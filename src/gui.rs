use crate::builder::{build_thief2_kpf, BuildConfig, BuildOptions};
use crate::detect::{
    detect_remaster_install, detect_t2_install, inspect_remaster_dir, inspect_t2_dir,
    RemasterInstallInfo, T2InstallInfo,
};
use crate::ffmpeg::{download_ffmpeg, find_ffmpeg};
use crate::fm::{build_fm_batch, discover_fm_targets, scan_fm, FmBatchConfig};
use crate::scripts_catalog::find_cached_tnhscript3;
use eframe::egui;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

enum PickerTarget {
    T2Dir,
    RemasterDir,
    FfmpegFile,
    FmZip,
    FmDir,
    ScriptPackFile,
    ScriptPackDir,
}

enum WorkerEvent {
    Progress(f32, String),
    FfmpegDownloaded(PathBuf),
    PickerFinished(PickerTarget, Option<PathBuf>),
    Done(String),
    Error(String),
}

struct SharedState {
    busy: bool,
    dialog_open: bool,
    progress: f32,
    logs: Vec<String>,
    events: Vec<WorkerEvent>,
}

struct RunJobConfig {
    t2_dir: PathBuf,
    rem_dir: PathBuf,
    ffmpeg_found: Option<PathBuf>,
    options: BuildOptions,
    install_t2: bool,
    convert_fms: bool,
    fm_targets: Vec<PathBuf>,
    script_packs: Vec<PathBuf>,
    install_script_dlls: bool,
    auto_download_tnhscript: bool,
}

pub struct InstallerApp {
    t2_path: String,
    remaster_path: String,
    ffmpeg_path: String,
    fm_path: String,
    install_t2: bool,
    convert_fms: bool,
    fm_targets: Vec<PathBuf>,
    fm_valid: bool,
    fm_status_text: String,
    script_packs: Vec<PathBuf>,
    install_script_dlls: bool,
    auto_download_tnhscript: bool,
    t2_info: T2InstallInfo,
    rem_info: RemasterInstallInfo,
    ffmpeg_found: Option<PathBuf>,
    options: BuildOptions,
    shared: Arc<Mutex<SharedState>>,
}

impl InstallerApp {
    pub fn new() -> Self {
        let t2_path = detect_t2_install()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let remaster_path = detect_remaster_install()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let ffmpeg_found = find_ffmpeg(None);
        let ffmpeg_path = ffmpeg_found
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();

        let t2_info = inspect_t2_dir(Path::new(&t2_path));
        let rem_info = inspect_remaster_dir(Path::new(&remaster_path));

        let mut app = Self {
            t2_path,
            remaster_path,
            ffmpeg_path,
            fm_path: String::new(),
            install_t2: true,
            convert_fms: false,
            fm_targets: Vec::new(),
            fm_valid: false,
            fm_status_text: String::new(),
            script_packs: Vec::new(),
            install_script_dlls: false,
            auto_download_tnhscript: true,
            t2_info,
            rem_info,
            ffmpeg_found,
            options: BuildOptions::default(),
            shared: Arc::new(Mutex::new(SharedState {
                busy: false,
                dialog_open: false,
                progress: 0.0,
                logs: Vec::new(),
                events: Vec::new(),
            })),
        };
        app.refresh_fm_status();
        app
    }

    fn refresh_fm_status(&mut self) {
        let trimmed = self.fm_path.trim();
        if trimmed.is_empty() {
            self.fm_targets.clear();
            self.fm_valid = false;
            self.fm_status_text =
                "Select an FM .zip, extracted mission folder, or batch folder of FMs.".into();
            return;
        }
        match discover_fm_targets(Path::new(trimmed)) {
            Ok(list) => {
                self.fm_valid = true;
                self.fm_status_text = if list.len() == 1 {
                    let name = list[0]
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("FM");
                    format!("1 FM ready: {}", name)
                } else {
                    format!("{} FMs found in folder (batch mode)", list.len())
                };
                self.fm_targets = list;
            }
            Err(e) => {
                self.fm_targets.clear();
                self.fm_valid = false;
                self.fm_status_text = e;
            }
        }
    }

