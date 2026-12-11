use crate::darkdb::remap_trapflags_script;
use crate::overlay::OVERLAY_SCRIPTS;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScriptSupport {
    Native(String),
    T2Squirrel,
    FmSquirrel,
    Missing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModuleSupport {
    Native64,
    T2SquirrelEmulated,
    Unsupported32Bit,
}

pub struct ScriptCatalog {
    native_modules: BTreeSet<String>,
    native_scripts: HashMap<String, String>,
    t2_squirrel_scripts: HashSet<String>,
    fm_squirrel_scripts: HashSet<String>,
}

struct PeSection {
    name: [u8; 8],
    vaddr: u32,
    vsize: u32,
    rptr: u32,
    rsize: u32,
}

struct Pe64Image<'a> {
    bytes: &'a [u8],
    image_base: u64,
    sections: Vec<PeSection>,
}

fn read_u16_le(b: &[u8], off: usize) -> Option<u16> {
    let s = b.get(off..off.checked_add(2)?)?;
    Some(u16::from_le_bytes([s[0], s[1]]))
}

fn read_u32_le(b: &[u8], off: usize) -> Option<u32> {
    let s = b.get(off..off.checked_add(4)?)?;
    Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn read_u64_le(b: &[u8], off: usize) -> Option<u64> {
    let s = b.get(off..off.checked_add(8)?)?;
    Some(u64::from_le_bytes([
        s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
    ]))
}

impl<'a> Pe64Image<'a> {
    fn parse(bytes: &'a [u8]) -> Option<Self> {
        if bytes.len() < 0x40 || &bytes[0..2] != b"MZ" {
            return None;
        }
        let pe_off = read_u32_le(bytes, 0x3c)? as usize;
        if bytes.get(pe_off..pe_off.checked_add(24)?)? != &bytes[pe_off..pe_off + 24] {
            return None;
        }
        if bytes.get(pe_off..pe_off + 4)? != b"PE\0\0" {
            return None;
        }
        let num_sec = read_u16_le(bytes, pe_off + 6)? as usize;
        let opt_sz = read_u16_le(bytes, pe_off + 20)? as usize;
        let opt_off = pe_off + 24;
        if read_u16_le(bytes, opt_off)? != 0x20b {
            return None; // Only PE32+
        }
        let image_base = read_u64_le(bytes, opt_off + 24)?;
        let sec_table = opt_off.checked_add(opt_sz)?;

        let mut sections = Vec::with_capacity(num_sec);
        for i in 0..num_sec {
            let soff = sec_table.checked_add(i.checked_mul(40)?)?;
            let sh = bytes.get(soff..soff.checked_add(40)?)?;
            let mut name = [0u8; 8];
            name.copy_from_slice(&sh[0..8]);
            sections.push(PeSection {
                name,
                vsize: read_u32_le(sh, 8)?,
                vaddr: read_u32_le(sh, 12)?,
                rsize: read_u32_le(sh, 16)?,
                rptr: read_u32_le(sh, 20)?,
            });
        }

        Some(Self {
            bytes,
            image_base,
            sections,
        })
    }

    fn va_to_file_off(&self, va: u64) -> Option<usize> {
        let rva = va.checked_sub(self.image_base)?;
        if rva > u32::MAX as u64 {
            return None;
        }
        let rva = rva as u32;
        for sec in &self.sections {
            let end = sec.vaddr.saturating_add(sec.rsize);
            if rva >= sec.vaddr && rva < end {
                return Some((sec.rptr + (rva - sec.vaddr)) as usize);
            }
        }
        None
    }

    fn va_in_text(&self, va: u64) -> bool {
        let Some(rva) = va.checked_sub(self.image_base) else {
            return false;
        };
        if rva > u32::MAX as u64 {
            return false;
        }
        let rva = rva as u32;
        self.sections.iter().any(|sec| {
            sec.name.starts_with(b".text")
                && rva >= sec.vaddr
                && rva < sec.vaddr.saturating_add(sec.vsize.max(sec.rsize))
        })
    }

    fn read_c_ident(&self, va: u64) -> Option<String> {
        let off = self.va_to_file_off(va)?;
        let tail = self.bytes.get(off..)?;
        let max_scan = tail.len().min(64);
        let nul = tail[..max_scan].iter().position(|&b| b == 0)?;
        if nul == 0 {
            return None;
        }
        let slice = &tail[..nul];
        if !(slice[0].is_ascii_alphabetic() || slice[0] == b'_') {
            return None;
        }
        if slice.iter().all(|&b| b.is_ascii_alphanumeric() || b == b'_') {
            Some(String::from_utf8_lossy(slice).into_owned())
        } else {
            None
        }
    }

    fn read_ascii(&self, va: u64) -> Option<&str> {
        let off = self.va_to_file_off(va)?;
        let tail = self.bytes.get(off..)?;
        let max_scan = tail.len().min(64);
        let nul = tail[..max_scan].iter().position(|&b| b == 0)?;
        if nul == 0 {
            return None;
        }
        let slice = &tail[..nul];
        if slice.iter().all(|&b| (32..127).contains(&b)) {
            std::str::from_utf8(slice).ok()
        } else {
            None
        }
    }
}

/// Extracts registered `sScrClassDesc` script names from standard 64-bit Dark OSM DLLs
/// (such as `gen-windows-x86_64.dll` and `convict-windows-x86_64.dll`).
pub(crate) fn extract_sscr_class_names(dll_bytes: &[u8]) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let Some(img) = Pe64Image::parse(dll_bytes) else {
        return found;
    };
    for sec in &img.sections {
        if !(sec.name.starts_with(b".data") || sec.name.starts_with(b".rdata")) {
            continue;
        }
        let start = sec.rptr as usize;
        let end = start.saturating_add(sec.rsize as usize).min(dll_bytes.len());
        let mut off = start;
        while off + 32 <= end {
            let m_va = read_u64_le(dll_bytes, off).unwrap_or(0);
            let n_va = read_u64_le(dll_bytes, off + 8).unwrap_or(0);
            let b_va = read_u64_le(dll_bytes, off + 16).unwrap_or(0);
            let f_va = read_u64_le(dll_bytes, off + 24).unwrap_or(0);
            if (m_va == 0 || img.read_ascii(m_va).is_some()) && img.va_in_text(f_va) {
                if let (Some(name), Some(_base)) = (img.read_c_ident(n_va), img.read_c_ident(b_va)) {
                    found.insert(name);
                }
            }
            off += 8;
        }
    }
    found
}

