#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod builder;
mod darkdb;
mod detect;
mod dml;
mod ffmpeg;
mod fm;
mod gui;
mod imgconv;
mod overlay;
mod scripts_catalog;

use builder::{build_thief2_kpf, verify_kpf, BuildConfig, BuildOptions};
use clap::Parser;
use detect::{detect_remaster_install, detect_t2_install, inspect_remaster_dir, inspect_t2_dir};
use ffmpeg::{download_ffmpeg, find_ffmpeg};
use fm::{build_fm_kpf, scan_fm, FmBuildConfig};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(name = "t2-re-impatient-installer", version, about = "Install Thief II into Thief: The Dark Project Remastered")]
struct Cli {
    /// Run headless CLI mode instead of opening the GUI
    #[arg(long)]
    cli: bool,

    /// Path to Thief II: The Metal Age installation directory
    #[arg(long)]
    t2: Option<PathBuf>,

    /// Path to Thief: The Dark Project Remastered directory
    #[arg(long)]
    remaster: Option<PathBuf>,

    /// Explicit output .kpf path (defaults to <remaster>/fms/thief_2.kpf)
    #[arg(long)]
    output: Option<PathBuf>,

    /// Path to ffmpeg binary
    #[arg(long)]
    ffmpeg: Option<PathBuf>,

    /// Automatically download static ffmpeg if missing
    #[arg(long)]
    download_ffmpeg: bool,

    /// Skip .avi -> .webm movie conversion
    #[arg(long)]
    skip_movies: bool,

    /// Disable T2Fix layer detection/inclusion
    #[arg(long)]
    no_t2fix: bool,

    /// Keep old Thief 2 fonts/UI strings/book layouts instead of Tier 1 Remaster unshadowing
    #[arg(long)]
    no_tier1: bool,

    /// Keep old Thief 2 shared meshes/models instead of Tier 2 Remaster unshadowing
    #[arg(long)]
    no_tier2: bool,

    /// Disable Tier 3 dead-weight / duplicate stripping
    #[arg(long)]
    no_tier3: bool,

    /// Verify an existing .kpf archive and exit
    #[arg(long, value_name = "KPF_PATH")]
    verify_only: Option<PathBuf>,

    /// Analyze a Thief II FM (.zip or directory) for Remastered compatibility and exit
    #[arg(long, value_name = "FM_PATH")]
    fm_scan: Option<PathBuf>,

    /// Convert a Thief II FM (.zip or directory) into a Remastered .kpf archive
    #[arg(long, value_name = "FM_PATH")]
    fm: Option<PathBuf>,

    /// External Squirrel (.nut/.zip/dir) or 64-bit OSM DLL script pack (repeatable)
    #[arg(long = "script-pack", value_name = "PATH")]
    script_packs: Vec<PathBuf>,

    /// Install external 64-bit *-windows-x86_64.dll files from --script-pack into the Remastered folder
    #[arg(long)]
    install_script_dlls: bool,
}

fn attach_parent_console_if_windows() {
    #[cfg(windows)]
    {
        extern "system" {
            fn AttachConsole(dwProcessId: u32) -> i32;
        }
        unsafe {
            let _ = AttachConsole(0xFFFF_FFFF); // ATTACH_PARENT_PROCESS
        }
    }
}

fn run_verify_only(kpf: &std::path::Path) -> Result<(), String> {
    let rep = verify_kpf(kpf)?;
    println!(
        "Verify {}: entries={}, size={} B, non_stored={}, dupes={}, avi={}, dds={}, osm={}, init.nut={}, bad_receptron={}, ++Receptron={}, nuts={}",
        kpf.display(),
        rep.total_entries,
        rep.total_bytes,
        rep.non_stored_count,
        rep.duplicate_count,
        rep.avi_count,
        rep.dds_count,
        rep.osm_count,
        rep.has_init_nut,
        rep.bad_receptron_count,
        rep.plus_plus_receptron_count,
        rep.nut_count
    );
    if !rep.is_ok() {
        return Err("Archive failed invariant checks".into());
    }
    println!("Archive verification PASSED.");
    Ok(())
}