    fn refresh_status(&mut self) {
        self.t2_info = inspect_t2_dir(Path::new(self.t2_path.trim()));
        self.rem_info = inspect_remaster_dir(Path::new(self.remaster_path.trim()));
        let ff_ov = if self.ffmpeg_path.trim().is_empty() {
            None
        } else {
            Some(PathBuf::from(self.ffmpeg_path.trim()))
        };
        self.ffmpeg_found = find_ffmpeg(ff_ov.as_deref());
        self.refresh_fm_status();
    }

    fn push_event(shared: &Arc<Mutex<SharedState>>, ctx: &egui::Context, ev: WorkerEvent) {
        shared.lock().unwrap().events.push(ev);
        ctx.request_repaint();
    }

    fn run_file_dialog(target: &PickerTarget) -> Option<PathBuf> {
        std::panic::catch_unwind(|| match target {
            PickerTarget::T2Dir
            | PickerTarget::RemasterDir
            | PickerTarget::FmDir
            | PickerTarget::ScriptPackDir => rfd::FileDialog::new().pick_folder(),
            PickerTarget::FfmpegFile | PickerTarget::ScriptPackFile => {
                rfd::FileDialog::new().pick_file()
            }
            PickerTarget::FmZip => rfd::FileDialog::new()
                .add_filter("FM archive", &["zip"])
                .pick_file(),
        })
        .ok()
        .flatten()
    }

    fn open_picker(&self, ctx: egui::Context, target: PickerTarget) {
        {
            let mut s = self.shared.lock().unwrap();
            if s.busy || s.dialog_open {
                return;
            }
            s.dialog_open = true;
        }
        #[cfg(not(target_os = "macos"))]
        {
            let shared = Arc::clone(&self.shared);
            std::thread::spawn(move || {
                let picked = Self::run_file_dialog(&target);
                Self::push_event(&shared, &ctx, WorkerEvent::PickerFinished(target, picked));
            });
        }
        #[cfg(target_os = "macos")]
        {
            let picked = Self::run_file_dialog(&target);
            Self::push_event(&self.shared, &ctx, WorkerEvent::PickerFinished(target, picked));
        }
    }

    fn apply_picker_result(&mut self, target: PickerTarget, picked: Option<PathBuf>) -> bool {
        let Some(path) = picked else {
            return false;
        };
        let path_str = path.to_string_lossy().into_owned();
        match target {
            PickerTarget::T2Dir => self.t2_path = path_str,
            PickerTarget::RemasterDir => self.remaster_path = path_str,
            PickerTarget::FfmpegFile => self.ffmpeg_path = path_str,
            PickerTarget::FmZip | PickerTarget::FmDir => self.fm_path = path_str,
            PickerTarget::ScriptPackFile | PickerTarget::ScriptPackDir => {
                if !self.script_packs.contains(&path) {
                    self.script_packs.push(path);
                }
                return false;
            }
        }
        true
    }

    fn start_ffmpeg_download(&self, ctx: egui::Context) {
        let shared = Arc::clone(&self.shared);
        {
            let mut s = shared.lock().unwrap();
            s.busy = true;
            s.logs.push("Downloading ffmpeg...".into());
        }
        std::thread::spawn(move || {
            let res = download_ffmpeg(|msg| {
                Self::push_event(&shared, &ctx, WorkerEvent::Progress(0.05, msg.to_string()));
            });
            match res {
                Ok(p) => Self::push_event(&shared, &ctx, WorkerEvent::FfmpegDownloaded(p)),
                Err(e) => Self::push_event(&shared, &ctx, WorkerEvent::Error(e)),
            }
        });
    }

    fn start_fm_scan(&self, ctx: egui::Context) {
        let targets = self.fm_targets.clone();
        let rem_dir = if self.rem_info.valid {
            Some(PathBuf::from(self.remaster_path.trim()))
        } else {
            None
        };
        let mut script_packs = self.script_packs.clone();
        if self.auto_download_tnhscript {
            if let Some(cached) = find_cached_tnhscript3() {
                if !script_packs.contains(&cached) {
                    script_packs.push(cached);
                }
            }
        }
        let shared = Arc::clone(&self.shared);
        {
            let mut s = shared.lock().unwrap();
            s.busy = true;
            s.progress = 0.0;
            s.logs.clear();
            s.logs.push(format!("Scanning {} FM target(s)...", targets.len()));
        }
        std::thread::spawn(move || {
            let total = targets.len().max(1);
            for (idx, target) in targets.iter().enumerate() {
                let frac = (idx + 1) as f32 / total as f32;
                let header = if total > 1 {
                    format!("--- [{}/{}] {} ---", idx + 1, total, target.display())
                } else {
                    format!("--- {} ---", target.display())
                };
                Self::push_event(&shared, &ctx, WorkerEvent::Progress(frac * 0.95, header));
                match scan_fm(target, rem_dir.as_deref(), &script_packs) {
                    Ok(rep) => {
                        for line in rep.format_human().lines() {
                            Self::push_event(
                                &shared,
                                &ctx,
                                WorkerEvent::Progress(frac * 0.95, line.to_string()),
                            );
                        }
                    }
                    Err(e) => {
                        Self::push_event(
                            &shared,
                            &ctx,
                            WorkerEvent::Progress(frac * 0.95, format!("Scan error: {}", e)),
                        );
                    }
                }
            }
            Self::push_event(
                &shared,
                &ctx,
                WorkerEvent::Done(format!("Preflight scan finished ({} target(s)).", targets.len())),
            );
        });
    }

