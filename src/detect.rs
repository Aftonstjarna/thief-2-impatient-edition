use std::fs;
use std::path::{Path, PathBuf};

pub fn home_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        std::env::var_os("USERPROFILE").map(PathBuf::from)
    }
    #[cfg(not(windows))]
    {
        std::env::var_os("HOME").map(PathBuf::from)
    }
}

pub fn data_local_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .or_else(|| home_dir().map(|h| h.join("AppData").join("Local")))
    }
    #[cfg(not(windows))]
    {
        std::env::var_os("XDG_DATA_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| home_dir().map(|h| h.join(".local").join("share")))
    }
}

pub const T2_MISSION_NUMS: &[u32] = &[1, 2, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];

#[allow(dead_code)]
#[derive(Clone, Debug, Default)]
pub struct T2InstallInfo {
    pub valid: bool,
    pub has_dark_gam: bool,
    pub missions_found: usize,
    pub crf_count: usize,
    pub avi_count: usize,
    pub has_t2fix: bool,
    pub status_text: String,
}

#[allow(dead_code)]
#[derive(Clone, Debug, Default)]
pub struct RemasterInstallInfo {
    pub valid: bool,
    pub has_exe: bool,
    pub has_thief_kpf: bool,
    pub has_thiefee_kpf: bool,
    pub has_mods_thiefee_kpf: bool,
    pub has_fms_dir: bool,
    pub status_text: String,
}

/// Case-insensitive multi-segment path lookup relative to `root`.
pub fn find_ci_path(root: &Path, segments: &[&str]) -> Option<PathBuf> {
    let mut cur = root.to_path_buf();
    for seg in segments {
        let direct = cur.join(seg);
        if direct.exists() {
            cur = direct;
            continue;
        }
        let target_low = seg.to_ascii_lowercase();
        let entries = fs::read_dir(&cur).ok()?;
        let mut found = None;
        for entry in entries.flatten() {
            if let Some(name) = entry.file_name().to_str() {
                if name.to_ascii_lowercase() == target_low {
                    found = Some(entry.path());
                    break;
                }
            }
        }
        cur = found?;
    }
    Some(cur)
}

pub fn inspect_t2_dir(root: &Path) -> T2InstallInfo {
    if root.as_os_str().is_empty() {
        return T2InstallInfo {
            status_text: "Select your Thief II folder".into(),
            ..Default::default()
        };
    }
    if !root.is_dir() {
        return T2InstallInfo {
            status_text: "Folder does not exist".into(),
            ..Default::default()
        };
    }

    let has_dark_gam = find_ci_path(root, &["dark.gam"]).is_some();
    let mut missions_found = 0;
    for &m in T2_MISSION_NUMS {
        let name = format!("miss{}.mis", m);
        if find_ci_path(root, &[&name]).is_some() {
            missions_found += 1;
        }
    }

    let crf_count = find_ci_path(root, &["RES"])
        .and_then(|res| fs::read_dir(res).ok())
        .map(|rd| {
            rd.flatten()
                .filter(|e| {
                    e.path()
                        .extension()
                        .and_then(|x| x.to_str())
                        .map(|x| x.eq_ignore_ascii_case("crf"))
                        .unwrap_or(false)
                })
                .count()
        })
        .unwrap_or(0);

    let avi_count = find_ci_path(root, &["MOVIES"])
        .and_then(|mov| fs::read_dir(mov).ok())
        .map(|rd| {
            rd.flatten()
                .filter(|e| {
                    e.path()
                        .extension()
                        .and_then(|x| x.to_str())
                        .map(|x| x.eq_ignore_ascii_case("avi"))
                        .unwrap_or(false)
                })
                .count()
        })
        .unwrap_or(0);

    let has_t2fix = find_ci_path(root, &["dark.gam.dml"]).is_some()
        || find_ci_path(root, &["dbmods"]).is_some()
        || find_ci_path(root, &["cam_mod.ini"]).is_some();

    let valid = has_dark_gam && missions_found == T2_MISSION_NUMS.len() && crf_count > 0;
    let kind = if has_t2fix { "T2Fix detected" } else { "Stock install" };
    let status_text = if valid {
        format!(
            "{} · {} missions · {} cutscenes",
            kind, missions_found, avi_count
        )
    } else {
        let mut missing = Vec::new();
        if !has_dark_gam {
            missing.push("dark.gam".to_string());
        }
        if missions_found != T2_MISSION_NUMS.len() {
            missing.push(format!("mission files ({}/15 found)", missions_found));
        }
        if crf_count == 0 {
            missing.push("RES/*.crf".to_string());
        }
        format!("Missing: {}", missing.join(", "))
    };

    T2InstallInfo {
        valid,
        has_dark_gam,
        missions_found,
        crf_count,
        avi_count,
        has_t2fix,
        status_text,
    }
}

