use crate::darkdb::{
    generate_trapflags_dml, is_t1_colliding_mission_module, parse_dark_db,
    sanitize_t2_mis_scr_modules,
};
use crate::detect::{find_ci_path, T2_MISSION_NUMS};
use crate::dml::{ensure_script_directives, extract_unfingerprinted_dbmod_scripts, patch_dml_content};
use crate::ffmpeg::{convert_movies_parallel, extract_mission_thumbs_only, MovieJob};
use crate::imgconv::{
    composite_map_highlight_pcx_to_png, dds_to_png, decode_pcx_to_rgba, make_campaign_image_png,
    resize_png_to_thumb,
};
use crate::overlay::{
    OVERLAY_DMLS, OVERLAY_MATERIALS, OVERLAY_META, OVERLAY_SCRIPTS, STOCK_DARK_GAM_DML,
    T2WHEEL_DLL_BYTES, T2WHEEL_DLL_NAME, T2WHEEL_MOD_FILES, T2WHEEL_MOD_KPF_NAME,
};
use image::RgbaImage;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use walkdir::WalkDir;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

#[derive(Clone, Debug)]
pub struct BuildOptions {
    pub skip_movies: bool,
    pub include_t2fix: bool,
    pub unshadow_tier1: bool,
    pub unshadow_tier2: bool,
    pub clean_tier3: bool,
}

impl Default for BuildOptions {
    fn default() -> Self {
        Self {
            skip_movies: false,
            include_t2fix: true,
            unshadow_tier1: true,
            unshadow_tier2: true,
            clean_tier3: true,
        }
    }
}

#[derive(Clone, Debug)]
pub struct BuildConfig {
    pub t2_dir: PathBuf,
    pub remaster_dir: PathBuf,
    pub output_kpf: PathBuf,
    pub ffmpeg_path: Option<PathBuf>,
    pub options: BuildOptions,
}

#[derive(Clone, Debug, Default)]
pub struct VerificationReport {
    pub total_entries: usize,
    pub total_bytes: u64,
    pub non_stored_count: usize,
    pub duplicate_count: usize,
    pub avi_count: usize,
    pub dds_count: usize,
    pub osm_count: usize,
    pub has_init_nut: bool,
    pub bad_receptron_count: usize,
    pub plus_plus_receptron_count: usize,
    pub nut_count: usize,
}

impl VerificationReport {
    pub fn is_ok(&self) -> bool {
        self.total_entries > 0
            && self.non_stored_count == 0
            && self.duplicate_count == 0
            && self.avi_count == 0
            && self.dds_count == 0
            && self.osm_count == 0
            && !self.has_init_nut
            && self.bad_receptron_count == 0
            && self.nut_count >= OVERLAY_SCRIPTS.len()
    }
}

pub(crate) enum SourceEntry {
    Disk(PathBuf),
    ZipIdx {
        zip_path: PathBuf,
        idx: usize,
        size: u64,
        crc: u32,
    },
    Memory(Vec<u8>),
}

impl SourceEntry {
    pub(crate) fn read_bytes(&self, opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>) -> Result<Vec<u8>, String> {
        match self {
            SourceEntry::Disk(p) => fs::read(p).map_err(|e| format!("Read {}: {}", p.display(), e)),
            SourceEntry::ZipIdx { zip_path, idx, .. } => {
                if !opened_zips.contains_key(zip_path) {
                    let f = File::open(zip_path).map_err(|e| format!("Open {}: {}", zip_path.display(), e))?;
                    let za = ZipArchive::new(f).map_err(|e| format!("Zip {}: {}", zip_path.display(), e))?;
                    opened_zips.insert(zip_path.clone(), za);
                }
                let za = opened_zips.get_mut(zip_path).unwrap();
                let mut entry = za.by_index(*idx).map_err(|e| e.to_string())?;
                let mut buf = Vec::with_capacity(entry.size() as usize);
                entry.read_to_end(&mut buf).map_err(|e| e.to_string())?;
                Ok(buf)
            }
            SourceEntry::Memory(b) => Ok(b.clone()),
        }
    }

    fn size_and_crc(&self, _opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>) -> Result<(u64, u32), String> {
        match self {
            SourceEntry::ZipIdx { size, crc, .. } => Ok((*size, *crc)),
            SourceEntry::Disk(p) => {
                let f = File::open(p).map_err(|e| e.to_string())?;
                let meta = f.metadata().map_err(|e| e.to_string())?;
                let mut reader = std::io::BufReader::new(f);
                let mut h = crc32fast::Hasher::new();
                let mut buf = [0u8; 65536];
                loop {
                    let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
                    if n == 0 {
                        break;
                    }
                    h.update(&buf[..n]);
                }
                Ok((meta.len(), h.finalize()))
            }
            SourceEntry::Memory(b) => {
                let mut h = crc32fast::Hasher::new();
                h.update(b);
                Ok((b.len() as u64, h.finalize()))
            }
        }
    }
}

pub(crate) struct StagedEntry {
    pub(crate) canon_path: String,
    pub(crate) src: SourceEntry,
}

/// Maps a Thief II .crf filename stem to its archive VFS subdirectory prefix.
pub fn crf_prefix(crf_stem_lower: &str) -> Option<&'static str> {
    match crf_stem_lower {
        "bitmap" => Some("bitmap/"),
        "books" => Some("books/"),
        "camera" => Some("camera/"),
        "editor" => Some("editor/"),
        "fam" => Some("fam/"),
        "intrface" => Some("intrface/"),
        "mesh" => Some("mesh/"),
        "motions" => Some("motions/"),
        "obj" => Some("obj/"),
        "pal" => Some("pal/"),
        "snd" | "snd2" => Some("snd/"),
        "song" => Some("song/"),
        "strings" => Some("strings/"),
        _ => None,
    }
}

fn load_kpf_catalog_with_indices(
    path: Option<&Path>,
) -> (HashMap<String, (u64, u32)>, HashMap<String, usize>) {
    let mut map = HashMap::new();
    let mut indices = HashMap::new();
    let Some(p) = path else {
        return (map, indices);
    };
    let Ok(f) = File::open(p) else {
        return (map, indices);
    };
    let Ok(mut za) = ZipArchive::new(f) else {
        return (map, indices);
    };
    for i in 0..za.len() {
        if let Ok(e) = za.by_index_raw(i) {
            if !e.is_dir() {
                let norm = e.name().replace('\\', "/").to_ascii_lowercase();
                map.insert(norm.clone(), (e.size(), e.crc32()));
                indices.insert(norm, i);
            }
        }
    }
    (map, indices)
}

fn load_kpf_catalog(path: Option<PathBuf>) -> HashMap<String, (u64, u32)> {
    load_kpf_catalog_with_indices(path.as_deref()).0
}

pub(crate) fn add_zip_or_crf(
    archive_path: &Path,
    forced_prefix: Option<&str>,
    skip_thief1_dir: bool,
    entries: &mut BTreeMap<String, StagedEntry>,
) -> Result<(), String> {
    let f = File::open(archive_path).map_err(|e| format!("Open {}: {}", archive_path.display(), e))?;
    let mut za = ZipArchive::new(f).map_err(|e| format!("Open zip {}: {}", archive_path.display(), e))?;
    for i in 0..za.len() {
        let e = za.by_index_raw(i).map_err(|e| e.to_string())?;
        if e.is_dir() {
            continue;
        }
        let raw_name = e.name().replace('\\', "/");
        let rel = raw_name.trim_start_matches('/');
        if rel.is_empty() {
            continue;
        }
        let rel_low = rel.to_ascii_lowercase();
        if skip_thief1_dir && rel_low.starts_with("thief1/") {
            continue;
        }

        let canon = match forced_prefix {
            Some(pfx) if !rel_low.starts_with(pfx) => format!("{}{}", pfx, rel),
            _ => rel.to_string(),
        };
        let key = canon.to_ascii_lowercase();
        entries.insert(
            key,
            StagedEntry {
                canon_path: canon,
                src: SourceEntry::ZipIdx {
                    zip_path: archive_path.to_path_buf(),
                    idx: i,
                    size: e.size(),
                    crc: e.crc32(),
                },
            },
        );
    }
    Ok(())
}

fn add_loose_dir(
    dir_path: &Path,
    vfs_prefix: &str,
    skip_thief1_dir: bool,
    entries: &mut BTreeMap<String, StagedEntry>,
) {
    for dent in WalkDir::new(dir_path).into_iter().flatten() {
        if !dent.file_type().is_file() {
            continue;
        }
        let Ok(rel) = dent.path().strip_prefix(dir_path) else {
            continue;
        };
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        let rel_low = rel_str.to_ascii_lowercase();
        if skip_thief1_dir && rel_low.starts_with("thief1/") {
            continue;
        }
        let canon = if vfs_prefix.is_empty() {
            rel_str
        } else {
            format!("{}/{}", vfs_prefix.trim_end_matches('/'), rel_str)
        };
        let key = canon.to_ascii_lowercase();
        entries.insert(
            key,
            StagedEntry {
                canon_path: canon,
                src: SourceEntry::Disk(dent.path().to_path_buf()),
            },
        );
    }
}

fn parse_cam_mod_paths(t2_dir: &Path) -> Vec<PathBuf> {
    let Some(ini_path) = find_ci_path(t2_dir, &["cam_mod.ini"]) else {
        return Vec::new();
    };
    let Ok(txt) = fs::read_to_string(ini_path) else {
        return Vec::new();
    };
    let mut mods = Vec::new();
    for line in txt.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with(';') {
            continue;
        }
        let mut parts = trimmed.splitn(2, char::is_whitespace);
        let key = parts.next().unwrap_or("").to_ascii_lowercase();
        let val = parts.next().unwrap_or("").trim();
        if matches!(key.as_str(), "uber_mod_path" | "mod_path") {
            for item in val.split('+') {
                let cleaned = item.trim().replace('\\', "/");
                if cleaned.is_empty() {
                    continue;
                }
                if let Some(p) = find_ci_path(t2_dir, &cleaned.split('/').collect::<Vec<_>>()) {
                    mods.push(p);
                }
            }
        }
    }
    // In cam_mod.ini, highest priority is first; reverse so later overwrites earlier
    mods.reverse();
    mods
}

fn parse_darkinst_resname_base(t2_dir: &Path) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(cfg_path) = find_ci_path(t2_dir, &["darkinst.cfg"]) {
        if let Ok(txt) = fs::read_to_string(cfg_path) {
            for line in txt.lines() {
                let trimmed = line.trim();
                if trimmed.is_empty() || trimmed.starts_with(';') {
                    continue;
                }
                let mut parts = trimmed.splitn(2, char::is_whitespace);
                let key = parts.next().unwrap_or("").to_ascii_lowercase();
                let val = parts.next().unwrap_or("").trim();
                if key == "resname_base" {
                    for item in val.split('+') {
                        let cleaned = item.trim().replace('\\', "/");
                        let segs: Vec<&str> = cleaned
                            .split('/')
                            .filter(|s| !s.is_empty() && *s != ".")
                            .collect();
                        if segs.is_empty() {
                            continue;
                        }
                        if let Some(p) = find_ci_path(t2_dir, &segs).filter(|p| p.is_dir()) {
                            dirs.push(p);
                        }
                    }
                }
            }
        }
    }
    // In darkinst.cfg, highest priority is first; reverse so later overwrites earlier.
    dirs.reverse();

    if dirs.is_empty() {
        for segs in [&["RES"][..], &["RES", "RESPATCH"][..]] {
            if let Some(p) = find_ci_path(t2_dir, segs).filter(|p| p.is_dir()) {
                dirs.push(p);
            }
        }
    }

    let mut deduped = Vec::new();
    for d in dirs {
        if !deduped.contains(&d) {
            deduped.push(d);
        }
    }
    deduped
}

fn read_f32_le(bytes: &[u8], off: usize) -> f32 {
    f32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]])
}

fn read_u16_le(bytes: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([bytes[off], bytes[off + 1]])
}

fn read_u32_le(bytes: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]])
}