    fn run_combined_worker(
        job: RunJobConfig,
        shared: Arc<Mutex<SharedState>>,
        ctx: egui::Context,
    ) {
        let t2_units = usize::from(job.install_t2) as f32;
        let fm_units = if job.convert_fms {
            job.fm_targets.len() as f32
        } else {
            0.0
        };
        let total_units = (t2_units + fm_units).max(1.0);
        let mut summary_parts = Vec::new();

        if job.install_t2 {
            let cfg = BuildConfig {
                t2_dir: job.t2_dir.clone(),
                remaster_dir: job.rem_dir.clone(),
                output_kpf: job.rem_dir.join("fms").join("thief_2.kpf"),
                ffmpeg_path: job.ffmpeg_found.clone(),
                options: job.options.clone(),
            };
            let t2_span = 1.0 / total_units;
            let res = build_thief2_kpf(&cfg, |frac, msg| {
                Self::push_event(
                    &shared,
                    &ctx,
                    WorkerEvent::Progress(frac.clamp(0.0, 1.0) * t2_span, msg.to_string()),
                );
            });
            match res {
                Ok(rep) => {
                    let msg = format!(
                        "Thief II installed ({} files, {:.1} MB).",
                        rep.total_entries,
                        rep.total_bytes as f64 / (1024.0 * 1024.0)
                    );
                    Self::push_event(&shared, &ctx, WorkerEvent::Progress(t2_span, msg.clone()));
                    summary_parts.push(msg);
                }
                Err(e) => {
                    Self::push_event(&shared, &ctx, WorkerEvent::Error(e));
                    return;
                }
            }
        }

        if job.convert_fms {
            let base = t2_units / total_units;
            let span = fm_units / total_units;
            let batch_cfg = FmBatchConfig {
                targets: job.fm_targets,
                t2_dir: job.t2_dir,
                remaster_dir: job.rem_dir.clone(),
                output_dir: job.rem_dir.join("fms"),
                explicit_single_output: None,
                ffmpeg_path: job.ffmpeg_found,
                options: job.options,
                script_packs: job.script_packs,
                install_script_dlls: job.install_script_dlls,
                auto_download_tnhscript: job.auto_download_tnhscript,
            };
            match build_fm_batch(&batch_cfg, |frac, msg| {
                Self::push_event(
                    &shared,
                    &ctx,
                    WorkerEvent::Progress(base + span * frac.clamp(0.0, 1.0), msg.to_string()),
                );
            }) {
                Ok(outcome) => {
                    let fm_summary = format!(
                        "FMs: {} converted, {} failed.",
                        outcome.succeeded.len(),
                        outcome.failed.len()
                    );
                    summary_parts.push(fm_summary);
                    if !outcome.failed.is_empty() {
                        for (path, err) in &outcome.failed {
                            Self::push_event(
                                &shared,
                                &ctx,
                                WorkerEvent::Progress(1.0, format!("Failed {}: {}", path.display(), err)),
                            );
                        }
                        Self::push_event(&shared, &ctx, WorkerEvent::Error(summary_parts.join(" ")));
                        return;
                    }
                }
                Err(e) => {
                    Self::push_event(&shared, &ctx, WorkerEvent::Error(e));
                    return;
                }
            }
        }

        Self::push_event(&shared, &ctx, WorkerEvent::Done(summary_parts.join(" ")));
    }

