use crate::builder::{
    convert_automap_highlights, crf_prefix, extract_logo_pcx, filter_and_transform_entries,
    install_t2wheel_dll, install_t2wheel_mod_kpf, is_authoring_junk, is_protected_remaster_ui_str,
    stage_disk, stage_memory, stage_t2_shared_base, stage_t2fix_layers, write_and_verify_kpf,
    BuildOptions, RemasterCatalogs, SourceEntry, StagedEntry, VerificationReport,
};
use crate::darkdb::{
    collect_mission_scripts, generate_diff_fix_dml, generate_fm_diff_fix_nut,
    generate_safe_gam_compat_dml, generate_trapflags_dml, parse_dark_db, DarkDbChunkData,
};
use crate::dml::{ensure_script_directives, extract_unfingerprinted_dbmod_scripts, patch_dml_content};
use crate::ffmpeg::{convert_movies_parallel, extract_mission_thumbs_only, MovieJob};
use crate::imgconv::{dds_to_png, make_campaign_image_png, resize_png_to_thumb};
use crate::overlay::{OVERLAY_MATERIALS, OVERLAY_SCRIPTS};
use crate::scripts_catalog::{
    download_tnhscript3, identify_known_pack, ExternalScriptPacks, KnownScriptPack, ModuleSupport,
    ScriptCatalog, ScriptSupport,
};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs::{self, File};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use walkdir::WalkDir;
use zip::ZipArchive;

const FM_DEFAULT_LINES: &[(&str, &str)] = &[
    ("obj_min", "obj_min -18192"),
    ("obj_max", "obj_max 8184"),
    ("max_refs", "max_refs 47740"),
    ("player_model", "player_model garstd"),
    ("player_crouch_model", "player_crouch_model garcrh"),
    ("new_mantle", "new_mantle"),
    ("small_portal_repel", "small_portal_repel"),
    ("force_correct_rope_lengths", "force_correct_rope_lengths 1"),
    ("fogging", "fogging 1"),
    ("enhanced_sky", "enhanced_sky 1"),
    ("render_weather", "render_weather 1"),
    ("sfx_channels", "sfx_channels 48"),
    ("enhanced_aidetect_trace", "enhanced_aidetect_trace"),
    ("enhanced_precip_trace", "enhanced_precip_trace"),
    ("d3d_disp_2d_overlay_alpha", "d3d_disp_2d_overlay_alpha 1"),
];

const DARK_ROOT_DIRS: &[&str] = &[
    "bitmap", "books", "camera", "dbmods", "fam", "intrface", "mesh", "motions", "movies", "obj",
    "pal", "res", "snd", "song", "sq_scripts", "strings", "subtitles",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompatibilityRating {
    High,
    Caution,
    Unsupported,
}

impl CompatibilityRating {
    pub fn as_str(self) -> &'static str {
        match self {
            CompatibilityRating::High => "HIGH (ready to play)",
            CompatibilityRating::Caution => "CAUTION (review module/warnings)",
            CompatibilityRating::Unsupported => "UNSUPPORTED (missing scripts/OSMs)",
        }
    }
}

#[derive(Clone, Debug)]
pub struct FmMetadata {
    pub title: String,
    pub author: String,
    pub description: String,
    pub slug: String,
    pub missions: Vec<u32>,
    pub mission_map: Vec<u32>,
    pub starting_mission: u32,
}

#[derive(Clone, Debug)]
pub struct FmPreflightReport {
    pub meta: FmMetadata,
    pub referenced_gams: BTreeSet<String>,
    pub custom_gams_in_fm: BTreeSet<String>,
    pub modules: Vec<(String, ModuleSupport)>,
    pub bundled_osms: Vec<String>,
    pub native_scripts: BTreeMap<String, (String, usize)>,
    pub t2_squirrel_scripts: BTreeMap<String, usize>,
    pub fm_squirrel_scripts: BTreeMap<String, usize>,
    pub external_pack_scripts: BTreeMap<String, (String, usize)>,
    pub missing_scripts: BTreeMap<String, usize>,
    pub missing_by_known_pack: BTreeMap<String, (String, Vec<String>)>,
    pub external_script_dlls: Vec<String>,
    pub dds_count: usize,
    pub avi_count: usize,
    pub dml_count: usize,
    pub has_init_nut: bool,
    pub trapflags_missions: usize,
    pub diff_fix_objects: usize,
    pub native_modules_loaded: usize,
    pub rating: CompatibilityRating,
}

impl FmPreflightReport {
    pub fn format_human(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("FM Title:      {}\n", self.meta.title));
        out.push_str(&format!("Author:        {}\n", self.meta.author));
        out.push_str(&format!("Output Slug:   {}.kpf\n", self.meta.slug));
        out.push_str(&format!("Compatibility: {}\n", self.rating.as_str()));
        out.push_str(&format!(
            "Missions:      {:?} (mission_map={:?}, start={})\n",
            self.meta.missions, self.meta.mission_map, self.meta.starting_mission
        ));
        out.push_str(&format!(
            "Gamesys:       referenced={:?}, bundled={:?}\n",
            self.referenced_gams, self.custom_gams_in_fm
        ));
        out.push_str(&format!(
            "Assets:        dds={}, avi={}, dml={}, init.nut={}\n",
            self.dds_count, self.avi_count, self.dml_count, self.has_init_nut
        ));
        out.push_str(&format!(
            "Auto-fixes:    trapflags_missions={}, diff_fix_objects={}\n",
            self.trapflags_missions, self.diff_fix_objects
        ));
        if self.native_modules_loaded == 0 {
            out.push_str("Note:          Remastered install not detected; native DLL scripts were not checked.\n");
        }
        if !self.modules.is_empty() {
            out.push_str("Script Modules:\n");
            for (name, sup) in &self.modules {
                let tag = match sup {
                    ModuleSupport::Native64 => "native 64-bit DLL",
                    ModuleSupport::T2SquirrelEmulated => "covered by T2 Squirrel",
                    ModuleSupport::Unsupported32Bit => "UNSUPPORTED 32-bit OSM",
                };
                out.push_str(&format!("  - {} ({})\n", name, tag));
            }
        }
        if !self.bundled_osms.is_empty() {
            out.push_str(&format!("Bundled .osm:  {:?}\n", self.bundled_osms));
        }
        if !self.external_script_dlls.is_empty() {
            out.push_str(&format!(
                "External DLLs: {:?} (must be in game root via --install-script-dlls)\n",
                self.external_script_dlls
            ));
        }
        out.push_str(&format!(
            "Scripts Used:  native={}, t2_squirrel={}, fm_squirrel={}, external_pack={}, missing={}\n",
            self.native_scripts.len(),
            self.t2_squirrel_scripts.len(),
            self.fm_squirrel_scripts.len(),
            self.external_pack_scripts.len(),
            self.missing_scripts.len()
        ));
        if !self.missing_scripts.is_empty() {
            let mut grouped_names = BTreeSet::new();
            for (pack_name, (hint, scripts)) in &self.missing_by_known_pack {
                out.push_str(&format!("Missing Scripts ({}):\n", pack_name));
                out.push_str(&format!("  Hint: {}\n", hint));
                for sname in scripts {
                    grouped_names.insert(sname.clone());
                    let cnt = self.missing_scripts.get(sname).copied().unwrap_or(0);
                    out.push_str(&format!("  - {} ({} obj)\n", sname, cnt));
                }
            }
            let remaining: Vec<(&String, &usize)> = self
                .missing_scripts
                .iter()
                .filter(|(k, _)| !grouped_names.contains(*k))
                .collect();
            if !remaining.is_empty() {
                out.push_str("Missing Scripts (Other):\n");
                for (name, cnt) in remaining {
                    out.push_str(&format!("  - {} ({} obj)\n", name, cnt));
                }
            }
        }
        out
    }
}

pub struct FmBuildConfig {
    pub fm_path: PathBuf,
    pub t2_dir: PathBuf,
    pub remaster_dir: PathBuf,
    pub output_kpf: PathBuf,
    pub ffmpeg_path: Option<PathBuf>,
    pub options: BuildOptions,
    pub script_packs: Vec<PathBuf>,
    pub install_script_dlls: bool,
    pub auto_download_tnhscript: bool,
}

pub fn report_needs_tnhscript3(report: &FmPreflightReport) -> bool {
    report
        .missing_by_known_pack
        .contains_key(KnownScriptPack::TnhScriptSquirrel.display_name())
}

fn is_ignored_fm_entry(low: &str) -> bool {
    let fname = low.rsplit('/').next().unwrap_or(low);
    low.starts_with("__macosx/") || fname == ".ds_store" || fname == "thumbs.db"
}

fn detect_wrapper_prefix(raw_items: &[(String, SourceEntry)]) -> Option<String> {
    let first = raw_items.first()?;
    let slash_idx = first.0.find('/')?;
    let top_orig = &first.0[..slash_idx];
    let top_low = top_orig.to_ascii_lowercase();
    if DARK_ROOT_DIRS.contains(&top_low.as_str()) {
        return None;
    }
    let prefix_low = format!("{}/", top_low);
    if raw_items
        .iter()
        .all(|(p, _)| p.to_ascii_lowercase().starts_with(&prefix_low))
    {
        Some(format!("{}/", top_orig))
    } else {
        None
    }
}

fn unpack_crf_from_memory(
    bytes: &[u8],
    forced_prefix: Option<&str>,
    entries: &mut BTreeMap<String, StagedEntry>,
) -> Result<(), String> {
    let mut za = ZipArchive::new(Cursor::new(bytes))
        .map_err(|e| format!("Invalid inner CRF archive: {}", e))?;
    for i in 0..za.len() {
        let mut e = za.by_index(i).map_err(|e| e.to_string())?;
        if e.is_dir() {
            continue;
        }
        let rel = e.name().replace('\\', "/");
        let rel = rel.trim_start_matches('/');
        if rel.is_empty() {
            continue;
        }
        let rel_low = rel.to_ascii_lowercase();
        let canon = match forced_prefix {
            Some(pfx) if !rel_low.starts_with(pfx) => format!("{}{}", pfx, rel),
            _ => rel.to_string(),
        };
        let mut buf = Vec::with_capacity(e.size() as usize);
        std::io::Read::read_to_end(&mut e, &mut buf).map_err(|e| e.to_string())?;
        stage_memory(entries, canon, buf);
    }
    Ok(())
}

fn expand_fm_inner_crfs(
    entries: &mut BTreeMap<String, StagedEntry>,
    opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>,
) -> Result<(), String> {
    let crf_keys: Vec<String> = entries
        .keys()
        .filter(|k| k.ends_with(".crf") && (!k.contains('/') || k.starts_with("res/")))
        .cloned()
        .collect();
    for key in crf_keys {
        let Some(item) = entries.remove(&key) else {
            continue;
        };
        let stem = Path::new(&key)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let pfx = crf_prefix(&stem);
        let raw = item.src.read_bytes(opened_zips)?;
        unpack_crf_from_memory(&raw, pfx, entries)?;
    }
    Ok(())
}

