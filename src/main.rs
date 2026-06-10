mod app;
mod clipboard;
mod config;
mod gemini;

use eframe::egui;

fn main() -> eframe::Result {
    let selection = clipboard::read_primary_selection();
    // Overlay windows (correcting a live selection) get a dedicated app_id:
    // a KWin rule keeps that class above other windows and refuses it
    // keyboard focus, so Ctrl+V still goes to the app being corrected.
    // Without a selection the window is a normal, focusable one for typing.
    let app_id = if selection.is_some() {
        "pixies-overlay"
    } else {
        "pixies"
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Pixies")
            .with_app_id(app_id)
            .with_inner_size([app::WINDOW_WIDTH, app::LOADING_HEIGHT])
            .with_min_inner_size([420.0, 140.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Pixies",
        options,
        Box::new(|cc| Ok(Box::new(app::PixiesApp::new(cc, selection)))),
    )
}
