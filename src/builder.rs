use crate::detect::{find_ci_path, T2_MISSION_NUMS};
use crate::dml::patch_dml_content;
use crate::ffmpeg::{convert_movies_parallel, extract_mission_thumbs_only, MovieJob};
use crate::imgconv::{dds_to_png, make_campaign_image_png, resize_png_to_thumb};
use crate::overlay::{OVERLAY_DMLS, OVERLAY_MATERIALS, OVERLAY_META, OVERLAY_SCRIPTS, STOCK_DARK_GAM_DML};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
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

enum SourceEntry {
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
    fn read_bytes(&self, opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>) -> Result<Vec<u8>, String> {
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

struct StagedEntry {
    canon_path: String,
    src: SourceEntry,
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

fn load_kpf_catalog(path: Option<PathBuf>) -> HashMap<String, (u64, u32)> {
    let mut map = HashMap::new();
    let Some(p) = path else {
        return map;
    };
    let Ok(f) = File::open(&p) else {
        return map;
    };
    let Ok(mut za) = ZipArchive::new(f) else {
        return map;
    };
    for i in 0..za.len() {
        if let Ok(e) = za.by_index_raw(i) {
            if !e.is_dir() {
                let norm = e.name().replace('\\', "/").to_ascii_lowercase();
                map.insert(norm, (e.size(), e.crc32()));
            }
        }
    }
    map
}

fn add_zip_or_crf(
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

fn is_authoring_junk(low: &str) -> bool {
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

struct RemasterCatalogs {
    thief: HashMap<String, (u64, u32)>,
    thiefee: HashMap<String, (u64, u32)>,
    mods_thiefee: HashMap<String, (u64, u32)>,
}

impl RemasterCatalogs {
    fn load(remaster_dir: &Path) -> Self {
        Self {
            thief: load_kpf_catalog(find_ci_path(remaster_dir, &["thief.kpf"])),
            thiefee: load_kpf_catalog(find_ci_path(remaster_dir, &["thiefee.kpf"])),
            mods_thiefee: load_kpf_catalog(find_ci_path(remaster_dir, &["mods", "thiefee.kpf"])),
        }
    }
}

fn stage_memory(entries: &mut BTreeMap<String, StagedEntry>, canon_path: impl Into<String>, bytes: Vec<u8>) {
    let canon_path = canon_path.into();
    entries.insert(
        canon_path.to_ascii_lowercase(),
        StagedEntry {
            canon_path,
            src: SourceEntry::Memory(bytes),
        },
    );
}

fn stage_disk(entries: &mut BTreeMap<String, StagedEntry>, canon_path: impl Into<String>, path: PathBuf) {
    let canon_path = canon_path.into();
    entries.insert(
        canon_path.to_ascii_lowercase(),
        StagedEntry {
            canon_path,
            src: SourceEntry::Disk(path),
        },
    );
}

fn is_ext_ci(path: &Path, ext: &str) -> bool {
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

fn drop_tier1_ui_str(
    low: &str,
    _src: &SourceEntry,
    cats: &RemasterCatalogs,
    _opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>,
) -> bool {
    low.starts_with("intrface/")
        && low.ends_with(".str")
        && !low.contains("/miss")
        && low != "intrface/english/debrief.str"
        && low != "intrface/english/loadout.str"
        && cats.thiefee.contains_key(low)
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

fn stage_base_assets(
    t2_dir: &Path,
    entries: &mut BTreeMap<String, StagedEntry>,
) -> Result<(), String> {
    if let Some(res_dir) = find_ci_path(t2_dir, &["RES"]) {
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
    for &m in T2_MISSION_NUMS {
        let mname = format!("miss{}.mis", m);
        if let Some(p) = find_ci_path(t2_dir, &[&mname]) {
            stage_disk(entries, mname, p);
        }
    }
    Ok(())
}

fn stage_t2fix_layers(t2_dir: &Path, entries: &mut BTreeMap<String, StagedEntry>) {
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
}

fn extract_logo_pcx(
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

fn filter_and_transform_entries(
    entries: BTreeMap<String, StagedEntry>,
    opts: &BuildOptions,
    cats: &RemasterCatalogs,
    opened_zips: &mut HashMap<PathBuf, ZipArchive<File>>,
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
            if is_official_t2_dml(&low) {
                let raw = item.src.read_bytes(opened_zips)?;
                let patched = patch_dml_content(&low, &raw);
                stage_memory(&mut filtered, item.canon_path, patched);
            }
            continue;
        }
        filtered.insert(low, item);
    }

    if !filtered.contains_key("dark.gam.dml") {
        stage_memory(&mut filtered, "dark.gam.dml", STOCK_DARK_GAM_DML.to_vec());
    }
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
    Ok(())
}

fn write_and_verify_kpf<F: FnMut(f32, &str)>(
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

pub fn build_thief2_kpf<F: FnMut(f32, &str) + Send>(
    cfg: &BuildConfig,
    mut on_progress: F,
) -> Result<VerificationReport, String> {
    on_progress(0.02, "Indexing Nightdive Remaster archives...");
    let cats = RemasterCatalogs::load(&cfg.remaster_dir);

    on_progress(0.08, "Collecting Thief II CRFs, missions, and patches...");
    let mut entries: BTreeMap<String, StagedEntry> = BTreeMap::new();
    stage_base_assets(&cfg.t2_dir, &mut entries)?;
    if cfg.options.include_t2fix {
        stage_t2fix_layers(&cfg.t2_dir, &mut entries);
    }

    on_progress(0.22, "Filtering, unshadowing Remaster assets, and converting textures/DMLs...");
    let mut opened_zips: HashMap<PathBuf, ZipArchive<File>> = HashMap::new();
    let logo_pcx_bytes = extract_logo_pcx(&entries, &mut opened_zips);
    let mut filtered = filter_and_transform_entries(entries, &cfg.options, &cats, &mut opened_zips)?;

    let work_tmp_dir = cfg
        .output_kpf
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(".t2_installer_work");
    let _ = fs::remove_dir_all(&work_tmp_dir);

    let mission_thumbs = stage_movies_and_thumbs(cfg, &work_tmp_dir, &mut filtered, &mut on_progress)?;

    on_progress(0.72, "Generating campaign & mission thumbnails + injecting Remastered scripts...");
    stage_overlay_and_trapflags(logo_pcx_bytes.as_deref(), mission_thumbs, &mut filtered, &mut opened_zips)?;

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

#[derive(Default)]
struct DarkDbChunkData {
    trap_flags: HashMap<i32, u32>,
    scripts: HashMap<i32, ([String; 4], bool)>,
    metaprops: HashMap<i32, Vec<i32>>,
}

fn read_u32_le(b: &[u8], off: usize) -> Option<u32> {
    let slice = b.get(off..off.checked_add(4)?)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_i32_le(b: &[u8], off: usize) -> Option<i32> {
    let slice = b.get(off..off.checked_add(4)?)?;
    Some(i32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn parse_trap_flags_chunk(payload: &[u8], out: &mut HashMap<i32, u32>) {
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
            if let Some(flags) = read_u32_le(payload, pos) {
                out.insert(oid, flags);
            }
        }
        pos = end;
    }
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

fn parse_dark_db(data: &[u8]) -> Option<DarkDbChunkData> {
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
            "P$TrapFlags" => parse_trap_flags_chunk(payload, &mut out.trap_flags),
            "P$Scripts" => parse_scripts_chunk(payload, &mut out.scripts),
            "L$MetaProp" => parse_metaprop_chunk(payload, &mut out.metaprops),
            _ => {}
        }
    }

    Some(out)
}

fn remap_trapflags_script(name: &str) -> Option<&'static str> {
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

fn effective_scripts(oid: i32, gam: &DarkDbChunkData, mis: &DarkDbChunkData) -> Vec<String> {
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

fn generate_trapflags_dml(gam: &DarkDbChunkData, mis: &DarkDbChunkData) -> Option<String> {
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

        let _ = fs::remove_dir_all(&tmp);
    }

    fn build_mock_dark_db(chunks: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buf = vec![0u8; 4]; // placeholder for toc_off
        let mut toc_entries = Vec::new();
        for &(name, payload) in chunks {
            let chunk_off = buf.len() as u32;
            buf.extend_from_slice(&[0u8; 24]); // 24-byte Dark DB chunk header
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

        // Mission has:
        // - obj 316: inherits RelayTrap (-1704), local TrapFlags=7 -> T2TrapRelay
        // - obj 400: local Scripts=["VOSounds", "TrapRelay"], local TrapFlags=9 -> VOSounds + T2TrapRelay
        // - obj 500: inherits RelayTrap (-1704), NO TrapFlags -> untouched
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
}