fn collect_rtti_nvscript_names(data: &[u8], out: &mut BTreeSet<String>) {
    let needle = b".?AVcScr_";
    let mut pos = 0usize;
    while let Some(idx) = data[pos..].windows(needle.len()).position(|w| w == needle) {
        let start = pos + idx + needle.len();
        if let Some(end_rel) = data[start..data.len().min(start + 64)]
            .windows(2)
            .position(|w| w == b"@@")
        {
            if end_rel > 0 {
                let s = &data[start..start + end_rel];
                if s.iter().all(|&b| b.is_ascii_alphanumeric() || b == b'_') {
                    out.insert(String::from_utf8_lossy(s).into_owned());
                }
            }
        }
        pos = start;
    }
}

fn collect_nv_string_names(data: &[u8], out: &mut BTreeSet<String>) {
    for slice in data.split(|&b| b == 0) {
        if slice.len() >= 4
            && slice.len() <= 48
            && slice.starts_with(b"NV")
            && slice[2].is_ascii_uppercase()
            && slice[3..].iter().all(|&b| b.is_ascii_alphanumeric() || b == b'_')
        {
            out.insert(String::from_utf8_lossy(slice).into_owned());
        }
    }
}

/// Extracts `NV*` script class names from Nightdive's `nvscript-windows-x86_64.dll`
/// via RTTI `.?AVcScr_<Name>@@` symbols and `.rdata` `NV*` identifiers.
pub(crate) fn extract_nvscript_class_names(dll_bytes: &[u8]) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    collect_rtti_nvscript_names(dll_bytes, &mut found);
    if let Some(img) = Pe64Image::parse(dll_bytes) {
        for sec in &img.sections {
            if sec.name.starts_with(b".rdata") {
                let start = sec.rptr as usize;
                let end = start.saturating_add(sec.rsize as usize).min(dll_bytes.len());
                if start < end {
                    collect_nv_string_names(&dll_bytes[start..end], &mut found);
                }
            }
        }
    } else {
        collect_nv_string_names(dll_bytes, &mut found);
    }
    found
}

/// Extracts `class <Ident> extends ...` names from a Squirrel `.nut` script.
pub(crate) fn extract_squirrel_classes(nut_text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for line in nut_text.lines() {
        let code = line.split("//").next().unwrap_or("").trim();
        let Some(rest) = code.strip_prefix("class") else {
            continue;
        };
        if !rest.starts_with(char::is_whitespace) {
            continue;
        }
        let mut tokens = rest.split_whitespace();
        let Some(name_tok) = tokens.next() else {
            continue;
        };
        let Some(next_tok) = tokens.next() else {
            continue;
        };
        if next_tok == "extends"
            && !name_tok.is_empty()
            && name_tok
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            out.insert(name_tok.to_string());
        }
    }
    out
}