fn load_fm_entries(
    fm_path: &Path,
    opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>,
) -> Result<BTreeMap<String, StagedEntry>, String> {
    let mut raw_items: Vec<(String, SourceEntry)> = Vec::new();
    if fm_path.is_dir() {
        for dent in WalkDir::new(fm_path).into_iter().flatten() {
            if !dent.file_type().is_file() {
                continue;
            }
            let Ok(rel) = dent.path().strip_prefix(fm_path) else {
                continue;
            };
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            if is_ignored_fm_entry(&rel_str.to_ascii_lowercase()) {
                continue;
            }
            raw_items.push((rel_str, SourceEntry::Disk(dent.path().to_path_buf())));
        }
    } else if fm_path.is_file() {
        let f = File::open(fm_path).map_err(|e| format!("Open FM {}: {}", fm_path.display(), e))?;
        let mut za = ZipArchive::new(f).map_err(|e| format!("Invalid FM zip {}: {}", fm_path.display(), e))?;
        for i in 0..za.len() {
            let e = za.by_index_raw(i).map_err(|e| e.to_string())?;
            if e.is_dir() {
                continue;
            }
            let rel = e.name().replace('\\', "/");
            let rel = rel.trim_start_matches('/').to_string();
            if rel.is_empty() || is_ignored_fm_entry(&rel.to_ascii_lowercase()) {
                continue;
            }
            raw_items.push((
                rel,
                SourceEntry::ZipIdx {
                    zip_path: fm_path.to_path_buf(),
                    idx: i,
                    size: e.size(),
                    crc: e.crc32(),
                },
            ));
        }
    } else {
        return Err(format!("FM path does not exist: {}", fm_path.display()));
    }

    let strip_len = detect_wrapper_prefix(&raw_items).map(|p| p.len()).unwrap_or(0);
    let mut entries = BTreeMap::new();
    for (canon, src) in raw_items {
        let trimmed = if strip_len > 0 && canon.len() > strip_len {
            canon[strip_len..].to_string()
        } else {
            canon
        };
        entries.insert(
            trimmed.to_ascii_lowercase(),
            StagedEntry {
                canon_path: trimmed,
                src,
            },
        );
    }
    expand_fm_inner_crfs(&mut entries, opened_zips)?;
    Ok(entries)
}

fn parse_mission_num_from_key(low: &str) -> Option<u32> {
    if low.contains('/') {
        return None;
    }
    low.strip_prefix("miss")?
        .strip_suffix(".mis")?
        .parse::<u32>()
        .ok()
}

fn extract_xml_tag(xml: &str, tag: &str) -> Option<String> {
    let low = xml.to_ascii_lowercase();
    let open_pat = format!("<{}", tag.to_ascii_lowercase());
    let start_pos = low.find(&open_pat)?;
    let after_name = &low[start_pos + open_pat.len()..];
    let gt_rel = after_name.find('>')?;
    let body_start = start_pos + open_pat.len() + gt_rel + 1;
    let close_pat = format!("</{}>", tag.to_ascii_lowercase());
    let end_rel = low[body_start..].find(&close_pat)?;
    let mut val = xml[body_start..body_start + end_rel].trim().to_string();
    if val.starts_with("<![CDATA[") && val.ends_with("]]>") {
        val = val[9..val.len() - 3].trim().to_string();
    }
    let unescaped = val
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'");
    if unescaped.is_empty() {
        None
    } else {
        Some(unescaped)
    }
}

fn extract_title_from_titles_str(text: &str, first_miss: u32) -> Option<String> {
    let target = format!("title_{}:", first_miss);
    for pat in [target.as_str(), "title_"] {
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.to_ascii_lowercase().starts_with(pat) {
                if let (Some(q1), Some(q2)) = (trimmed.find('"'), trimmed.rfind('"')) {
                    if q2 > q1 + 1 {
                        return Some(trimmed[q1 + 1..q2].trim().to_string());
                    }
                }
            }
        }
    }
    None
}

fn parse_skipped_missions(text: &str) -> BTreeSet<u32> {
    let mut skipped = BTreeSet::new();
    for line in text.lines() {
        let low = line.trim().to_ascii_lowercase();
        let Some(rest) = low.strip_prefix("miss_") else {
            continue;
        };
        let Some((num_s, val)) = rest.split_once(':') else {
            continue;
        };
        if val.contains("skip") {
            if let Ok(m) = num_s.trim().parse::<u32>() {
                skipped.insert(m);
            }
        }
    }
    skipped
}

fn prettify_stem(path: &Path) -> String {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Thief 2 FM");
    stem.replace('_', " ")
}

fn slugify(title: &str) -> String {
    let mut out = String::new();
    let mut prev_us = true;
    for ch in title.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_us = false;
        } else if !prev_us {
            out.push('_');
            prev_us = true;
        }
    }
    let trimmed = out.trim_matches('_').to_string();
    if trimmed.is_empty() {
        "thief2_fm".to_string()
    } else {
        trimmed
    }
}

fn parse_fm_cfg_missions(cfg_txt: &str) -> (Option<u32>, Vec<u32>) {
    let mut start = None;
    let mut map = Vec::new();
    for line in cfg_txt.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with(';') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(k) = parts.next() else {
            continue;
        };
        if k.eq_ignore_ascii_case("starting_mission") {
            start = parts.next().and_then(|v| v.parse::<u32>().ok());
        } else if k.eq_ignore_ascii_case("mission_map") {
            map = parts.filter_map(|v| v.parse::<u32>().ok()).collect();
        }
    }
    (start, map)
}

fn extract_fm_metadata(
    fm_path: &Path,
    entries: &BTreeMap<String, StagedEntry>,
    opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>,
) -> FmMetadata {
    let mut missions: Vec<u32> = entries
        .keys()
        .filter_map(|k| parse_mission_num_from_key(k))
        .collect();
    missions.sort_unstable();
    missions.dedup();

    let mut title = None;
    let mut author = None;
    let mut description = None;

    if let Some(fminfo) = entries
        .get("fminfo.xml")
        .and_then(|e| e.src.read_bytes(opened_zips).ok())
    {
        let xml = String::from_utf8_lossy(&fminfo);
        title = extract_xml_tag(&xml, "Name");
        author = extract_xml_tag(&xml, "Author");
        description = extract_xml_tag(&xml, "Description");
    }

    if title.is_none() {
        let first_m = missions.first().copied().unwrap_or(1);
        for cand in ["strings/english/titles.str", "strings/titles.str"] {
            if let Some(bytes) = entries.get(cand).and_then(|e| e.src.read_bytes(opened_zips).ok()) {
                let txt = String::from_utf8_lossy(&bytes);
                if let Some(t) = extract_title_from_titles_str(&txt, first_m) {
                    title = Some(t);
                    break;
                }
            }
        }
    }

    let final_title = title.unwrap_or_else(|| prettify_stem(fm_path));
    let final_author = author.unwrap_or_else(|| "Unknown Author".to_string());
    let final_desc = description
        .unwrap_or_else(|| format!("{} converted for Thief: The Dark Project Remastered.", final_title));
    let slug = slugify(&final_title);

    let skipped = ["strings/english/missflag.str", "strings/missflag.str"]
        .iter()
        .filter_map(|k| entries.get(*k))
        .filter_map(|e| e.src.read_bytes(opened_zips).ok())
        .fold(BTreeSet::new(), |mut acc, b| {
            acc.extend(parse_skipped_missions(&String::from_utf8_lossy(&b)));
            acc
        });

    let cfg_txt = entries
        .get("fm.cfg")
        .and_then(|e| e.src.read_bytes(opened_zips).ok())
        .map(|b| String::from_utf8_lossy(&b).into_owned());
    let (cfg_start, cfg_map) = cfg_txt
        .as_deref()
        .map(parse_fm_cfg_missions)
        .unwrap_or((None, Vec::new()));

    let mut mission_map: Vec<u32> = if !cfg_map.is_empty() {
        cfg_map
    } else {
        missions
            .iter()
            .copied()
            .filter(|m| !skipped.contains(m))
            .collect()
    };
    if mission_map.is_empty() {
        mission_map = missions.clone();
    }
    let starting_mission = cfg_start
        .or_else(|| mission_map.first().copied())
        .or_else(|| missions.first().copied())
        .unwrap_or(1);

    FmMetadata {
        title: final_title,
        author: final_author,
        description: final_desc,
        slug,
        missions,
        mission_map,
        starting_mission,
    }
}

fn escape_json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

fn build_campaigninfo_json(meta: &FmMetadata) -> Vec<u8> {
    format!(
        "{{\n\t\"title\": \"{}\",\n\t\"version\": \"1.0\",\n\t\"description\": {{\n\t\t\"en\": \"{}\"\n\t}},\n\t\"author\": \"{}\",\n\t\"mod_hd\": \"\",\n\t\"requirements\": []\n}}\n",
        escape_json_str(&meta.title),
        escape_json_str(&meta.description),
        escape_json_str(&meta.author),
    )
    .into_bytes()
}

fn build_fm_cfg(existing: Option<&str>, meta: &FmMetadata) -> Vec<u8> {
    let mut existing_keys = BTreeSet::new();
    let mut lines: Vec<String> = Vec::new();
    if let Some(txt) = existing {
        for line in txt.lines() {
            let trimmed = line.trim();
            if !trimmed.is_empty() && !trimmed.starts_with(';') {
                if let Some(k) = trimmed.split_whitespace().next() {
                    if k.eq_ignore_ascii_case("starting_mission")
                        || k.eq_ignore_ascii_case("starting_mission_id")
                    {
                        continue;
                    }
                    existing_keys.insert(k.to_ascii_lowercase());
                }
            }
            lines.push(line.to_string());
        }
    }

    if !existing_keys.contains("mission_map") && !meta.mission_map.is_empty() {
        let nums: Vec<String> = meta.mission_map.iter().map(ToString::to_string).collect();
        lines.push(format!("mission_map {}", nums.join(" ")));
    }
    for &(key, default_line) in FM_DEFAULT_LINES {
        if !existing_keys.contains(key) {
            lines.push(default_line.to_string());
        }
    }

    let mut out = lines.join("\r\n");
    out.push_str("\r\n");
    out.into_bytes()
}

fn read_fm_squirrel_sources(
    entries: &BTreeMap<String, StagedEntry>,
    opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>,
) -> Vec<String> {
    let mut out = Vec::new();
    for (k, v) in entries {
        if k.starts_with("sq_scripts/") && k.ends_with(".nut") {
            if let Ok(b) = v.src.read_bytes(opened_zips) {
                out.push(String::from_utf8_lossy(&b).into_owned());
            }
        }
    }
    out
}

fn parse_fm_gams(
    entries: &BTreeMap<String, StagedEntry>,
    opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>,
) -> HashMap<String, DarkDbChunkData> {
    let mut gams = HashMap::new();
    for (k, v) in entries {
        if !k.contains('/') && k.ends_with(".gam") {
            if let Ok(b) = v.src.read_bytes(opened_zips) {
                if let Some(db) = parse_dark_db(&b) {
                    gams.insert(k.clone(), db);
                }
            }
        }
    }
    gams
}

