use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Key, RichText, ScrollArea, TextEdit};

use crate::clipboard;
use crate::config::{self, Config, DEFAULT_MODEL};
use crate::gemini::{self, Correction};

const ORIGINAL_COLOR: Color32 = Color32::from_rgb(229, 115, 115);
const CORRECTED_COLOR: Color32 = Color32::from_rgb(129, 199, 132);

pub const WINDOW_WIDTH: f32 = 560.0;
pub const LOADING_HEIGHT: f32 = 150.0;
const MAX_HEIGHT: f32 = 760.0;

enum Phase {
    /// No config file yet: show first-run instructions.
    MissingConfig {
        path: String,
    },
    /// No selected text: let the user type or paste it.
    Input,
    Loading,
    Ready {
        correction: Correction,
        copied: bool,
        /// Wall-clock time the Gemini request took, shown in the footer.
        elapsed: Duration,
    },
    Failed(String),
}

#[derive(PartialEq)]
enum Action {
    Submit,
    ReloadConfig,
}

pub struct PixiesApp {
    config: Option<Config>,
    input: String,
    phase: Phase,
    pending: Option<Receiver<(anyhow::Result<Correction>, Duration)>>,
    /// Phase the window is currently sized for. On the first frames the
    /// compositor may override the requested size, so the request is
    /// re-sent until it is observed applied (or attempts run out).
    sized_for: Option<std::mem::Discriminant<Phase>>,
    resize_done: bool,
    resize_attempts: u8,
}

impl PixiesApp {
    pub fn new(cc: &eframe::CreationContext<'_>, selection: Option<String>) -> Self {
        let mut app = Self {
            config: None,
            input: selection.unwrap_or_default(),
            phase: Phase::Input,
            pending: None,
            sized_for: None,
            resize_done: false,
            resize_attempts: 0,
        };
        // Offline UI testing: skip config and network, show a canned result.
        if std::env::var_os("PIXIES_MOCK").is_some() {
            app.phase = Phase::Ready {
                correction: gemini::mock_correction(),
                copied: false,
                elapsed: Duration::ZERO,
            };
            return app;
        }
        app.reload_config();
        if app.config.is_some() && !app.input.trim().is_empty() {
            app.start_request(&cc.egui_ctx);
        }
        app
    }

    fn reload_config(&mut self) {
        match config::load() {
            Ok(Some(config)) => {
                self.config = Some(config);
                self.phase = Phase::Input;
            }
            Ok(None) => {
                let path = config::config_path().map_or_else(
                    || "~/.config/pixies/config.toml".to_owned(),
                    |path| path.display().to_string(),
                );
                self.phase = Phase::MissingConfig { path };
            }
            Err(error) => self.phase = Phase::Failed(format!("{error:#}")),
        }
    }

    fn start_request(&mut self, ctx: &egui::Context) {
        let Some(config) = &self.config else {
            return;
        };
        let text = self.input.trim().to_owned();
        if text.is_empty() {
            self.phase = Phase::Input;
            return;
        }
        let api_key = config.api_key.clone();
        let model = config.model.clone();
        let ctx = ctx.clone();
        let (sender, receiver) = channel();
        thread::spawn(move || {
            let started = Instant::now();
            let result = gemini::correct_text(&api_key, &model, &text);
            let _ = sender.send((result, started.elapsed()));
            ctx.request_repaint();
        });
        self.pending = Some(receiver);
        self.phase = Phase::Loading;
    }

    fn poll_pending(&mut self) {
        let Some(receiver) = &self.pending else {
            return;
        };
        match receiver.try_recv() {
            Ok((Ok(correction), elapsed)) => {
                let copied = clipboard::copy_to_clipboard(&correction.corrected_text).is_ok();
                self.phase = Phase::Ready {
                    correction,
                    copied,
                    elapsed,
                };
                self.pending = None;
            }
            Ok((Err(error), _)) => {
                self.phase = Phase::Failed(format!("{error:#}"));
                self.pending = None;
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.phase = Phase::Failed("the request was interrupted".to_owned());
                self.pending = None;
            }
        }
    }

    fn model_label(&self) -> &str {
        self.config
            .as_ref()
            .map_or(DEFAULT_MODEL, |config| config.model.as_str())
    }
}

impl eframe::App for PixiesApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if ctx.input(|input| input.key_pressed(Key::Escape)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        self.poll_pending();

        let model = self.model_label().to_owned();
        let mut desired_height = LOADING_HEIGHT;
        let action = match &mut self.phase {
            Phase::MissingConfig { path } => {
                desired_height = 300.0;
                show_missing_config(ui, path)
            }
            Phase::Input => {
                desired_height = 360.0;
                show_input(ui, &mut self.input)
            }
            Phase::Loading => {
                show_loading(ui);
                None
            }
            Phase::Ready {
                correction,
                copied,
                elapsed,
            } => {
                desired_height = show_results(ui, correction, copied, &model, *elapsed);
                None
            }
            Phase::Failed(message) => {
                desired_height = 260.0;
                show_failure(ui, message)
            }
        };

        // Fit the window to the current phase's content, once per phase change.
        let kind = std::mem::discriminant(&self.phase);
        if self.sized_for != Some(kind) {
            self.sized_for = Some(kind);
            self.resize_done = false;
            self.resize_attempts = 0;
        }
        if !self.resize_done {
            let height = desired_height.clamp(LOADING_HEIGHT, MAX_HEIGHT);
            if (ctx.content_rect().height() - height).abs() <= 1.0 || self.resize_attempts >= 30 {
                self.resize_done = true;
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                    WINDOW_WIDTH,
                    height,
                )));
                self.resize_attempts += 1;
                ctx.request_repaint();
            }
        }

        match action {
            Some(Action::Submit) => self.start_request(&ctx),
            Some(Action::ReloadConfig) => {
                self.reload_config();
                if self.config.is_some() && !self.input.trim().is_empty() {
                    self.start_request(&ctx);
                }
            }
            None => {}
        }
    }
}