fn resolve_t2_and_remaster(
    t2_opt: Option<PathBuf>,
    rem_opt: Option<PathBuf>,
) -> Result<(PathBuf, PathBuf), String> {
    let t2_dir = t2_opt
        .or_else(detect_t2_install)
        .ok_or_else(|| "Could not auto-detect Thief II directory; pass --t2 <DIR>".to_string())?;
    let t2_info = inspect_t2_dir(&t2_dir);
    println!("Thief II ({}): {}", t2_dir.display(), t2_info.status_text);
    if !t2_info.valid {
        return Err(format!("Invalid Thief II folder: {}", t2_dir.display()));
    }

    let rem_dir = rem_opt
        .or_else(detect_remaster_install)
        .ok_or_else(|| "Could not auto-detect Thief Remastered directory; pass --remaster <DIR>".to_string())?;
    let rem_info = inspect_remaster_dir(&rem_dir);
    println!("Remastered ({}): {}", rem_dir.display(), rem_info.status_text);
    if !rem_info.valid {
        return Err(format!("Invalid Remastered folder: {}", rem_dir.display()));
    }
    Ok((t2_dir, rem_dir))
}

fn resolve_ffmpeg_if_needed(
    needed: bool,
    override_path: Option<&std::path::Path>,
    allow_download: bool,
) -> Result<Option<PathBuf>, String> {
    let mut ff = find_ffmpeg(override_path);
    if needed && ff.is_none() && allow_download {
        ff = Some(download_ffmpeg(|m| println!("{}", m))?);
    }
    if needed && ff.is_none() {
        return Err("ffmpeg not found; install ffmpeg, pass --ffmpeg <PATH>, pass --download-ffmpeg, or pass --skip-movies".into());
    }
    Ok(ff)
}

fn run_cli(args: Cli) -> Result<(), String> {
    if let Some(kpf) = args.verify_only.as_deref() {
        return run_verify_only(kpf);
    }

    if let Some(fm_path) = args.fm_scan.as_deref() {
        let rem_dir = args.remaster.or_else(detect_remaster_install);
        let rep = scan_fm(fm_path, rem_dir.as_deref(), &args.script_packs)?;
        print!("{}", rep.format_human());
        return Ok(());
    }

    let (t2_dir, rem_dir) = resolve_t2_and_remaster(args.t2, args.remaster)?;
    let options = BuildOptions {
        skip_movies: args.skip_movies,
        include_t2fix: !args.no_t2fix,
        unshadow_tier1: !args.no_tier1,
        unshadow_tier2: !args.no_tier2,
        clean_tier3: !args.no_tier3,
    };

    if let Some(fm_path) = args.fm {
        let scan = scan_fm(&fm_path, Some(&rem_dir), &args.script_packs)?;
        print!("{}", scan.format_human());
        let needs_ff = !options.skip_movies && scan.avi_count > 0;
        let ff = resolve_ffmpeg_if_needed(needs_ff, args.ffmpeg.as_deref(), args.download_ffmpeg)?;
        let output_kpf = args
            .output
            .unwrap_or_else(|| rem_dir.join("fms").join(format!("{}.kpf", scan.meta.slug)));
        let cfg = FmBuildConfig {
            fm_path,
            t2_dir,
            remaster_dir: rem_dir,
            output_kpf,
            ffmpeg_path: ff,
            options,
            script_packs: args.script_packs,
            install_script_dlls: args.install_script_dlls,
        };
        let (rep, ver) = build_fm_kpf(&cfg, |frac, msg| {
            println!("[{:3}%] {}", (frac * 100.0) as u32, msg);
        })?;
        println!(
            "FM conversion complete ({}): {} -> {} entries, {} bytes.",
            rep.rating.as_str(),
            cfg.output_kpf.display(),
            ver.total_entries,
            ver.total_bytes
        );
        return Ok(());
    }

    let ff = resolve_ffmpeg_if_needed(!options.skip_movies, args.ffmpeg.as_deref(), args.download_ffmpeg)?;
    let output_kpf = args
        .output
        .unwrap_or_else(|| rem_dir.join("fms").join("thief_2.kpf"));

    let cfg = BuildConfig {
        t2_dir,
        remaster_dir: rem_dir,
        output_kpf,
        ffmpeg_path: ff,
        options,
    };

    let rep = build_thief2_kpf(&cfg, |frac, msg| {
        println!("[{:3}%] {}", (frac * 100.0) as u32, msg);
    })?;
    println!(
        "Install complete: {} entries, {} bytes, 0 errors.",
        rep.total_entries, rep.total_bytes
    );
    Ok(())
}

fn main() {
    let raw_args: Vec<String> = std::env::args().collect();
    if raw_args.len() <= 1 {
        if let Err(e) = gui::run_gui() {
            attach_parent_console_if_windows();
            eprintln!("{}", e);
            std::process::exit(1);
        }
    } else {
        attach_parent_console_if_windows();
        let args = Cli::parse();
        if let Err(e) = run_cli(args) {
            eprintln!("Error: {}", e);
            std::process::exit(1);
        }
    }
}
