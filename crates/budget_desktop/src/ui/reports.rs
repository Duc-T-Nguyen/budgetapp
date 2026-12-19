use crate::app::BudgetApp;
use crate::layout::{CardId, CardRenderContext, SectionId};
use budget_core::AnnualSummary;
use eframe::egui;

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

const MONTHS_SHORT: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

pub fn render(app: &mut BudgetApp, ui: &mut egui::Ui) {
    ui.add_space(4.0);
    year_selector_bar(app, ui);
    ui.add_space(8.0);

    // O(1) cached annual summary for this frame.
    let annual = app.engine.annual_summary(app.filter_year).clone();

    app.render_section_layout(ui, SectionId::Reports, |app, ui, ctx| match ctx.card_id {
        CardId::ReportsAnnualSummary => render_annual_summary(&annual, ui),
        CardId::ReportsMonthlyChart => render_monthly_chart(app, &annual, ui, ctx),
        CardId::ReportsSavingsHighlights => render_savings_highlights(&annual, ui),
        CardId::ReportsMonthlyBreakdown => render_monthly_breakdown(app, &annual, ui, ctx),
        _ => {}
    });
}

fn year_selector_bar(app: &mut BudgetApp, ui: &mut egui::Ui) {
    egui::Frame::none()
        .fill(egui::Color32::from_rgb(28, 31, 36))
        .rounding(egui::Rounding::same(8.0))
        .inner_margin(egui::Margin::symmetric(10.0, 6.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Annual Report Year:").size(13.0).strong());
                if ui.small_button("◀").clicked() {
                    app.filter_year -= 1;
                }
                ui.label(
                    egui::RichText::new(app.filter_year.to_string())
                        .size(14.0)
                        .strong()
                        .color(egui::Color32::from_rgb(120, 210, 155)),
                );
                if ui.small_button("▶").clicked() {
                    app.filter_year += 1;
                }
            });
        });
}

fn render_annual_summary(annual: &AnnualSummary, ui: &mut egui::Ui) {
    ui.horizontal_wrapped(|ui| {
        summary_pill(
            ui,
            "Annual Income",
            annual.annual_income.format_dollars(),
            egui::Color32::from_rgb(80, 200, 120),
        );
        summary_pill(
            ui,
            "Annual Expenses",
            annual.annual_expenses.format_dollars(),
            egui::Color32::from_rgb(220, 80, 80),
        );
        let bal_col = if !annual.annual_balance.is_negative() {
            egui::Color32::from_rgb(80, 180, 220)
        } else {
            egui::Color32::from_rgb(220, 120, 50)
        };
        summary_pill(
            ui,
            "Annual Balance",
            annual.annual_balance.format_dollars(),
            bal_col,
        );
        let sr_col = match annual.annual_savings_rate_pct {
            Some(r) if r >= 20.0 => egui::Color32::from_rgb(80, 200, 120),
            Some(r) if r > 0.0 => egui::Color32::from_rgb(230, 160, 40),
            _ => egui::Color32::GRAY,
        };
        summary_pill(
            ui,
            "Annual Savings Rate",
            match annual.annual_savings_rate_pct {
                Some(r) => format!("{:.0}%", r),
                None => "—".to_string(),
            },
            sr_col,
        );
    });
}

