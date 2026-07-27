mod dashboard;
mod transactions;
mod categories;
mod reports;
mod nav;

use crate::app::{ActiveTab, BudgetApp};
use eframe::egui;

pub fn render(app: &mut BudgetApp, ctx: &egui::Context) {
    // Apply a clean dark-ish theme
    let mut style = (*ctx.style()).clone();
    style.visuals.window_rounding = egui::Rounding::same(8.0);
    style.visuals.widgets.noninteractive.rounding = egui::Rounding::same(4.0);
    style.visuals.widgets.inactive.rounding = egui::Rounding::same(4.0);
    style.visuals.widgets.active.rounding = egui::Rounding::same(4.0);
    style.visuals.widgets.hovered.rounding = egui::Rounding::same(4.0);
    ctx.set_style(style);

    // Left nav panel
    egui::SidePanel::left("nav_panel")
        .exact_width(180.0)
        .resizable(false)
        .show(ctx, |ui| {
            nav::render(app, ui);
        });

    // Main content
    egui::CentralPanel::default().show(ctx, |ui| {
        match &app.active_tab {
            ActiveTab::Dashboard => dashboard::render(app, ui),
            ActiveTab::Transactions => transactions::render(app, ui),
            ActiveTab::Categories => categories::render(app, ui),
            ActiveTab::Reports => reports::render(app, ui),
        }
    });
}