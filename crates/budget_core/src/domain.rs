use crate::money::Money;
use chrono::{Datelike, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TransactionType {
    Income,
    Expense,
}

impl TransactionType {
    pub const fn as_db_str(self) -> &'static str {
        match self {
            TransactionType::Income => "income",
            TransactionType::Expense => "expense",
        }
    }

    pub fn from_db_str(raw: &str) -> Option<Self> {
        match raw {
            "income" | "Income" => Some(TransactionType::Income),
            "expense" | "Expense" => Some(TransactionType::Expense),
            _ => None,
        }
    }
}

impl fmt::Display for TransactionType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TransactionType::Income => write!(f, "Income"),
            TransactionType::Expense => write!(f, "Expense"),
        }
    }
}

/// Normalized category entity with an optional monthly budget limit in exact cents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Category {
    pub id: String,
    pub name: String,
    pub budget_limit: Option<Money>,
}

/// Normalized transaction entity referencing its category by `category_id`
/// alongside the resolved `category_name` for display and search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Transaction {
    pub id: String,
    pub transaction_type: TransactionType,
    pub amount: Money,
    pub description: String,
    pub category_id: String,
    pub category_name: String,
    pub date: NaiveDate,
}

/// Framework-agnostic input command for creating a validated transaction.
#[derive(Debug, Clone)]
pub struct NewTransactionInput<'a> {
    pub transaction_type: TransactionType,
    pub amount_input: &'a str,
    pub description: &'a str,
    pub category_id: &'a str,
    pub date_input: &'a str,
}

/// Framework-agnostic input command for creating a validated category.
#[derive(Debug, Clone)]
pub struct NewCategoryInput<'a> {
    pub name: &'a str,
    pub limit_input: &'a str,
}

/// Domain validation and storage errors shared across all frontends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DomainError {
    InvalidAmount,
    EmptyDescription,
    MissingCategory,
    InvalidDate,
    EmptyCategoryName,
    DuplicateCategory(String),
    InvalidBudgetLimit,
    CannotDeleteLastUsedCategory,
    NotFound(&'static str),
    Storage(String),
}

impl fmt::Display for DomainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DomainError::InvalidAmount => {
                write!(
                    f,
                    "Invalid amount. Please enter a positive number (up to 2 decimal places)."
                )
            }
            DomainError::EmptyDescription => write!(f, "Description cannot be empty."),
            DomainError::MissingCategory => write!(f, "Please select a valid category."),
            DomainError::InvalidDate => {
                write!(f, "Invalid date format. Expected YYYY-MM-DD.")
            }
            DomainError::EmptyCategoryName => write!(f, "Category name cannot be empty."),
            DomainError::DuplicateCategory(name) => {
                write!(f, "Category '{}' already exists.", name)
            }
            DomainError::InvalidBudgetLimit => write!(
                f,
                "Invalid limit. Enter a positive number or leave blank for no limit."
            ),
            DomainError::CannotDeleteLastUsedCategory => write!(
                f,
                "Cannot delete the last remaining category while transactions exist."
            ),
            DomainError::NotFound(kind) => write!(f, "{} not found.", kind),
            DomainError::Storage(msg) => write!(f, "Storage error: {}", msg),
        }
    }
}

impl std::error::Error for DomainError {}

pub fn current_year_month() -> (i32, u32) {
    let now = Local::now();
    (now.year(), now.month())
}

pub fn today_iso() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

pub fn default_seed_categories() -> Vec<(&'static str, Option<Money>)> {
    vec![
        ("Housing", Some(Money::from_dollars(1500))),
        ("Food", Some(Money::from_dollars(600))),
        ("Transport", Some(Money::from_dollars(300))),
        ("Entertainment", Some(Money::from_dollars(200))),
        ("Healthcare", Some(Money::from_dollars(200))),
        ("Utilities", Some(Money::from_dollars(250))),
        ("Salary", None),
        ("Freelance", None),
        ("Other", None),
    ]
}
