use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;

use eframe::egui::{self, Color32, Key, RichText, ScrollArea, TextEdit};

use crate::clipboard;
use crate::config::{self, Config, DEFAULT_MODEL};
use crate::gemini::{self, Correction};

const ORIGINAL_COLOR: Color32 = Color32::from_rgb(229, 115, 115);
const CORRECTED_COLOR: Color32 = Color32::from_rgb(129, 199, 132);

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
    pending: Option<Receiver<anyhow::Result<Correction>>>,
}

impl PixiesApp {
    pub fn new(cc: &eframe::CreationContext<'_>, selection: Option<String>) -> Self {
        let mut app = Self {
            config: None,
            input: selection.unwrap_or_default(),
            phase: Phase::Input,
            pending: None,
        };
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
            let result = gemini::correct_text(&api_key, &model, &text);
            let _ = sender.send(result);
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
            Ok(Ok(correction)) => {
                let copied = clipboard::copy_to_clipboard(&correction.corrected_text).is_ok();
                self.phase = Phase::Ready { correction, copied };
                self.pending = None;
            }
            Ok(Err(error)) => {
                self.phase = Phase::Failed(format!("{error:#}"));
                self.pending = None;
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.phase = Phase::Failed("la requête s'est interrompue".to_owned());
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
        let action = match &mut self.phase {
            Phase::MissingConfig { path } => show_missing_config(ui, path),
            Phase::Input => show_input(ui, &mut self.input),
            Phase::Loading => {
                show_loading(ui);
                None
            }
            Phase::Ready { correction, copied } => {
                show_results(ui, correction, copied, &model);
                None
            }
            Phase::Failed(message) => show_failure(ui, message),
        };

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
    ui.heading("🧚 Bienvenue dans Pixies");
    ui.add_space(8.0);
    ui.label("Il manque une clé API Gemini (gratuite, sans carte bancaire) :");
    ui.add_space(4.0);
    ui.label("1. Crée une clé ici :");
    ui.hyperlink("https://aistudio.google.com/apikey");
    ui.add_space(4.0);
    ui.label(format!("2. Crée le fichier {path} avec :"));
    ui.code("api_key = \"ta-clé\"");
    ui.add_space(12.0);
    ui.button("J'ai créé le fichier — recharger")
        .clicked()
        .then_some(Action::ReloadConfig)
}

fn show_input(ui: &mut egui::Ui, input: &mut String) -> Option<Action> {
    ui.heading("🧚 Pixies");
    ui.add_space(4.0);
    ui.label("Aucun texte sélectionné — colle ou écris ton texte :");
    ui.add_space(4.0);
    ScrollArea::vertical()
        .max_height(ui.available_height() - 40.0)
        .show(ui, |ui| {
            ui.add(
                TextEdit::multiline(input)
                    .desired_rows(10)
                    .desired_width(f32::INFINITY),
            );
        });
    ui.add_space(8.0);
    ui.add_enabled(!input.trim().is_empty(), egui::Button::new("✨ Corriger"))
        .clicked()
        .then_some(Action::Submit)
}

fn show_loading(ui: &mut egui::Ui) {
    ui.centered_and_justified(|ui| {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Les fées relisent ton texte…");
        });
    });
}

fn show_failure(ui: &mut egui::Ui, message: &str) -> Option<Action> {
    ui.heading("🧚 Pixies");
    ui.add_space(8.0);
    ui.colored_label(ORIGINAL_COLOR, format!("Oups : {message}"));
    ui.add_space(12.0);
    ui.button("Réessayer").clicked().then_some(Action::Submit)
}

fn show_results(ui: &mut egui::Ui, correction: &Correction, copied: &mut bool, model: &str) {
    egui::Panel::bottom("footer").show_inside(ui, |ui| {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let count = correction.faults.len();
            let plural = if count > 1 { "s" } else { "" };
            ui.weak(format!(
                "{count} faute{plural} · {model} · Échap pour fermer"
            ));
        });
        ui.add_space(2.0);
    });

    egui::CentralPanel::default().show_inside(ui, |ui| {
        ScrollArea::vertical().show(ui, |ui| {
            if correction.faults.is_empty() {
                ui.heading("Aucune faute trouvée ✨");
                ui.label("Ton texte est déjà impeccable.");
                return;
            }
            for fault in &correction.faults {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!("« {} »", fault.original))
                            .color(ORIGINAL_COLOR)
                            .strikethrough(),
                    );
                    ui.label("→");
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
            ui.heading("Version corrigée");
            ui.add_space(4.0);
            // Read-only TextEdit keeps the text selectable for partial copying.
            ui.add(
                TextEdit::multiline(&mut correction.corrected_text.as_str())
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("📋 Copier").clicked() {
                    *copied = clipboard::copy_to_clipboard(&correction.corrected_text).is_ok();
                }
                if *copied {
                    ui.colored_label(CORRECTED_COLOR, "✔ copiée — Ctrl+V pour coller");
                }
            });
        });
    });
}
