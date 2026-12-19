use crate::app::BudgetApp;
use crate::layout::{CardId, CardRenderContext, SectionId};
use budget_core::{Category, Money, MonthSummary};
use eframe::egui;

pub fn render(app: &mut BudgetApp, ui: &mut egui::Ui) {
    ui.add_space(4.0);
    let summary = app
        .engine
        .month_summary(app.filter_year, app.filter_month)
        .clone();

    app.render_section_layout(ui, SectionId::Categories, |app, ui, ctx| match ctx.card_id {
        CardId::CategoriesAddForm => render_add_category_form(app, ui, ctx),
        CardId::CategoriesBudgetOverview => render_budget_overview(app, &summary, ui, ctx),
        CardId::CategoriesList => render_category_list(app, &summary, ui, ctx),
        _ => {}
    });
}

fn render_add_category_form(app: &mut BudgetApp, ui: &mut egui::Ui, ctx: CardRenderContext) {
    let field_w = (ctx.inner_width - 130.0).clamp(110.0, 240.0);

    egui::Grid::new(("cat_form", ctx.is_drag_preview))
        .num_columns(2)
        .spacing([10.0, 8.0])
        .show(ui, |ui| {
            ui.label("Name:");
            ui.add(
                egui::TextEdit::singleline(&mut app.cat_name)
                    .hint_text("e.g. Subscriptions")
                    .desired_width(field_w),
            );
            ui.end_row();

            ui.label("Budget Limit ($):");
            ui.add(
                egui::TextEdit::singleline(&mut app.cat_limit)
                    .hint_text("optional, e.g. 150")
                    .desired_width(field_w),
            );
            ui.end_row();
        });

    ui.add_space(10.0);
    if ui
        .add(
            egui::Button::new(egui::RichText::new("  Add Category  ").size(13.5).strong())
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
    if let Some(notice) = &app.cat_notice.clone() {
        ui.add_space(4.0);
        ui.label(egui::RichText::new(notice).color(egui::Color32::from_rgb(120, 195, 225)));
    }
}

fn render_budget_overview(
    app: &BudgetApp,
    summary: &MonthSummary,
    ui: &mut egui::Ui,
    ctx: CardRenderContext,
) {
    ui.horizontal_wrapped(|ui| {
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new("Total Monthly Budget")
                    .size(11.5)
                    .color(egui::Color32::GRAY),
            );
            ui.label(
                egui::RichText::new(summary.total_budget_limit.format_whole_dollars())
                    .size(24.0)
                    .strong()
                    .color(egui::Color32::from_rgb(230, 165, 60)),
            );
        });
        ui.add_space(20.0);
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new(format!("Spent ({:02}/{})", summary.month, summary.year))
                    .size(11.5)
                    .color(egui::Color32::GRAY),
            );
            ui.label(
                egui::RichText::new(summary.expenses.format_dollars())
                    .size(24.0)
                    .strong()
                    .color(egui::Color32::from_rgb(220, 85, 85)),
            );
        });
    });

    ui.add_space(8.0);

    let ratio = summary.expenses.ratio_of(summary.total_budget_limit) as f32;
    let bar_col = if ratio > 1.0 {
        egui::Color32::from_rgb(220, 70, 70)
    } else if ratio > 0.8 {
        egui::Color32::from_rgb(230, 160, 40)
    } else {
        egui::Color32::from_rgb(80, 195, 120)
    };

    let bar_w = ctx.inner_width.max(80.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(bar_w, 12.0), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, 4.0, egui::Color32::from_gray(48));
    ui.painter().rect_filled(
        egui::Rect::from_min_size(
            rect.min,
            egui::vec2(rect.width() * ratio.clamp(0.0, 1.0), rect.height()),
        ),
        4.0,
        bar_col,
    );

    ui.add_space(6.0);
    ui.label(
        egui::RichText::new(format!(
            "{} of {} categories have monthly limits ({:.0}% utilized)",
            summary.budgeted_category_count,
            app.engine.categories().len(),
            ratio * 100.0
        ))
        .size(11.5)
        .color(egui::Color32::GRAY),
    );
}

