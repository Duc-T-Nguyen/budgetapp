mod app;
mod data;
mod ui;

use app::BudgetApp;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_title("Budget Tracker App")
                .with_inner_size([1100.0, 700.0])
                .with_min_inner_size([800.0, 500.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Budget tracker",
        options,
        Box::new(|cc| Box::new(BudgetApp::new(cc))),
    )
    
}