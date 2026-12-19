use crate::app::BudgetApp;
use crate::layout::{CardId, CardRenderContext, SectionId};
use budget_core::TransactionType;
use eframe::egui;

pub fn render(app: &mut BudgetApp, ui: &mut egui::Ui) {
    ui.add_space(4.0);
    app.render_section_layout(ui, SectionId::Transactions, |app, ui, ctx| match ctx.card_id {
        CardId::TransactionsAddForm => render_add_form(app, ui, ctx),
        CardId::TransactionsFilterSummary => render_filter_summary(app, ui, ctx),
        CardId::TransactionsLedger => render_ledger(app, ui, ctx),
        _ => {}
    });
}

fn render_add_form(app: &mut BudgetApp, ui: &mut egui::Ui, ctx: CardRenderContext) {
    let field_width = (ctx.inner_width - 115.0).clamp(120.0, 280.0);

    ui.horizontal(|ui| {
        ui.label("Type:");
        ui.radio_value(&mut app.form_type, TransactionType::Expense, "Expense");
        ui.radio_value(&mut app.form_type, TransactionType::Income, "Income");
    });

    ui.add_space(8.0);

    let selected_cat_name = app
        .engine
        .category_by_id(&app.form_category_id)
        .map(|c| c.name.clone())
        .unwrap_or_else(|| "Select category".to_string());
    let categories: Vec<(String, String)> = app
        .engine
        .categories()
        .iter()
        .map(|c| (c.id.clone(), c.name.clone()))
        .collect();

    egui::Grid::new(("tx_form", ctx.is_drag_preview))
        .num_columns(2)
        .spacing([10.0, 8.0])
        .show(ui, |ui| {
            ui.label("Amount ($):");
            ui.add(
                egui::TextEdit::singleline(&mut app.form_amount)
                    .hint_text("0.00")
                    .desired_width(field_width.min(160.0)),
            );
            ui.end_row();

            ui.label("Description:");
            ui.add(
                egui::TextEdit::singleline(&mut app.form_description)
                    .hint_text("e.g. Grocery run")
                    .desired_width(field_width),
            );
            ui.end_row();

            ui.label("Category:");
            egui::ComboBox::from_id_source(("cat_select", ctx.is_drag_preview))
                .selected_text(&selected_cat_name)
                .width(field_width.min(220.0))
                .show_ui(ui, |ui| {
                    for (cat_id, cat_name) in &categories {
                        ui.selectable_value(&mut app.form_category_id, cat_id.clone(), cat_name);
                    }
                });
            ui.end_row();

            ui.label("Date:");
            ui.add(
                egui::TextEdit::singleline(&mut app.form_date)
                    .hint_text("YYYY-MM-DD")
                    .desired_width(field_width.min(160.0)),
            );
            ui.end_row();
        });

    ui.add_space(10.0);

    if ui
        .add(
            egui::Button::new(
                egui::RichText::new("  Add Transaction  ")
                    .size(13.5)
                    .strong(),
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
}

fn render_filter_summary(app: &mut BudgetApp, ui: &mut egui::Ui, ctx: CardRenderContext) {
    ui.horizontal(|ui| {
        ui.label("Search:");
        let search_w = (ctx.inner_width - 115.0).max(90.0);
        ui.add(
            egui::TextEdit::singleline(&mut app.tx_search)
                .hint_text("description or category")
                .desired_width(search_w),
        );
        if !app.tx_search.is_empty() && ui.small_button("Clear").clicked() {
            app.tx_search.clear();
        }
    });

    ui.add_space(8.0);

    ui.horizontal_wrapped(|ui| {
        ui.label("Show:");
        let mut type_pill = |label: &str, value: Option<TransactionType>| {
            let selected = app.tx_type_filter == value;
            let btn = egui::Button::new(egui::RichText::new(label).size(12.0).color(
                if selected {
                    egui::Color32::WHITE
                } else {
                    egui::Color32::from_gray(190)
                },
            ))
            .fill(if selected {
                egui::Color32::from_rgb(60, 130, 90)
            } else {
                egui::Color32::from_gray(46)
            })
            .min_size(egui::vec2(58.0, 22.0));
            if ui.add(btn).clicked() {
                app.tx_type_filter = value;
            }
        };
        type_pill("All", None);
        type_pill("Income", Some(TransactionType::Income));
        type_pill("Expense", Some(TransactionType::Expense));
    });

    ui.add_space(12.0);
    ui.separator();
    ui.add_space(8.0);

    let filtered = app
        .engine
        .filter_transactions(&app.tx_search, app.tx_type_filter);

    ui.horizontal_wrapped(|ui| {
        stat_chip(
            ui,
            "Matching",
            filtered.items.len().to_string(),
            egui::Color32::from_gray(225),
        );
        stat_chip(
            ui,
            "Income",
            filtered.total_income.format_dollars(),
            egui::Color32::from_rgb(80, 200, 120),
        );
        stat_chip(
            ui,
            "Expenses",
            filtered.total_expenses.format_dollars(),
            egui::Color32::from_rgb(220, 85, 85),
        );
        stat_chip(
            ui,
            "Net",
            filtered.net.format_dollars(),
            if !filtered.net.is_negative() {
                egui::Color32::from_rgb(80, 180, 220)
            } else {
                egui::Color32::from_rgb(220, 120, 50)
            },
        );
    });
}

fn render_ledger(app: &mut BudgetApp, ui: &mut egui::Ui, ctx: CardRenderContext) {
    let filtered = app
        .engine
        .filter_transactions(&app.tx_search, app.tx_type_filter);

    if filtered.items.is_empty() {
        let msg = if app.engine.transactions().is_empty() {
            "No transactions yet. Add one in the Add Transaction card!"
        } else {
            "No transactions match the current filter."
        };
        ui.label(egui::RichText::new(msg).color(egui::Color32::GRAY));
        return;
    }

    let compact = ctx.inner_width < 520.0;
    let available_categories: Vec<(String, String)> = app
        .engine
        .categories()
        .iter()
        .map(|c| (c.id.clone(), c.name.clone()))
        .collect();

    if !compact {
        let date_w = 84.0;
        let type_w = 60.0;
        let cat_w = 132.0;
        let right_w = 110.0;
        let desc_w = (ctx.inner_width - date_w - type_w - cat_w - right_w - 32.0).max(75.0);

        ui.horizontal(|ui| {
            ui.add_sized(
                [date_w, 16.0],
                egui::Label::new(
                    egui::RichText::new("Date")
                        .size(11.5)
                        .strong()
                        .color(egui::Color32::GRAY),
                ),
            );
            ui.add_sized(
                [type_w, 16.0],
                egui::Label::new(
                    egui::RichText::new("Type")
                        .size(11.5)
                        .strong()
                        .color(egui::Color32::GRAY),
                ),
            );
            ui.add_sized(
                [desc_w, 16.0],
                egui::Label::new(
                    egui::RichText::new("Description")
                        .size(11.5)
                        .strong()
                        .color(egui::Color32::GRAY),
                ),
            );
            ui.add_sized(
                [cat_w, 16.0],
                egui::Label::new(
                    egui::RichText::new("Category")
                        .size(11.5)
                        .strong()
                        .color(egui::Color32::GRAY),
                ),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new("Amount")
                        .size(11.5)
                        .strong()
                        .color(egui::Color32::GRAY),
                );
            });
        });
        ui.separator();
    }

    let mut to_delete: Option<String> = None;
    let mut category_change: Option<(String, String)> = None;
    let max_rows_height = if ctx.is_drag_preview { 180.0 } else { 360.0 };

    egui::ScrollArea::vertical()
        .id_source(("tx_ledger_rows", ctx.is_drag_preview))
        .max_height(max_rows_height)
        .show(ui, |ui| {
            for (idx, tx) in filtered.items.iter().enumerate() {
                let color = match tx.transaction_type {
                    TransactionType::Income => egui::Color32::from_rgb(80, 200, 120),
                    TransactionType::Expense => egui::Color32::from_rgb(220, 80, 80),
                };

                if compact {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(&tx.description).size(13.0).strong());
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(tx.date.format("%Y-%m-%d").to_string())
                                        .size(11.0)
                                        .color(egui::Color32::GRAY),
                                );
                                if ctx.is_drag_preview || available_categories.is_empty() {
                                    ui.label(
                                        egui::RichText::new(&tx.category_name)
                                            .size(11.0)
                                            .color(egui::Color32::GRAY),
                                    );
                                } else {
                                    let mut selected_id = tx.category_id.clone();
                                    egui::ComboBox::from_id_source(("tx_cat_compact", &tx.id))
                                        .selected_text(
                                            egui::RichText::new(&tx.category_name).size(11.0),
                                        )
                                        .width(116.0)
                                        .show_ui(ui, |ui| {
                                            for (cat_id, cat_name) in &available_categories {
                                                if ui
                                                    .selectable_value(
                                                        &mut selected_id,
                                                        cat_id.clone(),
                                                        cat_name,
                                                    )
                                                    .clicked()
                                                {
                                                    category_change =
                                                        Some((tx.id.clone(), cat_id.clone()));
                                                }
                                            }
                                        });
                                }
                            });
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(egui::RichText::new("×").size(12.0))
                                        .fill(egui::Color32::from_gray(50))
                                        .min_size(egui::vec2(22.0, 20.0)),
                                )
                                .on_hover_text("Delete transaction")
                                .clicked()
                            {
                                to_delete = Some(tx.id.clone());
                            }
                            ui.label(
                                egui::RichText::new(tx.amount.format_signed(tx.transaction_type))
                                    .size(13.0)
                                    .color(color)
                                    .strong(),
                            );
                        });
                    });
                } else {
                    let date_w = 84.0;
                    let type_w = 60.0;
                    let cat_w = 132.0;
                    let right_w = 110.0;
                    let desc_w =
                        (ctx.inner_width - date_w - type_w - cat_w - right_w - 40.0).max(70.0);

                    ui.horizontal(|ui| {
                        ui.add_sized(
                            [date_w, 22.0],
                            egui::Label::new(
                                egui::RichText::new(tx.date.format("%Y-%m-%d").to_string())
                                    .size(12.0)
                                    .color(egui::Color32::GRAY),
                            ),
                        );

                        let type_text = match tx.transaction_type {
                            TransactionType::Income => egui::RichText::new("Income")
                                .color(egui::Color32::from_rgb(80, 200, 120)),
                            TransactionType::Expense => egui::RichText::new("Expense")
                                .color(egui::Color32::from_rgb(220, 80, 80)),
                        };
                        ui.add_sized([type_w, 22.0], egui::Label::new(type_text.size(12.0)));

                        ui.add_sized(
                            [desc_w, 22.0],
                            egui::Label::new(egui::RichText::new(&tx.description).size(13.0))
                                .truncate(true),
                        );

                        if ctx.is_drag_preview || available_categories.is_empty() {
                            ui.add_sized(
                                [cat_w, 22.0],
                                egui::Label::new(
                                    egui::RichText::new(&tx.category_name)
                                        .size(12.0)
                                        .color(egui::Color32::GRAY),
                                )
                                .truncate(true),
                            );
                        } else {
                            let mut selected_id = tx.category_id.clone();
                            egui::ComboBox::from_id_source(("tx_cat_inline", &tx.id))
                                .selected_text(egui::RichText::new(&tx.category_name).size(12.0))
                                .width(cat_w - 8.0)
                                .show_ui(ui, |ui| {
                                    for (cat_id, cat_name) in &available_categories {
                                        if ui
                                            .selectable_value(
                                                &mut selected_id,
                                                cat_id.clone(),
                                                cat_name,
                                            )
                                            .clicked()
                                        {
                                            category_change =
                                                Some((tx.id.clone(), cat_id.clone()));
                                        }
                                    }
                                });
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(egui::RichText::new("×").size(12.0))
                                        .fill(egui::Color32::from_gray(50))
                                        .min_size(egui::vec2(24.0, 20.0)),
                                )
                                .on_hover_text("Delete transaction")
                                .clicked()
                            {
                                to_delete = Some(tx.id.clone());
                            }

                            ui.label(
                                egui::RichText::new(tx.amount.format_signed(tx.transaction_type))
                                    .size(13.0)
                                    .color(color)
                                    .strong(),
                            );
                        });
                    });
                }

                if idx + 1 < filtered.items.len() {
                    ui.separator();
                }
            }
        });

    if let Some((tx_id, new_cat_id)) = category_change {
        app.reassign_transaction_category(&tx_id, &new_cat_id);
    }
    if let Some(id) = to_delete {
        app.delete_transaction(&id);
    }
}

fn stat_chip(ui: &mut egui::Ui, label: &str, value: String, color: egui::Color32) {
    egui::Frame::none()
        .fill(egui::Color32::from_rgb(24, 27, 32))
        .rounding(egui::Rounding::same(6.0))
        .inner_margin(egui::Margin::symmetric(10.0, 6.0))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new(label)
                        .size(10.5)
                        .color(egui::Color32::GRAY),
                );
                ui.label(egui::RichText::new(value).size(15.0).strong().color(color));
            });
        });
}