fn normalize_module_name(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.len() >= 4 && trimmed[trimmed.len() - 4..].eq_ignore_ascii_case(".osm") {
        trimmed[..trimmed.len() - 4].to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn scan_fm(
    fm_path: &Path,
    remaster_dir: Option<&Path>,
    script_packs: &[PathBuf],
) -> Result<FmPreflightReport, String> {
    let packs = ExternalScriptPacks::load(script_packs)?;
    let mut opened_zips = HashMap::new();
    let entries = load_fm_entries(fm_path, &mut opened_zips)?;
    let meta = extract_fm_metadata(fm_path, &entries, &mut opened_zips);
    let fm_nuts = read_fm_squirrel_sources(&entries, &mut opened_zips);
    let catalog = ScriptCatalog::load(remaster_dir, &fm_nuts, &packs);

    let gams = parse_fm_gams(&entries, &mut opened_zips);
    let custom_gams_in_fm: BTreeSet<String> = gams.keys().cloned().collect();

    let mut referenced_gams = BTreeSet::new();
    let mut seen_modules: BTreeMap<String, String> = BTreeMap::new();
    let mut script_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut trapflags_missions = 0usize;
    let mut diff_fix_objects = 0usize;

    for &m in &meta.missions {
        let mkey = format!("miss{}.mis", m);
        let Some(bytes) = entries.get(&mkey).and_then(|e| e.src.read_bytes(&mut opened_zips).ok()) else {
            continue;
        };
        let Some(mis_db) = parse_dark_db(&bytes) else {
            continue;
        };
        let gam_name = mis_db.gam_file.clone().unwrap_or_else(|| "dark.gam".to_string());
        referenced_gams.insert(gam_name.clone());
        let gam_db = gams.get(&gam_name).or_else(|| gams.get("dark.gam"));

        for mname in &mis_db.scr_modules {
            let norm = normalize_module_name(mname);
            if !norm.is_empty() {
                seen_modules
                    .entry(norm.to_ascii_lowercase())
                    .or_insert(norm);
            }
        }
        for (sname, cnt) in collect_mission_scripts(gam_db, &mis_db) {
            *script_counts.entry(sname).or_insert(0) += cnt;
        }
        if gam_db.is_some_and(|g| generate_trapflags_dml(g, &mis_db).is_some())
            || (!mis_db.scripts.is_empty()
                && generate_trapflags_dml(&DarkDbChunkData::default(), &mis_db).is_some())
        {
            trapflags_missions += 1;
        }
        diff_fix_objects += mis_db.diff_destroy.len() + mis_db.diff_permit.len();
    }

    let bundled_osms: Vec<String> = entries
        .keys()
        .filter(|k| k.ends_with(".osm"))
        .cloned()
        .collect();
    for osm in &bundled_osms {
        let raw_stem = Path::new(osm)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(osm);
        let norm = normalize_module_name(raw_stem);
        if !norm.is_empty() {
            seen_modules
                .entry(norm.to_ascii_lowercase())
                .or_insert(norm);
        }
    }

    let modules: Vec<(String, ModuleSupport)> = seen_modules
        .into_values()
        .map(|name| {
            let sup = catalog.classify_module(&name);
            (name, sup)
        })
        .collect();

    let mut native_scripts = BTreeMap::new();
    let mut t2_squirrel_scripts = BTreeMap::new();
    let mut fm_squirrel_scripts = BTreeMap::new();
    let mut external_pack_scripts = BTreeMap::new();
    let mut missing_scripts = BTreeMap::new();
    let mut missing_by_known_pack: BTreeMap<String, (String, Vec<String>)> = BTreeMap::new();
    for (name, cnt) in script_counts {
        match catalog.classify_script(&name) {
            ScriptSupport::Native(mod_name) => {
                native_scripts.insert(name, (mod_name, cnt));
            }
            ScriptSupport::T2Squirrel => {
                t2_squirrel_scripts.insert(name, cnt);
            }
            ScriptSupport::FmSquirrel => {
                fm_squirrel_scripts.insert(name, cnt);
            }
            ScriptSupport::ExternalPack(pack_label) => {
                external_pack_scripts.insert(name, (pack_label, cnt));
            }
            ScriptSupport::Missing => {
                if let Some(known) = identify_known_pack(&name) {
                    let entry = missing_by_known_pack
                        .entry(known.display_name().to_string())
                        .or_insert_with(|| (known.remediation_hint().to_string(), Vec::new()));
                    entry.1.push(name.clone());
                }
                missing_scripts.insert(name, cnt);
            }
        }
    }
    let external_script_dlls: Vec<String> = packs.dlls.iter().map(|d| d.filename.clone()).collect();

    let dds_count = entries.keys().filter(|k| k.ends_with(".dds")).count();
    let avi_count = entries.keys().filter(|k| k.ends_with(".avi")).count();
    let dml_count = entries.keys().filter(|k| k.ends_with(".dml")).count();
    let has_init_nut = entries.contains_key("sq_scripts/init.nut");
    let has_unsupported_mod = modules
        .iter()
        .any(|(_, s)| *s == ModuleSupport::Unsupported32Bit);

    let rating = if meta.missions.is_empty() || !missing_scripts.is_empty() {
        CompatibilityRating::Unsupported
    } else if has_unsupported_mod {
        CompatibilityRating::Caution
    } else {
        CompatibilityRating::High
    };

    Ok(FmPreflightReport {
        meta,
        referenced_gams,
        custom_gams_in_fm,
        modules,
        bundled_osms,
        native_scripts,
        t2_squirrel_scripts,
        fm_squirrel_scripts,
        external_pack_scripts,
        missing_scripts,
        missing_by_known_pack,
        external_script_dlls,
        dds_count,
        avi_count,
        dml_count,
        has_init_nut,
        trapflags_missions,
        diff_fix_objects,
        native_modules_loaded: catalog.native_module_count(),
        rating,
    })
}

struct FmOverlayResult {
    avi_entries: Vec<StagedEntry>,
    fm_logo_pcx: Option<Vec<u8>>,
    fm_cfg_text: Option<String>,
}

const LANG_SUBDIRS: &[&str] = &[
    "english", "french", "german", "italian", "spanish", "russian", "polish", "czech", "japanese",
    "chinese",
];

fn is_snd_audio_path(low: &str) -> bool {
    low.starts_with("snd/") && (low.ends_with(".wav") || low.ends_with(".ogg"))
}

fn split_lang_path(low: &str) -> Option<(&str, &str, &str)> {
    let (parent, file) = low.rsplit_once('/')?;
    let (dir, lang) = parent.rsplit_once('/')?;
    if LANG_SUBDIRS.contains(&lang) {
        Some((dir, lang, file))
    } else {
        None
    }
}

fn collect_fm_snd_by_basename(fm_staged_keys: &HashSet<String>) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for low in fm_staged_keys {
        if is_snd_audio_path(low) {
            if let Some(bn) = low.rsplit('/').next() {
                map.entry(bn.to_string()).or_insert_with(|| low.clone());
            }
        }
    }
    map
}

fn remove_shadowed_base_entries(
    fm_staged_keys: &HashSet<String>,
    fm_snd_by_basename: &BTreeMap<String, String>,
    filtered: &mut BTreeMap<String, StagedEntry>,
) {
    let mut remove_keys: HashSet<String> = HashSet::new();

    for low in fm_staged_keys {
        if let Some((dir, _lang, file)) = split_lang_path(low) {
            let neutral = format!("{}/{}", dir, file);
            if filtered.contains_key(&neutral) && !fm_staged_keys.contains(&neutral) {
                remove_keys.insert(neutral);
            }
            for &other_lang in LANG_SUBDIRS {
                let other = format!("{}/{}/{}", dir, other_lang, file);
                if filtered.contains_key(&other) && !fm_staged_keys.contains(&other) {
                    remove_keys.insert(other);
                }
            }
        } else if let Some((dir, file)) = low.rsplit_once('/') {
            for &lang in LANG_SUBDIRS {
                let lang_key = format!("{}/{}/{}", dir, lang, file);
                if filtered.contains_key(&lang_key) && !fm_staged_keys.contains(&lang_key) {
                    remove_keys.insert(lang_key);
                }
            }
        }
    }

    for k in filtered.keys() {
        if !fm_staged_keys.contains(k) && is_snd_audio_path(k) {
            if let Some(bn) = k.rsplit('/').next() {
                if fm_snd_by_basename.contains_key(bn) {
                    remove_keys.insert(k.clone());
                }
            }
        }
    }

    for k in &remove_keys {
        filtered.remove(k);
    }
}

fn mirror_remaster_overrides(
    fm_staged_keys: &HashSet<String>,
    fm_snd_by_basename: &BTreeMap<String, String>,
    filtered: &mut BTreeMap<String, StagedEntry>,
    cats: &RemasterCatalogs,
    opts: &BuildOptions,
    opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>,
) -> Result<(), String> {
    let mut mirrors: BTreeMap<String, String> = BTreeMap::new();
    for low in fm_staged_keys {
        if split_lang_path(low).is_some() {
            continue;
        }
        let Some((dir, file)) = low.rsplit_once('/') else {
            continue;
        };
        for &lang in LANG_SUBDIRS {
            let lang_key = format!("{}/{}/{}", dir, lang, file);
            if !fm_staged_keys.contains(&lang_key)
                && cats.contains_any(&lang_key)
                && !(opts.unshadow_tier1 && is_protected_remaster_ui_str(&lang_key, cats))
            {
                mirrors.entry(lang_key).or_insert_with(|| low.clone());
            }
        }
    }

    let cats_snd = cats.snd_paths_by_basename();
    for (bn, fm_key) in fm_snd_by_basename {
        let Some(cat_paths) = cats_snd.get(bn) else {
            continue;
        };
        for cat_path in cat_paths {
            if !fm_staged_keys.contains(cat_path) && !filtered.contains_key(cat_path) {
                mirrors
                    .entry(cat_path.clone())
                    .or_insert_with(|| fm_key.clone());
            }
        }
    }

    for (target_key, src_key) in mirrors {
        if filtered.contains_key(&target_key) {
            continue;
        }
        if let Some(entry) = filtered.get(&src_key) {
            let bytes = entry.src.read_bytes(opened_zips)?;
            stage_memory(filtered, target_key, bytes);
        }
    }

    Ok(())
}

fn is_sub_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn skip_ws_and_comments(raw: &[u8], mut i: usize) -> usize {
    while i < raw.len() {
        if raw[i].is_ascii_whitespace() {
            i += 1;
        } else if raw[i..].starts_with(b"//") {
            i += 2;
            while i < raw.len() && raw[i] != b'\n' {
                i += 1;
            }
            if i < raw.len() {
                i += 1;
            }
        } else if raw[i..].starts_with(b"/*") {
            i += 2;
            while i + 1 < raw.len() && !(raw[i] == b'*' && raw[i + 1] == b'/') {
                i += 1;
            }
            i = if i + 1 < raw.len() { i + 2 } else { raw.len() };
        } else {
            break;
        }
    }
    i
}

fn copy_comment_or_string(raw: &[u8], i: usize, out: &mut Vec<u8>) -> Option<usize> {
    if raw[i] == b'"' {
        let mut j = i + 1;
        while j < raw.len() {
            if raw[j] == b'\\' && j + 1 < raw.len() {
                j += 2;
            } else if raw[j] == b'"' {
                j += 1;
                break;
            } else {
                j += 1;
            }
        }
        out.extend_from_slice(&raw[i..j]);
        return Some(j);
    }
    if raw[i..].starts_with(b"//") || raw[i..].starts_with(b"/*") {
        let end = skip_ws_and_comments(raw, i);
        out.extend_from_slice(&raw[i..end]);
        return Some(end);
    }
    None
}

fn parse_quoted_stem(raw: &[u8], start: usize) -> Option<(String, usize)> {
    if raw.get(start) != Some(&b'"') {
        return None;
    }
    let mut j = start + 1;
    let mut s = String::new();
    while j < raw.len() {
        if raw[j] == b'\\' && j + 1 < raw.len() {
            s.push((raw[j + 1] as char).to_ascii_lowercase());
            j += 2;
        } else if raw[j] == b'"' {
            let norm = s
                .strip_suffix(".wav")
                .or_else(|| s.strip_suffix(".ogg"))
                .unwrap_or(&s)
                .to_string();
            return Some((norm, j + 1));
        } else {
            s.push((raw[j] as char).to_ascii_lowercase());
            j += 1;
        }
    }
    None
}

fn find_matching_brace_end(raw: &[u8], open_brace_idx: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut j = open_brace_idx;
    while j < raw.len() {
        if raw[j] == b'"' {
            j += 1;
            while j < raw.len() {
                if raw[j] == b'\\' && j + 1 < raw.len() {
                    j += 2;
                } else if raw[j] == b'"' {
                    j += 1;
                    break;
                } else {
                    j += 1;
                }
            }
        } else if raw[j..].starts_with(b"//") || raw[j..].starts_with(b"/*") {
            j = skip_ws_and_comments(raw, j);
        } else if raw[j] == b'{' {
            depth += 1;
            j += 1;
        } else if raw[j] == b'}' {
            depth -= 1;
            j += 1;
            if depth == 0 {
                return Some(j);
            }
        } else {
            j += 1;
        }
    }
    None
}

fn match_overridden_sub_block(
    raw: &[u8],
    i: usize,
    overridden_stems: &HashSet<String>,
) -> Option<usize> {
    if i > 0 && is_sub_ident_byte(raw[i - 1]) {
        return None;
    }
    let kw_len = if raw
        .get(i..i + 8)
        .is_some_and(|s| s.eq_ignore_ascii_case(b"multisub"))
    {
        8
    } else if raw
        .get(i..i + 3)
        .is_some_and(|s| s.eq_ignore_ascii_case(b"sub"))
    {
        3
    } else {
        return None;
    };
    if raw.get(i + kw_len).is_some_and(|&b| is_sub_ident_byte(b)) {
        return None;
    }

    let str_pos = skip_ws_and_comments(raw, i + kw_len);
    let (stem, after_quote) = parse_quoted_stem(raw, str_pos)?;
    if !overridden_stems.contains(&stem) {
        return None;
    }

    let brace_pos = skip_ws_and_comments(raw, after_quote);
    if raw.get(brace_pos) != Some(&b'{') {
        return None;
    }
    let mut end = find_matching_brace_end(raw, brace_pos)?;
    while end < raw.len() && matches!(raw[end], b' ' | b'\t') {
        end += 1;
    }
    if raw.get(end) == Some(&b'\r') {
        end += 1;
    }
    if raw.get(end) == Some(&b'\n') {
        end += 1;
    }
    Some(end)
}

fn strip_sub_entries_for_stems(raw: &[u8], overridden_stems: &HashSet<String>) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0usize;
    let mut changed = false;

    while i < raw.len() {
        if let Some(next_i) = copy_comment_or_string(raw, i, &mut out) {
            i = next_i;
            continue;
        }
        if let Some(end) = match_overridden_sub_block(raw, i, overridden_stems) {
            let mut line_start = out.len();
            while line_start > 0 && matches!(out[line_start - 1], b' ' | b'\t') {
                line_start -= 1;
            }
            if line_start == 0 || out[line_start - 1] == b'\n' {
                out.truncate(line_start);
            }
            i = end;
            changed = true;
            continue;
        }
        out.push(raw[i]);
        i += 1;
    }

    if changed {
        Some(out)
    } else {
        None
    }
}

