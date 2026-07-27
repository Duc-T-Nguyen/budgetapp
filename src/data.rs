use chrono::{Datelike, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum TransactionType {
    Income,
    Expense,
}
 
impl std::fmt::Display for TransactionType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TransactionType::Income => write!(f, "Income"),
            TransactionType::Expense => write!(f, "Expense"),
        }
    }
}
 
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transaction {
    pub id: String,
    pub transaction_type: TransactionType,
    pub amount: f64,
    pub description: String,
    pub category: String,
    pub date: NaiveDate,
}
 
impl Transaction {
    pub fn new(
        transaction_type: TransactionType,
        amount: f64,
        description: String,
        category: String,
        date: NaiveDate,
    ) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            transaction_type,
            amount,
            description,
            category,
            date,
        }
    }
}
 
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Category {
    pub name: String,
    pub budget_limit: Option<f64>,
}
 
impl Category {
    pub fn new(name: String, budget_limit: Option<f64>) -> Self {
        Self { name, budget_limit }
    }
}
 
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppData {
    pub transactions: Vec<Transaction>,
    pub categories: Vec<Category>,
}
 
impl Default for AppData {
    fn default() -> Self {
        Self {
            transactions: Vec::new(),
            categories: vec![
                Category::new("Housing".into(), Some(1500.0)),
                Category::new("Food".into(), Some(600.0)),
                Category::new("Transport".into(), Some(300.0)),
                Category::new("Entertainment".into(), Some(200.0)),
                Category::new("Healthcare".into(), Some(200.0)),
                Category::new("Utilities".into(), Some(250.0)),
                Category::new("Salary".into(), None),
                Category::new("Freelance".into(), None),
                Category::new("Other".into(), None),
            ],
        }
    }
}
 
impl AppData {
    pub fn save(&self) {
        let path = Self::data_path();
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::create_dir_all(path.parent().unwrap());
            let _ = std::fs::write(&path, json);
        }
    }
 
    pub fn load() -> Self {
        let path = Self::data_path();
        if let Ok(contents) = std::fs::read_to_string(&path) {
            serde_json::from_str(&contents).unwrap_or_default()
        } else {
            Self::default()
        }
    }
 
    fn data_path() -> std::path::PathBuf {
        let mut path = dirs_next::data_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("."));
        path.push("budget_app");
        path.push("data.json");
        path
    }
 
    pub fn total_income_for_month(&self, year: i32, month: u32) -> f64 {
        self.transactions
            .iter()
            .filter(|t| {
                t.transaction_type == TransactionType::Income
                    && t.date.year() == year
                    && t.date.month() == month
            })
            .map(|t| t.amount)
            .sum()
    }
 
    pub fn total_expenses_for_month(&self, year: i32, month: u32) -> f64 {
        self.transactions
            .iter()
            .filter(|t| {
                t.transaction_type == TransactionType::Expense
                    && t.date.year() == year
                    && t.date.month() == month
            })
            .map(|t| t.amount)
            .sum()
    }
 
    pub fn expenses_by_category(&self, year: i32, month: u32) -> Vec<(String, f64)> {
        let mut map: std::collections::HashMap<String, f64> = std::collections::HashMap::new();
        for t in &self.transactions {
            if t.transaction_type == TransactionType::Expense
                && t.date.year() == year
                && t.date.month() == month
            {
                *map.entry(t.category.clone()).or_default() += t.amount;
            }
        }
        let mut result: Vec<(String, f64)> = map.into_iter().collect();
        result.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        result
    }
 
    pub fn current_year_month() -> (i32, u32) {
        let now = Local::now();
        (now.year(), now.month())
    }
}