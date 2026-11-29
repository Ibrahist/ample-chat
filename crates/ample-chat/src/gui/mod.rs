pub mod app;
pub mod state;

pub use app::GuiApp;
pub use state::{GuiState, Screen};

use eframe::egui;

/// Runs the native ample-chat desktop GUI application.
pub fn run_gui() -> Result<(), eframe::Error> {
    let rt = tokio::runtime::Runtime::new().expect("Failed to initialize Tokio runtime");
    let rt_handle = rt.handle().clone();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([880.0, 580.0])
            .with_min_inner_size([640.0, 400.0])
            .with_title("ample-chat"),
        ..Default::default()
    };

    eframe::run_native(
        "ample-chat",
        options,
        Box::new(move |_cc| Ok(Box::new(GuiApp::new(rt_handle)))),
    )
}
