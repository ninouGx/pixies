mod app;
mod clipboard;
mod config;
mod gemini;

use eframe::egui;

fn main() -> eframe::Result {
    let selection = clipboard::read_primary_selection();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Pixies")
            .with_app_id("pixies")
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
