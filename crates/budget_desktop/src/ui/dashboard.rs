use crate::app::BudgetApp;
use crate::layout::{CardId, CardRenderContext, SectionId};
use budget_core::{MonthSummary, TransactionType};
use eframe::egui;

pub fn render(app: &mut BudgetApp, ui: &mut egui::Ui) {
    ui.add_space(4.0);
    month_selector(app, ui);
    ui.add_space(8.0);

    // Fetch cached O(1) monthly rollup once for this frame.
    let summary = app
        .engine
        .month_summary(app.filter_year, app.filter_month)
        .clone();

    app.render_section_layout(ui, SectionId::Dashboard, |app, ui, ctx| match ctx.card_id {
        CardId::DashboardIncome => render_income_kpi(&summary, ui),
        CardId::DashboardExpenses => render_expenses_kpi(&summary, ui),
        CardId::DashboardBalance => render_balance_kpi(&summary, ui),
        CardId::DashboardSpendingByCategory => render_spending_by_category(&summary, ui, ctx),
        CardId::DashboardBudgetHealth => render_budget_health(&summary, ui, ctx),
        CardId::DashboardRecentTransactions => render_recent_transactions(app, ui, ctx),
        _ => {}
    });
}

fn month_selector(app: &mut BudgetApp, ui: &mut egui::Ui) {
    let months = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];

    egui::Frame::none()
        .fill(egui::Color32::from_rgb(28, 31, 36))
        .rounding(egui::Rounding::same(8.0))
        .inner_margin(egui::Margin::symmetric(10.0, 6.0))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("Period:").size(12.5).strong());
                for (i, name) in months.iter().enumerate() {
                    let m = i as u32 + 1;
                    let selected = app.filter_month == m;
                    let btn = egui::Button::new(egui::RichText::new(*name).size(11.5).color(
                        if selected {
                            egui::Color32::WHITE
                        } else {
                            egui::Color32::from_gray(195)
                        },
                    ))
                    .fill(if selected {
                        egui::Color32::from_rgb(60, 130, 90)
                    } else {
                        egui::Color32::from_gray(46)
                    })
                    .min_size(egui::vec2(34.0, 22.0));
                    if ui.add(btn).clicked() {
                        app.filter_month = m;
                    }
                }
                ui.add_space(10.0);
                ui.label(egui::RichText::new("Year:").size(12.5).strong());
                if ui.small_button("◀").clicked() {
                    app.filter_year -= 1;
                }
                ui.label(
                    egui::RichText::new(app.filter_year.to_string())
                        .size(13.0)
                        .strong(),
                );
                if ui.small_button("▶").clicked() {
                    app.filter_year += 1;
                }
            });
        });
}

fn render_income_kpi(summary: &MonthSummary, ui: &mut egui::Ui) {
    ui.label(
        egui::RichText::new(summary.income.format_dollars())
            .size(28.0)
            .strong()
            .color(egui::Color32::from_rgb(80, 200, 120)),
    );
    ui.add_space(2.0);
    ui.label(
        egui::RichText::new(format!(
            "{} income entr{} in {:02}/{}",
            summary.income_count,
            if summary.income_count == 1 { "y" } else { "ies" },
            summary.month,
            summary.year
        ))
        .size(11.5)
        .color(egui::Color32::GRAY),
    );
}

fn render_expenses_kpi(summary: &MonthSummary, ui: &mut egui::Ui) {
    ui.label(
        egui::RichText::new(summary.expenses.format_dollars())
            .size(28.0)
            .strong()
            .color(egui::Color32::from_rgb(220, 85, 85)),
    );
    ui.add_space(2.0);
    ui.label(
        egui::RichText::new(format!(
            "{} expense entr{} in {:02}/{}",
            summary.expense_count,
            if summary.expense_count == 1 { "y" } else { "ies" },
            summary.month,
            summary.year
        ))
        .size(11.5)
        .color(egui::Color32::GRAY),
    );
}

fn render_balance_kpi(summary: &MonthSummary, ui: &mut egui::Ui) {
    let bal_color = if !summary.balance.is_negative() {
        egui::Color32::from_rgb(80, 180, 220)
    } else {
        egui::Color32::from_rgb(220, 120, 50)
    };

    ui.label(
        egui::RichText::new(summary.balance.format_dollars())
            .size(28.0)
            .strong()
            .color(bal_color),
    );
    ui.add_space(2.0);
    let savings_text = match summary.savings_rate_pct {
        Some(rate) => format!("Savings rate: {:.0}%", rate),
        None => "No income recorded this month".to_string(),
    };
    ui.label(
        egui::RichText::new(savings_text)
            .size(11.5)
            .color(egui::Color32::GRAY),
    );
}

