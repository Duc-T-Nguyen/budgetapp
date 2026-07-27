use crate::app::BudgetApp;
use eframe::egui;

pub fn render(app: &mut BudgetApp, ui: &mut egui::Ui) {
    ui.add_space(8.0);
    ui.label(egui::RichText::new("Monthly Report").size(18.0).strong());
    ui.add_space(6.0);

    // Year selector
    ui.horizontal(|ui| {
        ui.label("Year:");
        if ui.button("◀").clicked() {
            app.filter_year -= 1;
        }
        ui.label(egui::RichText::new(app.filter_year.to_string()).size(14.0).strong());
        if ui.button("▶").clicked() {
            app.filter_year += 1;
        }
    });

    ui.add_space(12.0);

    let months = [
        "January", "February", "March", "April", "May", "June",
        "July", "August", "September", "October", "November", "December",
    ];

    let year = app.filter_year;

    // Annual totals
    let annual_income: f64 = (1..=12)
        .map(|m| app.data.total_income_for_month(year, m))
        .sum();
    let annual_expenses: f64 = (1..=12)
        .map(|m| app.data.total_expenses_for_month(year, m))
        .sum();
    let annual_balance = annual_income - annual_expenses;

    // Summary banner
    ui.horizontal(|ui| {
        summary_pill(
            ui,
            "Annual Income",
            format!("${:.2}", annual_income),
            egui::Color32::from_rgb(80, 200, 120),
        );
        ui.add_space(12.0);
        summary_pill(
            ui,
            "Annual Expenses",
            format!("${:.2}", annual_expenses),
            egui::Color32::from_rgb(220, 80, 80),
        );
        ui.add_space(12.0);
        let col = if annual_balance >= 0.0 {
            egui::Color32::from_rgb(80, 180, 220)
        } else {
            egui::Color32::from_rgb(220, 120, 50)
        };
        summary_pill(ui, "Annual Balance", format!("${:.2}", annual_balance), col);
    });

    ui.add_space(16.0);
    ui.separator();
    ui.add_space(8.0);

    // Column headers
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Month").size(12.0).strong().color(egui::Color32::GRAY));
        ui.add_space(62.0);
        ui.label(egui::RichText::new("Income").size(12.0).strong().color(egui::Color32::GRAY));
        ui.add_space(54.0);
        ui.label(egui::RichText::new("Expenses").size(12.0).strong().color(egui::Color32::GRAY));
        ui.add_space(44.0);
        ui.label(egui::RichText::new("Balance").size(12.0).strong().color(egui::Color32::GRAY));
        ui.add_space(44.0);
        ui.label(egui::RichText::new("Savings Rate").size(12.0).strong().color(egui::Color32::GRAY));
    });
    ui.separator();

    egui::ScrollArea::vertical().show(ui, |ui| {
        for (i, month_name) in months.iter().enumerate() {
            let m = i as u32 + 1;
            let income = app.data.total_income_for_month(year, m);
            let expenses = app.data.total_expenses_for_month(year, m);
            let balance = income - expenses;
            let savings_rate = if income > 0.0 {
                (balance / income * 100.0).round()
            } else {
                0.0
            };

            let is_current_filter = m == app.filter_month;

            let row_bg = if is_current_filter {
                egui::Color32::from_gray(40)
            } else {
                egui::Color32::TRANSPARENT
            };

            egui::Frame::none()
                .fill(row_bg)
                .rounding(egui::Rounding::same(4.0))
                .inner_margin(egui::Margin::symmetric(4.0, 3.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let name_text = if is_current_filter {
                            egui::RichText::new(*month_name).size(13.0).strong()
                        } else {
                            egui::RichText::new(*month_name).size(13.0)
                        };
                        ui.label(name_text);

                        ui.add_space(6.0);

                        ui.label(
                            egui::RichText::new(format!("${:.2}", income))
                                .size(13.0)
                                .color(if income > 0.0 {
                                    egui::Color32::from_rgb(80, 200, 120)
                                } else {
                                    egui::Color32::GRAY
                                }),
                        );
                        ui.add_space(6.0);

                        ui.label(
                            egui::RichText::new(format!("${:.2}", expenses))
                                .size(13.0)
                                .color(if expenses > 0.0 {
                                    egui::Color32::from_rgb(220, 80, 80)
                                } else {
                                    egui::Color32::GRAY
                                }),
                        );
                        ui.add_space(6.0);

                        let bal_col = if balance > 0.0 {
                            egui::Color32::from_rgb(80, 180, 220)
                        } else if balance < 0.0 {
                            egui::Color32::from_rgb(220, 120, 50)
                        } else {
                            egui::Color32::GRAY
                        };
                        ui.label(
                            egui::RichText::new(format!("${:.2}", balance))
                                .size(13.0)
                                .color(bal_col),
                        );

                        ui.add_space(6.0);

                        let sr_col = if savings_rate >= 20.0 {
                            egui::Color32::from_rgb(80, 200, 120)
                        } else if savings_rate > 0.0 {
                            egui::Color32::from_rgb(230, 160, 40)
                        } else {
                            egui::Color32::GRAY
                        };
                        ui.label(
                            egui::RichText::new(if income > 0.0 {
                                format!("{:.0}%", savings_rate)
                            } else {
                                "—".to_string()
                            })
                            .size(13.0)
                            .color(sr_col),
                        );

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(egui::RichText::new("View").size(11.0))
                                        .fill(egui::Color32::from_gray(55))
                                        .min_size(egui::vec2(42.0, 20.0)),
                                )
                                .clicked()
                            {
                                app.filter_month = m;
                            }
                        });
                    });
                });

            ui.separator();
        }
    });
}

fn summary_pill(ui: &mut egui::Ui, label: &str, value: String, color: egui::Color32) {
    egui::Frame::none()
        .fill(egui::Color32::from_gray(35))
        .rounding(egui::Rounding::same(8.0))
        .inner_margin(egui::Margin::same(12.0))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new(label)
                        .size(11.0)
                        .color(egui::Color32::GRAY),
                );
                ui.label(egui::RichText::new(value).size(20.0).strong().color(color));
            });
        });
}