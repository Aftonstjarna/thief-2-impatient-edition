use crate::builder::{build_thief2_kpf, BuildConfig, BuildOptions};
use crate::detect::{
    detect_remaster_install, detect_t2_install, inspect_remaster_dir, inspect_t2_dir,
    RemasterInstallInfo, T2InstallInfo,
};
use crate::ffmpeg::{download_ffmpeg, find_ffmpeg};
use eframe::egui;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

enum WorkerEvent {
    Progress(f32, String),
    FfmpegDownloaded(PathBuf),
    Done(String),
    Error(String),
}

struct SharedState {
    busy: bool,
    progress: f32,
    logs: Vec<String>,
    events: Vec<WorkerEvent>,
}

pub struct InstallerApp {
    t2_path: String,
    remaster_path: String,
    ffmpeg_path: String,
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

        let t2_info = inspect_t2_dir(PathBuf::from(&t2_path).as_path());
        let rem_info = inspect_remaster_dir(PathBuf::from(&remaster_path).as_path());

        Self {
            t2_path,
            remaster_path,
            ffmpeg_path,
            t2_info,
            rem_info,
            ffmpeg_found,
            options: BuildOptions::default(),
            shared: Arc::new(Mutex::new(SharedState {
                busy: false,
                progress: 0.0,
                logs: vec!["Ready. Select your Thief II and Thief Remastered folders.".into()],
                events: Vec::new(),
            })),
        }
    }

    fn refresh_status(&mut self) {
        self.t2_info = inspect_t2_dir(PathBuf::from(self.t2_path.trim()).as_path());
        self.rem_info = inspect_remaster_dir(PathBuf::from(self.remaster_path.trim()).as_path());
        let ff_ov = if self.ffmpeg_path.trim().is_empty() {
            None
        } else {
            Some(PathBuf::from(self.ffmpeg_path.trim()))
        };
        self.ffmpeg_found = find_ffmpeg(ff_ov.as_deref());
    }

    fn start_ffmpeg_download(&self, ctx: egui::Context) {
        let shared = Arc::clone(&self.shared);
        {
            let mut s = shared.lock().unwrap();
            s.busy = true;
            s.logs.push("Starting static ffmpeg download...".into());
        }
        std::thread::spawn(move || {
            let res = download_ffmpeg(|msg| {
                let mut s = shared.lock().unwrap();
                s.events.push(WorkerEvent::Progress(0.05, msg.to_string()));
                ctx.request_repaint();
            });
            let mut s = shared.lock().unwrap();
            match res {
                Ok(p) => s.events.push(WorkerEvent::FfmpegDownloaded(p)),
                Err(e) => s.events.push(WorkerEvent::Error(e)),
            }
            ctx.request_repaint();
        });
    }

    fn start_install(&self, ctx: egui::Context) {
        let rem = PathBuf::from(self.remaster_path.trim());
        let cfg = BuildConfig {
            t2_dir: PathBuf::from(self.t2_path.trim()),
            remaster_dir: rem.clone(),
            output_kpf: rem.join("fms").join("thief_2.kpf"),
            ffmpeg_path: self.ffmpeg_found.clone(),
            options: self.options.clone(),
        };
        let shared = Arc::clone(&self.shared);
        {
            let mut s = shared.lock().unwrap();
            s.busy = true;
            s.progress = 0.0;
            s.logs.clear();
            s.logs.push("Starting Thief II Remastered KPF build...".into());
        }
        std::thread::spawn(move || {
            let res = build_thief2_kpf(&cfg, |frac, msg| {
                let mut s = shared.lock().unwrap();
                s.events.push(WorkerEvent::Progress(frac, msg.to_string()));
                ctx.request_repaint();
            });
            let mut s = shared.lock().unwrap();
            match res {
                Ok(rep) => s.events.push(WorkerEvent::Done(format!(
                    "SUCCESS: {} entries, {:.2} MB, 0 errors.",
                    rep.total_entries,
                    rep.total_bytes as f64 / (1024.0 * 1024.0)
                ))),
                Err(e) => s.events.push(WorkerEvent::Error(e)),
            }
            ctx.request_repaint();
        });
    }

    fn drain_worker_events(&mut self) -> bool {
        let mut need_refresh = false;
        let mut s = self.shared.lock().unwrap();
        let evs = std::mem::take(&mut s.events);
        for ev in evs {
            match ev {
                WorkerEvent::Progress(p, m) => {
                    s.progress = p;
                    s.logs.push(m);
                }
                WorkerEvent::FfmpegDownloaded(p) => {
                    self.ffmpeg_path = p.to_string_lossy().into_owned();
                    s.logs.push(format!("ffmpeg installed: {}", self.ffmpeg_path));
                    s.busy = false;
                    need_refresh = true;
                }
                WorkerEvent::Done(m) => {
                    s.progress = 1.0;
                    s.logs.push(m);
                    s.busy = false;
                }
                WorkerEvent::Error(e) => {
                    s.logs.push(format!("ERROR: {}", e));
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
        busy: bool,
    ) -> bool {
        ui.label(label);
        let mut changed = ui
            .add_enabled(!busy, egui::TextEdit::singleline(path).desired_width(430.0))
            .changed();
        if ui.add_enabled(!busy, egui::Button::new("Browse...")).clicked() {
            if let Some(p) = rfd::FileDialog::new().pick_folder() {
                *path = p.to_string_lossy().into_owned();
                changed = true;
            }
        }
        ui.end_row();

        ui.label("");
        ui.colored_label(
            if valid { egui::Color32::LIGHT_GREEN } else { egui::Color32::LIGHT_RED },
            status_text,
        );
        ui.label("");
        ui.end_row();
        changed
    }

    fn render_ffmpeg_row(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, busy: bool) {
        ui.horizontal(|ui| {
            ui.label("ffmpeg:");
            let ff_text = match &self.ffmpeg_found {
                Some(p) => format!("Found: {}", p.display()),
                None => "Not found (needed for .avi -> .webm cutscenes)".to_string(),
            };
            ui.colored_label(
                if self.ffmpeg_found.is_some() { egui::Color32::LIGHT_GREEN } else { egui::Color32::YELLOW },
                ff_text,
            );
            if self.ffmpeg_found.is_none() && ui.add_enabled(!busy, egui::Button::new("Download ffmpeg")).clicked() {
                self.start_ffmpeg_download(ctx.clone());
            }
            if ui.add_enabled(!busy, egui::Button::new("Browse...")).clicked() {
                if let Some(p) = rfd::FileDialog::new().pick_file() {
                    self.ffmpeg_path = p.to_string_lossy().into_owned();
                    self.refresh_status();
                }
            }
        });
    }

    fn render_options_section(&mut self, ui: &mut egui::Ui, busy: bool) {
        ui.label("Build Options:");
        let opts = &mut self.options;
        ui.add_enabled(!busy, egui::Checkbox::new(&mut opts.include_t2fix, "Include T2Fix / cam_mod.ini layers if present"));
        ui.add_enabled(!busy, egui::Checkbox::new(&mut opts.unshadow_tier1, "Restore Remaster TrueType fonts, UI strings & book layouts (Tier 1)"));
        ui.add_enabled(!busy, egui::Checkbox::new(&mut opts.unshadow_tier2, "Use Remaster HD shared 3D models where available (Tier 2)"));
        ui.add_enabled(!busy, egui::Checkbox::new(&mut opts.clean_tier3, "Strip dead 32-bit .osm binaries, authoring junk & T1 duplicates (Tier 3)"));
        ui.add_enabled(!busy, egui::Checkbox::new(&mut opts.skip_movies, "Skip .avi cutscene/briefing conversion (faster test build)"));
    }
}

impl eframe::App for InstallerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.drain_worker_events() {
            self.refresh_status();
        }

        let busy = self.shared.lock().unwrap().busy;

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Thief II: The Metal Age — Remastered Installer");
            ui.label("Packages your Thief II installation into fms/thief_2.kpf for Nightdive's Thief: The Dark Project Remastered.");
            ui.add_space(8.0);

            let mut need_refresh = false;
            egui::Grid::new("paths_grid").num_columns(3).spacing([8.0, 6.0]).show(ui, |ui| {
                need_refresh |= Self::path_picker_row(
                    ui,
                    "Thief II Folder:",
                    &mut self.t2_path,
                    self.t2_info.valid,
                    &self.t2_info.status_text,
                    busy,
                );
                need_refresh |= Self::path_picker_row(
                    ui,
                    "Remastered Folder:",
                    &mut self.remaster_path,
                    self.rem_info.valid,
                    &self.rem_info.status_text,
                    busy,
                );
            });
            if need_refresh {
                self.refresh_status();
            }

            ui.separator();
            self.render_ffmpeg_row(ui, ctx, busy);

            ui.separator();
            self.render_options_section(ui, busy);

            ui.add_space(8.0);
            let can_install = !busy
                && self.t2_info.valid
                && self.rem_info.valid
                && (self.options.skip_movies || self.ffmpeg_found.is_some());

            ui.horizontal(|ui| {
                if ui.add_enabled(can_install, egui::Button::new("Build & Install thief_2.kpf")).clicked() {
                    self.start_install(ctx.clone());
                }
                if !can_install && !busy && !self.options.skip_movies && self.ffmpeg_found.is_none() {
                    ui.label("Install or download ffmpeg (or enable Skip movies) to proceed.");
                }
            });

            ui.add_space(8.0);
            let s = self.shared.lock().unwrap();
            ui.add(egui::ProgressBar::new(s.progress).show_percentage());
            ui.add_space(4.0);
            egui::ScrollArea::vertical().stick_to_bottom(true).show(ui, |ui| {
                for line in &s.logs {
                    ui.monospace(line);
                }
            });
        });
    }
}

pub fn run_gui() -> Result<(), String> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([680.0, 520.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Thief II Remastered Installer",
        opts,
        Box::new(|_cc| Ok(Box::new(InstallerApp::new()))),
    )
    .map_err(|e| format!("GUI error: {}", e))
}