fn render_spending_by_category(summary: &MonthSummary, ui: &mut egui::Ui, ctx: CardRenderContext) {
    if summary.spending_by_category.is_empty() {
        ui.label(
            egui::RichText::new("No expenses recorded for this month.")
                .color(egui::Color32::GRAY),
        );
        return;
    }

    let compact = ctx.inner_width < 360.0;

    for row in &summary.spending_by_category {
        let pct = row.spent.ratio_of(summary.expenses).clamp(0.0, 1.0) as f32;
        let bar_color = if let Some(limit) = row.budget_limit {
            if row.spent > limit {
                egui::Color32::from_rgb(220, 70, 70)
            } else if row.spent.ratio_of(limit) > 0.8 {
                egui::Color32::from_rgb(230, 160, 40)
            } else {
                egui::Color32::from_rgb(80, 190, 120)
            }
        } else {
            egui::Color32::from_rgb(100, 160, 220)
        };

        if compact {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(&row.category_name).size(12.5).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(limit) = row.budget_limit {
                        ui.label(
                            egui::RichText::new(format!("/ {}", limit.format_whole_dollars()))
                                .size(11.0)
                                .color(egui::Color32::GRAY),
                        );
                    }
                    ui.label(egui::RichText::new(row.spent.format_dollars()).size(12.5));
                });
            });
            let bar_w = ctx.inner_width.max(80.0);
            let (rect, _) = ui.allocate_exact_size(egui::vec2(bar_w, 12.0), egui::Sense::hover());
            let painter = ui.painter();
            painter.rect_filled(rect, 4.0, egui::Color32::from_gray(48));
            painter.rect_filled(
                egui::Rect::from_min_size(rect.min, egui::vec2(rect.width() * pct, rect.height())),
                4.0,
                bar_color,
            );
            ui.add_space(6.0);
        } else {
            let label_w = 115.0_f32;
            let value_w = 140.0_f32;
            let bar_w = (ctx.inner_width - label_w - value_w - 20.0).max(80.0);

            ui.horizontal(|ui| {
                ui.add_sized(
                    [label_w, 18.0],
                    egui::Label::new(egui::RichText::new(&row.category_name).size(12.5).strong())
                        .truncate(true),
                );

                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(bar_w, 16.0), egui::Sense::hover());
                let painter = ui.painter();
                painter.rect_filled(rect, 4.0, egui::Color32::from_gray(48));
                painter.rect_filled(
                    egui::Rect::from_min_size(
                        rect.min,
                        egui::vec2(rect.width() * pct, rect.height()),
                    ),
                    4.0,
                    bar_color,
                );

                ui.add_space(6.0);
                ui.label(egui::RichText::new(row.spent.format_dollars()).size(12.5));
                if let Some(limit) = row.budget_limit {
                    ui.label(
                        egui::RichText::new(format!("/ {} limit", limit.format_whole_dollars()))
                            .size(11.0)
                            .color(egui::Color32::GRAY),
                    );
                }
            });
            ui.add_space(5.0);
        }
    }
}

fn render_budget_health(summary: &MonthSummary, ui: &mut egui::Ui, ctx: CardRenderContext) {
    if summary.budgeted_category_count == 0 {
        ui.label(
            egui::RichText::new("No monthly category limits configured.")
                .color(egui::Color32::GRAY),
        );
        return;
    }

    let overall_ratio = summary
        .total_budgeted_spent
        .ratio_of(summary.total_budget_limit) as f32;
    let has_over = summary.budget_alerts.iter().any(|a| a.over_budget);
    let has_near = !summary.budget_alerts.is_empty();

    let status_color = if has_over {
        egui::Color32::from_rgb(225, 85, 85)
    } else if has_near {
        egui::Color32::from_rgb(235, 165, 50)
    } else {
        egui::Color32::from_rgb(80, 200, 120)
    };

    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(format!("{:.0}% used", overall_ratio * 100.0))
                .size(18.0)
                .strong()
                .color(status_color),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(format!(
                    "{} / {}",
                    summary.total_budgeted_spent.format_whole_dollars(),
                    summary.total_budget_limit.format_whole_dollars()
                ))
                .size(12.0)
                .color(egui::Color32::GRAY),
            );
        });
    });

    ui.add_space(4.0);
    let bar_w = ctx.inner_width.max(80.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(bar_w, 10.0), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, 4.0, egui::Color32::from_gray(48));
    ui.painter().rect_filled(
        egui::Rect::from_min_size(
            rect.min,
            egui::vec2(rect.width() * overall_ratio.clamp(0.0, 1.0), rect.height()),
        ),
        4.0,
        status_color,
    );

    ui.add_space(10.0);

    if summary.budget_alerts.is_empty() {
        ui.label(
            egui::RichText::new("All budgeted categories are comfortably within limit.")
                .size(12.0)
                .color(egui::Color32::from_rgb(130, 200, 150)),
        );
    } else {
        for alert in &summary.budget_alerts {
            let (tag, col) = if alert.over_budget {
                ("OVER", egui::Color32::from_rgb(225, 85, 85))
            } else {
                ("NEAR", egui::Color32::from_rgb(235, 165, 50))
            };
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(tag).size(10.5).strong().color(col));
                ui.label(egui::RichText::new(&alert.category_name).size(12.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "{}/{}",
                            alert.spent.format_whole_dollars(),
                            alert.limit.format_whole_dollars()
                        ))
                        .size(11.5)
                        .color(col),
                    );
                });
            });
        }
    }
}

fn render_recent_transactions(app: &BudgetApp, ui: &mut egui::Ui, ctx: CardRenderContext) {
    let recent = app.engine.recent_transactions(6);
    if recent.is_empty() {
        ui.label(egui::RichText::new("No transactions yet.").color(egui::Color32::GRAY));
        return;
    }

    let compact = ctx.inner_width < 360.0;

    for (idx, tx) in recent.iter().enumerate() {
        let color = match tx.transaction_type {
            TransactionType::Income => egui::Color32::from_rgb(80, 200, 120),
            TransactionType::Expense => egui::Color32::from_rgb(220, 80, 80),
        };

        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(tx.date.format("%b %d").to_string())
                    .size(12.0)
                    .color(egui::Color32::GRAY),
            );
            ui.add(
                egui::Label::new(egui::RichText::new(&tx.description).size(13.0)).truncate(true),
            );
            if !compact {
                ui.label(
                    egui::RichText::new(&tx.category_name)
                        .size(11.0)
                        .color(egui::Color32::from_gray(145)),
                );
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(tx.amount.format_signed(tx.transaction_type))
                        .size(13.0)
                        .color(color)
                        .strong(),
                );
            });
        });

        if idx + 1 < recent.len() {
            ui.separator();
        }
    }
}