fn show_missing_config(ui: &mut egui::Ui, path: &str) -> Option<Action> {
    ui.heading("✨ Welcome to Pixies");
    ui.add_space(8.0);
    ui.label("A Gemini API key is required (free, no credit card):");
    ui.add_space(4.0);
    ui.label("1. Create a key here:");
    ui.hyperlink("https://aistudio.google.com/apikey");
    ui.add_space(4.0);
    ui.label(format!("2. Create the file {path} with:"));
    ui.code("api_key = \"your-key\"");
    ui.add_space(12.0);
    ui.button("File created — reload")
        .clicked()
        .then_some(Action::ReloadConfig)
}

fn show_input(ui: &mut egui::Ui, input: &mut String) -> Option<Action> {
    ui.heading("✨ Pixies");
    ui.add_space(4.0);
    ui.label("No text selected — paste or type your text:");
    ui.add_space(4.0);
    ScrollArea::vertical()
        .max_height(ui.available_height() - 40.0)
        .show(ui, |ui| {
            let response = ui.add(
                TextEdit::multiline(input)
                    .desired_rows(10)
                    .desired_width(f32::INFINITY),
            );
            // Focus the text area on arrival so Ctrl+V works right away.
            if ui.memory(|memory| memory.focused().is_none()) {
                response.request_focus();
            }
        });
    ui.add_space(8.0);
    ui.add_enabled(!input.trim().is_empty(), egui::Button::new("✨ Correct"))
        .clicked()
        .then_some(Action::Submit)
}

fn show_loading(ui: &mut egui::Ui) {
    ui.centered_and_justified(|ui| {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("The fairies are proofreading your text…");
        });
    });
}

fn show_failure(ui: &mut egui::Ui, message: &str) -> Option<Action> {
    ui.heading("✨ Pixies");
    ui.add_space(8.0);
    ui.colored_label(ORIGINAL_COLOR, format!("Oops: {message}"));
    ui.add_space(12.0);
    let mut action = None;
    ui.horizontal(|ui| {
        if ui.button("Retry").clicked() {
            action = Some(Action::Submit);
        }
        if ui.button("Close").clicked() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    });
    action
}

/// Renders the results screen and returns the window height needed to show
/// the whole content without scrolling.
fn show_results(
    ui: &mut egui::Ui,
    correction: &Correction,
    copied: &mut bool,
    model: &str,
    elapsed: Duration,
) -> f32 {
    let footer = egui::Panel::bottom("footer").show_inside(ui, |ui| {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let count = correction.faults.len();
            let plural = if count == 1 { "" } else { "s" };
            ui.weak(format!(
                "{count} mistake{plural} · {model} · {:.1}s",
                elapsed.as_secs_f32()
            ));
            // The overlay window never has keyboard focus (KWin rule), so
            // closing must be possible with the pointer alone.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Close").clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });
        ui.add_space(2.0);
    });

    let inner = egui::CentralPanel::default().show_inside(ui, |ui| {
        let output = ScrollArea::vertical().show(ui, |ui| {
            if correction.faults.is_empty() {
                ui.heading("No mistakes found ✨");
                ui.label("Your text is already flawless.");
                return;
            }
            for fault in &correction.faults {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!("« {} »", fault.original))
                            .color(ORIGINAL_COLOR)
                            .strikethrough(),
                    );
                    // U+2192 arrow is missing from egui's bundled fonts; ➡ is covered.
                    ui.label("➡");
                    ui.label(
                        RichText::new(format!("« {} »", fault.corrected))
                            .color(CORRECTED_COLOR)
                            .strong(),
                    );
                });
                ui.label(RichText::new(&fault.explanation).weak());
                ui.add_space(10.0);
            }

            ui.separator();
            ui.heading("Corrected version");
            ui.add_space(4.0);
            // Read-only TextEdit keeps the text selectable for partial copying.
            ui.add(
                TextEdit::multiline(&mut correction.corrected_text.as_str())
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("📋 Copy").clicked() {
                    *copied = clipboard::copy_to_clipboard(&correction.corrected_text).is_ok();
                }
                if *copied {
                    ui.colored_label(CORRECTED_COLOR, "✔ copied — Ctrl+V to paste");
                }
            });
        });
        output.content_size.y
    });

    inner.inner + footer.response.rect.height() + 40.0
}