    fn start_run(&self, ctx: egui::Context) {
        let job = RunJobConfig {
            t2_dir: PathBuf::from(self.t2_path.trim()),
            rem_dir: PathBuf::from(self.remaster_path.trim()),
            ffmpeg_found: self.ffmpeg_found.clone(),
            options: self.options.clone(),
            install_t2: self.install_t2,
            convert_fms: self.convert_fms,
            fm_targets: self.fm_targets.clone(),
            script_packs: self.script_packs.clone(),
            install_script_dlls: self.install_script_dlls,
            auto_download_tnhscript: self.auto_download_tnhscript,
        };
        let shared = Arc::clone(&self.shared);
        {
            let mut s = shared.lock().unwrap();
            s.busy = true;
            s.progress = 0.0;
            s.logs.clear();
            s.logs.push("Starting selected task(s)...".into());
        }
        std::thread::spawn(move || Self::run_combined_worker(job, shared, ctx));
    }

    fn drain_worker_events(&mut self) -> bool {
        let mut need_refresh = false;
        let evs = {
            let mut s = self.shared.lock().unwrap();
            std::mem::take(&mut s.events)
        };
        for ev in evs {
            match ev {
                WorkerEvent::Progress(p, m) => {
                    let mut s = self.shared.lock().unwrap();
                    s.progress = p;
                    s.logs.push(m);
                }
                WorkerEvent::FfmpegDownloaded(p) => {
                    self.ffmpeg_path = p.to_string_lossy().into_owned();
                    let mut s = self.shared.lock().unwrap();
                    s.logs.push(format!("ffmpeg ready: {}", self.ffmpeg_path));
                    s.busy = false;
                    need_refresh = true;
                }
                WorkerEvent::PickerFinished(target, picked) => {
                    self.shared.lock().unwrap().dialog_open = false;
                    need_refresh |= self.apply_picker_result(target, picked);
                }
                WorkerEvent::Done(m) => {
                    let mut s = self.shared.lock().unwrap();
                    s.progress = 1.0;
                    s.logs.push(m);
                    s.busy = false;
                }
                WorkerEvent::Error(e) => {
                    let mut s = self.shared.lock().unwrap();
                    s.logs.push(format!("Error: {}", e));
                    s.busy = false;
                }
            }
        }
        need_refresh
    }

    fn path_picker_row(
        ui: &mut egui::Ui,
        label: &str,
        path: &mut String,
        valid: bool,
        status_text: &str,
        locked: bool,
    ) -> (bool, bool) {
        ui.label(label);
        let changed = ui
            .add_enabled(!locked, egui::TextEdit::singleline(path).desired_width(420.0))
            .changed();
        let browse_clicked = ui.add_enabled(!locked, egui::Button::new("Browse...")).clicked();
        ui.end_row();

        ui.label("");
        if valid {
            ui.weak(status_text);
        } else if !status_text.is_empty() {
            ui.colored_label(egui::Color32::from_rgb(235, 110, 110), status_text);
        } else {
            ui.label("");
        }
        ui.label("");
        ui.end_row();
        (changed, browse_clicked)
    }

    fn render_fm_picker(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, locked: bool) {
        let mut fm_changed = false;
        let mut pick_target = None;
        ui.horizontal(|ui| {
            ui.label("FM Zip or Folder:");
            fm_changed |= ui
                .add_enabled(!locked, egui::TextEdit::singleline(&mut self.fm_path).desired_width(340.0))
                .changed();
            if ui.add_enabled(!locked, egui::Button::new("Zip...")).clicked() {
                pick_target = Some(PickerTarget::FmZip);
            }
            if ui.add_enabled(!locked, egui::Button::new("Folder...")).clicked() {
                pick_target = Some(PickerTarget::FmDir);
            }
        });
        if fm_changed {
            self.refresh_fm_status();
        }
        if let Some(target) = pick_target {
            self.open_picker(ctx.clone(), target);
        }
        if self.fm_valid {
            ui.weak(&self.fm_status_text);
        } else {
            ui.colored_label(egui::Color32::from_rgb(235, 110, 110), &self.fm_status_text);
        }
    }

    fn render_tasks_section(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, locked: bool) {
        ui.horizontal(|ui| {
            ui.add_enabled(!locked, egui::Checkbox::new(&mut self.install_t2, "Install Thief II campaign"));
            ui.add_enabled(
                !locked,
                egui::Checkbox::new(&mut self.convert_fms, "Convert Thief II fan mission(s)"),
            );
        });
        if self.convert_fms {
            ui.add_space(4.0);
            self.render_fm_picker(ui, ctx, locked);
        }
    }

