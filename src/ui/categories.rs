use crate::app::BudgetApp;
use eframe::egui;

pub fn render(app: &mut BudgetApp, ui: &mut egui::Ui) {
    ui.add_space(8.0);
    ui.label(egui::RichText::new("Manage Categories").size(18.0).strong());
    ui.add_space(10.0);
    egui::Frame::none()
        .fill(egui::Color32::from_gray(32))
        .rounding(egui::Rounding::same(8.0))
        .inner_margin(egui::Margin::same(14.0))
        .show(ui, |ui| {
            ui.label(egui::RichText::new("Add New Category").size(14.0).strong());
            ui.add_space(8.0);
            egui::Grid::new("cat_form")
                .num_columns(2)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    ui.label("Name:");
                    ui.add(
                        egui::TextEdit::singleline(&mut app.cat_name)
                            .hint_text("e.g. Subscriptions")
                            .desired_width(200.0),
                    );
                    ui.end_row();

                    ui.label("Budget Limit ($):");
                    ui.add(
                        egui::TextEdit::singleline(&mut app.cat_limit)
                            .hint_text("optional, e.g. 150")
                            .desired_width(200.0),
                    );
                    ui.end_row();
                });

            ui.add_space(8.0);
            if ui
                .add(
                    egui::Button::new(egui::RichText::new("  Add Category  ").size(14.0).strong())
                        .fill(egui::Color32::from_rgb(60, 130, 90)),
                )
                .clicked()
            {
                app.add_category();
            }

            if let Some(err) = &app.cat_error.clone() {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(err).color(egui::Color32::from_rgb(220, 80, 80)));
            }
        });
    ui.add_space(16.0);
    ui.separator();
    ui.add_space(8.0);
    ui.label(egui::RichText::new("All Categories").size(16.0).strong());
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("Category Name")
                .size(12.0)
                .strong()
                .color(egui::Color32::GRAY),
        );
        ui.add_space(130.0);
        ui.label(
            egui::RichText::new("Budget Limit")
                .size(12.0)
                .strong()
                .color(egui::Color32::GRAY),
        );
        ui.add_space(60.0);
        ui.label(
            egui::RichText::new("Actions")
                .size(12.0)
                .strong()
                .color(egui::Color32::GRAY),
        );
    });
    ui.separator();

    let mut to_remove: Option<String> = None;

    egui::ScrollArea::vertical().show(ui, |ui| {
        let cats: Vec<crate::data::Category> = app.data.categories.clone();
        for cat in &cats {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(&cat.name).size(13.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(egui::RichText::new("Delete").size(12.0))
                                .fill(egui::Color32::from_rgb(160, 50, 50))
                                .min_size(egui::vec2(56.0, 22.0)),
                        )
                        .clicked()
                    {
                        to_remove = Some(cat.name.clone());
                    }
                    match cat.budget_limit {
                        Some(limit) => ui.label(
                            egui::RichText::new(format!("${:.0} / month", limit))
                                .size(13.0)
                                .color(egui::Color32::from_rgb(230, 160, 40)),
                        ),
                        None => ui.label(
                            egui::RichText::new("No limit")
                                .size(12.0)
                                .color(egui::Color32::GRAY),
                        ),
                    };
                });
            });
            ui.separator();
        }
    });
    if let Some(name) = to_remove {
        app.data.categories.retain(|c| c.name != name);
        app.data.save();
    }
}