impl ScriptCatalog {
    pub(crate) fn load(remaster_dir: Option<&Path>, fm_squirrel_sources: &[String]) -> Self {
        let mut native_modules = BTreeSet::new();
        let mut native_scripts: HashMap<String, String> = HashMap::new();

        if let Some(dir) = remaster_dir {
            if let Ok(rd) = fs::read_dir(dir) {
                for dent in rd.flatten() {
                    let path = dent.path();
                    if !path.is_file() {
                        continue;
                    }
                    let Some(fname) = path.file_name().and_then(|n| n.to_str()) else {
                        continue;
                    };
                    let low = fname.to_ascii_lowercase();
                    let Some(mod_stem) = low.strip_suffix("-windows-x86_64.dll") else {
                        continue;
                    };
                    native_modules.insert(mod_stem.to_string());
                    let Ok(bytes) = fs::read(&path) else {
                        continue;
                    };
                    let mut names = extract_sscr_class_names(&bytes);
                    if mod_stem == "nvscript" {
                        names.extend(extract_nvscript_class_names(&bytes));
                    }
                    for name in names {
                        native_scripts
                            .entry(name.to_ascii_lowercase())
                            .or_insert_with(|| mod_stem.to_string());
                    }
                }
            }
        }

        let mut t2_squirrel_scripts = HashSet::new();
        for ov in OVERLAY_SCRIPTS {
            let txt = String::from_utf8_lossy(ov.bytes);
            for cls in extract_squirrel_classes(&txt) {
                t2_squirrel_scripts.insert(cls.to_ascii_lowercase());
            }
        }

        let mut fm_squirrel_scripts = HashSet::new();
        for src in fm_squirrel_sources {
            for cls in extract_squirrel_classes(src) {
                fm_squirrel_scripts.insert(cls.to_ascii_lowercase());
            }
        }

        Self {
            native_modules,
            native_scripts,
            t2_squirrel_scripts,
            fm_squirrel_scripts,
        }
    }

    pub(crate) fn native_module_count(&self) -> usize {
        self.native_modules.len()
    }

    pub(crate) fn classify_script(&self, name: &str) -> ScriptSupport {
        let low = name.to_ascii_lowercase();
        if self.fm_squirrel_scripts.contains(&low) {
            return ScriptSupport::FmSquirrel;
        }
        if let Some(remapped) = remap_trapflags_script(name) {
            if self
                .t2_squirrel_scripts
                .contains(&remapped.to_ascii_lowercase())
            {
                return ScriptSupport::T2Squirrel;
            }
        }
        if self.t2_squirrel_scripts.contains(&low) {
            return ScriptSupport::T2Squirrel;
        }
        if let Some(mod_name) = self.native_scripts.get(&low) {
            return ScriptSupport::Native(mod_name.clone());
        }
        ScriptSupport::Missing
    }

    pub(crate) fn classify_module(&self, module: &str) -> ModuleSupport {
        let mut low = module.trim().to_ascii_lowercase();
        if let Some(stripped) = low.strip_suffix(".osm") {
            low = stripped.to_string();
        }
        if self.native_modules.contains(&low) {
            return ModuleSupport::Native64;
        }
        if matches!(
            low.as_str(),
            "archer"
                | "miss1"
                | "miss2"
                | "miss3"
                | "miss4"
                | "miss5"
                | "miss6"
                | "miss7"
                | "miss8"
                | "miss9"
                | "miss10"
                | "miss11"
                | "miss12"
                | "miss13"
                | "miss14"
                | "miss15"
                | "miss16"
                | "miss18"
                | "miss19"
        ) {
            return ModuleSupport::T2SquirrelEmulated;
        }
        ModuleSupport::Unsupported32Bit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_squirrel_classes_and_t2_emulation() {
        let sample = "// class Ignored extends Foo\nclass CustomTrap extends SqRootScript {\n}\n  class HelperDoor extends Door\n";
        let classes = extract_squirrel_classes(sample);
        assert!(classes.contains("CustomTrap"));
        assert!(classes.contains("HelperDoor"));
        assert!(!classes.contains("Ignored"));

        let cat = ScriptCatalog::load(None, &[sample.to_string()]);
        assert_eq!(cat.classify_script("CustomTrap"), ScriptSupport::FmSquirrel);
        assert_eq!(cat.classify_script("TrapRelay"), ScriptSupport::T2Squirrel);
        assert_eq!(cat.classify_script("Phantom"), ScriptSupport::T2Squirrel);
        assert_eq!(cat.classify_script("UnknownModTrap"), ScriptSupport::Missing);
        assert_eq!(cat.classify_module("tnhScript"), ModuleSupport::Unsupported32Bit);
        assert_eq!(cat.classify_module("miss16.osm"), ModuleSupport::T2SquirrelEmulated);
    }

    #[test]
    fn test_extract_nvscript_names_fallback() {
        let blob = b"\0.?AVcScr_NVRelayTrap@@\0.?AVcScr_NVBookHack@@\0\0NVRelayTrap2\0bad_nv\0";
        let names = extract_nvscript_class_names(blob);
        assert!(names.contains("NVRelayTrap"));
        assert!(names.contains("NVBookHack"));
        assert!(names.contains("NVRelayTrap2"));
        assert!(!names.contains("bad_nv"));
    }
}
