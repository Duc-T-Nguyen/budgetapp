use crate::app::BudgetApp;
use crate::data::TransactionType;
use eframe::egui;

pub fn render(app: &mut BudgetApp, ui: &mut egui::Ui) {
    ui.add_space(8.0);
    ui.label(egui::RichText::new("Add Transaction").size(18.0).strong());
    ui.add_space(10.0);

    egui::Frame::none()
        .fill(egui::Color32::from_gray(32))
        .rounding(egui::Rounding::same(8.0))
        .inner_margin(egui::Margin::same(14.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("Type:");
                ui.radio_value(&mut app.form_type, TransactionType::Expense, "Expense");
                ui.radio_value(&mut app.form_type, TransactionType::Income, "Income");
            });

            ui.add_space(8.0);

            egui::Grid::new("tx_form")
                .num_columns(2)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    ui.label("Amount ($):");
                    ui.add(
                        egui::TextEdit::singleline(&mut app.form_amount)
                            .hint_text("0.00")
                            .desired_width(140.0),
                    );
                    ui.end_row();

                    ui.label("Description:");
                    ui.add(
                        egui::TextEdit::singleline(&mut app.form_description)
                            .hint_text("e.g. Grocery run")
                            .desired_width(300.0),
                    );
                    ui.end_row();

                    ui.label("Category:");
                    egui::ComboBox::from_id_source("cat_select")
                        .selected_text(&app.form_category)
                        .width(200.0)
                        .show_ui(ui, |ui| {
                            let cats: Vec<String> = app
                                .data
                                .categories
                                .iter()
                                .map(|c| c.name.clone())
                                .collect();
                            for cat in cats {
                                ui.selectable_value(
                                    &mut app.form_category,
                                    cat.clone(),
                                    &cat,
                                );
                            }
                        });
                    ui.end_row();

                    ui.label("Date:");
                    ui.add(
                        egui::TextEdit::singleline(&mut app.form_date)
                            .hint_text("YYYY-MM-DD")
                            .desired_width(140.0),
                    );
                    ui.end_row();
                });

            ui.add_space(8.0);

            if ui
                .add(
                    egui::Button::new(
                        egui::RichText::new("  Add Transaction  ").size(14.0).strong(),
                    )
                    .fill(egui::Color32::from_rgb(60, 130, 90)),
                )
                .clicked()
            {
                app.submit_transaction();
            }

            if let Some(err) = &app.form_error.clone() {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(err).color(egui::Color32::from_rgb(220, 80, 80)));
            }
            if let Some(msg) = &app.form_success.clone() {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(msg).color(egui::Color32::from_rgb(80, 200, 120)));
            }
        });

    ui.add_space(16.0);
    ui.separator();
    ui.add_space(8.0);

    ui.label(egui::RichText::new("All Transactions").size(16.0).strong());
    ui.add_space(6.0);

    if app.data.transactions.is_empty() {
        ui.label(egui::RichText::new("No transactions yet. Add one above!").color(egui::Color32::GRAY));
        return;
    }

    // Table header
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Date").size(12.0).strong().color(egui::Color32::GRAY));
        ui.add_space(32.0);
        ui.label(egui::RichText::new("Type").size(12.0).strong().color(egui::Color32::GRAY));
        ui.add_space(28.0);
        ui.label(egui::RichText::new("Description").size(12.0).strong().color(egui::Color32::GRAY));
        ui.add_space(130.0);
        ui.label(egui::RichText::new("Category").size(12.0).strong().color(egui::Color32::GRAY));
        ui.add_space(60.0);
        ui.label(egui::RichText::new("Amount").size(12.0).strong().color(egui::Color32::GRAY));
    });
    ui.separator();

    let mut to_delete: Option<String> = None;

    egui::ScrollArea::vertical().show(ui, |ui| {
        for tx in &app.data.transactions {
            ui.horizontal(|ui| {
                let (sign, color) = match tx.transaction_type {
                    TransactionType::Income => ("+", egui::Color32::from_rgb(80, 200, 120)),
                    TransactionType::Expense => ("-", egui::Color32::from_rgb(220, 80, 80)),
                };

                ui.label(
                    egui::RichText::new(tx.date.format("%Y-%m-%d").to_string())
                        .size(12.0)
                        .color(egui::Color32::GRAY),
                );

                let type_text = match tx.transaction_type {
                    TransactionType::Income => {
                        egui::RichText::new("Income").color(egui::Color32::from_rgb(80, 200, 120))
                    }
                    TransactionType::Expense => {
                        egui::RichText::new("Expense").color(egui::Color32::from_rgb(220, 80, 80))
                    }
                };
                ui.label(type_text.size(12.0));
                ui.label(egui::RichText::new(&tx.description).size(13.0));
                ui.label(
                    egui::RichText::new(&tx.category)
                        .size(12.0)
                        .color(egui::Color32::GRAY),
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(egui::RichText::new("🗑").size(12.0))
                                .fill(egui::Color32::from_gray(50))
                                .min_size(egui::vec2(24.0, 20.0)),
                        )
                        .clicked()
                    {
                        to_delete = Some(tx.id.clone());
                    }

                    ui.label(
                        egui::RichText::new(format!("{}{:.2}", sign, tx.amount))
                            .size(13.0)
                            .color(color)
                            .strong(),
                    );
                });
            });
            ui.separator();
        }
    });

    if let Some(id) = to_delete {
        app.delete_transaction(&id);
    }
}