fn render_monthly_chart(
    app: &BudgetApp,
    annual: &AnnualSummary,
    ui: &mut egui::Ui,
    ctx: CardRenderContext,
) {
    let max_cents = annual
        .months
        .iter()
        .flat_map(|m| [m.income.cents(), m.expenses.cents()])
        .max()
        .unwrap_or(0)
        .max(100);

    ui.horizontal(|ui| {
        legend_dot(ui, egui::Color32::from_rgb(80, 200, 120), "Income");
        ui.add_space(10.0);
        legend_dot(ui, egui::Color32::from_rgb(220, 85, 85), "Expenses");
    });
    ui.add_space(6.0);

    let chart_h = 148.0;
    let chart_w = ctx.inner_width.max(160.0);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(chart_w, chart_h), egui::Sense::hover());
    let painter = ui.painter();

    painter.rect_filled(rect, 6.0, egui::Color32::from_rgb(24, 27, 32));

    let pad_top = 12.0;
    let pad_bottom = 22.0;
    let pad_x = 10.0;
    let plot_h = (rect.height() - pad_top - pad_bottom).max(20.0);
    let plot_bottom = rect.max.y - pad_bottom;
    let slot_w = (rect.width() - pad_x * 2.0) / 12.0;

    for step in 1..=3 {
        let y = plot_bottom - plot_h * (step as f32 / 3.0);
        painter.hline(
            (rect.min.x + pad_x)..=(rect.max.x - pad_x),
            y,
            egui::Stroke::new(0.75, egui::Color32::from_gray(42)),
        );
    }

    let hover_pos = response.hover_pos();
    let mut hovered_month: Option<usize> = None;

    for (idx, m) in annual.months.iter().enumerate() {
        let group_left = rect.min.x + pad_x + idx as f32 * slot_w;
        let group_rect = egui::Rect::from_min_max(
            egui::pos2(group_left, rect.min.y),
            egui::pos2(group_left + slot_w, rect.max.y),
        );

        let is_selected = m.month == app.filter_month;
        let is_hovered = hover_pos.is_some_and(|p| group_rect.contains(p));
        if is_hovered {
            hovered_month = Some(idx);
        }

        if is_selected || is_hovered {
            painter.rect_filled(
                group_rect.shrink(1.5),
                4.0,
                egui::Color32::from_rgba_unmultiplied(
                    120,
                    200,
                    150,
                    if is_hovered { 28 } else { 16 },
                ),
            );
        }

        let bar_gap = 2.0;
        let bar_w = ((slot_w - 8.0 - bar_gap) * 0.5).clamp(3.0, 16.0);
        let center_x = group_left + slot_w * 0.5;

        let inc_h = ((m.income.cents() as f64 / max_cents as f64) as f32 * plot_h)
            .max(if m.income.is_positive() { 2.0 } else { 0.0 });
        let exp_h = ((m.expenses.cents() as f64 / max_cents as f64) as f32 * plot_h)
            .max(if m.expenses.is_positive() { 2.0 } else { 0.0 });

        if inc_h > 0.0 {
            let inc_rect = egui::Rect::from_min_max(
                egui::pos2(center_x - bar_gap * 0.5 - bar_w, plot_bottom - inc_h),
                egui::pos2(center_x - bar_gap * 0.5, plot_bottom),
            );
            painter.rect_filled(inc_rect, 2.0, egui::Color32::from_rgb(80, 200, 120));
        }
        if exp_h > 0.0 {
            let exp_rect = egui::Rect::from_min_max(
                egui::pos2(center_x + bar_gap * 0.5, plot_bottom - exp_h),
                egui::pos2(center_x + bar_gap * 0.5 + bar_w, plot_bottom),
            );
            painter.rect_filled(exp_rect, 2.0, egui::Color32::from_rgb(220, 85, 85));
        }

        painter.text(
            egui::pos2(center_x, plot_bottom + 11.0),
            egui::Align2::CENTER_CENTER,
            MONTHS_SHORT[idx],
            egui::FontId::proportional(if slot_w < 30.0 { 8.5 } else { 10.0 }),
            if is_selected {
                egui::Color32::WHITE
            } else {
                egui::Color32::from_gray(150)
            },
        );
    }

    if let Some(m_idx) = hovered_month {
        let m = annual.months[m_idx];
        response.on_hover_text(format!(
            "{} {}\nIncome: {}\nExpenses: {}\nNet: {}",
            MONTHS[m_idx],
            annual.year,
            m.income.format_dollars(),
            m.expenses.format_dollars(),
            m.balance.format_dollars(),
        ));
    }
}