    fn render_ffmpeg_row(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, locked: bool) {
        let mut want_download = false;
        let mut pick_ffmpeg = false;
        ui.horizontal(|ui| {
            ui.label("Cutscene converter (ffmpeg):");
            match &self.ffmpeg_found {
                Some(p) => {
                    ui.weak(p.display().to_string());
                    if ui.add_enabled(!locked, egui::Button::new("Change...")).clicked() {
                        pick_ffmpeg = true;
                    }
                }
                None => {
                    if self.options.skip_movies {
                        ui.weak("Not found (cutscenes skipped)");
                    } else {
                        ui.colored_label(
                            egui::Color32::from_rgb(230, 175, 65),
                            "Not found (needed for cutscenes)",
                        );
                    }
                    if ui.add_enabled(!locked, egui::Button::new("Download")).clicked() {
                        want_download = true;
                    }
                    if ui.add_enabled(!locked, egui::Button::new("Browse...")).clicked() {
                        pick_ffmpeg = true;
                    }
                }
            }
        });
        if want_download {
            self.start_ffmpeg_download(ctx.clone());
        } else if pick_ffmpeg {
            self.open_picker(ctx.clone(), PickerTarget::FfmpegFile);
        }
    }

    fn render_script_packs_section(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, locked: bool) {
        ui.separator();
        let mut pick_target = None;
        ui.horizontal(|ui| {
            ui.label("External script packs:");
            if ui.add_enabled(!locked, egui::Button::new("Add File...")).clicked() {
                pick_target = Some(PickerTarget::ScriptPackFile);
            }
            if ui.add_enabled(!locked, egui::Button::new("Add Folder...")).clicked() {
                pick_target = Some(PickerTarget::ScriptPackDir);
            }
            if !self.script_packs.is_empty() && ui.add_enabled(!locked, egui::Button::new("Clear")).clicked() {
                self.script_packs.clear();
            }
        });
        if let Some(target) = pick_target {
            self.open_picker(ctx.clone(), target);
        }

        let mut remove_idx = None;
        for (idx, pack) in self.script_packs.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.weak(pack.display().to_string());
                if ui.add_enabled(!locked, egui::Button::new("Remove")).clicked() {
                    remove_idx = Some(idx);
                }
            });
        }
        if let Some(idx) = remove_idx {
            self.script_packs.remove(idx);
        }

        ui.add_enabled(
            !locked,
            egui::Checkbox::new(
                &mut self.auto_download_tnhscript,
                "Auto-download tnhScript 3 (GPLv3) when an FM needs it",
            ),
        );
        ui.add_enabled(
            !locked,
            egui::Checkbox::new(
                &mut self.install_script_dlls,
                "Install 64-bit script DLLs from script packs into Remastered folder",
            ),
        );
    }

    fn render_options_section(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, locked: bool) {
        egui::CollapsingHeader::new("Advanced options")
            .default_open(false)
            .show(ui, |ui| {
                let opts = &mut self.options;
                ui.add_enabled(!locked, egui::Checkbox::new(&mut opts.include_t2fix, "Include T2Fix patches if installed"));
                ui.add_enabled(!locked, egui::Checkbox::new(&mut opts.unshadow_tier1, "Use Remastered fonts, menus, and book layouts"));
                ui.add_enabled(!locked, egui::Checkbox::new(&mut opts.unshadow_tier2, "Use Remastered HD shared models"));
                ui.add_enabled(!locked, egui::Checkbox::new(&mut opts.clean_tier3, "Remove unused 32-bit binaries and duplicate files"));
                ui.add_enabled(!locked, egui::Checkbox::new(&mut opts.skip_movies, "Skip cutscene and briefing video conversion"));
                self.render_script_packs_section(ui, ctx, locked);
            });
    }

    fn action_button_label(&self, busy: bool) -> String {
        if busy {
            return "Working...".into();
        }
        let fm_count = self.fm_targets.len();
        match (self.install_t2, self.convert_fms) {
            (true, true) if fm_count == 1 => "Install Thief II & Convert 1 FM".into(),
            (true, true) => format!("Install Thief II & Convert {} FMs", fm_count.max(1)),
            (true, false) => "Install Thief II".into(),
            (false, true) if fm_count <= 1 => "Convert FM".into(),
            (false, true) => format!("Convert {} FMs", fm_count),
            (false, false) => "Select a task above".into(),
        }
    }

    fn render_action_row(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        busy: bool,
        locked: bool,
    ) {
        let t2_ff_ok = !self.install_t2 || self.options.skip_movies || self.ffmpeg_found.is_some();
        let fm_ready = !self.convert_fms || (self.fm_valid && !self.fm_targets.is_empty());
        let can_run = !locked
            && self.t2_info.valid
            && self.rem_info.valid
            && (self.install_t2 || self.convert_fms)
            && t2_ff_ok
            && fm_ready;

        ui.horizontal(|ui| {
            let label = self.action_button_label(busy);
            if ui.add_enabled(can_run, egui::Button::new(label)).clicked() {
                self.start_run(ctx.clone());
            }
            if self.convert_fms {
                let can_scan = !locked && self.rem_info.valid && self.fm_valid && !self.fm_targets.is_empty();
                if ui.add_enabled(can_scan, egui::Button::new("Scan FMs")).clicked() {
                    self.start_fm_scan(ctx.clone());
                }
            }
            if !can_run
                && !locked
                && self.t2_info.valid
                && self.rem_info.valid
                && self.install_t2
                && !self.options.skip_movies
                && self.ffmpeg_found.is_none()
            {
                ui.weak("Download or locate ffmpeg, or skip videos in Advanced options.");
            }
        });
    }
}

