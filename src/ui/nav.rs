use crate::app::{ActiveTab, BudgetApp};
use eframe::egui;

pub fn render(app: &mut BudgetApp, ui: &mut egui::Ui) {
    ui.add_space(16.0);
    ui.vertical_centered(|ui| {
        ui.label(
            egui::RichText::new("Budget")
                .size(22.0)
                .strong()
                .color(egui::Color32::from_rgb(100, 200, 130)),
        );
        ui.label(
            egui::RichText::new("Tracker")
                .size(14.0)
                .color(egui::Color32::GRAY),
        );
    });
    ui.add_space(24.0);
    ui.separator();
    ui.add_space(12.0);
    // Nav Buttons 
    let tabs = [
        (ActiveTab::Dashboard, "Home"),
        (ActiveTab::Transactions, "Transactions"),
        (ActiveTab::Categories, "Categories & Budgets"),
        (ActiveTab::Reports, "Annual Reports"),
    ];

    for (tab, label) in &tabs {
        let selected = &app.active_tab == tab;
        let text = egui::RichText::new(*label).size(14.5);

        let btn = if selected {
            egui::Button::new(text.strong().color(egui::Color32::WHITE))
                .fill(egui::Color32::from_rgb(60, 130, 90))
                .min_size(egui::vec2(160.0, 36.0))
        } else {
            egui::Button::new(text.color(egui::Color32::LIGHT_GRAY))
                .fill(egui::Color32::TRANSPARENT)
                .min_size(egui::vec2(160.0, 36.0))
        };

        if ui.add(btn).clicked() {
            app.active_tab = tab.clone();
        }
        ui.add_space(4.0);
    }

    // Bottom:current filter month display
    ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
        ui.add_space(12.0);
        ui.separator();
        ui.label(
            egui::RichText::new(format!(
                "Viewing: {}/{}",
                app.filter_month, app.filter_year
            ))
            .size(11.0)
            .color(egui::Color32::DARK_GRAY),
        );
        ui.add_space(4.0);
    });
}