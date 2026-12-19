use crate::app::{ActiveTab, BudgetApp};
use eframe::egui;

pub fn render(app: &mut BudgetApp, ui: &mut egui::Ui, nav_width: f32) {
    let compact = nav_width < 160.0;
    let btn_width = (nav_width - 20.0).max(110.0);

    ui.add_space(16.0);
    ui.vertical_centered(|ui| {
        ui.label(
            egui::RichText::new("Budget")
                .size(if compact { 19.0 } else { 22.0 })
                .strong()
                .color(egui::Color32::from_rgb(100, 200, 130)),
        );
        ui.label(
            egui::RichText::new("Tracker")
                .size(13.0)
                .color(egui::Color32::GRAY),
        );
    });
    ui.add_space(20.0);
    ui.separator();
    ui.add_space(10.0);

    let tabs = [
        (ActiveTab::Dashboard, "Home", "Home"),
        (ActiveTab::Transactions, "Transactions", "Transactions"),
        (
            ActiveTab::Categories,
            "Categories & Budgets",
            "Categories",
        ),
        (ActiveTab::Reports, "Annual Reports", "Reports"),
    ];

    for (tab, full_label, short_label) in tabs {
        let selected = app.active_tab == tab;
        let label = if compact { short_label } else { full_label };
        let visible_cards = app.layouts.get(tab.section_id()).visible_cards().len();
        let total_cards = app.layouts.get(tab.section_id()).cards.len();

        let text = egui::RichText::new(label).size(if compact { 13.0 } else { 14.0 });

        let btn = if selected {
            egui::Button::new(text.strong().color(egui::Color32::WHITE))
                .fill(egui::Color32::from_rgb(60, 130, 90))
                .min_size(egui::vec2(btn_width, 36.0))
        } else {
            egui::Button::new(text.color(egui::Color32::LIGHT_GRAY))
                .fill(egui::Color32::TRANSPARENT)
                .min_size(egui::vec2(btn_width, 36.0))
        };

        if ui
            .add(btn)
            .on_hover_text(format!(
                "{} ({}/{} cards visible)",
                full_label, visible_cards, total_cards
            ))
            .clicked()
        {
            app.active_tab = tab;
        }
        ui.add_space(4.0);
    }

    // Bottom status: active period + SQLite engine status
    ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
        ui.add_space(10.0);
        let db_tip = app
            .engine
            .db_path()
            .map(|p| format!("SQLite WAL: {}", p.display()))
            .unwrap_or_else(|| "SQLite in-memory session".to_string());
        ui.label(
            egui::RichText::new(format!("SQLite · rev {}", app.engine.data_version()))
                .size(10.5)
                .color(egui::Color32::from_gray(110)),
        )
        .on_hover_text(db_tip);

        ui.label(
            egui::RichText::new(format!(
                "Viewing: {:02}/{}",
                app.filter_month, app.filter_year
            ))
            .size(11.0)
            .color(egui::Color32::from_gray(140)),
        );
        ui.add_space(4.0);
        ui.separator();
    });
}