/// Moves recessed Y=0 front/back textured quads on stock Thief II `dor18x24.bin` /
/// `dor18x12.bin` models outward to the existing Y=±half_y corner vertices (`d = -half_y`).
/// Without this (or T2Fix's RES/RESPATCH override), those faces sit coplanar with the closed
/// `Blocks Vision` door portal plane and render solid black in Remastered.
fn patch_recessed_bay_door_bin(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() < 122 || &bytes[0..4] != b"LGMD" || read_u32_le(bytes, 4) != 4 {
        return None;
    }
    let npg = read_u16_le(bytes, 60) as usize;
    let pt_o = read_u32_le(bytes, 86) as usize;
    let lgt_o = read_u32_le(bytes, 90) as usize;
    let norm_o = read_u32_le(bytes, 94) as usize;
    let pgon_o = read_u32_le(bytes, 98) as usize;
    let node_o = read_u32_le(bytes, 102) as usize;
    if !(pt_o < lgt_o && lgt_o <= norm_o && norm_o <= pgon_o && pgon_o <= node_o && node_o <= bytes.len()) {
        return None;
    }

    let vert_count = (lgt_o - pt_o) / 12;
    let light_count = (norm_o - lgt_o) / 8;
    let norm_count = (pgon_o - norm_o) / 12;
    if vert_count == 0 || norm_count == 0 {
        return None;
    }

    let mut verts = Vec::with_capacity(vert_count);
    for i in 0..vert_count {
        let off = pt_o + i * 12;
        verts.push((read_f32_le(bytes, off), read_f32_le(bytes, off + 4), read_f32_le(bytes, off + 8)));
    }
    let half_y = verts.iter().map(|v| v.1.abs()).fold(0.0_f32, f32::max);
    if half_y < 0.1 {
        return None;
    }

    let mut norms = Vec::with_capacity(norm_count);
    for i in 0..norm_count {
        let off = norm_o + i * 12;
        norms.push((read_f32_le(bytes, off), read_f32_le(bytes, off + 4), read_f32_le(bytes, off + 8)));
    }

    let mut out = bytes.to_vec();
    let mut patched_any = false;
    let mut p = pgon_o;
    for _ in 0..npg {
        if p + 12 > node_o {
            return None;
        }
        let ptype = out[p + 4];
        let nverts = out[p + 5] as usize;
        let norm_idx = read_u16_le(&out, p + 6) as usize;
        let d = read_f32_le(&out, p + 8);
        let is_textured = (ptype & 3) == 3;
        let step = 12 + nverts * if is_textured { 6 } else { 4 } + 1;
        if p + step > node_o {
            return None;
        }

        if nverts == 4 && is_textured && norm_idx < norms.len() && d.abs() < 0.01 {
            let (nx, ny, nz) = norms[norm_idx];
            if nx.abs() < 0.01 && nz.abs() < 0.01 && ny.abs() > 0.99 {
                let target_y = if ny > 0.0 { half_y } else { -half_y };
                let mut mapped: Vec<(usize, usize, usize)> = Vec::with_capacity(4);
                let mut all_valid = true;
                for k in 0..4 {
                    let v_idx = read_u16_le(&out, p + 12 + k * 2) as usize;
                    let l_idx = read_u16_le(&out, p + 12 + 8 + k * 2) as usize;
                    if v_idx >= verts.len() || verts[v_idx].1.abs() >= 0.01 {
                        all_valid = false;
                        break;
                    }
                    let (vx, _, vz) = verts[v_idx];
                    let mut matches = verts.iter().enumerate().filter(|(_, v)| {
                        (v.0 - vx).abs() < 0.01
                            && (v.1 - target_y).abs() < 0.01
                            && (v.2 - vz).abs() < 0.01
                    });
                    let Some((new_v, _)) = matches.next() else {
                        all_valid = false;
                        break;
                    };
                    if matches.next().is_some() {
                        all_valid = false;
                        break;
                    }
                    mapped.push((v_idx, new_v, l_idx));
                }
                if all_valid {
                    out[p + 8..p + 12].copy_from_slice(&(-half_y).to_le_bytes());
                    for (k, (old_v, new_v, l_idx)) in mapped.into_iter().enumerate() {
                        out[p + 12 + k * 2..p + 12 + k * 2 + 2]
                            .copy_from_slice(&(new_v as u16).to_le_bytes());
                        if l_idx < light_count {
                            let lv_off = lgt_o + l_idx * 8 + 2;
                            if read_u16_le(&out, lv_off) as usize == old_v {
                                out[lv_off..lv_off + 2]
                                    .copy_from_slice(&(new_v as u16).to_le_bytes());
                            }
                        }
                    }
                    patched_any = true;
                }
            }
        }
        p += step;
    }

    if patched_any {
        Some(out)
    } else {
        None
    }
}

fn is_t2_flipped_sconce_bin(low: &str) -> bool {
    matches!(
        low,
        "obj/newt01.bin"
            | "obj/newt02.bin"
            | "obj/newt03.bin"
            | "obj/newt04.bin"
            | "obj/newt05.bin"
    )
}

fn is_t2_inverted_slider_bin(low: &str) -> bool {
    low == "obj/swchup.bin"
}

fn neg_f32_le(buf: &mut [u8], off: usize) {
    let v = -read_f32_le(buf, off);
    buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

fn neg_s10(v: u32) -> u32 {
    let raw = (v & 0x3ff) as i32;
    let signed = if raw >= 512 { raw - 1024 } else { raw };
    ((-signed).clamp(-511, 511) as u32) & 0x3ff
}

/// Flips `subobj[1]`'s sliding axis and origin on a 2+-subobject LGMD v4 model so joint
/// parameter `p` maps to the opposite endpoint `min_range + max_range - p` while keeping
/// triangle winding (`det = +1`), world-space vertex positions/normals, and polygon plane
/// distances invariant.
fn invert_lgmd_v4_slider_subobj(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() < 122 || &bytes[0..4] != b"LGMD" || read_u32_le(bytes, 4) != 4 {
        return None;
    }
    let nv = read_u16_le(bytes, 62) as usize;
    let nvhots = bytes[68] as usize;
    let nobjs = bytes[69] as usize;
    if nobjs < 2 {
        return None;
    }

    let obj_o = read_u32_le(bytes, 70) as usize;
    let vhot_o = read_u32_le(bytes, 82) as usize;
    let pt_o = read_u32_le(bytes, 86) as usize;
    let lgt_o = read_u32_le(bytes, 90) as usize;
    let norm_o = read_u32_le(bytes, 94) as usize;
    let pgon_o = read_u32_le(bytes, 98) as usize;
    let node_o = read_u32_le(bytes, 102) as usize;
    let mod_sz = read_u32_le(bytes, 106) as usize;

    let obj_end = obj_o.checked_add(nobjs.checked_mul(93)?)?;
    let vhot_end = vhot_o.checked_add(nvhots.checked_mul(16)?)?;
    let pt_end = pt_o.checked_add(nv.checked_mul(12)?)?;
    if obj_end > bytes.len()
        || vhot_end > pt_o
        || pt_end > lgt_o
        || lgt_o > norm_o
        || !(norm_o - lgt_o).is_multiple_of(8)
        || norm_o > pgon_o
        || !(pgon_o - norm_o).is_multiple_of(12)
        || pgon_o > node_o
        || node_o > mod_sz
        || mod_sz > bytes.len()
    {
        return None;
    }

    let light_cnt = (norm_o - lgt_o) / 8;
    let norm_cnt = (pgon_o - norm_o) / 12;

    let so = obj_o + 93;
    let mv = bytes[so + 8];
    let parm = read_u32_le(bytes, so + 9);
    let min_range = read_f32_le(bytes, so + 13);
    let max_range = read_f32_le(bytes, so + 17);
    let child = i16::from_le_bytes([bytes[so + 69], bytes[so + 70]]);
    if mv != 2 || parm != 0 || !min_range.is_finite() || !max_range.is_finite() || max_range <= min_range || child != -1 {
        return None;
    }

    let vhot_start = read_u16_le(bytes, so + 73) as usize;
    let num_vhots = read_u16_le(bytes, so + 75) as usize;
    let vert_start = read_u16_le(bytes, so + 77) as usize;
    let num_verts = read_u16_le(bytes, so + 79) as usize;
    let light_start = read_u16_le(bytes, so + 81) as usize;
    let num_lights = read_u16_le(bytes, so + 83) as usize;
    let norm_start = read_u16_le(bytes, so + 85) as usize;
    let num_norms = read_u16_le(bytes, so + 87) as usize;
    let node_start = read_u16_le(bytes, so + 89) as usize;
    let num_nodes = read_u16_le(bytes, so + 91) as usize;

    if vhot_start.checked_add(num_vhots)? > nvhots
        || vert_start.checked_add(num_verts)? > nv
        || light_start.checked_add(num_lights)? > light_cnt
        || norm_start.checked_add(num_norms)? > norm_cnt
        || num_nodes != 1
    {
        return None;
    }

    let n_off = node_o.checked_add(node_start)?;
    let n_hdr_end = n_off.checked_add(22)?;
    if n_hdr_end > mod_sz || bytes[n_off] != 4 || bytes[n_off + 1] != 1 {
        return None;
    }
    let node_cnt = read_u16_le(bytes, n_off + 20) as usize;
    if n_hdr_end.checked_add(node_cnt.checked_mul(2)?)? > mod_sz {
        return None;
    }

    let mut out = bytes.to_vec();

    // Shift origin to the opposite endpoint: pos_new = pos + (min_range + max_range) * r0.
    let span = min_range + max_range;
    let r0 = [
        read_f32_le(&out, so + 21),
        read_f32_le(&out, so + 25),
        read_f32_le(&out, so + 29),
    ];
    for (i, &axis) in r0.iter().enumerate() {
        let p_off = so + 57 + i * 4;
        let new_p = read_f32_le(&out, p_off) + span * axis;
        out[p_off..p_off + 4].copy_from_slice(&new_p.to_le_bytes());
    }

    // Rotate subobj[1]'s basis 180 degrees around local Z (negate r0 and r1; det stays +1).
    for i in 0..3 {
        neg_f32_le(&mut out, so + 21 + i * 4);
        neg_f32_le(&mut out, so + 33 + i * 4);
    }

    // Compensate subobj[1]'s local geometry by (x, y, z) -> (-x, -y, z).
    for i in vhot_start..vhot_start + num_vhots {
        let off = vhot_o + i * 16;
        neg_f32_le(&mut out, off + 4);
        neg_f32_le(&mut out, off + 8);
    }
    for i in vert_start..vert_start + num_verts {
        let off = pt_o + i * 12;
        neg_f32_le(&mut out, off);
        neg_f32_le(&mut out, off + 4);
    }
    for i in light_start..light_start + num_lights {
        let off = lgt_o + i * 8 + 4;
        let packed = read_u32_le(&out, off);
        let nx = neg_s10(packed >> 22);
        let ny = neg_s10(packed >> 12);
        let new_packed = (nx << 22) | (ny << 12) | (packed & 0xfff);
        out[off..off + 4].copy_from_slice(&new_packed.to_le_bytes());
    }
    for i in norm_start..norm_start + num_norms {
        let off = norm_o + i * 12;
        neg_f32_le(&mut out, off);
        neg_f32_le(&mut out, off + 4);
    }
    neg_f32_le(&mut out, n_off + 4);
    neg_f32_le(&mut out, n_off + 8);

    Some(out)
}

/// Rotates a static single-subobject, single-node LGMD v4 model 180 degrees around Z
/// `(x, y, z) -> (-x, -y, z)`. Under this rotation triangle winding (`det = +1`) and
/// polygon plane distances `d = n · p` are invariant.
fn rotate_lgmd_v4_z180(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() < 122 || &bytes[0..4] != b"LGMD" || read_u32_le(bytes, 4) != 4 {
        return None;
    }
    let nv = read_u16_le(bytes, 62) as usize;
    let nvhots = bytes[68] as usize;
    let nobjs = bytes[69] as usize;
    if nobjs != 1 {
        return None;
    }

    let obj_o = read_u32_le(bytes, 70) as usize;
    let vhot_o = read_u32_le(bytes, 82) as usize;
    let pt_o = read_u32_le(bytes, 86) as usize;
    let lgt_o = read_u32_le(bytes, 90) as usize;
    let norm_o = read_u32_le(bytes, 94) as usize;
    let pgon_o = read_u32_le(bytes, 98) as usize;
    let node_o = read_u32_le(bytes, 102) as usize;
    let mod_sz = read_u32_le(bytes, 106) as usize;

    let obj_end = obj_o.checked_add(93)?;
    let vhot_end = vhot_o.checked_add(nvhots.checked_mul(16)?)?;
    let pt_end = pt_o.checked_add(nv.checked_mul(12)?)?;
    let node_hdr_end = node_o.checked_add(22)?;
    if obj_end > bytes.len()
        || vhot_end > pt_o
        || pt_end > lgt_o
        || lgt_o > norm_o
        || !(norm_o - lgt_o).is_multiple_of(8)
        || norm_o > pgon_o
        || !(pgon_o - norm_o).is_multiple_of(12)
        || pgon_o > node_o
        || node_hdr_end > mod_sz
        || mod_sz > bytes.len()
    {
        return None;
    }

    // Require static subobject 0 with zero transform and single MD_NODE_RAW node.
    if bytes[obj_o + 8] != 0 || !bytes[obj_o + 21..obj_o + 69].iter().all(|&b| b == 0) {
        return None;
    }
    let node_cnt = read_u16_le(bytes, node_o + 20) as usize;
    if bytes[node_o] != 4 || node_hdr_end.checked_add(node_cnt.checked_mul(2)?)? != mod_sz {
        return None;
    }

    let mut out = bytes.to_vec();

    // Header bbox_max (24..36) and bbox_min (36..48): swap and negate X/Y, preserve Z.
    let old_bmax_x = read_f32_le(&out, 24);
    let old_bmax_y = read_f32_le(&out, 28);
    let old_bmin_x = read_f32_le(&out, 36);
    let old_bmin_y = read_f32_le(&out, 40);
    out[24..28].copy_from_slice(&(-old_bmin_x).to_le_bytes());
    out[28..32].copy_from_slice(&(-old_bmin_y).to_le_bytes());
    out[36..40].copy_from_slice(&(-old_bmax_x).to_le_bytes());
    out[40..44].copy_from_slice(&(-old_bmax_y).to_le_bytes());

    // Header center (48..60).
    neg_f32_le(&mut out, 48);
    neg_f32_le(&mut out, 52);

    // VHots: u32 id + (f32 x, y, z).
    for i in 0..nvhots {
        let off = vhot_o + i * 16;
        neg_f32_le(&mut out, off + 4);
        neg_f32_le(&mut out, off + 8);
    }

    // Vertices: (f32 x, y, z).
    for i in 0..nv {
        let off = pt_o + i * 12;
        neg_f32_le(&mut out, off);
        neg_f32_le(&mut out, off + 4);
    }

    // Lights: u16 mat, u16 pt, u32 packed 10-10-10 normal (X: 22..31, Y: 12..21, Z: 2..11).
    let light_cnt = (norm_o - lgt_o) / 8;
    for i in 0..light_cnt {
        let off = lgt_o + i * 8 + 4;
        let packed = read_u32_le(&out, off);
        let nx = neg_s10(packed >> 22);
        let ny = neg_s10(packed >> 12);
        let new_packed = (nx << 22) | (ny << 12) | (packed & 0xfff);
        out[off..off + 4].copy_from_slice(&new_packed.to_le_bytes());
    }

    // Polygon normals: (f32 nx, ny, nz).
    let norm_cnt = (pgon_o - norm_o) / 12;
    for i in 0..norm_cnt {
        let off = norm_o + i * 12;
        neg_f32_le(&mut out, off);
        neg_f32_le(&mut out, off + 4);
    }

    // MD_NODE_RAW bounding sphere center (node_o + 4..node_o + 12).
    neg_f32_le(&mut out, node_o + 4);
    neg_f32_le(&mut out, node_o + 8);

    Some(out)
}

pub(crate) fn is_authoring_junk(low: &str) -> bool {
    let junk_exts = [
        ".jbf", ".psd", ".exe", ".bat", ".1", ".foparchn", ".rc", ".lst", ".ind", ".map", ".mjo",
    ];
    if junk_exts.iter().any(|ext| low.ends_with(ext)) {
        return true;
    }
    let junk_paths = [
        "intrface/miss10/english/bak",
        "intrface/miss2/english/tags",
        "fam/city/dir.txt",
        "fam/city/dir2.txt",
        "fam/core_1/dir.txt",
        "fam/core_1/dir2.txt",
        "fam/core_2/dir.txt",
        "fam/core_2/dir2.txt",
        "motions/animlog.txt",
    ];
    if junk_paths.contains(&low) {
        return true;
    }
    low.starts_with("editor/") || low.starts_with("default/")
}

fn is_rtg_source_mesh(
    low: &str,
    src: &SourceEntry,
    opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>,
) -> bool {
    if !low.starts_with("mesh/") {
        return false;
    }
    let fname = low.rsplit('/').next().unwrap_or("");
    if fname.contains('.') {
        return false;
    }
    if let Ok(bytes) = src.read_bytes(opened_zips) {
        return bytes.starts_with(b"HEADER_TITLE Alias|Wavefront");
    }
    false
}

/// Returns true only for official Thief II campaign DML patches (missions 1, 2, 4..16 and dark.gam),
/// excluding third-party FM compatibility patches such as dbmods/miss_all/*.dml, t2x.gam.dml, etc.
pub fn is_official_t2_dml(low: &str) -> bool {
    if low == "dark.gam.dml" || low == "miss_all.dml" {
        return true;
    }
    if let Some(rest) = low.strip_prefix("miss").and_then(|s| s.strip_suffix(".mis.dml")) {
        if let Ok(n) = rest.parse::<u32>() {
            return T2_MISSION_NUMS.contains(&n);
        }
    }
    if let Some(sub) = low.strip_prefix("dbmods/") {
        if !sub.contains('/') && sub.contains("dark.gam") && sub.ends_with(".dml") {
            return true;
        }
        if sub.starts_with("dark.gam/") && sub.ends_with(".dml") {
            return true;
        }
        if let Some((dir, _file)) = sub.split_once('/') {
            if let Some(rest) = dir.strip_prefix("miss").and_then(|s| s.strip_suffix(".mis")) {
                if let Ok(n) = rest.parse::<u32>() {
                    return T2_MISSION_NUMS.contains(&n);
                }
            }
        }
    }
    false
}

pub(crate) struct RemasterCatalogs {
    thief: HashMap<String, (u64, u32)>,
    thiefee: HashMap<String, (u64, u32)>,
    mods_thiefee: HashMap<String, (u64, u32)>,
    mods_thiefee_path: Option<PathBuf>,
    mods_thiefee_idx: HashMap<String, usize>,
}

impl RemasterCatalogs {
    pub(crate) fn load(remaster_dir: &Path) -> Self {
        let mods_thiefee_path = find_ci_path(remaster_dir, &["mods", "thiefee.kpf"]);
        let (mods_thiefee, mods_thiefee_idx) =
            load_kpf_catalog_with_indices(mods_thiefee_path.as_deref());
        Self {
            thief: load_kpf_catalog(find_ci_path(remaster_dir, &["thief.kpf"])),
            thiefee: load_kpf_catalog(find_ci_path(remaster_dir, &["thiefee.kpf"])),
            mods_thiefee,
            mods_thiefee_path,
            mods_thiefee_idx,
        }
    }

    fn read_mods_thiefee_entry(
        &self,
        low: &str,
        opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>,
    ) -> Option<Vec<u8>> {
        let zip_path = self.mods_thiefee_path.clone()?;
        let idx = *self.mods_thiefee_idx.get(low)?;
        let (size, crc) = *self.mods_thiefee.get(low)?;
        SourceEntry::ZipIdx {
            zip_path,
            idx,
            size,
            crc,
        }
        .read_bytes(opened_zips)
        .ok()
    }

    pub(crate) fn contains_any(&self, low: &str) -> bool {
        self.thief.contains_key(low)
            || self.thiefee.contains_key(low)
            || self.mods_thiefee.contains_key(low)
    }

    pub(crate) fn snd_paths_by_basename(&self) -> HashMap<String, Vec<String>> {
        let mut by_bn: HashMap<String, Vec<String>> = HashMap::new();
        for map in [&self.thief, &self.thiefee, &self.mods_thiefee] {
            for k in map.keys() {
                if k.starts_with("snd/") && (k.ends_with(".wav") || k.ends_with(".ogg")) {
                    if let Some(bn) = k.rsplit('/').next() {
                        by_bn.entry(bn.to_string()).or_default().push(k.clone());
                    }
                }
            }
        }
        for paths in by_bn.values_mut() {
            paths.sort();
            paths.dedup();
        }
        by_bn
    }
}

pub(crate) fn stage_memory(
    entries: &mut BTreeMap<String, StagedEntry>,
    canon_path: impl Into<String>,
    bytes: Vec<u8>,
) {
    let canon_path = canon_path.into();
    entries.insert(
        canon_path.to_ascii_lowercase(),
        StagedEntry {
            canon_path,
            src: SourceEntry::Memory(bytes),
        },
    );
}

pub(crate) fn stage_disk(entries: &mut BTreeMap<String, StagedEntry>, canon_path: impl Into<String>, path: PathBuf) {
    let canon_path = canon_path.into();
    entries.insert(
        canon_path.to_ascii_lowercase(),
        StagedEntry {
            canon_path,
            src: SourceEntry::Disk(path),
        },
    );
}

pub(crate) fn is_ext_ci(path: &Path, ext: &str) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case(ext))
}

