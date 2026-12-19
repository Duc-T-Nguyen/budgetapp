mod categories;
mod dashboard;
mod nav;
mod reports;
mod transactions;

use crate::app::{ActiveTab, BudgetApp};
use eframe::egui;

pub fn render(app: &mut BudgetApp, ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals.window_rounding = egui::Rounding::same(8.0);
    style.visuals.widgets.noninteractive.rounding = egui::Rounding::same(5.0);
    style.visuals.widgets.inactive.rounding = egui::Rounding::same(5.0);
    style.visuals.widgets.active.rounding = egui::Rounding::same(5.0);
    style.visuals.widgets.hovered.rounding = egui::Rounding::same(5.0);
    ctx.set_style(style);

    let window_width = ctx.screen_rect().width();
    let nav_width = if window_width < 700.0 { 142.0 } else { 184.0 };

    egui::SidePanel::left("nav_panel")
        .exact_width(nav_width)
        .resizable(false)
        .show(ctx, |ui| {
            nav::render(app, ui, nav_width);
        });

    egui::CentralPanel::default().show(ctx, |ui| match app.active_tab {
        ActiveTab::Dashboard => dashboard::render(app, ui),
        ActiveTab::Transactions => transactions::render(app, ui),
        ActiveTab::Categories => categories::render(app, ui),
        ActiveTab::Reports => reports::render(app, ui),
    });
}
