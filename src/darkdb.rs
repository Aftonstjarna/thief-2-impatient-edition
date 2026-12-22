use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

#[derive(Default)]
pub(crate) struct DarkDbChunkData {
    pub(crate) trap_flags: HashMap<i32, u32>,
    pub(crate) scripts: HashMap<i32, ([String; 4], bool)>,
    pub(crate) metaprops: HashMap<i32, Vec<i32>>,
    pub(crate) sym_names: HashMap<i32, String>,
    pub(crate) diff_destroy: Vec<(i32, u32)>,
    pub(crate) diff_permit: Vec<(i32, u32)>,
    pub(crate) scr_modules: Vec<String>,
    pub(crate) gam_file: Option<String>,
}

fn read_u32_le(b: &[u8], off: usize) -> Option<u32> {
    let slice = b.get(off..off.checked_add(4)?)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_i32_le(b: &[u8], off: usize) -> Option<i32> {
    let slice = b.get(off..off.checked_add(4)?)?;
    Some(i32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn parse_u32_prop_chunk(payload: &[u8], out: &mut HashMap<i32, u32>) {
    let mut pos = 0usize;
    while pos + 8 <= payload.len() {
        let Some(oid) = read_i32_le(payload, pos) else {
            break;
        };
        let Some(sz) = read_u32_le(payload, pos + 4).map(|v| v as usize) else {
            break;
        };
        pos += 8;
        let Some(end) = pos.checked_add(sz) else {
            break;
        };
        if end > payload.len() {
            break;
        }
        if sz >= 4 {
            if let Some(val) = read_u32_le(payload, pos) {
                out.insert(oid, val);
            }
        }
        pos = end;
    }
}

fn parse_diff_vec(payload: &[u8]) -> Vec<(i32, u32)> {
    let mut map = HashMap::new();
    parse_u32_prop_chunk(payload, &mut map);
    let mut entries: Vec<(i32, u32)> = map.into_iter().filter(|&(oid, _)| oid > 0).collect();
    entries.sort_by_key(|&(oid, _)| oid);
    entries
}

fn parse_scripts_chunk(payload: &[u8], out: &mut HashMap<i32, ([String; 4], bool)>) {
    let mut pos = 0usize;
    while pos + 8 <= payload.len() {
        let Some(oid) = read_i32_le(payload, pos) else {
            break;
        };
        let Some(sz) = read_u32_le(payload, pos + 4).map(|v| v as usize) else {
            break;
        };
        pos += 8;
        let Some(end) = pos.checked_add(sz) else {
            break;
        };
        if end > payload.len() {
            break;
        }
        let body = &payload[pos..end];
        let mut slots: [String; 4] = Default::default();
        for (s_idx, slot) in slots.iter_mut().enumerate() {
            if (s_idx + 1) * 32 <= body.len() {
                let sraw = &body[s_idx * 32..(s_idx + 1) * 32];
                let slen = sraw.iter().position(|&b| b == 0).unwrap_or(32);
                *slot = String::from_utf8_lossy(&sraw[..slen]).into_owned();
            }
        }
        let dont_inh = body.len() >= 132 && read_u32_le(body, 128).unwrap_or(0) != 0;
        out.insert(oid, (slots, dont_inh));
        pos = end;
    }
}

fn parse_metaprop_chunk(payload: &[u8], out: &mut HashMap<i32, Vec<i32>>) {
    let mut pos = 0usize;
    while pos + 14 <= payload.len() {
        let (Some(src), Some(dst)) = (read_i32_le(payload, pos + 4), read_i32_le(payload, pos + 8)) else {
            break;
        };
        out.entry(src).or_default().push(dst);
        pos += 14;
    }
}

fn parse_sym_name_chunk(payload: &[u8], out: &mut HashMap<i32, String>) {
    let mut pos = 0usize;
    while pos + 8 <= payload.len() {
        let Some(oid) = read_i32_le(payload, pos) else {
            break;
        };
        let Some(sz) = read_u32_le(payload, pos + 4).map(|v| v as usize) else {
            break;
        };
        pos += 8;
        let Some(end) = pos.checked_add(sz) else {
            break;
        };
        if end > payload.len() {
            break;
        }
        let body = &payload[pos..end];
        if body.len() > 4 {
            let declared_len = read_u32_le(body, 0).unwrap_or(0) as usize;
            let text_end = 4usize.saturating_add(declared_len).min(body.len());
            let raw_str = &body[4..text_end];
            let nul_end = raw_str.iter().position(|&b| b == 0).unwrap_or(raw_str.len());
            if nul_end > 0 {
                out.insert(oid, String::from_utf8_lossy(&raw_str[..nul_end]).into_owned());
            }
        }
        pos = end;
    }
}

fn parse_scr_modules_chunk(payload: &[u8]) -> Vec<String> {
    let mut mods = Vec::new();
    for slot in payload.as_chunks::<128>().0 {
        let nul = slot.iter().position(|&b| b == 0).unwrap_or(slot.len());
        let s = String::from_utf8_lossy(&slot[..nul]).trim().to_string();
        if !s.is_empty() {
            mods.push(s);
        }
    }
    mods
}

/// Returns true if `name` (with optional `.osm` suffix) matches a Thief 1 Remastered
/// 2-digit mission script DLL (`miss01`..=`miss16`), which shadows `convict`'s `VictoryCheck`.
pub(crate) fn is_t1_colliding_mission_module(name: &str) -> bool {
    let trimmed = name.trim();
    let base = if trimmed.len() >= 4 && trimmed[trimmed.len() - 4..].eq_ignore_ascii_case(".osm") {
        &trimmed[..trimmed.len() - 4]
    } else {
        trimmed
    };
    if base.len() != 6 || !base[..4].eq_ignore_ascii_case("miss") {
        return false;
    }
    let digits = &base[4..];
    digits.bytes().all(|b| b.is_ascii_digit())
        && digits
            .parse::<u32>()
            .is_ok_and(|n| (1..=16).contains(&n))
}

/// Rewrites colliding Thief 1 `miss01`..`miss16` slots inside a mission's `ScrModules` chunk
/// in place (prefixing them with `t2_`, zero-padded to 128 bytes) so chunk lengths and TOC
/// offsets stay unchanged. Returns `Some(patched)` only when at least one slot changed.
pub(crate) fn sanitize_t2_mis_scr_modules(data: &[u8]) -> Option<Vec<u8>> {
    if data.len() < 8 {
        return None;
    }
    let toc_off = read_u32_le(data, 0)? as usize;
    let count = read_u32_le(data, toc_off)? as usize;
    let toc_end = toc_off.checked_add(4)?.checked_add(count.checked_mul(20)?)?;
    if toc_end > data.len() {
        return None;
    }

    let mut patched: Option<Vec<u8>> = None;
    for i in 0..count {
        let ent_off = toc_off + 4 + i * 20;
        let raw_name = &data[ent_off..ent_off + 12];
        let name_len = raw_name.iter().position(|&b| b == 0).unwrap_or(12);
        if &raw_name[..name_len] != b"ScrModules" {
            continue;
        }
        let chunk_off = read_u32_le(data, ent_off + 12)? as usize;
        let chunk_len = read_u32_le(data, ent_off + 16)? as usize;
        let pay_start = chunk_off.checked_add(24)?;
        let pay_end = pay_start.checked_add(chunk_len)?;
        if pay_end > data.len() {
            continue;
        }
        let n_slots = chunk_len / 128;
        for s in 0..n_slots {
            let slot_start = pay_start + s * 128;
            let slot = &data[slot_start..slot_start + 128];
            let nul = slot.iter().position(|&b| b == 0).unwrap_or(128);
            let name = String::from_utf8_lossy(&slot[..nul]);
            if is_t1_colliding_mission_module(&name) {
                let replacement = format!("t2_{}", name.trim());
                let rep_bytes = replacement.as_bytes();
                let buf = patched.get_or_insert_with(|| data.to_vec());
                let dst = &mut buf[slot_start..slot_start + 128];
                dst.fill(0);
                let copy_len = rep_bytes.len().min(127);
                dst[..copy_len].copy_from_slice(&rep_bytes[..copy_len]);
            }
        }
    }

    patched
}

fn parse_gam_file_chunk(payload: &[u8]) -> Option<String> {
    let nul = payload.iter().position(|&b| b == 0).unwrap_or(payload.len());
    let raw = String::from_utf8_lossy(&payload[..nul]).trim().replace('\\', "/");
    let base = raw.rsplit('/').next().unwrap_or("").trim().to_ascii_lowercase();
    if base.is_empty() {
        None
    } else {
        Some(base)
    }
}

pub(crate) fn parse_dark_db(data: &[u8]) -> Option<DarkDbChunkData> {
    if data.len() < 8 {
        return None;
    }
    let toc_off = read_u32_le(data, 0)? as usize;
    let count = read_u32_le(data, toc_off)? as usize;
    let toc_end = toc_off.checked_add(4)?.checked_add(count.checked_mul(20)?)?;
    if toc_end > data.len() {
        return None;
    }

    let mut out = DarkDbChunkData::default();
    for i in 0..count {
        let ent_off = toc_off + 4 + i * 20;
        let raw_name = &data[ent_off..ent_off + 12];
        let name_len = raw_name.iter().position(|&b| b == 0).unwrap_or(12);
        let cname = String::from_utf8_lossy(&raw_name[..name_len]);
        let chunk_off = read_u32_le(data, ent_off + 12)? as usize;
        let chunk_len = read_u32_le(data, ent_off + 16)? as usize;
        let pay_start = chunk_off.checked_add(24)?;
        let pay_end = pay_start.checked_add(chunk_len)?;
        if pay_end > data.len() {
            continue;
        }
        let payload = &data[pay_start..pay_end];

        match cname.as_ref() {
            "P$TrapFlags" => parse_u32_prop_chunk(payload, &mut out.trap_flags),
            "P$Scripts" => parse_scripts_chunk(payload, &mut out.scripts),
            "L$MetaProp" => parse_metaprop_chunk(payload, &mut out.metaprops),
            "P$SymName" => parse_sym_name_chunk(payload, &mut out.sym_names),
            "P$DiffDestr" => out.diff_destroy = parse_diff_vec(payload),
            "P$DiffPermi" => out.diff_permit = parse_diff_vec(payload),
            "ScrModules" => out.scr_modules = parse_scr_modules_chunk(payload),
            "GAM_FILE" => out.gam_file = parse_gam_file_chunk(payload),
            _ => {}
        }
    }

    Some(out)
}

pub(crate) fn remap_trapflags_script(name: &str) -> Option<&'static str> {
    match name {
        "TrapRelay" => Some("T2TrapRelay"),
        "TrapConverse" => Some("T2TrapConverse"),
        "TrapSetQVar" => Some("T2TrapSetQVar"),
        "TrapPatrol" => Some("T2TrapPatrol"),
        "TrapRelease" => Some("T2TrapRelease"),
        "TrapTeleporter" => Some("T2TrapTeleporter"),
        "TrapRequireAll" => Some("T2TrapRequireAll"),
        "TrigFlicker" => Some("T2TrigFlicker"),
        "TrigQVar" => Some("T2TrigQVar"),
        _ => None,
    }
}

fn push_parents(oid: i32, gam: &DarkDbChunkData, mis: &DarkDbChunkData, queue: &mut VecDeque<i32>) {
    if let Some(parents) = mis.metaprops.get(&oid) {
        queue.extend(parents.iter().copied());
    }
    if let Some(parents) = gam.metaprops.get(&oid) {
        queue.extend(parents.iter().copied());
    }
}

fn effective_trap_flags(oid: i32, gam: &DarkDbChunkData, mis: &DarkDbChunkData) -> u32 {
    let mut queue = VecDeque::from([oid]);
    let mut seen = HashSet::new();
    while let Some(cur) = queue.pop_front() {
        if !seen.insert(cur) {
            continue;
        }
        let val = if cur > 0 {
            mis.trap_flags.get(&cur).copied()
        } else {
            gam.trap_flags.get(&cur).copied()
        };
        if let Some(v) = val {
            return v;
        }
        push_parents(cur, gam, mis, &mut queue);
    }
    0
}

pub(crate) fn effective_scripts(oid: i32, gam: &DarkDbChunkData, mis: &DarkDbChunkData) -> Vec<String> {
    let mut out = Vec::new();
    let mut queue = VecDeque::from([oid]);
    let mut seen = HashSet::new();
    while let Some(cur) = queue.pop_front() {
        if !seen.insert(cur) {
            continue;
        }
        let entry = if cur > 0 {
            mis.scripts.get(&cur)
        } else {
            gam.scripts.get(&cur)
        };
        let mut stop = false;
        if let Some((slots, di)) = entry {
            for s in slots {
                if !s.is_empty() && out.len() < 4 {
                    out.push(s.clone());
                }
            }
            stop = *di;
        }
        if !stop {
            push_parents(cur, gam, mis, &mut queue);
        }
    }
    out
}

fn is_direct_t2_trap_script(name: &str) -> bool {
    matches!(
        name,
        "TrigQVar" | "TrapSetQVar" | "TrapPatrol" | "TrapTeleporter"
    )
}

pub(crate) fn generate_trapflags_dml(gam: &DarkDbChunkData, mis: &DarkDbChunkData) -> Option<String> {
    let mut candidates = BTreeSet::new();
    for &oid in mis.trap_flags.keys().chain(mis.scripts.keys()).chain(mis.metaprops.keys()) {
        if oid > 0 {
            candidates.insert(oid);
        }
    }

    let mut body = String::new();
    for oid in candidates {
        let has_direct_t2_trap = mis
            .scripts
            .get(&oid)
            .is_some_and(|(slots, _)| slots.iter().any(|s| is_direct_t2_trap_script(s)));
        if effective_trap_flags(oid, gam, mis) == 0 && !has_direct_t2_trap {
            continue;
        }
        let scripts = effective_scripts(oid, gam, mis);
        if !scripts.iter().any(|s| remap_trapflags_script(s).is_some()) {
            continue;
        }

        body.push_str(&format!("+ObjProp {} \"Scripts\"\r\n{{\r\n", oid));
        for (idx, s) in scripts.iter().take(4).enumerate() {
            let mapped = remap_trapflags_script(s).unwrap_or(s.as_str());
            body.push_str(&format!("\t\"Script {}\" \"{}\"\r\n", idx, mapped));
        }
        body.push_str("\t\"Don't Inherit\" TRUE\r\n}\r\n");
    }

    if body.is_empty() {
        None
    } else {
        Some(format!("DML1\r\n\r\n#script \"squirrel\"\r\n\r\n{}", body))
    }
}

pub(crate) fn collect_mission_scripts(
    gam: Option<&DarkDbChunkData>,
    mis: &DarkDbChunkData,
) -> BTreeMap<String, usize> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let empty_gam = DarkDbChunkData::default();
    let gam_ref = gam.unwrap_or(&empty_gam);

    let mut objs = BTreeSet::new();
    for &oid in mis
        .scripts
        .keys()
        .chain(mis.metaprops.keys())
        .chain(mis.trap_flags.keys())
    {
        if oid > 0 {
            objs.insert(oid);
        }
    }

    for oid in objs {
        for script_name in effective_scripts(oid, gam_ref, mis) {
            *counts.entry(script_name).or_insert(0) += 1;
        }
    }
    counts
}

pub(crate) fn generate_diff_fix_dml(miss_key: &str, mis: &DarkDbChunkData) -> Option<String> {
    if mis.diff_destroy.is_empty() && mis.diff_permit.is_empty() {
        return None;
    }

    let mut out = String::from("DML1\r\n\r\n#script \"squirrel\"\r\n\r\n");
    for &(oid, _) in &mis.diff_destroy {
        out.push_str(&format!("-ObjProp {} \"DiffDestroy\"\r\n", oid));
    }
    for &(oid, _) in &mis.diff_permit {
        out.push_str(&format!("-ObjProp {} \"DiffPermit\"\r\n", oid));
    }
    out.push_str(&format!(
        "\r\nCreate \"Marker\" \"T2DiffFixMarker\"\r\n{{\r\n\t+ObjProp \"Scripts\"\r\n\t{{\r\n\t\t\"Script 0\" \"T2DiffFix\"\r\n\t}}\r\n\t+ObjProp \"DesignNote\"\r\n\t{{\r\n\t\t\"\" \"t2mis={}\"\r\n\t}}\r\n}}\r\n",
        miss_key
    ));
    Some(out)
}

fn format_diff_pairs(pairs: &[(i32, u32)]) -> String {
    let inner: Vec<String> = pairs
        .iter()
        .map(|&(oid, mask)| format!("[{}, {}]", oid, mask))
        .collect();
    format!("[{}]", inner.join(", "))
}

pub(crate) type DiffPairLists = (Vec<(i32, u32)>, Vec<(i32, u32)>);

pub(crate) fn generate_fm_diff_fix_nut(mission_diffs: &BTreeMap<String, DiffPairLists>) -> String {
    let template = include_str!("../assets/sq_scripts/T2_DiffFix.nut");
    let class_start = template
        .find("class T2DiffFix")
        .expect("T2_DiffFix.nut missing class T2DiffFix");
    let class_body = &template[class_start..];

    let mut table = String::from("print(\"[T2DiffFix] loaded\\n\");\r\n\r\nT2_DIFF_OBJS <- {\r\n");
    for (idx, (mis_key, (dd, dp))) in mission_diffs.iter().enumerate() {
        let comma = if idx + 1 < mission_diffs.len() { "," } else { "" };
        table.push_str(&format!(
            "    {} = {{ dd = {}, dp = {} }}{}\r\n",
            mis_key,
            format_diff_pairs(dd),
            format_diff_pairs(dp),
            comma
        ));
    }
    table.push_str("};\r\n\r\n");
    table.push_str(class_body);
    table
}

fn find_archetype_id(gam: &DarkDbChunkData, name: &str) -> Option<i32> {
    gam.sym_names
        .iter()
        .filter(|(&oid, sym)| oid < 0 && sym.eq_ignore_ascii_case(name))
        .min_by_key(|(&oid, _)| oid)
        .map(|(&oid, _)| oid)
}

fn append_safe_trap_archetypes(gam: &DarkDbChunkData, body: &mut String) {
    const TRAP_OVERRIDES: &[(&str, &str, &str, bool)] = &[
        ("Inverter", "TrapRelay", "T2TrapRelay", false),
        ("CreateTrap", "TrapRelease", "T2TrapRelease", false),
        ("QuestVarTrigger", "TrigQVar", "T2TrigQVar", false),
        ("QuestVarTrap", "TrapSetQVar", "T2TrapSetQVar", false),
        ("PatrolTrap", "TrapPatrol", "T2TrapPatrol", false),
        ("TeleportTrap", "TrapTeleporter", "T2TrapTeleporter", false),
        ("TorchLever", "StdLever", "T2RotateLever", true),
    ];

    for &(arch, stock_s0, target_s0, dont_inh) in TRAP_OVERRIDES {
        let Some(oid) = find_archetype_id(gam, arch) else {
            continue;
        };
        let direct = gam.scripts.get(&oid);
        let safe_to_patch = match direct {
            None => arch == "TorchLever",
            Some((slots, _)) => {
                let s0 = slots[0].as_str();
                s0 == stock_s0 || (arch == "TorchLever" && s0.is_empty())
            }
        };
        if !safe_to_patch {
            continue;
        }
        let op = if direct.is_none() { "+ObjProp" } else { "ObjProp" };
        body.push_str(&format!(
            "{} \"{}\" \"Scripts\"\r\n{{\r\n\t\"Script 0\" \"{}\"\r\n",
            op, arch, target_s0
        ));
        if dont_inh {
            body.push_str("\t\"Don't Inherit\" TRUE\r\n");
        }
        body.push_str("}\r\n\r\n");
    }
}

/// Builds a non-destructive `.gam` compatibility DML for arbitrary T2 gamesys files.
/// Only patches archetypes that exist and match stock Thief II script expectations.
pub(crate) fn generate_safe_gam_compat_dml(gam: &DarkDbChunkData) -> Option<String> {
    let mut body = String::new();

    if find_archetype_id(gam, "WaterArrFX").is_some() {
        body.push_str(
            "++StimSource \"WaterArrFX\" \"WaterStim\"\r\n{\r\n\tIntensity 6.0\r\n\tPropagator \"Radius\"\r\n\t{\r\n\t\tLife\r\n\t\t{\r\n\t\t\t\"Flags\" \"[None]\"\r\n\t\t\t\"Period\" 5000\r\n\t\t\t\"Max Firings\" 1\r\n\t\t\t\"Intensity Slope\" 0.0\r\n\t\t}\r\n\t\tShape\r\n\t\t{\r\n\t\t\t\"Radius\" 3.5\r\n\t\t\t\"Flags\" \"[None]\"\r\n\t\t\t\"Dispersion\" \"Linear\"\r\n\t\t}\r\n\t}\r\n}\r\n\r\n",
        );
    }

    if let Some(oid) = find_archetype_id(gam, "gaslights") {
        if let Some((slots, true)) = gam.scripts.get(&oid) {
            if slots.iter().any(|s| s == "GasLight") {
                body.push_str("ObjProp \"gaslights\" \"Scripts\"\r\n{\r\n\t\"Script 0\" \"GasLight\"\r\n\t\"Don't Inherit\" FALSE\r\n}\r\n\r\n");
            }
        }
    }

    if let Some(oid) = find_archetype_id(gam, "NumberButton") {
        if let Some((slots, true)) = gam.scripts.get(&oid) {
            if slots.iter().any(|s| s == "NumberButton") {
                body.push_str("ObjProp \"NumberButton\" \"Scripts\"\r\n{\r\n\t\"Script 0\" \"NumberButton\"\r\n\t\"Don't Inherit\" FALSE\r\n}\r\n\r\n");
            }
        }
    }

    if let Some(oid) = find_archetype_id(gam, "HealingPotion") {
        let eff = effective_scripts(oid, gam, &DarkDbChunkData::default());
        if eff.iter().any(|s| s == "TimedPotion") && !eff.iter().any(|s| s == "EatFood") {
            body.push_str("ObjProp \"HealingPotion\" \"Scripts\"\r\n{\r\n\t\"Script 0\" \"EatFood\"\r\n\t\"Script 1\" \"CloneContactFrob\"\r\n\t\"Script 2\" \"TimedPotion\"\r\n\t\"Script 3\" \"\"\r\n\t\"Don't Inherit\" FALSE\r\n}\r\n\r\n");
        }
    }

    if let Some(oid) = find_archetype_id(gam, "Garrett") {
        if let Some((slots, _)) = gam.scripts.get(&oid) {
            if slots.iter().any(|s| s == "PlayerCheatScript") {
                body.push_str("ObjProp \"Garrett\" \"Scripts\"\r\n{\r\n");
                for (idx, s) in slots.iter().enumerate() {
                    let val = if s == "PlayerCheatScript" { "" } else { s.as_str() };
                    body.push_str(&format!("\t\"Script {}\" \"{}\"\r\n", idx, val));
                }
                body.push_str("}\r\n\r\n");
            }
        }
    }

    append_safe_trap_archetypes(gam, &mut body);

    if body.is_empty() {
        None
    } else {
        Some(format!("DML1\r\n\r\n{}", body))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_mock_dark_db(chunks: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buf = vec![0u8; 4];
        let mut toc_entries = Vec::new();
        for &(name, payload) in chunks {
            let chunk_off = buf.len() as u32;
            buf.extend_from_slice(&[0u8; 24]);
            buf.extend_from_slice(payload);
            let mut raw_name = [0u8; 12];
            let nb = name.as_bytes();
            raw_name[..nb.len().min(12)].copy_from_slice(&nb[..nb.len().min(12)]);
            toc_entries.push((raw_name, chunk_off, payload.len() as u32));
        }
        let toc_off = buf.len() as u32;
        buf[0..4].copy_from_slice(&toc_off.to_le_bytes());
        buf.extend_from_slice(&(toc_entries.len() as u32).to_le_bytes());
        for (raw_name, off, len) in toc_entries {
            buf.extend_from_slice(&raw_name);
            buf.extend_from_slice(&off.to_le_bytes());
            buf.extend_from_slice(&len.to_le_bytes());
        }
        buf
    }

    fn push_script_rec(buf: &mut Vec<u8>, oid: i32, slots: &[&str], dont_inh: bool) {
        buf.extend_from_slice(&oid.to_le_bytes());
        buf.extend_from_slice(&132u32.to_le_bytes());
        for i in 0..4 {
            let mut slot = [0u8; 32];
            if let Some(s) = slots.get(i) {
                let sb = s.as_bytes();
                slot[..sb.len().min(31)].copy_from_slice(&sb[..sb.len().min(31)]);
            }
            buf.extend_from_slice(&slot);
        }
        buf.extend_from_slice(&(u32::from(dont_inh)).to_le_bytes());
    }

    fn push_sym_rec(buf: &mut Vec<u8>, oid: i32, sym: &str) {
        let sb = sym.as_bytes();
        let str_len = (sb.len() + 1) as u32;
        buf.extend_from_slice(&oid.to_le_bytes());
        buf.extend_from_slice(&(4 + str_len).to_le_bytes());
        buf.extend_from_slice(&str_len.to_le_bytes());
        buf.extend_from_slice(sb);
        buf.push(0);
    }

    #[test]
    fn test_parse_dark_db_and_generate_trapflags_dml() {
        let mut g_scripts = Vec::new();
        push_script_rec(&mut g_scripts, -1704, &["TrapRelay"], false);
        push_script_rec(&mut g_scripts, -2120, &["TrapRelay"], false);

        let mut g_tf = Vec::new();
        g_tf.extend_from_slice(&(-2120i32).to_le_bytes());
        g_tf.extend_from_slice(&4u32.to_le_bytes());
        g_tf.extend_from_slice(&2u32.to_le_bytes());

        let gam_bytes = build_mock_dark_db(&[("P$Scripts", &g_scripts), ("P$TrapFlags", &g_tf)]);
        let gam_db = parse_dark_db(&gam_bytes).expect("gam db");

        let mut m_tf = Vec::new();
        for (oid, fl) in [(316i32, 7u32), (400, 9)] {
            m_tf.extend_from_slice(&oid.to_le_bytes());
            m_tf.extend_from_slice(&4u32.to_le_bytes());
            m_tf.extend_from_slice(&fl.to_le_bytes());
        }
        let mut m_scripts = Vec::new();
        push_script_rec(&mut m_scripts, 400, &["VOSounds", "TrapRelay"], false);

        let mut m_mp = Vec::new();
        for (lid, src, dst) in [(1u32, 316i32, -1704i32), (2, 500, -1704)] {
            m_mp.extend_from_slice(&lid.to_le_bytes());
            m_mp.extend_from_slice(&src.to_le_bytes());
            m_mp.extend_from_slice(&dst.to_le_bytes());
            m_mp.extend_from_slice(&1u16.to_le_bytes());
        }

        let mis_bytes = build_mock_dark_db(&[
            ("P$TrapFlags", &m_tf),
            ("P$Scripts", &m_scripts),
            ("L$MetaProp", &m_mp),
        ]);
        let mis_db = parse_dark_db(&mis_bytes).expect("mis db");

        let dml = generate_trapflags_dml(&gam_db, &mis_db).expect("generated dml");
        assert!(dml.contains("+ObjProp 316 \"Scripts\""));
        assert!(dml.contains("\"Script 0\" \"T2TrapRelay\""));
        assert!(dml.contains("+ObjProp 400 \"Scripts\""));
        assert!(dml.contains("\"Script 0\" \"VOSounds\""));
        assert!(dml.contains("\"Script 1\" \"T2TrapRelay\""));
        assert!(dml.contains("\"Don't Inherit\" TRUE"));
        assert!(!dml.contains(" 500 "));
    }

    #[test]
    fn test_parse_dark_db_handles_overflowing_record_size() {
        let mut bad_tf = Vec::new();
        bad_tf.extend_from_slice(&10i32.to_le_bytes());
        bad_tf.extend_from_slice(&u32::MAX.to_le_bytes());
        bad_tf.extend_from_slice(&1u32.to_le_bytes());

        let mut bad_scripts = Vec::new();
        bad_scripts.extend_from_slice(&10i32.to_le_bytes());
        bad_scripts.extend_from_slice(&u32::MAX.to_le_bytes());

        let db_bytes = build_mock_dark_db(&[("P$TrapFlags", &bad_tf), ("P$Scripts", &bad_scripts)]);
        let db = parse_dark_db(&db_bytes).expect("db should parse without wrapping");
        assert!(db.trap_flags.is_empty());
        assert!(db.scripts.is_empty());
    }

    #[test]
    fn test_generate_trapflags_dml_remaps_direct_t2_traps_without_flags() {
        let gam_db = DarkDbChunkData::default();
        let mut m_scripts = Vec::new();
        push_script_rec(&mut m_scripts, 163, &["TrigQVar"], false);
        push_script_rec(&mut m_scripts, 228, &["TrapTeleporter"], false);
        push_script_rec(&mut m_scripts, 300, &["StdButton"], false);

        let mis_bytes = build_mock_dark_db(&[("P$Scripts", &m_scripts)]);
        let mis_db = parse_dark_db(&mis_bytes).expect("mis db");

        let dml = generate_trapflags_dml(&gam_db, &mis_db).expect("generated dml");
        assert!(dml.contains("+ObjProp 163 \"Scripts\""));
        assert!(dml.contains("\"Script 0\" \"T2TrigQVar\""));
        assert!(dml.contains("+ObjProp 228 \"Scripts\""));
        assert!(dml.contains("\"Script 0\" \"T2TrapTeleporter\""));
        assert!(!dml.contains(" 300 "));
    }

    #[test]
    fn test_extended_chunks_and_safe_gam_compat_and_difffix() {
        let mut sym = Vec::new();
        push_sym_rec(&mut sym, -2099, "Garrett");
        push_sym_rec(&mut sym, -1700, "Inverter");
        push_sym_rec(&mut sym, -3364, "gaslights");

        let mut g_scripts = Vec::new();
        push_script_rec(
            &mut g_scripts,
            -2099,
            &["CustomHUD", "CamReturn", "SecretSounds", "PlayerCheatScript"],
            false,
        );
        push_script_rec(&mut g_scripts, -1700, &["CustomInvScript"], false);
        push_script_rec(&mut g_scripts, -3364, &["GasLight"], true);

        let gam_bytes = build_mock_dark_db(&[("P$SymName", &sym), ("P$Scripts", &g_scripts)]);
        let gam = parse_dark_db(&gam_bytes).expect("gam");
        let compat = generate_safe_gam_compat_dml(&gam).expect("compat dml");
        assert!(compat.contains("\"Script 0\" \"CustomHUD\""));
        assert!(compat.contains("\"Script 3\" \"\""));
        assert!(!compat.contains("PlayerCheatScript"));
        assert!(compat.contains("ObjProp \"gaslights\" \"Scripts\""));
        assert!(!compat.contains("ObjProp \"Inverter\""));

        let mut scr_mods = vec![0u8; 256];
        scr_mods[..7].copy_from_slice(b"convict");
        scr_mods[128..137].copy_from_slice(b"tnhScript");
        let mut gam_file = vec![0u8; 256];
        gam_file[..12].copy_from_slice(b"my\\MYFM.GAM\0");

        let mut dd = Vec::new();
        dd.extend_from_slice(&42i32.to_le_bytes());
        dd.extend_from_slice(&4u32.to_le_bytes());
        dd.extend_from_slice(&3u32.to_le_bytes());

        let mis_bytes = build_mock_dark_db(&[
            ("ScrModules", &scr_mods),
            ("GAM_FILE", &gam_file),
            ("P$DiffDestr", &dd),
        ]);
        let mis = parse_dark_db(&mis_bytes).expect("mis");
        assert_eq!(mis.gam_file.as_deref(), Some("myfm.gam"));
        assert_eq!(mis.scr_modules, vec!["convict", "tnhScript"]);
        assert_eq!(mis.diff_destroy, vec![(42, 3)]);

        let diff_dml = generate_diff_fix_dml("miss20", &mis).expect("diff dml");
        assert!(diff_dml.contains("-ObjProp 42 \"DiffDestroy\""));
        assert!(diff_dml.contains("t2mis=miss20"));

        let mut diffs = BTreeMap::new();
        diffs.insert("miss20".to_string(), (mis.diff_destroy.clone(), Vec::new()));
        let nut = generate_fm_diff_fix_nut(&diffs);
        assert!(nut.contains("miss20 = { dd = [[42, 3]], dp = [] }"));
        assert!(nut.contains("class T2DiffFix extends SqRootScript"));
    }

    #[test]
    fn test_safe_gam_compat_adds_torchlever_scripts_with_plus_objprop() {
        let mut sym = Vec::new();
        push_sym_rec(&mut sym, -3090, "TorchLever");
        let gam_bytes = build_mock_dark_db(&[("P$SymName", &sym)]);
        let gam = parse_dark_db(&gam_bytes).expect("gam");
        let compat = generate_safe_gam_compat_dml(&gam).expect("compat dml");
        assert!(compat.contains("+ObjProp \"TorchLever\" \"Scripts\""));
        assert!(compat.contains("\"Script 0\" \"T2RotateLever\""));
        assert!(compat.contains("\"Don't Inherit\" TRUE"));
        assert!(!compat.contains("\nObjProp \"TorchLever\" \"Scripts\""));
    }

    #[test]
    fn test_sanitize_t2_mis_scr_modules() {
        assert!(is_t1_colliding_mission_module("miss03"));
        assert!(is_t1_colliding_mission_module("miss12.osm"));
        assert!(is_t1_colliding_mission_module("MISS16"));
        assert!(!is_t1_colliding_mission_module("miss7"));
        assert!(!is_t1_colliding_mission_module("convict"));
        assert!(!is_t1_colliding_mission_module("gen"));
        assert!(!is_t1_colliding_mission_module("miss17"));
        assert!(!is_t1_colliding_mission_module("miss00"));

        let mut scr_mods = vec![0u8; 512];
        scr_mods[..7].copy_from_slice(b"convict");
        scr_mods[128..134].copy_from_slice(b"miss12");
        scr_mods[256..259].copy_from_slice(b"gen");
        scr_mods[384..390].copy_from_slice(b"miss10");

        let mis_bytes = build_mock_dark_db(&[("ScrModules", &scr_mods)]);
        let patched = sanitize_t2_mis_scr_modules(&mis_bytes).expect("should patch colliding slots");
        assert_eq!(patched.len(), mis_bytes.len());
        let parsed = parse_dark_db(&patched).expect("patched db parses");
        assert_eq!(parsed.scr_modules, vec!["convict", "t2_miss12", "gen", "t2_miss10"]);

        let mut clean_mods = vec![0u8; 384];
        clean_mods[..7].copy_from_slice(b"convict");
        clean_mods[128..131].copy_from_slice(b"gen");
        clean_mods[256..261].copy_from_slice(b"miss7");
        let clean_bytes = build_mock_dark_db(&[("ScrModules", &clean_mods)]);
        assert!(sanitize_t2_mis_scr_modules(&clean_bytes).is_none());
    }
}
