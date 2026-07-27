use crate::data::{AppData, TransactionType};
use crate::ui;
use chrono::{Local, NaiveDate};
use eframe::egui;

#[derive(Clone, PartialEq)]
pub enum ActiveTab {
    Dashboard, 
    Transactions,
    Categories,
    Reports,
}

pub struct BudgetApp {
    pub data: AppData,
    pub active_tab: ActiveTab,
    pub form_type: TransactionType,
    pub form_amount: String,
    pub form_description: String,
    pub form_category: String,
    pub form_date: String,
    pub form_error: Option<String>,
    pub form_success: Option<String>,
    pub cat_name: String,
    pub cat_limit: String,
    pub cat_error: Option<String>,
    pub filter_year: i32,
    pub filter_month: u32,
}

impl BudgetApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let data = AppData::load();
        let (year, month) = AppData::current_year_month();
        let today = Local::now().format("%Y-%m-%d").to_string();
        let first_cat = data.categories.first().map(|c| c.name.clone()).unwrap_or_default();
        Self {
            data,
            active_tab: ActiveTab::Dashboard,
            form_type: TransactionType::Expense,
            form_amount: String::new(),
            form_description: String::new(),
            form_category: first_cat,
            form_date: today,
            form_error: None,
            form_success: None,
            cat_name: String::new(),
            cat_limit: String::new(),
            cat_error: None,
            filter_year: year,
            filter_month: month,
        }
    }

    pub fn submit_transaction(&mut self) {
        self.form_error = None;
        self.form_success = None;

        let amount: f64 = match self.form_amount.trim().parse() {
            Ok(v) if v > 0.0 => v,
            _ => {
                self.form_error = Some("Invalid amount. Please enter a valid number.".into());
                return;
            }
        };

        if self.form_description.trim().is_empty() {
            self.form_error = Some("Description cannot be empty.".into());
            return;
        }

        if self.form_category.is_empty() {
            self.form_error = Some("Please select a category.".into());
            return;
        }

        let date = match NaiveDate::parse_from_str(&self.form_date, "%Y-%m-%d") {
            Ok(d) => d,
            Err(_) => {
                self.form_error = Some("Invalid date format. Valid date format example: YYYY-MM-DD.".into());
                return;
            }
        };

        let transaction = crate::data::Transaction::new(
            self.form_type.clone(),
            amount,
            self.form_description.clone(),
            self.form_category.clone(),
            date,
        );
        self.data.transactions.push(transaction);
        self.data.transactions.sort_by(|a, b| b.date.cmp(&a.date));
        self.data.save();

        self.form_amount.clear();
        self.form_description.clear();
        self.form_success = Some("Transaction saved successfully.".into());
    }

    pub fn add_category(&mut self) {
        self.cat_error = None;

        let name = self.cat_name.trim().to_string();
        if name.is_empty() {
            self.cat_error = Some("Category name cannot be empty.".into());
            return;
        }
        if self.data.categories.iter().any(|c| c.name == name) {
            self.cat_error = Some("Category name already exists.".into());
            return;
        }
        let limit = if self.cat_limit.trim().is_empty() {
            None
        } else {
            match self.cat_limit.trim().parse::<f64>() {
                Ok(val) => Some(val),
                _ => {
                    self.cat_error = Some("Invalid limit. Please enter a valid number.".into());
                    return;
                }
            }
        };
        self.data.categories.push(crate::data::Category::new(name, limit));
        self.data.save();
        self.cat_name.clear();
        self.cat_limit.clear();
    }

    pub fn delete_transaction(&mut self, id: &str) {
        self.data.transactions.retain(|t| t.id != id);
        self.data.save();
    }
    }
 
impl eframe::App for BudgetApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ui::render(self, ctx);
    }
}