fn prune_overridden_base_subtitles(
    fm_staged_keys: &HashSet<String>,
    fm_snd_by_basename: &BTreeMap<String, String>,
    filtered: &mut BTreeMap<String, StagedEntry>,
    opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>,
) -> Result<(), String> {
    let fm_snd_stems: HashSet<String> = fm_snd_by_basename
        .keys()
        .map(|bn| {
            bn.strip_suffix(".wav")
                .or_else(|| bn.strip_suffix(".ogg"))
                .unwrap_or(bn)
                .to_string()
        })
        .collect();
    if fm_snd_stems.is_empty() {
        return Ok(());
    }

    let sub_keys: Vec<(String, String)> = filtered
        .iter()
        .filter(|(k, _)| {
            !fm_staged_keys.contains(*k) && k.starts_with("subtitles/") && k.ends_with(".sub")
        })
        .map(|(k, e)| (k.clone(), e.canon_path.clone()))
        .collect();

    for (k, canon_path) in sub_keys {
        let Some(entry) = filtered.get(&k) else {
            continue;
        };
        let raw = entry.src.read_bytes(opened_zips)?;
        if let Some(patched) = strip_sub_entries_for_stems(&raw, &fm_snd_stems) {
            stage_memory(filtered, canon_path, patched);
        }
    }

    Ok(())
}

fn unshadow_fm_entries(
    fm_staged_keys: &HashSet<String>,
    filtered: &mut BTreeMap<String, StagedEntry>,
    cats: &RemasterCatalogs,
    opts: &BuildOptions,
    opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>,
) -> Result<(), String> {
    let fm_snd_by_basename = collect_fm_snd_by_basename(fm_staged_keys);
    remove_shadowed_base_entries(fm_staged_keys, &fm_snd_by_basename, filtered);
    mirror_remaster_overrides(
        fm_staged_keys,
        &fm_snd_by_basename,
        filtered,
        cats,
        opts,
        opened_zips,
    )?;
    prune_overridden_base_subtitles(fm_staged_keys, &fm_snd_by_basename, filtered, opened_zips)
}

fn apply_fm_overlay(
    fm_entries: BTreeMap<String, StagedEntry>,
    filtered: &mut BTreeMap<String, StagedEntry>,
    cats: &RemasterCatalogs,
    opts: &BuildOptions,
    opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>,
) -> Result<FmOverlayResult, String> {
    let mut avi_entries = Vec::new();
    let mut fm_logo_pcx = extract_logo_pcx(&fm_entries, opened_zips);
    let mut fm_cfg_text = None;
    let mut fm_staged_keys = HashSet::new();

    for (low, item) in fm_entries {
        if low.ends_with(".osm")
            || low.ends_with(".dlx")
            || low.ends_with(".osl")
            || low == "user.cfg"
            || is_authoring_junk(&low)
        {
            continue;
        }
        if low == "fm.cfg" {
            if let Ok(b) = item.src.read_bytes(opened_zips) {
                fm_cfg_text = Some(String::from_utf8_lossy(&b).into_owned());
            }
            continue;
        }
        if low == "sq_scripts/init.nut" {
            let bytes = item.src.read_bytes(opened_zips)?;
            stage_memory(filtered, "sq_scripts/fm_init.nut", bytes);
            fm_staged_keys.insert("sq_scripts/fm_init.nut".to_string());
            continue;
        }
        if low.ends_with(".dds") {
            let raw = item.src.read_bytes(opened_zips)?;
            let png = dds_to_png(&raw)?;
            let new_canon = format!("{}.png", &item.canon_path[..item.canon_path.len() - 4]);
            fm_staged_keys.insert(new_canon.to_ascii_lowercase());
            stage_memory(filtered, new_canon, png);
            continue;
        }
        if low.ends_with(".dml") {
            let raw = item.src.read_bytes(opened_zips)?;
            let patched = patch_dml_content(&low, &raw);
            fm_staged_keys.insert(item.canon_path.to_ascii_lowercase());
            stage_memory(filtered, item.canon_path, patched);
            continue;
        }
        if low.ends_with(".avi") {
            avi_entries.push(item);
            continue;
        }
        if fm_logo_pcx.is_none() && low == "intrface/main_1.pcx" {
            fm_logo_pcx = item.src.read_bytes(opened_zips).ok();
        }
        fm_staged_keys.insert(low.clone());
        filtered.insert(low, item);
    }

    unshadow_fm_entries(&fm_staged_keys, filtered, cats, opts, opened_zips)?;
    convert_automap_highlights(filtered, opened_zips)?;

    Ok(FmOverlayResult {
        avi_entries,
        fm_logo_pcx,
        fm_cfg_text,
    })
}

fn stage_fm_movies<F: FnMut(f32, &str) + Send>(
    avi_entries: Vec<StagedEntry>,
    cfg: &FmBuildConfig,
    missions: &[u32],
    work_tmp_dir: &Path,
    filtered: &mut BTreeMap<String, StagedEntry>,
    opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>,
    on_progress: &mut F,
) -> Result<HashMap<u32, Vec<u8>>, String> {
    if avi_entries.is_empty() {
        return Ok(HashMap::new());
    }
    let avi_dir = work_tmp_dir.join("fm_avi");
    fs::create_dir_all(&avi_dir).map_err(|e| e.to_string())?;

    let mut jobs = Vec::new();
    for item in avi_entries {
        let fname = Path::new(&item.canon_path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("movie.avi");
        let stem_low = Path::new(fname)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("movie")
            .to_ascii_lowercase();
        let disk_avi = avi_dir.join(format!("{}.avi", stem_low));
        let bytes = item.src.read_bytes(opened_zips)?;
        fs::write(&disk_avi, bytes).map_err(|e| e.to_string())?;
        let thumb_m = stem_low
            .strip_prefix('b')
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|n| missions.contains(n));
        jobs.push(MovieJob {
            stem_low,
            avi_path: disk_avi,
            extract_thumb_miss: thumb_m,
        });
    }

    if cfg.options.skip_movies {
        let thumbs = cfg
            .ffmpeg_path
            .as_deref()
            .map(|ff| extract_mission_thumbs_only(ff, &avi_dir, work_tmp_dir, missions))
            .unwrap_or_default();
        return Ok(thumbs);
    }

    let ff = cfg.ffmpeg_path.as_deref().ok_or_else(|| {
        "ffmpeg is required to convert FM .avi cutscenes (or pass --skip-movies)".to_string()
    })?;
    on_progress(0.45, &format!("Converting {} FM AVI movies to WEBM...", jobs.len()));
    let cb_mtx = Mutex::new(on_progress);
    let results = convert_movies_parallel(ff, jobs, work_tmp_dir, |done, tot, stem| {
        let frac = 0.45 + 0.25 * (done as f32 / tot.max(1) as f32);
        (cb_mtx.lock().unwrap())(frac, &format!("Converted FM movie {}/{}: {}.webm", done, tot, stem));
    })?;

    let mut thumbs = HashMap::new();
    for mr in results {
        if let Some((m, png)) = mr.thumb_png {
            thumbs.insert(m, png);
        }
        stage_disk(filtered, mr.kpf_webm_path, mr.webm_disk_path);
    }
    Ok(thumbs)
}

const VANILLA_SCRIPT_STEMS: &[&str] = &[
    "gen", "convict", "squirrel", "nvscript", "miss01", "miss02", "miss03", "miss04", "miss05",
    "miss06", "miss07", "miss08", "miss09", "miss10", "miss11", "miss12", "miss13", "miss14",
    "miss15", "miss16",
];

fn stage_external_pack_nuts(
    packs: &ExternalScriptPacks,
    filtered: &mut BTreeMap<String, StagedEntry>,
) {
    for nut in &packs.nuts {
        let rel_trim = nut.rel_name.trim_start_matches('/');
        let rel_low = rel_trim.to_ascii_lowercase();
        let stripped = if let Some(pos) = rel_low.find("sq_scripts/") {
            &rel_trim[pos + "sq_scripts/".len()..]
        } else {
            rel_trim
        };
        let stripped = stripped.trim_start_matches('/');
        if stripped.is_empty() {
            continue;
        }
        let kpf_rel = if stripped.eq_ignore_ascii_case("init.nut") {
            format!("sq_scripts/pack_{}_init.nut", slugify(&nut.pack_label))
        } else {
            format!("sq_scripts/{}", stripped)
        };
        let low = kpf_rel.to_ascii_lowercase();
        if !filtered.contains_key(&low) {
            stage_memory(filtered, kpf_rel, nut.bytes.clone());
        }
    }
}