fn render_savings_highlights(annual: &AnnualSummary, ui: &mut egui::Ui) {
    if annual.active_months == 0 {
        ui.label(
            egui::RichText::new(format!("No activity recorded in {}.", annual.year))
                .color(egui::Color32::GRAY),
        );
        return;
    }

    highlight_row(
        ui,
        "Active Months",
        format!("{} / 12", annual.active_months),
        egui::Color32::from_gray(225),
    );
    highlight_row(
        ui,
        "Avg Monthly Income",
        annual.avg_monthly_income.format_dollars(),
        egui::Color32::from_rgb(80, 200, 120),
    );
    highlight_row(
        ui,
        "Avg Monthly Spend",
        annual.avg_monthly_spend.format_dollars(),
        egui::Color32::from_rgb(220, 85, 85),
    );
    if let Some((month, bal)) = annual.best_net_month {
        let m_name = MONTHS[(month as usize).saturating_sub(1).min(11)];
        highlight_row(
            ui,
            "Best Net Month",
            format!("{} ({})", m_name, bal.format_whole_dollars()),
            egui::Color32::from_rgb(80, 180, 220),
        );
    }
    if let Some((month, exp)) = annual.highest_spend_month {
        let m_name = MONTHS[(month as usize).saturating_sub(1).min(11)];
        highlight_row(
            ui,
            "Highest Spend",
            format!("{} ({})", m_name, exp.format_whole_dollars()),
            egui::Color32::from_rgb(230, 165, 50),
        );
    }
}