#[derive(Copy, Clone)]
enum DropTier {
    Always,
    Tier1,
    Tier2,
    Tier3,
}

impl DropTier {
    fn is_enabled(self, opts: &BuildOptions) -> bool {
        match self {
            DropTier::Always => true,
            DropTier::Tier1 => opts.unshadow_tier1,
            DropTier::Tier2 => opts.unshadow_tier2,
            DropTier::Tier3 => opts.clean_tier3,
        }
    }
}

type DropPredicate =
    fn(&str, &SourceEntry, &RemasterCatalogs, &mut HashMap<PathBuf, ZipArchive<File>>) -> bool;

struct DropRule {
    tier: DropTier,
    matches: DropPredicate,
}

fn drop_always_unsupported(
    low: &str,
    _src: &SourceEntry,
    _cats: &RemasterCatalogs,
    _opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>,
) -> bool {
    low.ends_with(".osm") || low == "sq_scripts/init.nut" || low.ends_with(".avi")
}

fn drop_tier3_junk_or_rtg(
    low: &str,
    src: &SourceEntry,
    _cats: &RemasterCatalogs,
    opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>,
) -> bool {
    is_authoring_junk(low) || is_rtg_source_mesh(low, src, opened_zips)
}

fn drop_tier3_remaster_duplicate(
    low: &str,
    src: &SourceEntry,
    cats: &RemasterCatalogs,
    opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>,
) -> bool {
    if low.ends_with(".dml") || low.ends_with(".mis") || low.ends_with(".gam") {
        return false;
    }
    let Ok((sz, crc)) = src.size_and_crc(opened_zips) else {
        return false;
    };
    cats.thief.get(low) == Some(&(sz, crc)) || cats.mods_thiefee.get(low) == Some(&(sz, crc))
}

fn drop_tier1_font(
    low: &str,
    _src: &SourceEntry,
    cats: &RemasterCatalogs,
    _opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>,
) -> bool {
    low.ends_with(".fon") && cats.thiefee.contains_key(low)
}

pub(crate) fn is_protected_remaster_ui_str(low: &str, cats: &RemasterCatalogs) -> bool {
    low.starts_with("intrface/")
        && low.ends_with(".str")
        && !low.contains("/miss")
        && low != "intrface/english/debrief.str"
        && low != "intrface/english/loadout.str"
        && cats.thiefee.contains_key(low)
}

fn drop_tier1_ui_str(
    low: &str,
    _src: &SourceEntry,
    cats: &RemasterCatalogs,
    _opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>,
) -> bool {
    is_protected_remaster_ui_str(low, cats)
}

fn drop_tier1_book_layout(
    low: &str,
    _src: &SourceEntry,
    cats: &RemasterCatalogs,
    _opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>,
) -> bool {
    low.starts_with("books/") && low.ends_with("/bookr.bin") && cats.mods_thiefee.contains_key(low)
}

fn drop_tier1_shared_sfx(
    low: &str,
    _src: &SourceEntry,
    cats: &RemasterCatalogs,
    _opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>,
) -> bool {
    low == "snd/sfx/bj_body1.wav" && cats.thief.contains_key(low)
}

fn drop_tier2_hd_model(
    low: &str,
    _src: &SourceEntry,
    cats: &RemasterCatalogs,
    _opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>,
) -> bool {
    if is_t2_flipped_sconce_bin(low) || is_t2_inverted_slider_bin(low) {
        return false;
    }
    (low.starts_with("mesh/") || (low.starts_with("obj/") && low.ends_with(".bin")))
        && cats.mods_thiefee.contains_key(low)
}

static DROP_RULES: &[DropRule] = &[
    DropRule { tier: DropTier::Always, matches: drop_always_unsupported },
    DropRule { tier: DropTier::Tier3, matches: drop_tier3_junk_or_rtg },
    DropRule { tier: DropTier::Tier3, matches: drop_tier3_remaster_duplicate },
    DropRule { tier: DropTier::Tier1, matches: drop_tier1_font },
    DropRule { tier: DropTier::Tier1, matches: drop_tier1_ui_str },
    DropRule { tier: DropTier::Tier1, matches: drop_tier1_book_layout },
    DropRule { tier: DropTier::Tier1, matches: drop_tier1_shared_sfx },
    DropRule { tier: DropTier::Tier2, matches: drop_tier2_hd_model },
];

fn should_drop_entry(
    low: &str,
    src: &SourceEntry,
    opts: &BuildOptions,
    cats: &RemasterCatalogs,
    opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>,
) -> bool {
    DROP_RULES
        .iter()
        .any(|rule| rule.tier.is_enabled(opts) && (rule.matches)(low, src, cats, opened_zips))
}

pub(crate) fn stage_t2_shared_base(
    t2_dir: &Path,
    entries: &mut BTreeMap<String, StagedEntry>,
) -> Result<(), String> {
    for res_dir in parse_darkinst_resname_base(t2_dir) {
        let mut crfs: Vec<PathBuf> = fs::read_dir(&res_dir)
            .map_err(|e| e.to_string())?
            .flatten()
            .map(|d| d.path())
            .filter(|p| is_ext_ci(p, "crf"))
            .collect();
        crfs.sort_by_key(|p| {
            let s = p.file_stem().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
            (s == "patch", s)
        });
        for crf in crfs {
            let stem = crf
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            add_zip_or_crf(&crf, crf_prefix(&stem), matches!(stem.as_str(), "ep" | "ep2"), entries)?;
        }
    }

    for dir_name in [
        "bitmap", "books", "camera", "fam", "intrface", "mesh", "motions", "obj", "pal", "snd",
        "song", "strings",
    ] {
        if let Some(d) = find_ci_path(t2_dir, &[dir_name]).filter(|p| p.is_dir()) {
            add_loose_dir(&d, dir_name, false, entries);
        }
    }

    for root_file in ["dark.gam", "motiondb.bin"] {
        if let Some(p) = find_ci_path(t2_dir, &[root_file]) {
            stage_disk(entries, root_file, p);
        }
    }
    Ok(())
}

fn stage_t2_official_missions(t2_dir: &Path, entries: &mut BTreeMap<String, StagedEntry>) {
    for &m in T2_MISSION_NUMS {
        let mname = format!("miss{}.mis", m);
        if let Some(p) = find_ci_path(t2_dir, &[&mname]) {
            stage_disk(entries, mname, p);
        }
    }
}

pub(crate) fn stage_t2fix_layers(
    t2_dir: &Path,
    entries: &mut BTreeMap<String, StagedEntry>,
    include_official_missions: bool,
) {
    if let Some(patch_dir) = find_ci_path(t2_dir, &["PATCH"]).filter(|p| p.is_dir()) {
        add_loose_dir(&patch_dir, "", true, entries);
    }

    for mod_path in parse_cam_mod_paths(t2_dir).into_iter().filter(|p| p.is_dir()) {
        let name_low = mod_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let skip_t1 = matches!(name_low.as_str(), "ep" | "ep2");
        add_loose_dir(&mod_path, "", skip_t1, entries);
        if let Ok(rd) = fs::read_dir(&mod_path) {
            for ip in rd.flatten().map(|d| d.path()).filter(|p| is_ext_ci(p, "crf")) {
                let _ = add_zip_or_crf(&ip, None, true, entries);
            }
        }
    }

    for dir_name in ["dbmods", "subtitles"] {
        if let Some(d) = find_ci_path(t2_dir, &[dir_name]).filter(|p| p.is_dir()) {
            add_loose_dir(&d, dir_name, false, entries);
        }
    }

    if let Ok(rd) = fs::read_dir(t2_dir) {
        for p in rd.flatten().map(|e| e.path()).filter(|p| p.is_file()) {
            let fname_opt = p
                .file_name()
                .and_then(|n| n.to_str())
                .filter(|s| s.to_ascii_lowercase().ends_with(".dml"))
                .map(str::to_string);
            if let Some(fname) = fname_opt {
                stage_disk(entries, fname, p);
            }
        }
    }

    if !include_official_missions {
        entries.retain(|low, _| {
            !is_official_mission_or_dml(low) && !is_official_t2_movie_subtitle(low)
        });
    }
}