pub fn inspect_remaster_dir(root: &Path) -> RemasterInstallInfo {
    if root.as_os_str().is_empty() {
        return RemasterInstallInfo {
            status_text: "Select your Thief Remastered folder".into(),
            ..Default::default()
        };
    }
    if !root.is_dir() {
        return RemasterInstallInfo {
            status_text: "Folder does not exist".into(),
            ..Default::default()
        };
    }

    let has_exe = find_ci_path(root, &["Thief1Remastered.exe"]).is_some();
    let has_thief_kpf = find_ci_path(root, &["thief.kpf"]).is_some();
    let has_thiefee_kpf = find_ci_path(root, &["thiefee.kpf"]).is_some();
    let has_mods_thiefee_kpf = find_ci_path(root, &["mods", "thiefee.kpf"]).is_some();
    let has_fms_dir = find_ci_path(root, &["fms"]).map(|p| p.is_dir()).unwrap_or(false);

    let valid = has_exe && has_thief_kpf && has_thiefee_kpf;
    let status_text = if valid {
        if has_mods_thiefee_kpf {
            "Ready (HD pack detected)".into()
        } else {
            "Ready".into()
        }
    } else {
        let mut missing = Vec::new();
        if !has_exe {
            missing.push("Thief1Remastered.exe");
        }
        if !has_thief_kpf {
            missing.push("thief.kpf");
        }
        if !has_thiefee_kpf {
            missing.push("thiefee.kpf");
        }
        format!("Missing: {}", missing.join(", "))
    };

    RemasterInstallInfo {
        valid,
        has_exe,
        has_thief_kpf,
        has_thiefee_kpf,
        has_mods_thiefee_kpf,
        has_fms_dir,
        status_text,
    }
}

fn parse_steam_library_vdf(vdf_path: &Path) -> Vec<PathBuf> {
    let mut libs = Vec::new();
    let Ok(text) = fs::read_to_string(vdf_path) else {
        return libs;
    };
    for line in text.lines() {
        let trimmed = line.trim();
        // Match: "path"		"/path/to/SteamLibrary"
        let parts: Vec<&str> = trimmed.split('"').collect();
        if parts.len() >= 4 && parts[1].eq_ignore_ascii_case("path") {
            let p = PathBuf::from(parts[3].replace("\\\\", "\\"));
            if p.is_dir() {
                libs.push(p);
            }
        }
    }
    libs
}

fn steam_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(home) = home_dir() {
        roots.push(home.join(".local/share/Steam"));
        roots.push(home.join(".steam/steam"));
        roots.push(home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"));
    }
    #[cfg(windows)]
    {
        use winreg::enums::*;
        use winreg::RegKey;
        if let Ok(hkcu) = RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Valve\\Steam") {
            if let Ok(p) = hkcu.get_value::<String, _>("SteamPath") {
                roots.push(PathBuf::from(p));
            }
        }
        if let Ok(hklm) = RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey("SOFTWARE\\WOW6432Node\\Valve\\Steam")
        {
            if let Ok(p) = hklm.get_value::<String, _>("InstallPath") {
                roots.push(PathBuf::from(p));
            }
        }
        roots.push(PathBuf::from(r"C:\Program Files (x86)\Steam"));
        roots.push(PathBuf::from(r"C:\Program Files\Steam"));
    }

    let mut all_libs = Vec::new();
    for r in roots {
        if r.is_dir() {
            all_libs.push(r.clone());
            for sub in ["steamapps/libraryfolders.vdf", "config/libraryfolders.vdf"] {
                all_libs.extend(parse_steam_library_vdf(&r.join(sub)));
            }
        }
    }
    all_libs
}