impl eframe::App for InstallerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.drain_worker_events() {
            self.refresh_status();
        }

        let (busy, dialog_open) = {
            let s = self.shared.lock().unwrap();
            (s.busy, s.dialog_open)
        };
        let locked = busy || dialog_open;

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Thief II & FM Installer for Thief Remastered");
            ui.weak("Install Thief II, convert Thief II fan missions, or both into your Remastered folder.");
            ui.add_space(10.0);

            let mut need_refresh = false;
            let mut browse_target = None;
            egui::Grid::new("paths_grid").num_columns(3).spacing([8.0, 6.0]).show(ui, |ui| {
                let (t2_ch, t2_br) = Self::path_picker_row(
                    ui,
                    "Thief II Folder:",
                    &mut self.t2_path,
                    self.t2_info.valid,
                    &self.t2_info.status_text,
                    locked,
                );
                need_refresh |= t2_ch;
                if t2_br {
                    browse_target = Some(PickerTarget::T2Dir);
                }

                let (rem_ch, rem_br) = Self::path_picker_row(
                    ui,
                    "Remastered Folder:",
                    &mut self.remaster_path,
                    self.rem_info.valid,
                    &self.rem_info.status_text,
                    locked,
                );
                need_refresh |= rem_ch;
                if rem_br {
                    browse_target = Some(PickerTarget::RemasterDir);
                }
            });
            if need_refresh {
                self.refresh_status();
            }
            if let Some(target) = browse_target {
                self.open_picker(ctx.clone(), target);
            }

            ui.add_space(8.0);
            self.render_tasks_section(ui, ctx, locked);

            ui.add_space(8.0);
            self.render_ffmpeg_row(ui, ctx, locked);

            ui.add_space(8.0);
            self.render_options_section(ui, ctx, locked);

            ui.add_space(10.0);
            self.render_action_row(ui, ctx, busy, locked);

            let s = self.shared.lock().unwrap();
            let show_progress = busy || s.progress > 0.0;
            let show_logs = busy || !s.logs.is_empty();
            if show_progress || show_logs {
                ui.add_space(10.0);
                ui.separator();
                ui.add_space(6.0);
            }
            if show_progress {
                ui.add(egui::ProgressBar::new(s.progress).show_percentage());
                ui.add_space(4.0);
            }
            if show_logs {
                egui::ScrollArea::vertical().stick_to_bottom(true).show(ui, |ui| {
                    for line in &s.logs {
                        ui.monospace(line);
                    }
                });
            }
        });
    }
}

pub fn run_gui() -> Result<(), String> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([680.0, 500.0])
            .with_min_inner_size([580.0, 380.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Thief II & FM Installer for Thief Remastered",
        opts,
        Box::new(|_cc| Ok(Box::new(InstallerApp::new()))),
    )
    .map_err(|e| format!("GUI error: {}", e))
}
