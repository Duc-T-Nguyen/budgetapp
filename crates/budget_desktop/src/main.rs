mod app;
mod layout;
mod ui;

use app::BudgetApp;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Budget Tracker App")
            .with_inner_size([1160.0, 740.0])
            .with_min_inner_size([540.0, 480.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Budget tracker",
        options,
        Box::new(|cc| Box::new(BudgetApp::new(cc))),
    )
}