fn is_official_t2_movie_subtitle(low: &str) -> bool {
    if !low.starts_with("subtitles/") {
        return false;
    }
    let fname = low.rsplit('/').next().unwrap_or("");
    fname == "movies.sub" || (fname.starts_with("movie_") && fname.ends_with(".srt"))
}

fn is_official_mission_or_dml(low: &str) -> bool {
    if low == "miss_all.dml" {
        return true;
    }
    if let Some(rest) = low.strip_prefix("miss").and_then(|s| s.strip_suffix(".mis")) {
        return rest.parse::<u32>().is_ok_and(|n| T2_MISSION_NUMS.contains(&n));
    }
    if let Some(rest) = low.strip_prefix("miss").and_then(|s| s.strip_suffix(".mis.dml")) {
        return rest.parse::<u32>().is_ok_and(|n| T2_MISSION_NUMS.contains(&n));
    }
    if let Some(sub) = low.strip_prefix("dbmods/") {
        if let Some((dir, _)) = sub.split_once('/') {
            if let Some(rest) = dir.strip_prefix("miss").and_then(|s| s.strip_suffix(".mis")) {
                return rest.parse::<u32>().is_ok_and(|n| T2_MISSION_NUMS.contains(&n));
            }
        }
    }
    false
}

pub(crate) fn extract_logo_pcx(
    entries: &BTreeMap<String, StagedEntry>,
    opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>,
) -> Option<Vec<u8>> {
    entries
        .get("intrface/english/main_1.pcx")
        .or_else(|| {
            entries
                .iter()
                .find(|(k, _)| {
                    k.starts_with("intrface/")
                        && k.ends_with("/main_1.pcx")
                        && !k.contains("/oldlogo/")
                })
                .map(|(_, v)| v)
        })
        .and_then(|e| e.src.read_bytes(opened_zips).ok())
}

fn parse_automap_highlight_pcx_path(low: &str) -> Option<(&str, &str, usize)> {
    if !low.starts_with("intrface/") || !low.ends_with(".pcx") {
        return None;
    }
    let (dir, fname) = low.rsplit_once('/')?;
    let b = fname.as_bytes();
    if b.len() != 12
        || b[0] != b'p'
        || !b[1..4].iter().all(u8::is_ascii_digit)
        || b[4] != b'r'
        || !b[5..8].iter().all(u8::is_ascii_digit)
        || &b[8..] != b".pcx"
    {
        return None;
    }
    let page_digits = &fname[1..4];
    let room_idx = fname[5..8].parse::<usize>().ok()?;
    Some((dir, page_digits, room_idx))
}

pub(crate) fn convert_automap_highlights(
    filtered: &mut BTreeMap<String, StagedEntry>,
    opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>,
) -> Result<(), String> {
    let matches: Vec<(String, String, String, String, usize)> = filtered
        .iter()
        .filter_map(|(low, item)| {
            let (dir, page_digits, room_idx) = parse_automap_highlight_pcx_path(low)?;
            Some((
                low.clone(),
                item.canon_path.clone(),
                dir.to_string(),
                page_digits.to_string(),
                room_idx,
            ))
        })
        .collect();

    if matches.is_empty() {
        return Ok(());
    }

    let mut page_cache: HashMap<String, Option<RgbaImage>> = HashMap::new();
    let mut rect_cache: HashMap<String, Option<Vec<[i16; 4]>>> = HashMap::new();

    for (low, canon_path, dir, page_digits, room_idx) in matches {
        let Some(item) = filtered.remove(&low) else {
            continue;
        };
        let raw = item.src.read_bytes(opened_zips)?;

        let page_base = format!("{}/page{}", dir, page_digits);
        let page_rgba = page_cache.entry(page_base.clone()).or_insert_with(|| {
            let pcx_key = format!("{}.pcx", page_base);
            if let Some(p_entry) = filtered.get(&pcx_key) {
                if let Ok(bytes) = p_entry.src.read_bytes(opened_zips) {
                    if let Ok(img) = decode_pcx_to_rgba(&bytes) {
                        return Some(img);
                    }
                }
            }
            for ext in ["png", "bmp", "tga"] {
                let key = format!("{}.{}", page_base, ext);
                if let Some(p_entry) = filtered.get(&key) {
                    if let Ok(bytes) = p_entry.src.read_bytes(opened_zips) {
                        if let Ok(img) = image::load_from_memory(&bytes) {
                            return Some(img.to_rgba8());
                        }
                    }
                }
            }
            None
        });

        let bin_key = format!("{}/p{}ra.bin", dir, page_digits);
        let rects = rect_cache.entry(bin_key.clone()).or_insert_with(|| {
            let b_entry = filtered.get(&bin_key)?;
            let bytes = b_entry.src.read_bytes(opened_zips).ok()?;
            let mut out = Vec::with_capacity(bytes.len() / 8);
            for chunk in bytes.as_chunks::<8>().0 {
                out.push([
                    i16::from_le_bytes([chunk[0], chunk[1]]),
                    i16::from_le_bytes([chunk[2], chunk[3]]),
                    i16::from_le_bytes([chunk[4], chunk[5]]),
                    i16::from_le_bytes([chunk[6], chunk[7]]),
                ]);
            }
            Some(out)
        });

        let rect = rects
            .as_ref()
            .and_then(|v| v.get(room_idx).copied())
            .map(|[x1, y1, x2, y2]| (x1, y1, x2, y2));
        let png = composite_map_highlight_pcx_to_png(&raw, page_rgba.as_ref(), rect)?;
        let new_canon = format!("{}.png", &canon_path[..canon_path.len() - 4]);
        stage_memory(filtered, new_canon, png);
    }

    Ok(())
}

pub(crate) fn filter_and_transform_entries(
    entries: BTreeMap<String, StagedEntry>,
    opts: &BuildOptions,
    cats: &RemasterCatalogs,
    opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>,
    keep_official_mission_dmls: bool,
) -> Result<BTreeMap<String, StagedEntry>, String> {
    let mut filtered: BTreeMap<String, StagedEntry> = BTreeMap::new();

    for (low, item) in entries {
        if should_drop_entry(&low, &item.src, opts, cats, opened_zips) {
            continue;
        }
        if low.ends_with(".dds") {
            let raw = item.src.read_bytes(opened_zips)?;
            let png = dds_to_png(&raw)?;
            let new_canon = format!("{}.png", &item.canon_path[..item.canon_path.len() - 4]);
            stage_memory(&mut filtered, new_canon, png);
            continue;
        }
        if low.ends_with(".dml") {
            let keep = if keep_official_mission_dmls {
                is_official_t2_dml(&low)
            } else {
                is_official_t2_dml(&low) && !is_official_mission_or_dml(&low)
            };
            if keep {
                let raw = item.src.read_bytes(opened_zips)?;
                let patched = patch_dml_content(&low, &raw);
                stage_memory(&mut filtered, item.canon_path, patched);
            }
            continue;
        }
        if low == "obj/dor18x24.bin" || low == "obj/dor18x12.bin" {
            let raw = item.src.read_bytes(opened_zips)?;
            if let Some(patched) = patch_recessed_bay_door_bin(&raw) {
                stage_memory(&mut filtered, item.canon_path, patched);
                continue;
            }
        }
        if opts.unshadow_tier2 && is_t2_flipped_sconce_bin(&low) {
            if let Some(rotated) = cats
                .read_mods_thiefee_entry(&low, opened_zips)
                .and_then(|ee| rotate_lgmd_v4_z180(&ee))
            {
                stage_memory(&mut filtered, item.canon_path, rotated);
                continue;
            }
        }
        if opts.unshadow_tier2 && is_t2_inverted_slider_bin(&low) {
            if let Some(inverted) = cats
                .read_mods_thiefee_entry(&low, opened_zips)
                .and_then(|ee| invert_lgmd_v4_slider_subobj(&ee))
            {
                stage_memory(&mut filtered, item.canon_path, inverted);
                continue;
            }
        }
        filtered.insert(low, item);
    }

    if !filtered.contains_key("dark.gam.dml") {
        stage_memory(&mut filtered, "dark.gam.dml", STOCK_DARK_GAM_DML.to_vec());
    }
    convert_automap_highlights(&mut filtered, opened_zips)?;
    Ok(filtered)
}

fn collect_movie_jobs(
    mov_dir: &Path,
    filtered: &mut BTreeMap<String, StagedEntry>,
) -> Result<Vec<MovieJob>, String> {
    let mut jobs = Vec::new();
    for p in fs::read_dir(mov_dir).map_err(|e| e.to_string())?.flatten().map(|d| d.path()) {
        if is_ext_ci(&p, "avi") {
            let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
            let thumb_m = stem
                .strip_prefix('b')
                .and_then(|s| s.parse::<u32>().ok())
                .filter(|n| T2_MISSION_NUMS.contains(n));
            jobs.push(MovieJob {
                stem_low: stem,
                avi_path: p,
                extract_thumb_miss: thumb_m,
            });
        } else if is_ext_ci(&p, "srt") {
            if let Some(fname) = p.file_name().and_then(|n| n.to_str()) {
                stage_disk(filtered, format!("movies/{}", fname.to_ascii_lowercase()), p);
            }
        }
    }
    Ok(jobs)
}

fn stage_movies_and_thumbs<F: FnMut(f32, &str) + Send>(
    cfg: &BuildConfig,
    work_tmp_dir: &Path,
    filtered: &mut BTreeMap<String, StagedEntry>,
    on_progress: &mut F,
) -> Result<HashMap<u32, Vec<u8>>, String> {
    let Some(mov_dir) = find_ci_path(&cfg.t2_dir, &["MOVIES"]) else {
        return Ok(HashMap::new());
    };
    if cfg.options.skip_movies {
        let thumbs = cfg
            .ffmpeg_path
            .as_deref()
            .map(|ff| extract_mission_thumbs_only(ff, &mov_dir, work_tmp_dir, T2_MISSION_NUMS))
            .unwrap_or_default();
        return Ok(thumbs);
    }

    let jobs = collect_movie_jobs(&mov_dir, filtered)?;
    if jobs.is_empty() {
        return Ok(HashMap::new());
    }

    let ff = cfg
        .ffmpeg_path
        .as_deref()
        .ok_or_else(|| "ffmpeg is required to convert .avi cutscenes (or pass --skip-movies)".to_string())?;
    on_progress(0.30, &format!("Converting {} AVI movies to VP9/Opus WEBM...", jobs.len()));

    let cb_mtx = Mutex::new(on_progress);
    let movies_res = convert_movies_parallel(ff, jobs, work_tmp_dir, |done, tot, stem| {
        let frac = 0.30 + 0.40 * (done as f32 / tot.max(1) as f32);
        (cb_mtx.lock().unwrap())(frac, &format!("Converted movie {}/{}: {}.webm", done, tot, stem));
    })?;

    let mut mission_thumbs = HashMap::new();
    for mr in movies_res {
        if let Some((m, png)) = mr.thumb_png {
            mission_thumbs.insert(m, png);
        }
        stage_disk(filtered, mr.kpf_webm_path, mr.webm_disk_path);
    }
    Ok(mission_thumbs)
}

fn stage_dynamic_trapflags_dmls(
    filtered: &mut BTreeMap<String, StagedEntry>,
    opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>,
) {
    let Some(gam_bytes) = filtered
        .get("dark.gam")
        .and_then(|e| e.src.read_bytes(opened_zips).ok())
    else {
        return;
    };
    let Some(gam_db) = parse_dark_db(&gam_bytes) else {
        return;
    };

    let mut trap_dmls: Vec<(String, Vec<u8>)> = Vec::new();
    for &m in T2_MISSION_NUMS {
        let mkey = format!("miss{}.mis", m);
        let Some(mis_entry) = filtered.get(&mkey) else {
            continue;
        };
        let Ok(mis_bytes) = mis_entry.src.read_bytes(opened_zips) else {
            continue;
        };
        if let Some(dml_txt) = parse_dark_db(&mis_bytes).and_then(|db| generate_trapflags_dml(&gam_db, &db)) {
            trap_dmls.push((format!("dbmods/{}/92_fix_trapflags.dml", mkey), dml_txt.into_bytes()));
        }
    }
    for (canon, bytes) in trap_dmls {
        stage_memory(filtered, canon, bytes);
    }
}

fn hoist_mission_dbmod_scripts(
    filtered: &mut BTreeMap<String, StagedEntry>,
    opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>,
) {
    let mut by_mission: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut seen_by_mission: HashMap<String, HashSet<String>> = HashMap::new();

    for (low, entry) in filtered.iter() {
        let Some(sub) = low.strip_prefix("dbmods/") else {
            continue;
        };
        if !sub.ends_with(".dml") {
            continue;
        }
        let Some((mis_dir, rest)) = sub.split_once('/') else {
            continue;
        };
        if rest.contains('/') || !mis_dir.ends_with(".mis") {
            continue;
        }
        let Ok(raw) = entry.src.read_bytes(opened_zips) else {
            continue;
        };
        for mname in extract_unfingerprinted_dbmod_scripts(&raw) {
            if mname.eq_ignore_ascii_case("squirrel") || is_t1_colliding_mission_module(&mname) {
                continue;
            }
            let seen = seen_by_mission.entry(mis_dir.to_string()).or_default();
            if seen.insert(mname.to_ascii_lowercase()) {
                by_mission
                    .entry(mis_dir.to_string())
                    .or_default()
                    .push(mname);
            }
        }
    }

    for (mis_name, mods) in by_mission {
        if mods.is_empty() {
            continue;
        }
        let dml_key = format!("{}.dml", mis_name);
        let raw = filtered
            .get(&dml_key)
            .and_then(|e| e.src.read_bytes(opened_zips).ok())
            .unwrap_or_else(|| b"DML1\r\n".to_vec());
        let updated = ensure_script_directives(&raw, &mods);
        stage_memory(filtered, dml_key, updated);
    }
}