pub fn detect_t2_install() -> Option<PathBuf> {
    let mut candidates = Vec::new();

    for lib in steam_roots() {
        let common = lib.join("steamapps/common");
        for name in ["Thief 2", "thief_2", "Thief II", "Thief 2 The Metal Age"] {
            candidates.push(common.join(name));
        }
    }

    if let Some(home) = home_dir() {
        for sub in [
            "GOG Games/Thief 2",
            "Games/Thief 2",
            "Games/thief-2",
            "Games/heroic/Thief 2",
            ".wine/drive_c/GOG Games/Thief 2",
            ".wine/drive_c/Program Files (x86)/GOG Galaxy/Games/Thief 2",
        ] {
            candidates.push(home.join(sub));
        }
    }

    #[cfg(windows)]
    {
        use winreg::enums::*;
        use winreg::RegKey;
        for key in [
            "SOFTWARE\\WOW6432Node\\GOG.com\\Games\\1207659065",
            "SOFTWARE\\GOG.com\\Games\\1207659065",
        ] {
            if let Ok(k) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(key) {
                if let Ok(p) = k.get_value::<String, _>("path") {
                    candidates.push(PathBuf::from(p));
                }
            }
        }
        candidates.push(PathBuf::from(r"C:\GOG Games\Thief 2"));
        candidates.push(PathBuf::from(r"D:\GOG Games\Thief 2"));
        candidates.push(PathBuf::from(r"C:\Games\Thief 2"));
    }

    candidates.into_iter().find(|p| inspect_t2_dir(p).valid)
}

pub fn detect_remaster_install() -> Option<PathBuf> {
    let mut candidates = Vec::new();

    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.clone());
        if let Some(parent) = cwd.parent() {
            candidates.push(parent.to_path_buf());
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d1) = exe.parent() {
            candidates.push(d1.to_path_buf());
            if let Some(d2) = d1.parent() {
                candidates.push(d2.to_path_buf());
                if let Some(d3) = d2.parent() {
                    candidates.push(d3.to_path_buf());
                }
            }
        }
    }

    for lib in steam_roots() {
        let common = lib.join("steamapps/common");
        for name in [
            "Thief The Dark Project Remastered",
            "Thief 1 Remastered",
            "Thief Remastered",
        ] {
            candidates.push(common.join(name));
        }
    }

    if let Some(home) = home_dir() {
        for sub in [
            "GOG Games/Thief The Dark Project Remastered",
            "Games/Heroic/Thief The Dark Project Remastered",
            "Games/heroic/Thief The Dark Project Remastered",
            "Games/gog/Thief The Dark Project Remastered",
            "Games/GOG/Thief The Dark Project Remastered",
            ".wine/drive_c/GOG Games/Thief The Dark Project Remastered",
            ".wine/drive_c/Program Files (x86)/GOG Galaxy/Games/Thief The Dark Project Remastered",
        ] {
            candidates.push(home.join(sub));
        }
    }

    #[cfg(windows)]
    {
        use winreg::enums::*;
        use winreg::RegKey;
        for key in [
            "SOFTWARE\\WOW6432Node\\GOG.com\\Games\\1477689565",
            "SOFTWARE\\GOG.com\\Games\\1477689565",
        ] {
            if let Ok(k) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(key) {
                if let Ok(p) = k.get_value::<String, _>("path") {
                    candidates.push(PathBuf::from(p));
                }
            }
        }
        candidates.push(PathBuf::from(r"C:\Program Files (x86)\Steam\steamapps\common\Thief The Dark Project Remastered"));
        candidates.push(PathBuf::from(r"C:\GOG Games\Thief The Dark Project Remastered"));
        candidates.push(PathBuf::from(r"D:\GOG Games\Thief The Dark Project Remastered"));
        candidates.push(PathBuf::from(r"C:\Program Files (x86)\GOG Galaxy\Games\Thief The Dark Project Remastered"));
    }

    candidates.into_iter().find(|p| inspect_remaster_dir(p).valid)
}
