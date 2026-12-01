#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! RepoCrate — select repository files, count tokens, copy everything formatted for an LLM.

mod app;
mod settings;
mod ui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("RepoCrate")
            .with_app_id("repocrate")
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([820.0, 520.0])
            .with_icon(std::sync::Arc::new(ui::theme::app_icon())),
        persist_window: true,
        ..Default::default()
    };
    eframe::run_native(
        "RepoCrate",
        options,
        Box::new(|cc| Ok(Box::new(app::RepoCrateApp::new(cc)))),
    )
}