fn collect_required_gam_scripts(
    filtered: &BTreeMap<String, StagedEntry>,
    opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>,
    catalog: &ScriptCatalog,
    packs: &ExternalScriptPacks,
) -> Vec<String> {
    let mut required = vec!["squirrel".to_string()];
    let mut seen: BTreeSet<String> = ["squirrel".to_string()].into_iter().collect();

    for (low, entry) in filtered {
        if low.starts_with("dbmods/") && low.ends_with(".dml") {
            if let Ok(raw) = entry.src.read_bytes(opened_zips) {
                for mname in extract_unfingerprinted_dbmod_scripts(&raw) {
                    let supported = mname.eq_ignore_ascii_case("squirrel")
                        || matches!(catalog.classify_module(&mname), ModuleSupport::Native64);
                    if supported && seen.insert(mname.to_ascii_lowercase()) {
                        required.push(mname);
                    }
                }
            }
        }
    }

    for dll in &packs.dlls {
        if seen.insert(dll.mod_stem.to_ascii_lowercase()) {
            required.push(dll.mod_stem.clone());
        }
    }

    required
}

fn inject_fm_compat_overlays(
    meta: &FmMetadata,
    report: &FmPreflightReport,
    remaster_dir: &Path,
    packs: &ExternalScriptPacks,
    filtered: &mut BTreeMap<String, StagedEntry>,
    opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>,
) {
    let mut gams: HashMap<String, DarkDbChunkData> = HashMap::new();
    let mut gam_names: BTreeSet<String> = report.referenced_gams.clone();
    gam_names.insert("dark.gam".to_string());

    for gname in &gam_names {
        if let Some(db) = filtered
            .get(gname)
            .and_then(|e| e.src.read_bytes(opened_zips).ok())
            .and_then(|b| parse_dark_db(&b))
        {
            gams.insert(gname.clone(), db);
        }
    }

    let catalog = ScriptCatalog::load(Some(remaster_dir), &[], packs);
    let required_scripts = collect_required_gam_scripts(filtered, opened_zips, &catalog, packs);

    for gname in &gam_names {
        let dml_key = format!("{}.dml", gname);
        let updated = filtered
            .get(&dml_key)
            .and_then(|e| e.src.read_bytes(opened_zips).ok())
            .map(|b| ensure_script_directives(&b, &required_scripts))
            .unwrap_or_else(|| ensure_script_directives(b"DML1\r\n", &required_scripts));
        stage_memory(filtered, dml_key, updated);

        if let Some(gam_db) = gams.get(gname) {
            if let Some(compat) = generate_safe_gam_compat_dml(gam_db) {
                stage_memory(
                    filtered,
                    format!("dbmods/{}/99_t2_compat_fix.dml", gname),
                    compat.into_bytes(),
                );
            }
        }
    }

    let mut mission_diffs = BTreeMap::new();
    for &m in &meta.missions {
        let mkey = format!("miss{}.mis", m);
        let Some(mis_db) = filtered
            .get(&mkey)
            .and_then(|e| e.src.read_bytes(opened_zips).ok())
            .and_then(|b| parse_dark_db(&b))
        else {
            continue;
        };
        let gam_name = mis_db.gam_file.as_deref().unwrap_or("dark.gam");
        let empty_gam = DarkDbChunkData::default();
        let gam_db = gams.get(gam_name).or_else(|| gams.get("dark.gam")).unwrap_or(&empty_gam);

        if let Some(tf_dml) = generate_trapflags_dml(gam_db, &mis_db) {
            stage_memory(
                filtered,
                format!("dbmods/{}/92_fix_trapflags.dml", mkey),
                tf_dml.into_bytes(),
            );
        }
        let mis_id = format!("miss{}", m);
        if let Some(df_dml) = generate_diff_fix_dml(&mis_id, &mis_db) {
            stage_memory(
                filtered,
                format!("dbmods/{}/90_fix_diffdestr.dml", mkey),
                df_dml.into_bytes(),
            );
            mission_diffs.insert(mis_id, (mis_db.diff_destroy, mis_db.diff_permit));
        }
    }

    for ov in OVERLAY_SCRIPTS {
        if ov.kpf_path.eq_ignore_ascii_case("sq_scripts/T2_DiffFix.nut") {
            let nut = generate_fm_diff_fix_nut(&mission_diffs);
            stage_memory(filtered, ov.kpf_path, nut.into_bytes());
        } else {
            stage_memory(filtered, ov.kpf_path, ov.bytes.to_vec());
        }
    }
    for mat in OVERLAY_MATERIALS {
        if !filtered.contains_key(&mat.kpf_path.to_ascii_lowercase()) {
            stage_memory(filtered, mat.kpf_path, mat.bytes.to_vec());
        }
    }
}

pub fn build_fm_kpf<F: FnMut(f32, &str) + Send>(
    cfg: &FmBuildConfig,
    mut on_progress: F,
) -> Result<(FmPreflightReport, VerificationReport), String> {
    on_progress(0.02, "Running FM script & asset preflight scan...");
    let mut effective_packs = cfg.script_packs.clone();
    let mut report = scan_fm(&cfg.fm_path, Some(&cfg.remaster_dir), &effective_packs)?;
    if report.meta.missions.is_empty() {
        return Err(format!("No miss*.mis files found in FM {}", cfg.fm_path.display()));
    }
    if cfg.auto_download_tnhscript && report_needs_tnhscript3(&report) {
        let tnh_dir = download_tnhscript3(|msg| on_progress(0.05, msg))?;
        if !effective_packs.contains(&tnh_dir) {
            effective_packs.push(tnh_dir);
        }
        report = scan_fm(&cfg.fm_path, Some(&cfg.remaster_dir), &effective_packs)?;
    }
    let packs = ExternalScriptPacks::load(&effective_packs)?;

    on_progress(0.08, "Indexing Remaster archives & Thief II base assets...");
    let cats = RemasterCatalogs::load(&cfg.remaster_dir);
    let mut base_entries = BTreeMap::new();
    stage_t2_shared_base(&cfg.t2_dir, &mut base_entries)?;
    if cfg.options.include_t2fix {
        stage_t2fix_layers(&cfg.t2_dir, &mut base_entries, false);
    }

    let mut opened_zips: HashMap<PathBuf, ZipArchive<File>> = HashMap::new();
    let base_logo_pcx = extract_logo_pcx(&base_entries, &mut opened_zips);
    let mut filtered =
        filter_and_transform_entries(base_entries, &cfg.options, &cats, &mut opened_zips, false)?;

    on_progress(0.25, "Overlaying FM assets, converting DDS textures & DML patches...");
    let fm_entries = load_fm_entries(&cfg.fm_path, &mut opened_zips)?;
    let FmOverlayResult {
        avi_entries,
        fm_logo_pcx,
        fm_cfg_text,
    } = apply_fm_overlay(
        fm_entries,
        &mut filtered,
        &cats,
        &cfg.options,
        &mut opened_zips,
    )?;
    stage_external_pack_nuts(&packs, &mut filtered);

    let work_tmp_dir = cfg
        .output_kpf
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(".t2_fm_installer_work");
    let _ = fs::remove_dir_all(&work_tmp_dir);

    let mut thumbs = stage_fm_movies(
        avi_entries,
        cfg,
        &report.meta.missions,
        &work_tmp_dir,
        &mut filtered,
        &mut opened_zips,
        &mut on_progress,
    )?;

    on_progress(0.72, "Generating FM artwork, metadata, and compatibility patches...");
    if !filtered.contains_key("campaignimage.png") {
        let camp_png = make_campaign_image_png(fm_logo_pcx.as_deref().or(base_logo_pcx.as_deref()))?;
        for &m in &report.meta.missions {
            let thumb_key = format!("menu/miss/miss{}.png", m);
            if !filtered.contains_key(&thumb_key) {
                let b = match thumbs.remove(&m) {
                    Some(png) => png,
                    None => resize_png_to_thumb(&camp_png, false)?,
                };
                stage_memory(&mut filtered, thumb_key, b);
            }
        }
        stage_memory(&mut filtered, "campaignimage.png", camp_png);
    }

    if !filtered.contains_key("campaigninfo.json") {
        stage_memory(
            &mut filtered,
            "campaigninfo.json",
            build_campaigninfo_json(&report.meta),
        );
    }
    stage_memory(
        &mut filtered,
        "fm.cfg",
        build_fm_cfg(fm_cfg_text.as_deref(), &report.meta),
    );

    inject_fm_compat_overlays(
        &report.meta,
        &report,
        &cfg.remaster_dir,
        &packs,
        &mut filtered,
        &mut opened_zips,
    );

    let verify_rep =
        write_and_verify_kpf(&cfg.output_kpf, &work_tmp_dir, filtered, opened_zips, &mut on_progress)?;

    if !packs.dlls.is_empty() {
        if cfg.install_script_dlls {
            for dll in &packs.dlls {
                if VANILLA_SCRIPT_STEMS.contains(&dll.mod_stem.as_str()) {
                    return Err(format!(
                        "Refusing to overwrite protected vanilla script DLL: {}",
                        dll.filename
                    ));
                }
                let dst = cfg.remaster_dir.join(&dll.filename);
                fs::write(&dst, &dll.bytes)
                    .map_err(|e| format!("Install script DLL {}: {}", dst.display(), e))?;
                on_progress(
                    0.96,
                    &format!("Installed 64-bit script DLL into game folder: {}", dll.filename),
                );
            }
        } else {
            let names: Vec<&str> = packs.dlls.iter().map(|d| d.filename.as_str()).collect();
            on_progress(
                0.96,
                &format!(
                    "Note: external 64-bit DLL(s) [{}] were not copied to {}. Pass --install-script-dlls or copy them manually (KEX LoadNativeModule ignores DLLs inside .kpf).",
                    names.join(", "),
                    cfg.remaster_dir.display()
                ),
            );
        }
    }

    Ok((report, verify_rep))
}

fn is_ignored_dir_entry_name(name: &str) -> bool {
    name.starts_with('.') || name.eq_ignore_ascii_case("__macosx")
}

fn dir_has_direct_mission(dir: &Path) -> bool {
    let Ok(rd) = fs::read_dir(dir) else {
        return false;
    };
    for dent in rd.flatten() {
        let p = dent.path();
        if !p.is_file() {
            continue;
        }
        if let Some(low) = p.file_name().and_then(|n| n.to_str()).map(str::to_ascii_lowercase) {
            if parse_mission_num_from_key(&low).is_some() {
                return true;
            }
        }
    }
    false
}

fn dir_looks_like_single_fm(dir: &Path) -> bool {
    if dir_has_direct_mission(dir) {
        return true;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return false;
    };
    let mut subdirs = Vec::new();
    for dent in rd.flatten() {
        let p = dent.path();
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if is_ignored_dir_entry_name(name) {
            continue;
        }
        if p.is_file() && name.to_ascii_lowercase().ends_with(".zip") {
            return false;
        }
        if p.is_dir() {
            subdirs.push(p);
        }
    }
    subdirs.len() == 1 && dir_has_direct_mission(&subdirs[0])
}

