use crate::app::BudgetApp;
use eframe::egui;

pub fn render(app: &mut BudgetApp, ui: &mut egui::Ui) {
    let (year, month) = (app.filter_year, app.filter_month);
    let income = app.data.total_income_for_month(year, month);
    let expenses = app.data.total_expenses_for_month(year, month);
    let balance = income - expenses;

    ui.add_space(8.0);
    month_selector(app, ui);
    ui.add_space(16.0);

    ui.horizontal(|ui| {
        summary_card(
            ui,
            "Total Income",
            format!("${:.2}", income),
            egui::Color32::from_rgb(80, 200, 120),
        );
        ui.add_space(16.0);
        summary_card(
            ui,
            "Total Expenses",
            format!("${:.2}", expenses),
            egui::Color32::from_rgb(220, 80, 80),
        );
        ui.add_space(16.0);
        let bal_color = if balance >= 0.0 {
            egui::Color32::from_rgb(80, 180, 220)
        } else {
            egui::Color32::from_rgb(220, 120, 50)
        };
        summary_card(ui, "Net Balance", format!("${:.2}", balance), bal_color);
    });
    ui.add_space(24.0);
    ui.separator();
    ui.add_space(12.0);
    ui.label(egui::RichText::new("Spending by Category").size(16.0).strong());
    ui.add_space(8.0);
    let cat_expenses = app.data.expenses_by_category(year, month);
    if cat_expenses.is_empty() {
        ui.label(
            egui::RichText::new("No expenses recorded for this month.")
                .color(egui::Color32::GRAY),
        );
    } else {
        let total_exp = expenses.max(1.0);
        for (cat, amount) in &cat_expenses {
            let pct = amount / total_exp;
            let budget_limit = app
                .data
                .categories
                .iter()
                .find(|c| &c.name == cat)
                .and_then(|c| c.budget_limit);

            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!("{:<18}", cat))
                        .size(13.0)
                        .monospace(),
                );

                let bar_color = if let Some(limit) = budget_limit {
                    if amount > &limit {
                        egui::Color32::from_rgb(220, 70, 70)
                    } else if amount / limit > 0.8 {
                        egui::Color32::from_rgb(230, 160, 40)
                    } else {
                        egui::Color32::from_rgb(80, 190, 120)
                    }
                } else {
                    egui::Color32::from_rgb(100, 160, 220)
                };

                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(300.0, 18.0), egui::Sense::hover());
                let painter = ui.painter();
                painter.rect_filled(rect, 4.0, egui::Color32::from_gray(50));
                let fill_width = (rect.width() * pct as f32).min(rect.width());
                painter.rect_filled(
                    egui::Rect::from_min_size(rect.min, egui::vec2(fill_width, rect.height())),
                    4.0,
                    bar_color,
                );

                ui.add_space(8.0);
                ui.label(egui::RichText::new(format!("${:.2}", amount)).size(13.0));

                if let Some(limit) = budget_limit {
                    ui.label(
                        egui::RichText::new(format!("/ ${:.0} limit", limit))
                            .size(11.0)
                            .color(egui::Color32::GRAY),
                    );
                }
            });
            ui.add_space(4.0);
        }
    }
    ui.add_space(16.0);
    ui.separator();
    ui.add_space(12.0);
    ui.label(egui::RichText::new("Recent Transactions").size(16.0).strong());
    ui.add_space(8.0);
    let recent: Vec<_> = app.data.transactions.iter().take(5).collect();
    if recent.is_empty() {
        ui.label(egui::RichText::new("No transactions yet.").color(egui::Color32::GRAY));
    } else {
        for tx in recent {
            ui.horizontal(|ui| {
                let (sign, color) = match tx.transaction_type {
                    crate::data::TransactionType::Income => (
                        "+",
                        egui::Color32::from_rgb(80, 200, 120),
                    ),
                    crate::data::TransactionType::Expense => (
                        "-",
                        egui::Color32::from_rgb(220, 80, 80),
                    ),
                };
                ui.label(
                    egui::RichText::new(tx.date.format("%b %d").to_string())
                        .size(12.0)
                        .color(egui::Color32::GRAY),
                );
                ui.label(egui::RichText::new(&tx.description).size(13.0));
                ui.label(
                    egui::RichText::new(&tx.category)
                        .size(11.0)
                        .color(egui::Color32::GRAY),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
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
    }
}

fn month_selector(app: &mut BudgetApp, ui: &mut egui::Ui) {
    let months = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun",
        "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Month:").size(13.0));
        for (i, name) in months.iter().enumerate() {
            let m = i as u32 + 1;
            let selected = app.filter_month == m;
            let btn = egui::Button::new(egui::RichText::new(*name).size(12.0))
                .fill(if selected {
                    egui::Color32::from_rgb(60, 130, 90)
                } else {
                    egui::Color32::from_gray(50)
                })
                .min_size(egui::vec2(34.0, 24.0));
            if ui.add(btn).clicked() {
                app.filter_month = m;
            }
        }
        ui.add_space(12.0);
        ui.label(egui::RichText::new("Year:").size(13.0));
        if ui.button("<=").clicked() {
            app.filter_year -= 1;
        }
        ui.label(egui::RichText::new(app.filter_year.to_string()).size(13.0).strong());
        if ui.button("=>").clicked() {
            app.filter_year += 1;
        }
    });
}

fn summary_card(ui: &mut egui::Ui, title: &str, value: String, color: egui::Color32) {
    egui::Frame::none()
        .fill(egui::Color32::from_gray(35))
        .rounding(egui::Rounding::same(10.0))
        .inner_margin(egui::Margin::same(16.0))
        .show(ui, |ui| {
            ui.set_min_width(180.0);
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new(title)
                        .size(12.0)
                        .color(egui::Color32::GRAY),
                );
                ui.add_space(4.0);
                ui.label(egui::RichText::new(value).size(26.0).strong().color(color));
            });
        });
}