fn render_category_list(
    app: &mut BudgetApp,
    summary: &MonthSummary,
    ui: &mut egui::Ui,
    ctx: CardRenderContext,
) {
    let compact = ctx.inner_width < 460.0;

    if !compact {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Category Name")
                    .size(11.5)
                    .strong()
                    .color(egui::Color32::GRAY),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new("Actions")
                        .size(11.5)
                        .strong()
                        .color(egui::Color32::GRAY),
                );
                ui.add_space(74.0);
                ui.label(
                    egui::RichText::new("Budget Limit / Month Spent")
                        .size(11.5)
                        .strong()
                        .color(egui::Color32::GRAY),
                );
            });
        });
        ui.separator();
    }

    let mut to_remove: Option<String> = None;
    let mut start_edit: Option<String> = None;
    let mut save_edit: Option<String> = None;
    let mut clear_limit: Option<String> = None;
    let mut cancel_edit = false;

    let cats: Vec<Category> = app.engine.categories().to_vec();
    let max_h = if ctx.is_drag_preview { 180.0 } else { 360.0 };

    egui::ScrollArea::vertical()
        .id_source(("cat_list_rows", ctx.is_drag_preview))
        .max_height(max_h)
        .show(ui, |ui| {
            for (idx, cat) in cats.iter().enumerate() {
                let spent = summary
                    .spent_by_category_id
                    .get(&cat.id)
                    .copied()
                    .unwrap_or(Money::ZERO);
                let is_editing = !ctx.is_drag_preview
                    && app.editing_cat_limit_id.as_deref() == Some(cat.id.as_str());

                if is_editing {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new(&cat.name).size(13.0).strong());
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new("Limit ($):")
                                .size(12.0)
                                .color(egui::Color32::GRAY),
                        );
                        let edit_resp = ui.add(
                            egui::TextEdit::singleline(&mut app.editing_cat_limit_input)
                                .hint_text("blank = no limit")
                                .desired_width(if compact { 88.0 } else { 110.0 }),
                        );
                        if edit_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            save_edit = Some(cat.id.clone());
                        }
                        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            cancel_edit = true;
                        }

                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("Save").size(11.5).strong(),
                                )
                                .fill(egui::Color32::from_rgb(60, 130, 90))
                                .min_size(egui::vec2(44.0, 22.0)),
                            )
                            .clicked()
                        {
                            save_edit = Some(cat.id.clone());
                        }

                        if cat.budget_limit.is_some()
                            && ui
                                .add(
                                    egui::Button::new(egui::RichText::new("No Limit").size(11.0))
                                        .fill(egui::Color32::from_gray(55))
                                        .min_size(egui::vec2(58.0, 22.0)),
                                )
                                .on_hover_text("Remove monthly limit for this category")
                                .clicked()
                        {
                            clear_limit = Some(cat.id.clone());
                        }

                        if ui
                            .add(
                                egui::Button::new(egui::RichText::new("Cancel").size(11.0))
                                    .fill(egui::Color32::from_gray(46))
                                    .min_size(egui::vec2(48.0, 22.0)),
                            )
                            .clicked()
                        {
                            cancel_edit = true;
                        }
                    });

                    if let Some(err) = &app.cat_edit_error {
                        ui.add_space(2.0);
                        ui.label(
                            egui::RichText::new(err)
                                .size(11.5)
                                .color(egui::Color32::from_rgb(220, 80, 80)),
                        );
                    }
                } else {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(&cat.name).size(13.0).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(egui::RichText::new("Delete").size(11.5))
                                        .fill(egui::Color32::from_rgb(160, 50, 50))
                                        .min_size(egui::vec2(52.0, 22.0)),
                                )
                                .clicked()
                            {
                                to_remove = Some(cat.id.clone());
                            }

                            let edit_label = if compact { "Limit" } else { "Edit Limit" };
                            if ui
                                .add(
                                    egui::Button::new(egui::RichText::new(edit_label).size(11.5))
                                        .fill(egui::Color32::from_gray(54))
                                        .min_size(egui::vec2(
                                            if compact { 42.0 } else { 66.0 },
                                            22.0,
                                        )),
                                )
                                .on_hover_text("Change or remove monthly budget limit")
                                .clicked()
                            {
                                start_edit = Some(cat.id.clone());
                            }

                            ui.add_space(6.0);
                            match cat.budget_limit {
                                Some(limit) => {
                                    let col = if spent > limit {
                                        egui::Color32::from_rgb(225, 85, 85)
                                    } else {
                                        egui::Color32::from_rgb(230, 165, 50)
                                    };
                                    let label = if compact {
                                        format!(
                                            "{}/{}",
                                            spent.format_whole_dollars(),
                                            limit.format_whole_dollars()
                                        )
                                    } else {
                                        format!(
                                            "{} spent / {} limit",
                                            spent.format_whole_dollars(),
                                            limit.format_whole_dollars()
                                        )
                                    };
                                    ui.label(egui::RichText::new(label).size(12.5).color(col));
                                }
                                None => {
                                    ui.label(
                                        egui::RichText::new(if spent.is_positive() {
                                            format!(
                                                "{} spent · No limit",
                                                spent.format_whole_dollars()
                                            )
                                        } else {
                                            "No limit".to_string()
                                        })
                                        .size(12.0)
                                        .color(egui::Color32::GRAY),
                                    );
                                }
                            }
                        });
                    });
                }

                if idx + 1 < cats.len() {
                    ui.separator();
                }
            }
        });

    if let Some(id) = start_edit {
        app.start_edit_category_limit(&id);
    }
    if let Some(id) = save_edit {
        app.save_edited_category_limit(&id);
    }
    if let Some(id) = clear_limit {
        app.clear_category_limit(&id);
    }
    if cancel_edit {
        app.cancel_edit_category_limit();
    }
    if let Some(id) = to_remove {
        app.delete_category(&id);
    }
}