/// Resolves an FM `.zip`, single extracted FM folder, or batch folder containing
/// multiple `.zip` archives and/or extracted FM folders into sorted target paths.
pub fn discover_fm_targets(path: &Path) -> Result<Vec<PathBuf>, String> {
    if !path.exists() {
        return Err(format!("FM path does not exist: {}", path.display()));
    }
    if path.is_file() {
        let is_zip = path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.to_ascii_lowercase().ends_with(".zip"));
        if is_zip {
            return Ok(vec![path.to_path_buf()]);
        }
        return Err(format!(
            "Unsupported FM file {}: expected a .zip archive or folder",
            path.display()
        ));
    }
    if !path.is_dir() {
        return Err(format!("FM path is neither a file nor directory: {}", path.display()));
    }
    if dir_has_direct_mission(path) {
        return Ok(vec![path.to_path_buf()]);
    }

    let rd = fs::read_dir(path)
        .map_err(|e| format!("Read FM folder {}: {}", path.display(), e))?;
    let mut children: Vec<(String, PathBuf)> = Vec::new();
    for dent in rd.flatten() {
        let p = dent.path();
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if is_ignored_dir_entry_name(name) {
            continue;
        }
        let is_fm_zip = p.is_file() && name.to_ascii_lowercase().ends_with(".zip");
        let is_fm_dir = p.is_dir() && dir_looks_like_single_fm(&p);
        if is_fm_zip || is_fm_dir {
            children.push((name.to_string(), p));
        }
    }
    children.sort_by(|a, b| {
        a.0.to_ascii_lowercase()
            .cmp(&b.0.to_ascii_lowercase())
            .then_with(|| a.0.cmp(&b.0))
    });

    let targets: Vec<PathBuf> = children.into_iter().map(|(_, p)| p).collect();
    if targets.is_empty() {
        return Err(format!(
            "No Thief II FM (.zip or extracted mission folder) found in {}",
            path.display()
        ));
    }
    Ok(targets)
}

pub struct FmBatchConfig {
    pub targets: Vec<PathBuf>,
    pub t2_dir: PathBuf,
    pub remaster_dir: PathBuf,
    pub output_dir: PathBuf,
    pub explicit_single_output: Option<PathBuf>,
    pub ffmpeg_path: Option<PathBuf>,
    pub options: BuildOptions,
    pub script_packs: Vec<PathBuf>,
    pub install_script_dlls: bool,
    pub auto_download_tnhscript: bool,
}

pub struct FmBatchOutcome {
    pub succeeded: Vec<(PathBuf, PathBuf, FmPreflightReport, VerificationReport)>,
    pub failed: Vec<(PathBuf, String)>,
}

fn next_unique_slug(base_slug: &str, used: &mut HashSet<String>) -> String {
    if used.insert(base_slug.to_string()) {
        return base_slug.to_string();
    }
    let mut suffix = 2usize;
    loop {
        let cand = format!("{}_{}", base_slug, suffix);
        if used.insert(cand.clone()) {
            return cand;
        }
        suffix += 1;
    }
}

