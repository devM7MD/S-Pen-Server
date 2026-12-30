//! SPenServer Desktop — One UI themed control panel for S-Pen-Server.
//!
//! Layout mirrors the One UI design system:
//! - Focus blocks (rounded cards on surface color) for all content groups
//! - Samsung Blue `#0381FE` primary accent
//! - 18px button radius, 16px card radius, 26px dialog radius
//! - System + manual theme toggle (independently tuned light/dark tokens)

mod app;
mod config;
mod process;
mod theme;

use app::SpenApp;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([420.0, 720.0])
            .with_min_inner_size([360.0, 560.0])
            .with_title("SPenServer Desktop"),
        ..Default::default()
    };

    eframe::run_native(
        "SPenServer Desktop",
        options,
        Box::new(|cc| Ok(Box::new(SpenApp::new(cc)))),
    )
}