fn sanitize_staged_t2_mission_scr_modules(
    filtered: &mut BTreeMap<String, StagedEntry>,
    opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>,
) {
    let mut patches: Vec<(String, Vec<u8>)> = Vec::new();
    for &m in T2_MISSION_NUMS {
        let mkey = format!("miss{}.mis", m);
        let Some(entry) = filtered.get(&mkey) else {
            continue;
        };
        let Ok(mis_bytes) = entry.src.read_bytes(opened_zips) else {
            continue;
        };
        if let Some(patched) = sanitize_t2_mis_scr_modules(&mis_bytes) {
            patches.push((mkey, patched));
        }
    }
    for (mkey, patched) in patches {
        stage_memory(filtered, mkey, patched);
    }
}

fn stage_overlay_and_trapflags(
    logo_pcx_bytes: Option<&[u8]>,
    mut mission_thumbs: HashMap<u32, Vec<u8>>,
    filtered: &mut BTreeMap<String, StagedEntry>,
    opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>,
) -> Result<(), String> {
    let camp_png = make_campaign_image_png(logo_pcx_bytes)?;
    stage_memory(filtered, "campaignimage.png", camp_png.clone());

    for &m in T2_MISSION_NUMS {
        let thumb_bytes = match mission_thumbs.remove(&m) {
            Some(b) => b,
            None => resize_png_to_thumb(&camp_png, false)?,
        };
        stage_memory(filtered, format!("menu/miss/miss{}.png", m), thumb_bytes);
    }

    for ov in OVERLAY_SCRIPTS
        .iter()
        .chain(OVERLAY_DMLS.iter())
        .chain(OVERLAY_MATERIALS.iter())
        .chain(OVERLAY_META.iter())
    {
        stage_memory(filtered, ov.kpf_path, ov.bytes.to_vec());
    }

    stage_dynamic_trapflags_dmls(filtered, opened_zips);
    hoist_mission_dbmod_scripts(filtered, opened_zips);
    sanitize_staged_t2_mission_scr_modules(filtered, opened_zips);
    Ok(())
}

pub(crate) fn write_and_verify_kpf<F: FnMut(f32, &str)>(
    output_kpf: &Path,
    work_tmp_dir: &Path,
    filtered: BTreeMap<String, StagedEntry>,
    mut opened_zips: HashMap<PathBuf, ZipArchive<File>>,
    on_progress: &mut F,
) -> Result<VerificationReport, String> {
    on_progress(0.76, &format!("Packing {} entries (ZIP_STORED)...", filtered.len()));
    if let Some(parent) = output_kpf.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp_kpf = output_kpf.with_extension("kpf.tmp");
    {
        let out_file = File::create(&tmp_kpf).map_err(|e| format!("Create {}: {}", tmp_kpf.display(), e))?;
        let mut zw = ZipWriter::new(out_file);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        let tot = filtered.len();
        for (idx, (_, item)) in filtered.into_iter().enumerate() {
            let bytes = item.src.read_bytes(&mut opened_zips)?;
            zw.start_file(&item.canon_path, opts).map_err(|e| e.to_string())?;
            zw.write_all(&bytes).map_err(|e| e.to_string())?;
            if idx % 500 == 0 || idx + 1 == tot {
                let frac = 0.76 + 0.19 * ((idx + 1) as f32 / tot.max(1) as f32);
                on_progress(frac, &format!("Packed {}/{} entries...", idx + 1, tot));
            }
        }
        zw.finish().map_err(|e| e.to_string())?;
    }
    drop(opened_zips);
    let _ = fs::remove_dir_all(work_tmp_dir);

    on_progress(0.96, "Verifying archive invariants...");
    let report = verify_kpf(&tmp_kpf)?;
    if !report.is_ok() {
        let _ = fs::remove_file(&tmp_kpf);
        return Err(format!("KPF verification failed: {:?}", report));
    }

    if output_kpf.exists() {
        fs::remove_file(output_kpf).map_err(|e| e.to_string())?;
    }
    fs::rename(&tmp_kpf, output_kpf).map_err(|e| format!("Rename kpf: {}", e))?;

    on_progress(1.0, &format!("Done! Built {} ({} entries, {} bytes).", output_kpf.display(), report.total_entries, report.total_bytes));
    Ok(report)
}

pub fn build_t2wheel_mod_kpf_bytes() -> Result<Vec<u8>, String> {
    let mut cursor = std::io::Cursor::new(Vec::new());
    {
        let mut zw = ZipWriter::new(&mut cursor);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        for f in T2WHEEL_MOD_FILES {
            zw.start_file(f.kpf_path, opts)
                .map_err(|e| format!("Start {}: {}", f.kpf_path, e))?;
            zw.write_all(f.bytes)
                .map_err(|e| format!("Write {}: {}", f.kpf_path, e))?;
        }
        zw.finish().map_err(|e| format!("Finish t2wheel.kpf: {}", e))?;
    }
    Ok(cursor.into_inner())
}

pub fn install_t2wheel_dll(remaster_dir: &Path) -> Result<(PathBuf, bool), String> {
    let dest = remaster_dir.join(T2WHEEL_DLL_NAME);
    if let Ok(existing) = fs::read(&dest) {
        if existing == T2WHEEL_DLL_BYTES {
            return Ok((dest, false));
        }
    }
    fs::write(&dest, T2WHEEL_DLL_BYTES)
        .map_err(|e| format!("Write {}: {}", dest.display(), e))?;
    Ok((dest, true))
}

pub fn install_t2wheel_mod_kpf(remaster_dir: &Path) -> Result<(PathBuf, bool), String> {
    let mods_dir = remaster_dir.join("mods");
    fs::create_dir_all(&mods_dir)
        .map_err(|e| format!("Create {}: {}", mods_dir.display(), e))?;
    let dest = mods_dir.join(T2WHEEL_MOD_KPF_NAME);
    let kpf_bytes = build_t2wheel_mod_kpf_bytes()?;
    if let Ok(existing) = fs::read(&dest) {
        if existing == kpf_bytes {
            return Ok((dest, false));
        }
    }
    fs::write(&dest, &kpf_bytes)
        .map_err(|e| format!("Write {}: {}", dest.display(), e))?;
    Ok((dest, true))
}

pub fn build_thief2_kpf<F: FnMut(f32, &str) + Send>(
    cfg: &BuildConfig,
    mut on_progress: F,
) -> Result<VerificationReport, String> {
    on_progress(0.02, "Indexing Nightdive Remaster archives...");
    let cats = RemasterCatalogs::load(&cfg.remaster_dir);

    on_progress(0.08, "Collecting Thief II CRFs, missions, and patches...");
    let mut entries: BTreeMap<String, StagedEntry> = BTreeMap::new();
    stage_t2_shared_base(&cfg.t2_dir, &mut entries)?;
    stage_t2_official_missions(&cfg.t2_dir, &mut entries);
    if cfg.options.include_t2fix {
        stage_t2fix_layers(&cfg.t2_dir, &mut entries, true);
    }

    on_progress(0.22, "Filtering, unshadowing Remaster assets, and converting textures/DMLs...");
    let mut opened_zips: HashMap<PathBuf, ZipArchive<File>> = HashMap::new();
    let logo_pcx_bytes = extract_logo_pcx(&entries, &mut opened_zips);
    let mut filtered = filter_and_transform_entries(entries, &cfg.options, &cats, &mut opened_zips, true)?;

    let work_tmp_dir = cfg
        .output_kpf
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(".t2_installer_work");
    let _ = fs::remove_dir_all(&work_tmp_dir);

    let mission_thumbs = stage_movies_and_thumbs(cfg, &work_tmp_dir, &mut filtered, &mut on_progress)?;

    on_progress(0.72, "Generating campaign & mission thumbnails + injecting Remastered scripts...");
    stage_overlay_and_trapflags(logo_pcx_bytes.as_deref(), mission_thumbs, &mut filtered, &mut opened_zips)?;

    if cfg.remaster_dir.is_dir() {
        let (dll_path, wrote) = install_t2wheel_dll(&cfg.remaster_dir)?;
        if wrote {
            on_progress(0.95, &format!("Installed {}", dll_path.display()));
        }
        let (mod_path, mod_wrote) = install_t2wheel_mod_kpf(&cfg.remaster_dir)?;
        if mod_wrote {
            on_progress(0.95, &format!("Installed {}", mod_path.display()));
        }
    }

    write_and_verify_kpf(&cfg.output_kpf, &work_tmp_dir, filtered, opened_zips, &mut on_progress)
}

