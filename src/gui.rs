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
                logs: Vec::new(),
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
            s.logs.push("Downloading ffmpeg...".into());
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
            s.logs.push("Starting installation...".into());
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
                    "Install complete ({} files, {:.1} MB).",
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
                    s.logs.push(format!("ffmpeg ready: {}", self.ffmpeg_path));
                    s.busy = false;
                    need_refresh = true;
                }
                WorkerEvent::Done(m) => {
                    s.progress = 1.0;
                    s.logs.push(m);
                    s.busy = false;
                }
                WorkerEvent::Error(e) => {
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
        busy: bool,
    ) -> bool {
        ui.label(label);
        let mut changed = ui
            .add_enabled(!busy, egui::TextEdit::singleline(path).desired_width(420.0))
            .changed();
        if ui.add_enabled(!busy, egui::Button::new("Browse...")).clicked() {
            if let Some(p) = rfd::FileDialog::new().pick_folder() {
                *path = p.to_string_lossy().into_owned();
                changed = true;
            }
        }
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
        changed
    }

    fn render_ffmpeg_row(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, busy: bool) {
        ui.horizontal(|ui| {
            ui.label("Cutscene converter (ffmpeg):");
            match &self.ffmpeg_found {
                Some(p) => {
                    ui.weak(p.display().to_string());
                    if ui.add_enabled(!busy, egui::Button::new("Change...")).clicked() {
                        if let Some(picked) = rfd::FileDialog::new().pick_file() {
                            self.ffmpeg_path = picked.to_string_lossy().into_owned();
                            self.refresh_status();
                        }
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
                    if ui.add_enabled(!busy, egui::Button::new("Download")).clicked() {
                        self.start_ffmpeg_download(ctx.clone());
                    }
                    if ui.add_enabled(!busy, egui::Button::new("Browse...")).clicked() {
                        if let Some(picked) = rfd::FileDialog::new().pick_file() {
                            self.ffmpeg_path = picked.to_string_lossy().into_owned();
                            self.refresh_status();
                        }
                    }
                }
            }
        });
    }

    fn render_options_section(&mut self, ui: &mut egui::Ui, busy: bool) {
        egui::CollapsingHeader::new("Advanced options")
            .default_open(false)
            .show(ui, |ui| {
                let opts = &mut self.options;
                ui.add_enabled(!busy, egui::Checkbox::new(&mut opts.include_t2fix, "Include T2Fix patches if installed"));
                ui.add_enabled(!busy, egui::Checkbox::new(&mut opts.unshadow_tier1, "Use Remastered fonts, menus, and book layouts"));
                ui.add_enabled(!busy, egui::Checkbox::new(&mut opts.unshadow_tier2, "Use Remastered HD shared models"));
                ui.add_enabled(!busy, egui::Checkbox::new(&mut opts.clean_tier3, "Remove unused 32-bit binaries and duplicate files"));
                ui.add_enabled(!busy, egui::Checkbox::new(&mut opts.skip_movies, "Skip cutscene and briefing video conversion"));
            });
    }
}

impl eframe::App for InstallerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.drain_worker_events() {
            self.refresh_status();
        }

        let busy = self.shared.lock().unwrap().busy;

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Thief II for Thief Remastered");
            ui.weak("Builds a playable Thief II campaign inside your Remastered folder.");
            ui.add_space(10.0);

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

            ui.add_space(10.0);
            self.render_ffmpeg_row(ui, ctx, busy);

            ui.add_space(10.0);
            self.render_options_section(ui, busy);

            ui.add_space(12.0);
            let can_install = !busy
                && self.t2_info.valid
                && self.rem_info.valid
                && (self.options.skip_movies || self.ffmpeg_found.is_some());

            ui.horizontal(|ui| {
                let button_label = if busy { "Installing..." } else { "Install Thief II" };
                if ui.add_enabled(can_install, egui::Button::new(button_label)).clicked() {
                    self.start_install(ctx.clone());
                }
                if !can_install
                    && !busy
                    && self.t2_info.valid
                    && self.rem_info.valid
                    && !self.options.skip_movies
                    && self.ffmpeg_found.is_none()
                {
                    ui.weak("Download or locate ffmpeg, or skip videos in Advanced options.");
                }
            });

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
            .with_inner_size([660.0, 420.0])
            .with_min_inner_size([560.0, 340.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Thief II Remastered Installer",
        opts,
        Box::new(|_cc| Ok(Box::new(InstallerApp::new()))),
    )
    .map_err(|e| format!("GUI error: {}", e))
}