pub fn build_fm_batch<F: FnMut(f32, &str) + Send>(
    cfg: &FmBatchConfig,
    mut on_progress: F,
) -> Result<FmBatchOutcome, String> {
    if cfg.targets.is_empty() {
        return Err("No FM targets specified".into());
    }

    if cfg.remaster_dir.is_dir() {
        let (dll_path, wrote) = install_t2wheel_dll(&cfg.remaster_dir)?;
        if wrote {
            on_progress(0.0, &format!("Installed {}", dll_path.display()));
        }
        let (mod_path, mod_wrote) = install_t2wheel_mod_kpf(&cfg.remaster_dir)?;
        if mod_wrote {
            on_progress(0.0, &format!("Installed {}", mod_path.display()));
        }
    }

    let total = cfg.targets.len();
    let mut used_slugs = HashSet::new();
    let mut outcome = FmBatchOutcome {
        succeeded: Vec::new(),
        failed: Vec::new(),
    };

    for (idx, target) in cfg.targets.iter().enumerate() {
        let label = target
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("fm")
            .to_string();
        let base_frac = idx as f32 / total as f32;
        let span = 1.0 / total as f32;

        let scan = match scan_fm(target, Some(&cfg.remaster_dir), &cfg.script_packs) {
            Ok(s) => s,
            Err(e) => {
                let msg = format!("[{}/{} {}] Scan failed: {}", idx + 1, total, label, e);
                on_progress(base_frac + span, &msg);
                outcome.failed.push((target.clone(), e));
                continue;
            }
        };

        let out_kpf = if total == 1 {
            if let Some(explicit) = &cfg.explicit_single_output {
                explicit.clone()
            } else {
                let slug = next_unique_slug(&scan.meta.slug, &mut used_slugs);
                cfg.output_dir.join(format!("{}.kpf", slug))
            }
        } else {
            let slug = next_unique_slug(&scan.meta.slug, &mut used_slugs);
            cfg.output_dir.join(format!("{}.kpf", slug))
        };

        let fm_cfg = FmBuildConfig {
            fm_path: target.clone(),
            t2_dir: cfg.t2_dir.clone(),
            remaster_dir: cfg.remaster_dir.clone(),
            output_kpf: out_kpf.clone(),
            ffmpeg_path: cfg.ffmpeg_path.clone(),
            options: cfg.options.clone(),
            script_packs: cfg.script_packs.clone(),
            install_script_dlls: cfg.install_script_dlls,
            auto_download_tnhscript: cfg.auto_download_tnhscript,
        };

        let res = build_fm_kpf(&fm_cfg, |frac, msg| {
            let scaled = base_frac + span * frac.clamp(0.0, 1.0);
            if total > 1 {
                on_progress(scaled, &format!("[{}/{} {}] {}", idx + 1, total, label, msg));
            } else {
                on_progress(scaled, msg);
            }
        });

        match res {
            Ok((rep, ver)) => {
                let summary = format!(
                    "[{}/{} {}] Converted -> {} ({} entries, {} bytes, {})",
                    idx + 1,
                    total,
                    label,
                    out_kpf.display(),
                    ver.total_entries,
                    ver.total_bytes,
                    rep.rating.as_str()
                );
                on_progress(base_frac + span, &summary);
                outcome.succeeded.push((target.clone(), out_kpf, rep, ver));
            }
            Err(e) => {
                let err_msg = format!("[{}/{} {}] Failed: {}", idx + 1, total, label, e);
                on_progress(base_frac + span, &err_msg);
                outcome.failed.push((target.clone(), e));
            }
        }
    }

    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    fn build_minimal_db(chunks: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buf = vec![0u8; 4];
        let mut toc = Vec::new();
        for &(name, payload) in chunks {
            let coff = buf.len() as u32;
            buf.extend_from_slice(&[0u8; 24]);
            buf.extend_from_slice(payload);
            let mut rn = [0u8; 12];
            let nb = name.as_bytes();
            rn[..nb.len().min(12)].copy_from_slice(&nb[..nb.len().min(12)]);
            toc.push((rn, coff, payload.len() as u32));
        }
        let toc_off = buf.len() as u32;
        buf[0..4].copy_from_slice(&toc_off.to_le_bytes());
        buf.extend_from_slice(&(toc.len() as u32).to_le_bytes());
        for (rn, off, len) in toc {
            buf.extend_from_slice(&rn);
            buf.extend_from_slice(&off.to_le_bytes());
            buf.extend_from_slice(&len.to_le_bytes());
        }
        buf
    }

    #[test]
    fn test_scan_and_build_wrapped_zip_fm() {
        let tmp = std::env::temp_dir().join("t2_fm_unit_test");
        let _ = fs::remove_dir_all(&tmp);
        let t2 = tmp.join("t2");
        let rem = tmp.join("remaster");
        fs::create_dir_all(t2.join("RES")).unwrap();
        fs::create_dir_all(rem.join("fms")).unwrap();

        fs::write(t2.join("dark.gam"), build_minimal_db(&[])).unwrap();
        fs::write(t2.join("miss1.mis"), build_minimal_db(&[])).unwrap();
        for rp in ["thief.kpf", "thiefee.kpf"] {
            ZipWriter::new(File::create(rem.join(rp)).unwrap())
                .finish()
                .unwrap();
        }
        fs::write(rem.join("Thief1Remastered.exe"), b"MZ").unwrap();

        // Build a mock FM zip inside an outer wrapper folder `cool_fm/`
        let fm_zip = tmp.join("Cool_FM_v1.zip");
        let mut m_scripts = Vec::new();
        m_scripts.extend_from_slice(&101i32.to_le_bytes());
        m_scripts.extend_from_slice(&132u32.to_le_bytes());
        let mut s0 = [0u8; 32];
        s0[..9].copy_from_slice(b"TrapRelay");
        m_scripts.extend_from_slice(&s0);
        m_scripts.extend_from_slice(&[0u8; 96 + 4]);

        let mut m_tf = Vec::new();
        m_tf.extend_from_slice(&101i32.to_le_bytes());
        m_tf.extend_from_slice(&4u32.to_le_bytes());
        m_tf.extend_from_slice(&1u32.to_le_bytes());

        let mut m_dd = Vec::new();
        m_dd.extend_from_slice(&55i32.to_le_bytes());
        m_dd.extend_from_slice(&4u32.to_le_bytes());
        m_dd.extend_from_slice(&2u32.to_le_bytes());

        let mis_bytes = build_minimal_db(&[
            ("P$Scripts", &m_scripts),
            ("P$TrapFlags", &m_tf),
            ("P$DiffDestr", &m_dd),
        ]);

        {
            let mut zw = ZipWriter::new(File::create(&fm_zip).unwrap());
            let opts = SimpleFileOptions::default();
            zw.start_file("cool_fm/fminfo.xml", opts).unwrap();
            zw.write_all(b"<FMInfo><Name>Shadow Clock</Name><Author>Garrett &amp; Co</Author></FMInfo>").unwrap();
            zw.start_file("cool_fm/miss20.mis", opts).unwrap();
            zw.write_all(&mis_bytes).unwrap();
            zw.start_file("cool_fm/sq_scripts/init.nut", opts).unwrap();
            zw.write_all(b"class FmInitScript extends SqRootScript {}\n").unwrap();
            zw.start_file("cool_fm/miss20.mis.dml", opts).unwrap();
            zw.write_all(b"DML1\r\n+Receptron 1 \"FireStim\"\r\n{\r\n}\r\n").unwrap();
            zw.start_file("cool_fm/darkhooks.dlx", opts).unwrap();
            zw.write_all(b"MZ").unwrap();
            zw.start_file("cool_fm/dh2.osl", opts).unwrap();
            zw.write_all(b"MZ").unwrap();
            zw.start_file("cool_fm/USER.CFG", opts).unwrap();
            zw.write_all(b"edit_screen_size 800,600\n").unwrap();
            zw.finish().unwrap();
        }

        let scan = scan_fm(&fm_zip, Some(&rem), &[]).unwrap();
        assert_eq!(scan.meta.title, "Shadow Clock");
        assert_eq!(scan.meta.author, "Garrett & Co");
        assert_eq!(scan.meta.slug, "shadow_clock");
        assert_eq!(scan.meta.missions, vec![20]);
        assert_eq!(scan.rating, CompatibilityRating::High);
        assert!(scan.has_init_nut);
        assert_eq!(scan.trapflags_missions, 1);
        assert_eq!(scan.diff_fix_objects, 1);

        let out_kpf = rem.join("fms/shadow_clock.kpf");
        let cfg = FmBuildConfig {
            fm_path: fm_zip,
            t2_dir: t2,
            remaster_dir: rem,
            output_kpf: out_kpf.clone(),
            ffmpeg_path: None,
            options: BuildOptions {
                skip_movies: true,
                ..BuildOptions::default()
            },
            script_packs: Vec::new(),
            install_script_dlls: false,
            auto_download_tnhscript: false,
        };
        let (_rep, ver) = build_fm_kpf(&cfg, |_, _| {}).expect("build_fm_kpf");
        assert!(ver.is_ok());
        assert!(!ver.has_init_nut);

        let za = ZipArchive::new(File::open(&out_kpf).unwrap()).unwrap();
        let names: Vec<String> = (0..za.len())
            .map(|i| za.name_for_index(i).unwrap().to_string())
            .collect();
        assert!(names.contains(&"miss20.mis".to_string()));
        assert!(!names.contains(&"miss1.mis".to_string()));
        assert!(names.contains(&"sq_scripts/fm_init.nut".to_string()));
        assert!(names.contains(&"dbmods/miss20.mis/92_fix_trapflags.dml".to_string()));
        assert!(names.contains(&"dbmods/miss20.mis/90_fix_diffdestr.dml".to_string()));
        assert!(names.contains(&"menu/miss/miss20.png".to_string()));
        assert!(!names.iter().any(|n| {
            matches!(
                n.to_ascii_lowercase().as_str(),
                "darkhooks.dlx" | "dh2.osl" | "user.cfg"
            )
        }));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_scan_deduplicates_osm_module_suffix() {
        let tmp = std::env::temp_dir().join("t2_fm_dedup_mod_test");
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        let mut mod_slot = vec![0u8; 128];
        mod_slot[..12].copy_from_slice(b"nvscript.osm");
        let mis_bytes = build_minimal_db(&[("ScrModules", &mod_slot)]);
        fs::write(tmp.join("miss20.mis"), &mis_bytes).unwrap();
        fs::write(tmp.join("NVScript.osm"), b"MZ").unwrap();

        let rep = scan_fm(&tmp, None, &[]).unwrap();
        let nv_count = rep
            .modules
            .iter()
            .filter(|(name, _)| name.eq_ignore_ascii_case("nvscript"))
            .count();
        assert_eq!(nv_count, 1);

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_script_pack_resolution_hoisting_and_dll_install() {
        let tmp = std::env::temp_dir().join("t2_fm_script_pack_test");
        let _ = fs::remove_dir_all(&tmp);
        let t2 = tmp.join("t2");
        let rem = tmp.join("remaster");
        let fm_dir = tmp.join("fm_src");
        let pack_dir = tmp.join("tnh_pack");
        fs::create_dir_all(t2.join("RES")).unwrap();
        fs::create_dir_all(rem.join("fms")).unwrap();
        fs::create_dir_all(fm_dir.join("dbmods/dark.gam")).unwrap();
        fs::create_dir_all(pack_dir.join("sq_scripts")).unwrap();

        fs::write(t2.join("dark.gam"), build_minimal_db(&[])).unwrap();
        fs::write(t2.join("miss1.mis"), build_minimal_db(&[])).unwrap();
        for rp in ["thief.kpf", "thiefee.kpf"] {
            ZipWriter::new(File::create(rem.join(rp)).unwrap())
                .finish()
                .unwrap();
        }
        fs::write(rem.join("Thief1Remastered.exe"), b"MZ").unwrap();

        let mut m_scripts = Vec::new();
        m_scripts.extend_from_slice(&102i32.to_le_bytes());
        m_scripts.extend_from_slice(&132u32.to_le_bytes());
        let mut s0 = [0u8; 32];
        s0[..11].copy_from_slice(b"GenericTrap");
        m_scripts.extend_from_slice(&s0);
        m_scripts.extend_from_slice(&[0u8; 96 + 4]);
        let mis_bytes = build_minimal_db(&[("P$Scripts", &m_scripts)]);

        fs::write(fm_dir.join("miss21.mis"), mis_bytes).unwrap();
        fs::write(
            fm_dir.join("dbmods/dark.gam/10_extra.dml"),
            b"DML1\r\n#script \"testmod\"\r\n",
        )
        .unwrap();

        fs::write(
            pack_dir.join("sq_scripts/tnhScript.nut"),
            "class GenericTrap extends SqRootScript {}\n",
        )
        .unwrap();
        fs::write(
            pack_dir.join("sq_scripts/init.nut"),
            "// pack initializer\n",
        )
        .unwrap();
        fs::write(pack_dir.join("testmod-windows-x86_64.dll"), b"MZ").unwrap();

        let missing_scan = scan_fm(&fm_dir, Some(&rem), &[]).unwrap();
        assert_eq!(missing_scan.rating, CompatibilityRating::Unsupported);
        assert!(missing_scan.missing_scripts.contains_key("GenericTrap"));
        assert!(missing_scan.missing_by_known_pack.contains_key("tnhScript 3 (Squirrel)"));
        assert!(report_needs_tnhscript3(&missing_scan));

        let resolved_scan =
            scan_fm(&fm_dir, Some(&rem), std::slice::from_ref(&pack_dir)).unwrap();
        assert_eq!(resolved_scan.rating, CompatibilityRating::High);
        assert!(resolved_scan.missing_scripts.is_empty());
        assert!(!report_needs_tnhscript3(&resolved_scan));
        assert!(resolved_scan.external_pack_scripts.contains_key("GenericTrap"));
        assert_eq!(
            resolved_scan.external_script_dlls,
            vec!["testmod-windows-x86_64.dll".to_string()]
        );

        let out_kpf = rem.join("fms/pack_test.kpf");
        let mut cfg = FmBuildConfig {
            fm_path: fm_dir,
            t2_dir: t2,
            remaster_dir: rem.clone(),
            output_kpf: out_kpf.clone(),
            ffmpeg_path: None,
            options: BuildOptions {
                skip_movies: true,
                ..BuildOptions::default()
            },
            script_packs: vec![pack_dir],
            install_script_dlls: false,
            auto_download_tnhscript: false,
        };
        let (_rep, ver) = build_fm_kpf(&cfg, |_, _| {}).expect("build without dll install");
        assert!(ver.is_ok());
        assert!(!ver.has_init_nut);
        assert!(!rem.join("testmod-windows-x86_64.dll").exists());

        let mut za = ZipArchive::new(File::open(&out_kpf).unwrap()).unwrap();
        assert!(za.by_name("sq_scripts/tnhScript.nut").is_ok());
        assert!(za.by_name("sq_scripts/pack_tnh_pack_init.nut").is_ok());
        let mut dark_dml = String::new();
        std::io::Read::read_to_string(&mut za.by_name("dark.gam.dml").unwrap(), &mut dark_dml)
            .unwrap();
        assert!(dark_dml.contains("#script \"squirrel\""));
        assert!(dark_dml.contains("#script \"testmod\""));

        cfg.install_script_dlls = true;
        build_fm_kpf(&cfg, |_, _| {}).expect("build with dll install");
        assert!(rem.join("testmod-windows-x86_64.dll").exists());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_discover_fm_targets_single_and_batch() {
        let tmp = std::env::temp_dir().join("t2_discover_fm_targets_test");
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(tmp.join("single_dir")).unwrap();
        fs::create_dir_all(tmp.join("wrapped_dir/inner")).unwrap();
        fs::create_dir_all(tmp.join("batch/fm_extracted")).unwrap();
        fs::create_dir_all(tmp.join("batch/__MACOSX")).unwrap();

        fs::write(tmp.join("single.zip"), b"PK").unwrap();
        fs::write(tmp.join("single_dir/miss5.mis"), b"").unwrap();
        fs::write(tmp.join("wrapped_dir/inner/miss6.mis"), b"").unwrap();

        fs::write(tmp.join("batch/a_first.zip"), b"PK").unwrap();
        fs::write(tmp.join("batch/fm_extracted/miss1.mis"), b"").unwrap();
        fs::write(tmp.join("batch/z_last.zip"), b"PK").unwrap();
        fs::write(tmp.join("batch/readme.txt"), b"ignore").unwrap();

        assert_eq!(
            discover_fm_targets(&tmp.join("single.zip")).unwrap(),
            vec![tmp.join("single.zip")]
        );
        assert_eq!(
            discover_fm_targets(&tmp.join("single_dir")).unwrap(),
            vec![tmp.join("single_dir")]
        );
        assert_eq!(
            discover_fm_targets(&tmp.join("wrapped_dir")).unwrap(),
            vec![tmp.join("wrapped_dir/inner")]
        );
        assert_eq!(
            discover_fm_targets(&tmp.join("batch")).unwrap(),
            vec![
                tmp.join("batch/a_first.zip"),
                tmp.join("batch/fm_extracted"),
                tmp.join("batch/z_last.zip"),
            ]
        );
        assert!(discover_fm_targets(&tmp.join("batch/readme.txt")).is_err());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_build_fm_batch_dedup_slugs_and_isolates_failure() {
        let tmp = std::env::temp_dir().join("t2_fm_batch_test");
        let _ = fs::remove_dir_all(&tmp);
        let t2 = tmp.join("t2");
        let rem = tmp.join("remaster");
        let batch_dir = tmp.join("batch_fms");
        fs::create_dir_all(t2.join("RES")).unwrap();
        fs::create_dir_all(rem.join("fms")).unwrap();
        fs::create_dir_all(&batch_dir).unwrap();

        fs::write(t2.join("dark.gam"), build_minimal_db(&[])).unwrap();
        fs::write(t2.join("miss1.mis"), build_minimal_db(&[])).unwrap();
        for rp in ["thief.kpf", "thiefee.kpf"] {
            ZipWriter::new(File::create(rem.join(rp)).unwrap())
                .finish()
                .unwrap();
        }
        fs::write(rem.join("Thief1Remastered.exe"), b"MZ").unwrap();

        let mis_bytes = build_minimal_db(&[]);
        for fname in ["fm_a.zip", "fm_b.zip"] {
            let mut zw = ZipWriter::new(File::create(batch_dir.join(fname)).unwrap());
            let opts = SimpleFileOptions::default();
            zw.start_file("fminfo.xml", opts).unwrap();
            zw.write_all(b"<FMInfo><Name>Same Title</Name></FMInfo>").unwrap();
            zw.start_file("miss20.mis", opts).unwrap();
            zw.write_all(&mis_bytes).unwrap();
            zw.finish().unwrap();
        }
        fs::write(batch_dir.join("broken.zip"), b"not a zip").unwrap();

        let targets = discover_fm_targets(&batch_dir).unwrap();
        assert_eq!(targets.len(), 3);

        let batch_cfg = FmBatchConfig {
            targets,
            t2_dir: t2,
            remaster_dir: rem.clone(),
            output_dir: rem.join("fms"),
            explicit_single_output: None,
            ffmpeg_path: None,
            options: BuildOptions {
                skip_movies: true,
                ..BuildOptions::default()
            },
            script_packs: Vec::new(),
            install_script_dlls: false,
            auto_download_tnhscript: false,
        };
        let outcome = build_fm_batch(&batch_cfg, |_, _| {}).unwrap();
        assert_eq!(outcome.succeeded.len(), 2);
        assert_eq!(outcome.failed.len(), 1);
        assert!(rem.join("fms/same_title.kpf").exists());
        assert!(rem.join("fms/same_title_2.kpf").exists());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_fm_unshadows_base_language_subdirs_and_snd_basenames() {
        let tmp = std::env::temp_dir().join("t2_fm_unshadow_lang_test");
        let _ = fs::remove_dir_all(&tmp);
        let t2 = tmp.join("t2");
        let rem = tmp.join("remaster");
        let fm_dir = tmp.join("fm_src");
        fs::create_dir_all(t2.join("RES")).unwrap();
        fs::create_dir_all(rem.join("fms")).unwrap();
        fs::create_dir_all(fm_dir.join("snd/Mech4")).unwrap();
        fs::create_dir_all(fm_dir.join("snd/Karras")).unwrap();
        fs::create_dir_all(fm_dir.join("snd/Garrett")).unwrap();
        fs::create_dir_all(fm_dir.join("intrface")).unwrap();

        fs::write(t2.join("dark.gam"), build_minimal_db(&[])).unwrap();
        fs::write(t2.join("miss1.mis"), build_minimal_db(&[])).unwrap();

        {
            let mut zw = ZipWriter::new(File::create(t2.join("RES/snd.crf")).unwrap());
            let opts = SimpleFileOptions::default();
            zw.start_file("Mech4/english/mc41104B.wav", opts).unwrap();
            zw.write_all(b"BASE_ANGELWATCH").unwrap();
            zw.start_file("Garrett/english/gar0101.wav", opts).unwrap();
            zw.write_all(b"BASE_GAR0101").unwrap();
            zw.finish().unwrap();
        }
        {
            let mut zw = ZipWriter::new(File::create(t2.join("RES/intrface.crf")).unwrap());
            let opts = SimpleFileOptions::default();
            zw.start_file("english/DEBRIEF.STR", opts).unwrap();
            zw.write_all(b"BASE_DEBRIEF").unwrap();
            zw.finish().unwrap();
        }

        {
            let mut zw = ZipWriter::new(File::create(rem.join("thief.kpf")).unwrap());
            let opts = SimpleFileOptions::default();
            zw.start_file("snd/garrett/english/garbrea1.wav", opts).unwrap();
            zw.write_all(b"T1_GARBREA1").unwrap();
            zw.start_file("intrface/english/debrief.str", opts).unwrap();
            zw.write_all(b"T1_DEBRIEF").unwrap();
            zw.finish().unwrap();
        }
        {
            let mut zw = ZipWriter::new(File::create(rem.join("thiefee.kpf")).unwrap());
            let opts = SimpleFileOptions::default();
            zw.start_file("intrface/english/newgame.str", opts).unwrap();
            zw.write_all(b"EE_NEWGAME").unwrap();
            zw.finish().unwrap();
        }
        fs::write(rem.join("Thief1Remastered.exe"), b"MZ").unwrap();

        fs::write(fm_dir.join("miss20.mis"), build_minimal_db(&[])).unwrap();
        fs::write(fm_dir.join("snd/Mech4/mc41104B.wav"), b"FM_MC41104B").unwrap();
        fs::write(fm_dir.join("snd/Karras/gar0101.wav"), b"FM_KARRAS_GAR0101").unwrap();
        fs::write(fm_dir.join("snd/Garrett/GARBREA1.WAV"), b"FM_GARBREA1").unwrap();
        fs::write(fm_dir.join("intrface/debrief.str"), b"FM_DEBRIEF").unwrap();
        fs::write(fm_dir.join("intrface/newgame.str"), b"FM_NEWGAME").unwrap();

        let out_kpf = rem.join("fms/unshadow_test.kpf");
        let cfg = FmBuildConfig {
            fm_path: fm_dir,
            t2_dir: t2,
            remaster_dir: rem,
            output_kpf: out_kpf.clone(),
            ffmpeg_path: None,
            options: BuildOptions {
                skip_movies: true,
                ..BuildOptions::default()
            },
            script_packs: Vec::new(),
            install_script_dlls: false,
            auto_download_tnhscript: false,
        };
        let (_rep, ver) = build_fm_kpf(&cfg, |_, _| {}).expect("build_fm_kpf");
        assert!(ver.is_ok());

        let za = ZipArchive::new(File::open(&out_kpf).unwrap()).unwrap();
        let has_entry_ci = |zip: &ZipArchive<File>, target_low: &str| -> bool {
            (0..zip.len()).any(|i| {
                zip.name_for_index(i)
                    .is_some_and(|n| n.eq_ignore_ascii_case(target_low))
            })
        };
        assert!(!has_entry_ci(&za, "snd/mech4/english/mc41104b.wav"));
        assert!(!has_entry_ci(&za, "snd/garrett/english/gar0101.wav"));
        assert!(!has_entry_ci(&za, "intrface/english/newgame.str"));

        let mut za = za;

        let read_entry = |zip: &mut ZipArchive<File>, target_low: &str| -> Vec<u8> {
            for i in 0..zip.len() {
                let mut e = zip.by_index(i).unwrap();
                if e.name().eq_ignore_ascii_case(target_low) {
                    let mut buf = Vec::new();
                    std::io::Read::read_to_end(&mut e, &mut buf).unwrap();
                    return buf;
                }
            }
            panic!("missing entry {}", target_low);
        };

        assert_eq!(read_entry(&mut za, "snd/mech4/mc41104b.wav"), b"FM_MC41104B");
        assert_eq!(read_entry(&mut za, "snd/karras/gar0101.wav"), b"FM_KARRAS_GAR0101");
        assert_eq!(read_entry(&mut za, "snd/garrett/english/garbrea1.wav"), b"FM_GARBREA1");
        assert_eq!(read_entry(&mut za, "intrface/english/debrief.str"), b"FM_DEBRIEF");

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_strip_sub_entries_for_stems() {
        let sample = concat!(
            "SUB1\r\n",
            "// keep comment Sub \"MC41104B\" { Text \"x\" }\r\n",
            "{\r\n",
            "\tType \"convo\"\r\n",
            "\tSub \"MC41104B\" { Text \"Dost thou \\\"doubt\\\" } here?\" }\r\n",
            "\tMultiSub \"MC41104D\"\r\n",
            "\t{\r\n",
            "\t\t{ Time \"0\" Length \"5000\" Text \"Good.\" }\r\n",
            "\t\t{ Time \"4000\" Length \"5000\" Text \"Hold thy tongue.\" }\r\n",
            "\t}\r\n",
            "\tSub \"SG1_IDLE\" { Text \"Quiet night.\" }\r\n",
            "}\r\n"
        );
        let stems: HashSet<String> = ["mc41104b", "mc41104d"]
            .into_iter()
            .map(str::to_string)
            .collect();
        let out = strip_sub_entries_for_stems(sample.as_bytes(), &stems).expect("changed");
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("// keep comment Sub \"MC41104B\""));
        assert!(!text.contains("\tSub \"MC41104B\""));
        assert!(!text.contains("MultiSub \"MC41104D\""));
        assert!(!text.contains("Hold thy tongue."));
        assert!(text.contains("\tSub \"SG1_IDLE\" { Text \"Quiet night.\" }"));

        let empty_stems = HashSet::new();
        assert!(strip_sub_entries_for_stems(sample.as_bytes(), &empty_stems).is_none());
    }

    #[test]
    fn test_fm_prunes_base_subtitles_and_movie_srts() {
        let tmp = std::env::temp_dir().join("t2_fm_prune_subtitles_test");
        let _ = fs::remove_dir_all(&tmp);
        let t2 = tmp.join("t2");
        let rem = tmp.join("remaster");
        let fm_dir = tmp.join("fm_src");
        fs::create_dir_all(t2.join("RES")).unwrap();
        fs::create_dir_all(t2.join("subtitles")).unwrap();
        fs::create_dir_all(rem.join("fms")).unwrap();
        fs::create_dir_all(fm_dir.join("snd/Mech4")).unwrap();
        fs::create_dir_all(fm_dir.join("snd/Karras")).unwrap();

        fs::write(t2.join("dark.gam"), build_minimal_db(&[])).unwrap();
        fs::write(t2.join("miss1.mis"), build_minimal_db(&[])).unwrap();
        fs::write(
            t2.join("subtitles/SUBTITLES.SUB"),
            concat!(
                "SUB1\r\n{\r\n\tType \"convo\"\r\n",
                "\tSub \"MC41104B\" { Text \"Angelwatch 1\" }\r\n",
                "\tMultiSub \"MC41104D\" {\r\n\t\t{ Time \"0\" Length \"1000\" Text \"Angelwatch 2\" }\r\n\t}\r\n",
                "\tSub \"GAR0101\" { Text \"Better check my map.\" }\r\n",
                "\tSub \"SG1_IDLE\" { Text \"Nothing out here.\" }\r\n",
                "}\r\n"
            ),
        )
        .unwrap();
        fs::write(t2.join("subtitles/MOVIES.SUB"), b"SUB1\r\n").unwrap();
        fs::write(t2.join("subtitles/MOVIE_B01.SRT"), b"1\r\n00:00:01,000 --> 00:00:02,000\r\nIntro\r\n").unwrap();

        for rp in ["thief.kpf", "thiefee.kpf"] {
            ZipWriter::new(File::create(rem.join(rp)).unwrap())
                .finish()
                .unwrap();
        }
        fs::write(rem.join("Thief1Remastered.exe"), b"MZ").unwrap();

        fs::write(fm_dir.join("miss20.mis"), build_minimal_db(&[])).unwrap();
        fs::write(fm_dir.join("snd/Mech4/mc41104B.wav"), b"FM_WAV_B").unwrap();
        fs::write(fm_dir.join("snd/Mech4/mc41104D.wav"), b"FM_WAV_D").unwrap();
        fs::write(fm_dir.join("snd/Karras/gar0101.wav"), b"FM_WAV_G").unwrap();

        let out_kpf = rem.join("fms/prune_subs_test.kpf");
        let cfg = FmBuildConfig {
            fm_path: fm_dir,
            t2_dir: t2,
            remaster_dir: rem,
            output_kpf: out_kpf.clone(),
            ffmpeg_path: None,
            options: BuildOptions {
                skip_movies: true,
                include_t2fix: true,
                ..BuildOptions::default()
            },
            script_packs: Vec::new(),
            install_script_dlls: false,
            auto_download_tnhscript: false,
        };
        let (_rep, ver) = build_fm_kpf(&cfg, |_, _| {}).expect("build_fm_kpf");
        assert!(ver.is_ok());

        let mut za = ZipArchive::new(File::open(&out_kpf).unwrap()).unwrap();
        let has_entry_ci = |zip: &ZipArchive<File>, target_low: &str| -> bool {
            (0..zip.len()).any(|i| {
                zip.name_for_index(i)
                    .is_some_and(|n| n.eq_ignore_ascii_case(target_low))
            })
        };
        assert!(!has_entry_ci(&za, "subtitles/movies.sub"));
        assert!(!has_entry_ci(&za, "subtitles/movie_b01.srt"));
        assert!(has_entry_ci(&za, "subtitles/subtitles.sub"));

        let mut sub_txt = String::new();
        for i in 0..za.len() {
            let mut e = za.by_index(i).unwrap();
            if e.name().eq_ignore_ascii_case("subtitles/subtitles.sub") {
                std::io::Read::read_to_string(&mut e, &mut sub_txt).unwrap();
                break;
            }
        }
        assert!(!sub_txt.contains("MC41104B"));
        assert!(!sub_txt.contains("MC41104D"));
        assert!(!sub_txt.contains("GAR0101"));
        assert!(sub_txt.contains("SG1_IDLE"));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_build_fm_cfg_strips_and_omits_starting_mission() {
        let meta = FmMetadata {
            title: "Test FM".to_string(),
            author: "Tester".to_string(),
            description: "Desc".to_string(),
            slug: "test_fm".to_string(),
            missions: vec![24],
            mission_map: vec![24],
            starting_mission: 24,
        };

        let fresh = String::from_utf8(build_fm_cfg(None, &meta)).unwrap();
        assert!(fresh.contains("mission_map 24\r\n"));
        assert!(!fresh.to_ascii_lowercase().contains("starting_mission"));

        let existing = concat!(
            "; keep comment starting_mission 1\n",
            "starting_mission 24\r\n",
            "STARTING_MISSION_ID 24\r\n",
            "jump_speed_boost 1.4\r\n"
        );
        let stripped = String::from_utf8(build_fm_cfg(Some(existing), &meta)).unwrap();
        assert!(stripped.contains("; keep comment starting_mission 1"));
        assert!(stripped.contains("jump_speed_boost 1.4"));
        assert!(stripped.contains("mission_map 24"));
        assert!(!stripped
            .lines()
            .filter(|l| !l.trim_start().starts_with(';'))
            .any(|l| {
                let k = l.split_whitespace().next().unwrap_or("");
                k.eq_ignore_ascii_case("starting_mission")
                    || k.eq_ignore_ascii_case("starting_mission_id")
            }));
    }
}