pub fn verify_kpf(kpf_path: &Path) -> Result<VerificationReport, String> {
    let f = File::open(kpf_path).map_err(|e| format!("Open {}: {}", kpf_path.display(), e))?;
    let total_bytes = f.metadata().map_err(|e| e.to_string())?.len();
    let mut za = ZipArchive::new(f).map_err(|e| format!("Invalid ZIP {}: {}", kpf_path.display(), e))?;

    let mut seen: HashSet<String> = HashSet::with_capacity(za.len());
    let mut rep = VerificationReport {
        total_bytes,
        ..Default::default()
    };

    for i in 0..za.len() {
        let mut entry = za.by_index(i).map_err(|e| format!("Corrupt entry {}: {}", i, e))?;
        if entry.is_dir() {
            continue;
        }
        rep.total_entries += 1;
        if entry.compression() != CompressionMethod::Stored {
            rep.non_stored_count += 1;
        }
        let low = entry.name().to_ascii_lowercase();
        if !seen.insert(low.clone()) {
            rep.duplicate_count += 1;
        }
        if low.ends_with(".avi") {
            rep.avi_count += 1;
        }
        if low.ends_with(".dds") {
            rep.dds_count += 1;
        }
        if low.ends_with(".osm") {
            rep.osm_count += 1;
        }
        if low == "sq_scripts/init.nut" {
            rep.has_init_nut = true;
        }
        if low.starts_with("sq_scripts/") && low.ends_with(".nut") {
            rep.nut_count += 1;
        }
        if low.ends_with(".dml") {
            let mut txt = String::new();
            let _ = entry.read_to_string(&mut txt);
            for line in txt.lines() {
                let s = line.trim();
                if s.starts_with("++Receptron") {
                    rep.plus_plus_receptron_count += 1;
                } else if s.starts_with("+Receptron")
                    || s.starts_with("-Receptron")
                    || s.starts_with("Receptron")
                    || s.starts_with("StimSource")
                    || s.starts_with("+StimSource")
                {
                    rep.bad_receptron_count += 1;
                }
            }
        }
    }

    Ok(rep)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_mock_bgra_dds() -> Vec<u8> {
        let mut dds = vec![0u8; 128 + 16];
        dds[0..4].copy_from_slice(b"DDS ");
        dds[4..8].copy_from_slice(&124u32.to_le_bytes());
        dds[12..16].copy_from_slice(&2u32.to_le_bytes());
        dds[16..20].copy_from_slice(&2u32.to_le_bytes());
        dds[80..84].copy_from_slice(&0x41u32.to_le_bytes());
        dds[88..92].copy_from_slice(&32u32.to_le_bytes());
        dds[92..96].copy_from_slice(&0x00FF0000u32.to_le_bytes());
        dds[96..100].copy_from_slice(&0x0000FF00u32.to_le_bytes());
        dds[100..104].copy_from_slice(&0x000000FFu32.to_le_bytes());
        dds[104..108].copy_from_slice(&0xFF000000u32.to_le_bytes());
        dds
    }

    #[test]
    fn test_is_official_t2_dml_filters_fm_patches() {
        assert!(is_official_t2_dml("dark.gam.dml"));
        assert!(is_official_t2_dml("miss_all.dml"));
        assert!(is_official_t2_dml("miss1.mis.dml"));
        assert!(is_official_t2_dml("miss16.mis.dml"));
        assert!(is_official_t2_dml("dbmods/30_candles_dark.gam.dml"));
        assert!(is_official_t2_dml("dbmods/miss11.mis/30_candles.dml"));

        assert!(!is_official_t2_dml("dbmods/miss_all/sid_miss20.mis.dml"));
        assert!(!is_official_t2_dml("dbmods/miss_all/ack_miss17.mis.dml"));
        assert!(!is_official_t2_dml("library.gam.dml"));
        assert!(!is_official_t2_dml("t2x.gam.dml"));
        assert!(!is_official_t2_dml("dark_net.dml"));
        assert!(!is_official_t2_dml("miss20.mis.dml"));
    }

    #[test]
    fn test_crf_prefix() {
        assert_eq!(crf_prefix("fam"), Some("fam/"));
        assert_eq!(crf_prefix("obj"), Some("obj/"));
        assert_eq!(crf_prefix("ep"), None);
    }

    #[test]
    fn test_mock_end_to_end_build_and_verify() {
        let tmp = std::env::temp_dir().join("t2_installer_unit_test");
        let _ = fs::remove_dir_all(&tmp);
        let t2 = tmp.join("t2");
        let rem = tmp.join("remaster");
        fs::create_dir_all(t2.join("RES")).unwrap();
        fs::create_dir_all(t2.join("obj/txt")).unwrap();
        fs::create_dir_all(rem.join("fms")).unwrap();

        fs::write(t2.join("dark.gam"), b"DARKGAM").unwrap();
        for &m in T2_MISSION_NUMS {
            fs::write(t2.join(format!("miss{}.mis", m)), b"MIS").unwrap();
        }
        fs::write(t2.join("gen.osm"), b"MZ32").unwrap();
        fs::write(t2.join("obj/txt/TOWARM"), b"GIF87a").unwrap();
        fs::write(t2.join("dark.gam.dml"), b"DML1\r\n+Receptron -1 \"Heat\"\r\n{\r\n}\r\n").unwrap();

        // Write mock fam.crf with an uncompressed BGRA .dds
        {
            let f = File::create(t2.join("RES/fam.crf")).unwrap();
            let mut zw = ZipWriter::new(f);
            zw.start_file("skyhw/clouds.dds", SimpleFileOptions::default()).unwrap();
            zw.write_all(&make_mock_bgra_dds()).unwrap();
            zw.finish().unwrap();
        }
        // Minimal empty Remaster archives
        for rp in ["thief.kpf", "thiefee.kpf"] {
            let f = File::create(rem.join(rp)).unwrap();
            ZipWriter::new(f).finish().unwrap();
        }
        fs::write(rem.join("Thief1Remastered.exe"), b"MZ").unwrap();

        let out_kpf = rem.join("fms/thief_2.kpf");
        let cfg = BuildConfig {
            t2_dir: t2,
            remaster_dir: rem,
            output_kpf: out_kpf.clone(),
            ffmpeg_path: None,
            options: BuildOptions {
                skip_movies: true,
                ..BuildOptions::default()
            },
        };

        let rep = build_thief2_kpf(&cfg, |_, _| {}).expect("build_thief2_kpf");
        assert!(rep.is_ok());
        assert_eq!(rep.plus_plus_receptron_count, 1);

        let za = ZipArchive::new(File::open(&out_kpf).unwrap()).unwrap();
        let names: Vec<String> = (0..za.len()).map(|i| za.name_for_index(i).unwrap().to_string()).collect();
        assert!(names.iter().any(|n| n.eq_ignore_ascii_case("fam/skyhw/clouds.png")));
        assert!(names.iter().any(|n| n.eq_ignore_ascii_case("obj/txt/towarm")));
        assert!(names.iter().any(|n| n.eq_ignore_ascii_case("sq_scripts/T2_Miss16.nut")));
        assert!(!names.iter().any(|n| n.eq_ignore_ascii_case("gen.osm")));
        assert!(rem_dll_exists(&out_kpf));

        let _ = fs::remove_dir_all(&tmp);
    }

    fn rem_dll_exists(out_kpf: &Path) -> bool {
        out_kpf
            .parent()
            .and_then(|p| p.parent())
            .map(|rem| rem.join(T2WHEEL_DLL_NAME).is_file())
            .unwrap_or(false)
    }

    #[test]
    fn test_install_t2wheel_dll_is_idempotent() {
        let tmp = std::env::temp_dir().join(format!("t2wheel_install_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        let (p1, wrote1) = install_t2wheel_dll(&tmp).expect("first install");
        assert!(wrote1);
        assert_eq!(fs::read(&p1).unwrap(), T2WHEEL_DLL_BYTES);

        let (p2, wrote2) = install_t2wheel_dll(&tmp).expect("second install");
        assert!(!wrote2);
        assert_eq!(p1, p2);

        fs::write(&p1, b"stale").unwrap();
        let (_, wrote3) = install_t2wheel_dll(&tmp).expect("overwrite stale");
        assert!(wrote3);
        assert_eq!(fs::read(&p1).unwrap(), T2WHEEL_DLL_BYTES);

        let (m1, mw1) = install_t2wheel_mod_kpf(&tmp).expect("install mod kpf");
        assert!(mw1);
        let (m2, mw2) = install_t2wheel_mod_kpf(&tmp).expect("idempotent mod kpf");
        assert!(!mw2);
        assert_eq!(m1, m2);

        let mut za = ZipArchive::new(File::open(&m1).unwrap()).unwrap();
        assert_eq!(za.len(), 5);
        for i in 0..za.len() {
            let e = za.by_index(i).unwrap();
            assert_eq!(e.compression(), CompressionMethod::Stored);
        }
        assert!(za.by_name("modinfo.json").is_ok());
        assert!(za.by_name("miss_all.dml").is_ok());
        assert!(za.by_name("sq_scripts/t2wheel_tp.nut").is_ok());
        assert!(za.by_name("mcm.rml").is_ok());
        assert!(za.by_name("mcm.lua").is_ok());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_darkinst_resname_base_loads_respatch_over_res() {
        let tmp = std::env::temp_dir().join(format!("t2_respatch_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(tmp.join("RES/RESPATCH")).unwrap();
        fs::write(
            tmp.join("DARKINST.CFG"),
            "install_path .\\\r\nresname_base .\\RES\\RESPATCH+.\\RES\r\n",
        )
        .unwrap();

        {
            let mut zw = ZipWriter::new(File::create(tmp.join("RES/obj.crf")).unwrap());
            zw.start_file("dor18x24.bin", SimpleFileOptions::default()).unwrap();
            zw.write_all(b"OLD").unwrap();
            zw.finish().unwrap();
        }
        {
            let mut zw = ZipWriter::new(File::create(tmp.join("RES/RESPATCH/obj.crf")).unwrap());
            zw.start_file("dor18x24.bin", SimpleFileOptions::default()).unwrap();
            zw.write_all(b"NEW").unwrap();
            zw.finish().unwrap();
        }

        let mut entries = BTreeMap::new();
        stage_t2_shared_base(&tmp, &mut entries).expect("stage_t2_shared_base");
        let mut opened = HashMap::new();
        let bytes = entries
            .get("obj/dor18x24.bin")
            .expect("dor18x24 staged")
            .src
            .read_bytes(&mut opened)
            .expect("read bytes");
        assert_eq!(bytes, b"NEW");

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_patch_recessed_bay_door_bin_moves_coplanar_faces() {
        // Build minimal synthetic LGMD v4 with 8 outer box corners (Y=±0.5) and 4 inner Y=0 verts.
        let verts: [[f32; 3]; 12] = [
            [-12.0, -0.5, -4.0],
            [-12.0, 0.5, -4.0],
            [-12.0, -0.5, 14.0],
            [-12.0, 0.5, 14.0],
            [12.0, -0.5, -4.0],
            [12.0, 0.5, -4.0],
            [12.0, -0.5, 14.0],
            [12.0, 0.5, 14.0],
            [-12.0, 0.0, -4.0],
            [-12.0, 0.0, 14.0],
            [12.0, 0.0, -4.0],
            [12.0, 0.0, 14.0],
        ];
        let pt_o = 122usize;
        let lgt_o = pt_o + verts.len() * 12;
        let norm_o = lgt_o + 8 * 8;
        let pgon_o = norm_o + 2 * 12;
        let pgon_sz = 12 + 4 * 6 + 1;
        let node_o = pgon_o + 2 * pgon_sz;
        let mut b = vec![0u8; node_o];
        b[0..4].copy_from_slice(b"LGMD");
        b[4..8].copy_from_slice(&4u32.to_le_bytes());
        b[60..62].copy_from_slice(&2u16.to_le_bytes()); // npg
        b[62..64].copy_from_slice(&(verts.len() as u16).to_le_bytes());
        b[86..90].copy_from_slice(&(pt_o as u32).to_le_bytes());
        b[90..94].copy_from_slice(&(lgt_o as u32).to_le_bytes());
        b[94..98].copy_from_slice(&(norm_o as u32).to_le_bytes());
        b[98..102].copy_from_slice(&(pgon_o as u32).to_le_bytes());
        b[102..106].copy_from_slice(&(node_o as u32).to_le_bytes());
        b[106..110].copy_from_slice(&(node_o as u32).to_le_bytes());

        for (i, v) in verts.iter().enumerate() {
            for (c, &val) in v.iter().enumerate() {
                let off = pt_o + i * 12 + c * 4;
                b[off..off + 4].copy_from_slice(&val.to_le_bytes());
            }
        }
        // Lights 0..4 reference old Y=0 verts [11, 9, 8, 10]; lights 4..8 reference [10, 8, 9, 11].
        let lgt_verts = [11u16, 9, 8, 10, 10, 8, 9, 11];
        for (i, &lv) in lgt_verts.iter().enumerate() {
            let off = lgt_o + i * 8 + 2;
            b[off..off + 2].copy_from_slice(&lv.to_le_bytes());
        }
        // Normals: +Y and -Y
        b[norm_o + 4..norm_o + 8].copy_from_slice(&1.0f32.to_le_bytes());
        b[norm_o + 12 + 4..norm_o + 12 + 8].copy_from_slice(&(-1.0f32).to_le_bytes());
        // pgon 0 (+Y): vs=(11,9,8,10), ls=(0,1,2,3); pgon 1 (-Y): vs=(10,8,9,11), ls=(4,5,6,7)
        let write_pgon = |buf: &mut [u8], idx: usize, norm_idx: u16, vs: [u16; 4], ls: [u16; 4]| {
            let p = pgon_o + idx * pgon_sz;
            buf[p + 4] = 0x1b;
            buf[p + 5] = 4;
            buf[p + 6..p + 8].copy_from_slice(&norm_idx.to_le_bytes());
            buf[p + 8..p + 12].copy_from_slice(&0.0f32.to_le_bytes());
            for k in 0..4 {
                buf[p + 12 + k * 2..p + 12 + k * 2 + 2].copy_from_slice(&vs[k].to_le_bytes());
                buf[p + 20 + k * 2..p + 20 + k * 2 + 2].copy_from_slice(&ls[k].to_le_bytes());
            }
        };
        write_pgon(&mut b, 0, 0, [11, 9, 8, 10], [0, 1, 2, 3]);
        write_pgon(&mut b, 1, 1, [10, 8, 9, 11], [4, 5, 6, 7]);

        let patched = patch_recessed_bay_door_bin(&b).expect("should patch recessed bay door");
        assert!((read_f32_le(&patched, pgon_o + 8) - (-0.5)).abs() < 1e-5);
        assert!((read_f32_le(&patched, pgon_o + pgon_sz + 8) - (-0.5)).abs() < 1e-5);
        let p0_vs: Vec<u16> = (0..4).map(|k| read_u16_le(&patched, pgon_o + 12 + k * 2)).collect();
        let p1_vs: Vec<u16> = (0..4).map(|k| read_u16_le(&patched, pgon_o + pgon_sz + 12 + k * 2)).collect();
        assert_eq!(p0_vs, vec![7, 3, 1, 5]);
        assert_eq!(p1_vs, vec![4, 0, 2, 6]);
        let patched_lgt_vs: Vec<u16> = (0..8).map(|i| read_u16_le(&patched, lgt_o + i * 8 + 2)).collect();
        assert_eq!(patched_lgt_vs, vec![7, 3, 1, 5, 4, 0, 2, 6]);
        assert!(patch_recessed_bay_door_bin(&patched).is_none(), "patch must be idempotent");
    }

    fn make_test_pcx(width: u16, height: u16, pixels: &[u8], pal0: [u8; 3], pal1: [u8; 3]) -> Vec<u8> {
        let mut pcx = vec![0u8; 128];
        pcx[0] = 0x0A;
        pcx[1] = 5;
        pcx[2] = 0; // uncompressed
        pcx[3] = 8;
        pcx[8..10].copy_from_slice(&(width - 1).to_le_bytes());
        pcx[10..12].copy_from_slice(&(height - 1).to_le_bytes());
        pcx[65] = 1;
        pcx[66..68].copy_from_slice(&width.to_le_bytes());
        pcx.extend_from_slice(pixels);
        pcx.push(0x0C);
        let mut pal = vec![0u8; 768];
        pal[0..3].copy_from_slice(&pal0);
        pal[3..6].copy_from_slice(&pal1);
        pcx.extend_from_slice(&pal);
        pcx
    }

    #[test]
    fn test_parse_and_convert_automap_highlights() {
        assert_eq!(
            parse_automap_highlight_pcx_path("intrface/miss2/english/p001r010.pcx"),
            Some(("intrface/miss2/english", "001", 10))
        );
        assert_eq!(
            parse_automap_highlight_pcx_path("intrface/miss1/p000r000.pcx"),
            Some(("intrface/miss1", "000", 0))
        );
        assert_eq!(parse_automap_highlight_pcx_path("intrface/miss2/english/page001.pcx"), None);
        assert_eq!(parse_automap_highlight_pcx_path("intrface/miss2/english/p001ra.pcx"), None);
        assert_eq!(parse_automap_highlight_pcx_path("fam/p001r010.pcx"), None);

        let page_pcx = make_test_pcx(4, 4, &[0u8; 16], [55, 65, 75], [200, 200, 200]);
        let hl_pcx = make_test_pcx(2, 2, &[0, 1, 1, 0], [100, 255, 5], [230, 210, 160]);
        let mut bin = Vec::new();
        for v in [1i16, 1, 3, 3] {
            bin.extend_from_slice(&v.to_le_bytes());
        }

        let mut filtered = BTreeMap::new();
        stage_memory(&mut filtered, "intrface/miss2/english/PAGE001.PCX", page_pcx);
        stage_memory(&mut filtered, "intrface/miss2/english/P001RA.BIN", bin);
        stage_memory(&mut filtered, "intrface/miss2/english/P001R000.PCX", hl_pcx);

        let mut opened = HashMap::new();
        convert_automap_highlights(&mut filtered, &mut opened).expect("convert highlights");

        assert!(!filtered.contains_key("intrface/miss2/english/p001r000.pcx"));
        let entry = filtered
            .get("intrface/miss2/english/p001r000.png")
            .expect("highlight converted to png");
        assert_eq!(entry.canon_path, "intrface/miss2/english/P001R000.png");
        let png_bytes = entry.src.read_bytes(&mut opened).unwrap();
        let dec = image::load_from_memory(&png_bytes).unwrap().to_rgba8();
        assert_eq!(dec.dimensions(), (2, 2));
        assert_eq!(dec.get_pixel(0, 0).0, [55, 65, 75, 255]);
        assert_eq!(dec.get_pixel(1, 0).0, [230, 210, 160, 255]);
        assert_eq!(dec.get_pixel(0, 1).0, [230, 210, 160, 255]);
        assert_eq!(dec.get_pixel(1, 1).0, [55, 65, 75, 255]);
    }

    fn make_test_single_node_lgmd_v4() -> Vec<u8> {
        let obj_o = 132usize;
        let vhot_o = obj_o + 93;
        let pt_o = vhot_o + 16; // 1 vhot
        let lgt_o = pt_o + 12; // 1 vertex
        let norm_o = lgt_o + 8; // 1 light
        let pgon_o = norm_o + 12; // 1 normal
        let node_o = pgon_o; // 0 pgons
        let mod_sz = node_o + 22;

        let mut b = vec![0u8; mod_sz];
        b[0..4].copy_from_slice(b"LGMD");
        b[4..8].copy_from_slice(&4u32.to_le_bytes());
        // bbox_max: (0.6, 0.2, 1.5), bbox_min: (-0.4, -0.5, -1.2), center: (0.1, -0.2, 0.3)
        for (off, val) in [
            (24usize, 0.6_f32),
            (28, 0.2),
            (32, 1.5),
            (36, -0.4),
            (40, -0.5),
            (44, -1.2),
            (48, 0.1),
            (52, -0.2),
            (56, 0.3),
        ] {
            b[off..off + 4].copy_from_slice(&val.to_le_bytes());
        }
        b[60..62].copy_from_slice(&0u16.to_le_bytes()); // npg
        b[62..64].copy_from_slice(&1u16.to_le_bytes()); // nv
        b[68] = 1; // nvhots
        b[69] = 1; // nobjs
        b[70..74].copy_from_slice(&(obj_o as u32).to_le_bytes());
        b[82..86].copy_from_slice(&(vhot_o as u32).to_le_bytes());
        b[86..90].copy_from_slice(&(pt_o as u32).to_le_bytes());
        b[90..94].copy_from_slice(&(lgt_o as u32).to_le_bytes());
        b[94..98].copy_from_slice(&(norm_o as u32).to_le_bytes());
        b[98..102].copy_from_slice(&(pgon_o as u32).to_le_bytes());
        b[102..106].copy_from_slice(&(node_o as u32).to_le_bytes());
        b[106..110].copy_from_slice(&(mod_sz as u32).to_le_bytes());

        // Subobject 0 stays type 0 with zero xform.
        // VHot 1 at (-0.35, 0.05, 1.25).
        b[vhot_o..vhot_o + 4].copy_from_slice(&1u32.to_le_bytes());
        b[vhot_o + 4..vhot_o + 8].copy_from_slice(&(-0.35_f32).to_le_bytes());
        b[vhot_o + 8..vhot_o + 12].copy_from_slice(&(0.05_f32).to_le_bytes());
        b[vhot_o + 12..vhot_o + 16].copy_from_slice(&(1.25_f32).to_le_bytes());

        // Vertex 0 at (0.25, -0.75, 0.5).
        b[pt_o..pt_o + 4].copy_from_slice(&(0.25_f32).to_le_bytes());
        b[pt_o + 4..pt_o + 8].copy_from_slice(&(-0.75_f32).to_le_bytes());
        b[pt_o + 8..pt_o + 12].copy_from_slice(&(0.5_f32).to_le_bytes());

        // Light 0 packed 10-10-10 normal: x=+100, y=-200, z=+300, low2=1.
        let sx = 100u32 & 0x3ff;
        let sy = (-200i32 as u32) & 0x3ff;
        let sz = 300u32 & 0x3ff;
        let packed = (sx << 22) | (sy << 12) | (sz << 2) | 1;
        b[lgt_o + 4..lgt_o + 8].copy_from_slice(&packed.to_le_bytes());

        // Normal 0 at (-0.8, 0.6, 0.0).
        b[norm_o..norm_o + 4].copy_from_slice(&(-0.8_f32).to_le_bytes());
        b[norm_o + 4..norm_o + 8].copy_from_slice(&(0.6_f32).to_le_bytes());
        b[norm_o + 8..norm_o + 12].copy_from_slice(&(0.0_f32).to_le_bytes());

        // MD_NODE_RAW with sphere center (0.2, -0.3, 0.4), radius 1.7, count 0.
        b[node_o] = 4;
        b[node_o + 4..node_o + 8].copy_from_slice(&(0.2_f32).to_le_bytes());
        b[node_o + 8..node_o + 12].copy_from_slice(&(-0.3_f32).to_le_bytes());
        b[node_o + 12..node_o + 16].copy_from_slice(&(0.4_f32).to_le_bytes());
        b[node_o + 16..node_o + 20].copy_from_slice(&(1.7_f32).to_le_bytes());
        b[node_o + 20..node_o + 22].copy_from_slice(&0u16.to_le_bytes());
        b
    }

    #[test]
    fn test_rotate_lgmd_v4_z180_flips_xy_and_is_involution() {
        let orig = make_test_single_node_lgmd_v4();
        let rot = rotate_lgmd_v4_z180(&orig).expect("should rotate valid LGMD v4");
        let twice = rotate_lgmd_v4_z180(&rot).expect("involution rotate");

        let read_vec3 = |b: &[u8], off: usize| [read_f32_le(b, off), read_f32_le(b, off + 4), read_f32_le(b, off + 8)];
        let vhot_o = 132 + 93;
        let pt_o = vhot_o + 16;
        let lgt_o = pt_o + 12;
        let norm_o = lgt_o + 8;
        let node_o = norm_o + 12;

        assert_eq!(read_vec3(&rot, 24), [0.4, 0.5, 1.5]);
        assert_eq!(read_vec3(&rot, 36), [-0.6, -0.2, -1.2]);
        assert_eq!(read_vec3(&rot, 48), [-0.1, 0.2, 0.3]);
        assert_eq!(read_vec3(&rot, vhot_o + 4), [0.35, -0.05, 1.25]);
        assert_eq!(read_vec3(&rot, pt_o), [-0.25, 0.75, 0.5]);
        assert_eq!(read_vec3(&rot, norm_o), [0.8, -0.6, 0.0]);
        assert_eq!(read_vec3(&rot, node_o + 4), [-0.2, 0.3, 0.4]);
        assert_eq!(read_f32_le(&rot, node_o + 16), 1.7);

        let s10 = |v: u32| -> i32 {
            let r = (v & 0x3ff) as i32;
            if r >= 512 { r - 1024 } else { r }
        };
        let packed = read_u32_le(&rot, lgt_o + 4);
        assert_eq!([s10(packed >> 22), s10(packed >> 12), s10(packed >> 2)], [-100, 200, 300]);
        assert_eq!(packed & 3, 1);

        for off in [24, 36, 48, vhot_o + 4, pt_o, norm_o, node_o + 4] {
            assert_eq!(read_vec3(&twice, off), read_vec3(&orig, off));
        }
        assert_eq!(read_u32_le(&twice, lgt_o + 4), read_u32_le(&orig, lgt_o + 4));
    }

    #[test]
    fn test_filter_staged_entries_rotates_hd_sconce_or_keeps_stock() {
        let tmp = std::env::temp_dir().join(format!("t2_sconce_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(tmp.join("mods")).unwrap();

        let hd_sconce = make_test_single_node_lgmd_v4();
        let expected_rot = rotate_lgmd_v4_z180(&hd_sconce).unwrap();
        let stock_sconce = b"STOCK_NEWT01".to_vec();

        {
            let mut zw = ZipWriter::new(File::create(tmp.join("mods/thiefee.kpf")).unwrap());
            zw.start_file("obj/NEWT01.bin", SimpleFileOptions::default()).unwrap();
            zw.write_all(&hd_sconce).unwrap();
            zw.finish().unwrap();
        }

        let cats = RemasterCatalogs::load(&tmp);
        let mut opened = HashMap::new();

        // unshadow_tier2 = true -> rotated HD sconce from mods/thiefee.kpf.
        let mut entries_hd = BTreeMap::new();
        stage_memory(&mut entries_hd, "obj/newt01.bin", stock_sconce.clone());
        let out_hd = filter_and_transform_entries(
            entries_hd,
            &BuildOptions {
                unshadow_tier2: true,
                ..BuildOptions::default()
            },
            &cats,
            &mut opened,
            false,
        )
        .expect("filter hd");
        let got_hd = out_hd
            .get("obj/newt01.bin")
            .expect("newt01 present")
            .src
            .read_bytes(&mut opened)
            .unwrap();
        assert_eq!(got_hd, expected_rot);

        // unshadow_tier2 = false -> stock T2 sconce kept.
        let mut entries_stock = BTreeMap::new();
        stage_memory(&mut entries_stock, "obj/newt01.bin", stock_sconce.clone());
        let out_stock = filter_and_transform_entries(
            entries_stock,
            &BuildOptions {
                unshadow_tier2: false,
                ..BuildOptions::default()
            },
            &cats,
            &mut opened,
            false,
        )
        .expect("filter stock");
        let got_stock = out_stock
            .get("obj/newt01.bin")
            .expect("newt01 present")
            .src
            .read_bytes(&mut opened)
            .unwrap();
        assert_eq!(got_stock, stock_sconce);

        // Missing mods/thiefee.kpf -> stock T2 sconce kept even when unshadow_tier2 = true.
        let empty_tmp = tmp.join("empty");
        fs::create_dir_all(&empty_tmp).unwrap();
        let empty_cats = RemasterCatalogs::load(&empty_tmp);
        let mut entries_fallback = BTreeMap::new();
        stage_memory(&mut entries_fallback, "obj/newt01.bin", stock_sconce.clone());
        let out_fallback = filter_and_transform_entries(
            entries_fallback,
            &BuildOptions {
                unshadow_tier2: true,
                ..BuildOptions::default()
            },
            &empty_cats,
            &mut opened,
            false,
        )
        .expect("filter fallback");
        let got_fallback = out_fallback
            .get("obj/newt01.bin")
            .expect("newt01 present")
            .src
            .read_bytes(&mut opened)
            .unwrap();
        assert_eq!(got_fallback, stock_sconce);

        let _ = fs::remove_dir_all(&tmp);
    }

    fn make_test_slider_lgmd_v4() -> Vec<u8> {
        let obj_o = 132usize;
        let vhot_o = obj_o + 93 * 2;
        let pt_o = vhot_o + 16; // 1 vhot (belongs to subobj[1])
        let lgt_o = pt_o + 12 * 2; // 2 verts (0: subobj[0], 1: subobj[1])
        let norm_o = lgt_o + 8 * 2; // 2 lights (0: subobj[0], 1: subobj[1])
        let pgon_o = norm_o + 12 * 2; // 2 norms (0: subobj[0], 1: subobj[1])
        let node_o = pgon_o;
        let n1_rel = 26usize; // mimic 4-byte gap between subobj[0] node and subobj[1] node
        let mod_sz = node_o + n1_rel + 22;

        let mut b = vec![0u8; mod_sz];
        b[0..4].copy_from_slice(b"LGMD");
        b[4..8].copy_from_slice(&4u32.to_le_bytes());
        b[62..64].copy_from_slice(&2u16.to_le_bytes()); // nv
        b[68] = 1; // nvhots
        b[69] = 2; // nobjs
        b[70..74].copy_from_slice(&(obj_o as u32).to_le_bytes());
        b[82..86].copy_from_slice(&(vhot_o as u32).to_le_bytes());
        b[86..90].copy_from_slice(&(pt_o as u32).to_le_bytes());
        b[90..94].copy_from_slice(&(lgt_o as u32).to_le_bytes());
        b[94..98].copy_from_slice(&(norm_o as u32).to_le_bytes());
        b[98..102].copy_from_slice(&(pgon_o as u32).to_le_bytes());
        b[102..106].copy_from_slice(&(node_o as u32).to_le_bytes());
        b[106..110].copy_from_slice(&(mod_sz as u32).to_le_bytes());

        // subobj[0]: static housing.
        b[obj_o + 69..obj_o + 71].copy_from_slice(&1i16.to_le_bytes()); // child = 1
        b[obj_o + 71..obj_o + 73].copy_from_slice(&(-1i16).to_le_bytes()); // next = -1
        b[obj_o + 79..obj_o + 81].copy_from_slice(&1u16.to_le_bytes()); // num_verts = 1
        b[obj_o + 83..obj_o + 85].copy_from_slice(&1u16.to_le_bytes()); // num_lights = 1
        b[obj_o + 87..obj_o + 89].copy_from_slice(&1u16.to_le_bytes()); // num_norms = 1
        b[obj_o + 91..obj_o + 93].copy_from_slice(&1u16.to_le_bytes()); // num_nodes = 1

        // subobj[1]: slider moving along (0, 0, -1), range [0.0, 0.7], matching swchup.bin.
        let so = obj_o + 93;
        b[so + 8] = 2; // mv = MD_SUB_SLIDE
        b[so + 9..so + 13].copy_from_slice(&0u32.to_le_bytes()); // parm = 0
        b[so + 13..so + 17].copy_from_slice(&0.0_f32.to_le_bytes()); // min_range
        b[so + 17..so + 21].copy_from_slice(&0.7_f32.to_le_bytes()); // max_range
        // r0 = (0, 0, -1), r1 = (-1, 0, 0), r2 = (0, 1, 0)
        for (i, v) in [0.0_f32, 0.0, -1.0, -1.0, 0.0, 0.0, 0.0, 1.0, 0.0].into_iter().enumerate() {
            b[so + 21 + i * 4..so + 25 + i * 4].copy_from_slice(&v.to_le_bytes());
        }
        // pos = (0.17, 0.07, 0.35)
        for (i, v) in [0.17_f32, 0.07, 0.35].into_iter().enumerate() {
            b[so + 57 + i * 4..so + 61 + i * 4].copy_from_slice(&v.to_le_bytes());
        }
        b[so + 69..so + 71].copy_from_slice(&(-1i16).to_le_bytes()); // child = -1
        b[so + 71..so + 73].copy_from_slice(&(-1i16).to_le_bytes()); // next = -1
        b[so + 73..so + 75].copy_from_slice(&0u16.to_le_bytes()); // vhot_start
        b[so + 75..so + 77].copy_from_slice(&1u16.to_le_bytes()); // num_vhots
        b[so + 77..so + 79].copy_from_slice(&1u16.to_le_bytes()); // vert_start
        b[so + 79..so + 81].copy_from_slice(&1u16.to_le_bytes()); // num_verts
        b[so + 81..so + 83].copy_from_slice(&1u16.to_le_bytes()); // light_start
        b[so + 83..so + 85].copy_from_slice(&1u16.to_le_bytes()); // num_lights
        b[so + 85..so + 87].copy_from_slice(&1u16.to_le_bytes()); // norm_start
        b[so + 87..so + 89].copy_from_slice(&1u16.to_le_bytes()); // num_norms
        b[so + 89..so + 91].copy_from_slice(&(n1_rel as u16).to_le_bytes()); // node_start
        b[so + 91..so + 93].copy_from_slice(&1u16.to_le_bytes()); // num_nodes

        // VHot 0 (subobj[1]): (-0.1, 0.2, -0.3)
        b[vhot_o + 4..vhot_o + 8].copy_from_slice(&(-0.1_f32).to_le_bytes());
        b[vhot_o + 8..vhot_o + 12].copy_from_slice(&(0.2_f32).to_le_bytes());
        b[vhot_o + 12..vhot_o + 16].copy_from_slice(&(-0.3_f32).to_le_bytes());

        // Vertex 0 (subobj[0]): (0.4, 0.5, -0.5)
        for (i, v) in [0.4_f32, 0.5, -0.5].into_iter().enumerate() {
            b[pt_o + i * 4..pt_o + i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        // Vertex 1 (subobj[1]): (0.05, -0.15, -0.25)
        for (i, v) in [0.05_f32, -0.15, -0.25].into_iter().enumerate() {
            b[pt_o + 12 + i * 4..pt_o + 12 + i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }

        // Light 0 (subobj[0]) and Light 1 (subobj[1]).
        let pack = |x: i32, y: i32, z: i32, low2: u32| {
            (((x as u32) & 0x3ff) << 22) | (((y as u32) & 0x3ff) << 12) | (((z as u32) & 0x3ff) << 2) | low2
        };
        b[lgt_o + 4..lgt_o + 8].copy_from_slice(&pack(50, -60, 70, 2).to_le_bytes());
        b[lgt_o + 12..lgt_o + 16].copy_from_slice(&pack(120, -210, 300, 1).to_le_bytes());

        // Norm 0 (subobj[0]) and Norm 1 (subobj[1]).
        for (i, v) in [0.0_f32, -1.0, 0.0].into_iter().enumerate() {
            b[norm_o + i * 4..norm_o + i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        for (i, v) in [0.6_f32, -0.8, 0.0].into_iter().enumerate() {
            b[norm_o + 12 + i * 4..norm_o + 12 + i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }

        // Node 0 (subobj[0]): center (0.1, 0.2, 0.3).
        b[node_o] = 4;
        b[node_o + 1] = 0;
        for (i, v) in [0.1_f32, 0.2, 0.3].into_iter().enumerate() {
            b[node_o + 4 + i * 4..node_o + 4 + i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }

        // Node 1 (subobj[1]): center (-0.01, 0.02, -0.19).
        let n1 = node_o + n1_rel;
        b[n1] = 4;
        b[n1 + 1] = 1;
        for (i, v) in [-0.01_f32, 0.02, -0.19].into_iter().enumerate() {
            b[n1 + 4 + i * 4..n1 + 4 + i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        b
    }

    #[test]
    fn test_invert_lgmd_v4_slider_subobj_swaps_endpoints_and_preserves_world_geometry() {
        let orig = make_test_slider_lgmd_v4();
        let inv = invert_lgmd_v4_slider_subobj(&orig).expect("should invert valid slider LGMD v4");
        let twice = invert_lgmd_v4_slider_subobj(&inv).expect("involution invert");

        let obj_o = 132usize;
        let so = obj_o + 93;
        let vhot_o = obj_o + 93 * 2;
        let pt_o = vhot_o + 16;
        let lgt_o = pt_o + 12 * 2;
        let norm_o = lgt_o + 8 * 2;
        let node_o = norm_o + 12 * 2;
        let n1 = node_o + 26;

        let read_vec3 = |b: &[u8], off: usize| {
            [read_f32_le(b, off), read_f32_le(b, off + 4), read_f32_le(b, off + 8)]
        };
        let world_pt = |b: &[u8], p: f32| {
            let r0 = read_vec3(b, so + 21);
            let r1 = read_vec3(b, so + 33);
            let r2 = read_vec3(b, so + 45);
            let pos = read_vec3(b, so + 57);
            let v = read_vec3(b, pt_o + 12);
            [
                pos[0] + (v[0] + p) * r0[0] + v[1] * r1[0] + v[2] * r2[0],
                pos[1] + (v[0] + p) * r0[1] + v[1] * r1[1] + v[2] * r2[1],
                pos[2] + (v[0] + p) * r0[2] + v[1] * r1[2] + v[2] * r2[2],
            ]
        };
        let world_norm = |b: &[u8]| {
            let r0 = read_vec3(b, so + 21);
            let r1 = read_vec3(b, so + 33);
            let r2 = read_vec3(b, so + 45);
            let n = read_vec3(b, norm_o + 12);
            [
                n[0] * r0[0] + n[1] * r1[0] + n[2] * r2[0],
                n[0] * r0[1] + n[1] * r1[1] + n[2] * r2[1],
                n[0] * r0[2] + n[1] * r1[2] + n[2] * r2[2],
            ]
        };
        let assert_vec3_approx = |a: [f32; 3], b: [f32; 3]| {
            for i in 0..3 {
                assert!((a[i] - b[i]).abs() < 1e-5, "{:?} != {:?}", a, b);
            }
        };

        assert_vec3_approx(read_vec3(&inv, so + 57), [0.17, 0.07, -0.35]);
        assert_eq!(read_vec3(&inv, so + 21), [0.0, 0.0, 1.0]);
        assert_eq!(read_vec3(&inv, so + 33), [1.0, 0.0, 0.0]);
        assert_eq!(read_vec3(&inv, so + 45), [0.0, 1.0, 0.0]);

        assert_vec3_approx(world_pt(&inv, 0.0), world_pt(&orig, 0.7));
        assert_vec3_approx(world_pt(&inv, 0.7), world_pt(&orig, 0.0));
        assert_vec3_approx(world_norm(&inv), world_norm(&orig));

        // subobj[1] vhot, light normal, and node center rotated by (-x, -y, z).
        assert_eq!(read_vec3(&inv, vhot_o + 4), [0.1, -0.2, -0.3]);
        assert_eq!(read_vec3(&inv, n1 + 4), [0.01, -0.02, -0.19]);
        let s10 = |v: u32| -> i32 {
            let r = (v & 0x3ff) as i32;
            if r >= 512 { r - 1024 } else { r }
        };
        let packed = read_u32_le(&inv, lgt_o + 12);
        assert_eq!([s10(packed >> 22), s10(packed >> 12), s10(packed >> 2)], [-120, 210, 300]);
        assert_eq!(packed & 3, 1);

        // subobj[0] bytes remain untouched.
        assert_eq!(&inv[pt_o..pt_o + 12], &orig[pt_o..pt_o + 12]);
        assert_eq!(&inv[lgt_o..lgt_o + 8], &orig[lgt_o..lgt_o + 8]);
        assert_eq!(&inv[norm_o..norm_o + 12], &orig[norm_o..norm_o + 12]);
        assert_eq!(&inv[node_o..node_o + 22], &orig[node_o..node_o + 22]);

        // Applying twice returns the original endpoints and geometry.
        assert_vec3_approx(read_vec3(&twice, so + 57), read_vec3(&orig, so + 57));
        assert_vec3_approx(world_pt(&twice, 0.0), world_pt(&orig, 0.0));
        assert_vec3_approx(world_pt(&twice, 0.7), world_pt(&orig, 0.7));
        assert_eq!(read_u32_le(&twice, lgt_o + 12), read_u32_le(&orig, lgt_o + 12));
    }

    #[test]
    fn test_filter_and_transform_inverts_hd_swchup_when_tier2_enabled() {
        let tmp = std::env::temp_dir().join(format!("t2_swchup_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(tmp.join("mods")).unwrap();

        let hd_swchup = make_test_slider_lgmd_v4();
        let expected_inv = invert_lgmd_v4_slider_subobj(&hd_swchup).unwrap();
        let stock_swchup = b"STOCK_SWCHUP".to_vec();

        {
            let mut zw = ZipWriter::new(File::create(tmp.join("mods/thiefee.kpf")).unwrap());
            zw.start_file("obj/swchup.bin", SimpleFileOptions::default()).unwrap();
            zw.write_all(&hd_swchup).unwrap();
            zw.finish().unwrap();
        }

        let cats = RemasterCatalogs::load(&tmp);
        let mut opened = HashMap::new();

        // unshadow_tier2 = true -> inverted HD swchup.bin from mods/thiefee.kpf.
        let mut entries_hd = BTreeMap::new();
        stage_memory(&mut entries_hd, "obj/swchup.bin", stock_swchup.clone());
        let out_hd = filter_and_transform_entries(
            entries_hd,
            &BuildOptions {
                unshadow_tier2: true,
                ..BuildOptions::default()
            },
            &cats,
            &mut opened,
            false,
        )
        .expect("filter hd");
        let got_hd = out_hd
            .get("obj/swchup.bin")
            .expect("swchup present")
            .src
            .read_bytes(&mut opened)
            .unwrap();
        assert_eq!(got_hd, expected_inv);

        // unshadow_tier2 = false -> stock T2 swchup.bin kept.
        let mut entries_stock = BTreeMap::new();
        stage_memory(&mut entries_stock, "obj/swchup.bin", stock_swchup.clone());
        let out_stock = filter_and_transform_entries(
            entries_stock,
            &BuildOptions {
                unshadow_tier2: false,
                ..BuildOptions::default()
            },
            &cats,
            &mut opened,
            false,
        )
        .expect("filter stock");
        let got_stock = out_stock
            .get("obj/swchup.bin")
            .expect("swchup present")
            .src
            .read_bytes(&mut opened)
            .unwrap();
        assert_eq!(got_stock, stock_swchup);

        // Missing mods/thiefee.kpf -> stock T2 swchup.bin kept even when unshadow_tier2 = true.
        let empty_tmp = tmp.join("empty");
        fs::create_dir_all(&empty_tmp).unwrap();
        let empty_cats = RemasterCatalogs::load(&empty_tmp);
        let mut entries_fallback = BTreeMap::new();
        stage_memory(&mut entries_fallback, "obj/swchup.bin", stock_swchup.clone());
        let out_fallback = filter_and_transform_entries(
            entries_fallback,
            &BuildOptions {
                unshadow_tier2: true,
                ..BuildOptions::default()
            },
            &empty_cats,
            &mut opened,
            false,
        )
        .expect("filter fallback");
        let got_fallback = out_fallback
            .get("obj/swchup.bin")
            .expect("swchup present")
            .src
            .read_bytes(&mut opened)
            .unwrap();
        assert_eq!(got_fallback, stock_swchup);

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_hoist_mission_dbmod_scripts_hoists_overlay_modules_into_root_mission_dmls() {
        let mut filtered = BTreeMap::new();
        for ov in OVERLAY_DMLS {
            stage_memory(&mut filtered, ov.kpf_path, ov.bytes.to_vec());
        }
        stage_memory(
            &mut filtered,
            "miss6.mis.dml",
            b"DML1\r\n\r\nFINGERPRINT\r\n{\r\n\tQVAR T2origmis == 1\r\n}\r\n\r\n#script \"nvscript\"\r\n".to_vec(),
        );

        let mut opened = HashMap::new();
        hoist_mission_dbmod_scripts(&mut filtered, &mut opened);

        let read_dml = |k: &str, opened: &mut HashMap<PathBuf, ZipArchive<File>>| -> String {
            let b = filtered
                .get(k)
                .unwrap_or_else(|| panic!("missing {}", k))
                .src
                .read_bytes(opened)
                .unwrap();
            String::from_utf8(b).unwrap()
        };

        let m6 = read_dml("miss6.mis.dml", &mut opened);
        let fp_end = m6.find('}').unwrap();
        let convict_pos = m6.find("#script \"convict\"").unwrap();
        assert!(convict_pos > fp_end);

        for ov in OVERLAY_DMLS {
            for mname in extract_unfingerprinted_dbmod_scripts(ov.bytes) {
                assert!(
                    !is_t1_colliding_mission_module(&mname),
                    "overlay {} must not request T1 colliding module {}",
                    ov.kpf_path,
                    mname
                );
            }
        }
        for k in filtered.keys().cloned().collect::<Vec<_>>() {
            if k.ends_with(".mis.dml") {
                let txt = read_dml(&k, &mut opened);
                for mname in extract_unfingerprinted_dbmod_scripts(txt.as_bytes()) {
                    assert!(
                        !is_t1_colliding_mission_module(&mname),
                        "hoisted {} must not request T1 colliding module {}",
                        k,
                        mname
                    );
                }
            }
        }
    }
}