fn render_monthly_breakdown(
    app: &mut BudgetApp,
    annual: &AnnualSummary,
    ui: &mut egui::Ui,
    ctx: CardRenderContext,
) {
    let compact = ctx.inner_width < 490.0;

    if !compact {
        let col_w = ((ctx.inner_width - 70.0) / 5.0).max(70.0);
        ui.horizontal(|ui| {
            for heading in ["Month", "Income", "Expenses", "Balance", "Savings Rate"] {
                ui.add_sized(
                    [col_w, 16.0],
                    egui::Label::new(
                        egui::RichText::new(heading)
                            .size(11.5)
                            .strong()
                            .color(egui::Color32::GRAY),
                    ),
                );
            }
        });
        ui.separator();
    }

    let max_h = if ctx.is_drag_preview { 180.0 } else { 380.0 };

    egui::ScrollArea::vertical()
        .id_source(("reports_monthly_rows", ctx.is_drag_preview))
        .max_height(max_h)
        .show(ui, |ui| {
            for (i, m) in annual.months.iter().enumerate() {
                let month_name = MONTHS[i];
                let is_current_filter = m.month == app.filter_month;
                let row_bg = if is_current_filter {
                    egui::Color32::from_rgb(40, 52, 46)
                } else {
                    egui::Color32::TRANSPARENT
                };

                let bal_col = if m.balance.is_positive() {
                    egui::Color32::from_rgb(80, 180, 220)
                } else if m.balance.is_negative() {
                    egui::Color32::from_rgb(220, 120, 50)
                } else {
                    egui::Color32::GRAY
                };

                let sr_col = match m.savings_rate_pct {
                    Some(r) if r >= 20.0 => egui::Color32::from_rgb(80, 200, 120),
                    Some(r) if r > 0.0 => egui::Color32::from_rgb(230, 160, 40),
                    _ => egui::Color32::GRAY,
                };

                egui::Frame::none()
                    .fill(row_bg)
                    .rounding(egui::Rounding::same(4.0))
                    .inner_margin(egui::Margin::symmetric(4.0, 3.0))
                    .show(ui, |ui| {
                        if compact {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        egui::RichText::new(month_name).size(13.0).strong(),
                                    );
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "+{}  -{}  ({})",
                                            m.income.format_whole_dollars(),
                                            m.expenses.format_whole_dollars(),
                                            match m.savings_rate_pct {
                                                Some(r) => format!("{:.0}%", r),
                                                None => "—".into(),
                                            }
                                        ))
                                        .size(11.0)
                                        .color(egui::Color32::GRAY),
                                    );
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    egui::RichText::new("View").size(11.0),
                                                )
                                                .fill(egui::Color32::from_gray(55))
                                                .min_size(egui::vec2(42.0, 20.0)),
                                            )
                                            .clicked()
                                        {
                                            app.filter_month = m.month;
                                        }
                                        ui.label(
                                            egui::RichText::new(m.balance.format_dollars())
                                                .size(12.5)
                                                .color(bal_col)
                                                .strong(),
                                        );
                                    },
                                );
                            });
                        } else {
                            let col_w = ((ctx.inner_width - 78.0) / 5.0).max(70.0);
                            ui.horizontal(|ui| {
                                let name_text = if is_current_filter {
                                    egui::RichText::new(month_name).size(13.0).strong()
                                } else {
                                    egui::RichText::new(month_name).size(13.0)
                                };
                                ui.add_sized([col_w, 20.0], egui::Label::new(name_text));

                                ui.add_sized(
                                    [col_w, 20.0],
                                    egui::Label::new(
                                        egui::RichText::new(m.income.format_dollars())
                                            .size(12.5)
                                            .color(if m.income.is_positive() {
                                                egui::Color32::from_rgb(80, 200, 120)
                                            } else {
                                                egui::Color32::GRAY
                                            }),
                                    ),
                                );

                                ui.add_sized(
                                    [col_w, 20.0],
                                    egui::Label::new(
                                        egui::RichText::new(m.expenses.format_dollars())
                                            .size(12.5)
                                            .color(if m.expenses.is_positive() {
                                                egui::Color32::from_rgb(220, 80, 80)
                                            } else {
                                                egui::Color32::GRAY
                                            }),
                                    ),
                                );

                                ui.add_sized(
                                    [col_w, 20.0],
                                    egui::Label::new(
                                        egui::RichText::new(m.balance.format_dollars())
                                            .size(12.5)
                                            .color(bal_col),
                                    ),
                                );

                                ui.add_sized(
                                    [col_w, 20.0],
                                    egui::Label::new(
                                        egui::RichText::new(match m.savings_rate_pct {
                                            Some(r) => format!("{:.0}%", r),
                                            None => "—".to_string(),
                                        })
                                        .size(12.5)
                                        .color(sr_col),
                                    ),
                                );

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    egui::RichText::new("View").size(11.0),
                                                )
                                                .fill(egui::Color32::from_gray(55))
                                                .min_size(egui::vec2(42.0, 20.0)),
                                            )
                                            .clicked()
                                        {
                                            app.filter_month = m.month;
                                        }
                                    },
                                );
                            });
                        }
                    });

                if i + 1 < MONTHS.len() {
                    ui.separator();
                }
            }
        });
}

fn summary_pill(ui: &mut egui::Ui, label: &str, value: String, color: egui::Color32) {
    egui::Frame::none()
        .fill(egui::Color32::from_rgb(24, 27, 32))
        .rounding(egui::Rounding::same(8.0))
        .inner_margin(egui::Margin::symmetric(12.0, 8.0))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new(label)
                        .size(11.0)
                        .color(egui::Color32::GRAY),
                );
                ui.label(egui::RichText::new(value).size(19.0).strong().color(color));
            });
        });
}

fn legend_dot(ui: &mut egui::Ui, color: egui::Color32, label: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
        ui.painter().rect_filled(rect, 2.0, color);
        ui.label(
            egui::RichText::new(label)
                .size(11.5)
                .color(egui::Color32::from_gray(195)),
        );
    });
}

fn highlight_row(ui: &mut egui::Ui, label: &str, value: String, color: egui::Color32) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(label)
                .size(12.0)
                .color(egui::Color32::GRAY),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(value).size(12.5).strong().color(color));
        });
    });
    ui.add_space(4.0);
}
