use crate::domain::{Category, Transaction, TransactionType};
use crate::money::Money;
use chrono::Datelike;
use std::collections::HashMap;

/// Spending breakdown entry for a single category within a month.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategorySpend {
    pub category_id: String,
    pub category_name: String,
    pub spent: Money,
    pub budget_limit: Option<Money>,
}

/// Warning generated when a category nears (>= 80%) or exceeds (> 100%) its monthly limit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetAlert {
    pub category_name: String,
    pub spent: Money,
    pub limit: Money,
    pub over_budget: bool,
}

/// Cached monthly rollup computed once per `(year, month, data_version)`.
#[derive(Debug, Clone, PartialEq)]
pub struct MonthSummary {
    pub year: i32,
    pub month: u32,
    pub income: Money,
    pub expenses: Money,
    pub balance: Money,
    pub income_count: usize,
    pub expense_count: usize,
    pub savings_rate_pct: Option<f64>,
    pub spending_by_category: Vec<CategorySpend>,
    pub spent_by_category_id: HashMap<String, Money>,
    pub total_budget_limit: Money,
    pub total_budgeted_spent: Money,
    pub budgeted_category_count: usize,
    pub budget_alerts: Vec<BudgetAlert>,
}

/// Single month's aggregated totals inside an `AnnualSummary`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonthTotal {
    pub month: u32,
    pub income: Money,
    pub expenses: Money,
    pub balance: Money,
    pub savings_rate_pct: Option<f64>,
}

/// Cached 12-month annual rollup computed once per `(year, data_version)`.
#[derive(Debug, Clone, PartialEq)]
pub struct AnnualSummary {
    pub year: i32,
    pub months: [MonthTotal; 12],
    pub annual_income: Money,
    pub annual_expenses: Money,
    pub annual_balance: Money,
    pub annual_savings_rate_pct: Option<f64>,
    pub active_months: usize,
    pub avg_monthly_income: Money,
    pub avg_monthly_spend: Money,
    pub best_net_month: Option<(u32, Money)>,
    pub highest_spend_month: Option<(u32, Money)>,
}

/// Version-stamped rollup cache providing O(1) per-frame reads for UI views and APIs.
#[derive(Debug, Default)]
pub struct RollupCache {
    version: u64,
    months: HashMap<(i32, u32), MonthSummary>,
    annuals: HashMap<i32, AnnualSummary>,
    #[cfg(test)]
    pub compute_count: usize,
}

impl RollupCache {
    pub fn sync_version(&mut self, current_version: u64) {
        if self.version != current_version {
            self.months.clear();
            self.annuals.clear();
            self.version = current_version;
        }
    }

    pub fn month_summary(
        &mut self,
        current_version: u64,
        categories: &[Category],
        transactions: &[Transaction],
        year: i32,
        month: u32,
    ) -> &MonthSummary {
        self.sync_version(current_version);
        let key = (year, month);
        if !self.months.contains_key(&key) {
            #[cfg(test)]
            {
                self.compute_count += 1;
            }
            let summary = compute_month_summary(categories, transactions, year, month);
            self.months.insert(key, summary);
        }
        self.months.get(&key).expect("month summary inserted")
    }

    pub fn annual_summary(
        &mut self,
        current_version: u64,
        transactions: &[Transaction],
        year: i32,
    ) -> &AnnualSummary {
        self.sync_version(current_version);
        if !self.annuals.contains_key(&year) {
            #[cfg(test)]
            {
                self.compute_count += 1;
            }
            let summary = compute_annual_summary(transactions, year);
            self.annuals.insert(year, summary);
        }
        self.annuals.get(&year).expect("annual summary inserted")
    }
}

fn compute_month_summary(
    categories: &[Category],
    transactions: &[Transaction],
    year: i32,
    month: u32,
) -> MonthSummary {
    let mut income = Money::ZERO;
    let mut expenses = Money::ZERO;
    let mut income_count = 0usize;
    let mut expense_count = 0usize;
    let mut spent_by_cat: HashMap<String, Money> = HashMap::new();
    let mut cat_names: HashMap<String, String> = HashMap::new();

    for tx in transactions {
        if tx.date.year() != year || tx.date.month() != month {
            continue;
        }
        match tx.transaction_type {
            TransactionType::Income => {
                income += tx.amount;
                income_count += 1;
            }
            TransactionType::Expense => {
                expenses += tx.amount;
                expense_count += 1;
                *spent_by_cat.entry(tx.category_id.clone()).or_default() += tx.amount;
                cat_names
                    .entry(tx.category_id.clone())
                    .or_insert_with(|| tx.category_name.clone());
            }
        }
    }

    let balance = income - expenses;
    let savings_rate_pct = if income.is_positive() {
        Some((balance.ratio_of(income) * 100.0).round())
    } else {
        None
    };

    let cat_lookup: HashMap<&str, &Category> =
        categories.iter().map(|c| (c.id.as_str(), c)).collect();

    let mut spending_by_category: Vec<CategorySpend> = spent_by_cat
        .iter()
        .map(|(cat_id, &spent)| {
            let (name, budget_limit) = match cat_lookup.get(cat_id.as_str()) {
                Some(cat) => (cat.name.clone(), cat.budget_limit),
                None => (
                    cat_names
                        .get(cat_id)
                        .cloned()
                        .unwrap_or_else(|| "Unknown".to_string()),
                    None,
                ),
            };
            CategorySpend {
                category_id: cat_id.clone(),
                category_name: name,
                spent,
                budget_limit,
            }
        })
        .collect();
    spending_by_category.sort_by(|a, b| {
        b.spent
            .cmp(&a.spent)
            .then_with(|| a.category_name.cmp(&b.category_name))
    });

    let mut total_budget_limit = Money::ZERO;
    let mut total_budgeted_spent = Money::ZERO;
    let mut budgeted_category_count = 0usize;
    let mut budget_alerts = Vec::new();

    for cat in categories {
        if let Some(limit) = cat.budget_limit {
            budgeted_category_count += 1;
            total_budget_limit += limit;
            let spent = spent_by_cat.get(&cat.id).copied().unwrap_or(Money::ZERO);
            total_budgeted_spent += spent;

            if spent > limit {
                budget_alerts.push(BudgetAlert {
                    category_name: cat.name.clone(),
                    spent,
                    limit,
                    over_budget: true,
                });
            } else if limit.is_positive() && spent.ratio_of(limit) >= 0.8 {
                budget_alerts.push(BudgetAlert {
                    category_name: cat.name.clone(),
                    spent,
                    limit,
                    over_budget: false,
                });
            }
        }
    }

    MonthSummary {
        year,
        month,
        income,
        expenses,
        balance,
        income_count,
        expense_count,
        savings_rate_pct,
        spending_by_category,
        spent_by_category_id: spent_by_cat,
        total_budget_limit,
        total_budgeted_spent,
        budgeted_category_count,
        budget_alerts,
    }
}

fn compute_annual_summary(transactions: &[Transaction], year: i32) -> AnnualSummary {
    let mut incomes = [Money::ZERO; 12];
    let mut expenses = [Money::ZERO; 12];

    for tx in transactions {
        if tx.date.year() != year {
            continue;
        }
        let idx = (tx.date.month() as usize).saturating_sub(1).min(11);
        match tx.transaction_type {
            TransactionType::Income => incomes[idx] += tx.amount,
            TransactionType::Expense => expenses[idx] += tx.amount,
        }
    }

    let mut months = [MonthTotal {
        month: 1,
        income: Money::ZERO,
        expenses: Money::ZERO,
        balance: Money::ZERO,
        savings_rate_pct: None,
    }; 12];

    let mut annual_income = Money::ZERO;
    let mut annual_expenses = Money::ZERO;
    let mut active_months = 0usize;
    let mut best_net_month: Option<(u32, Money)> = None;
    let mut highest_spend_month: Option<(u32, Money)> = None;

    for idx in 0..12 {
        let m = (idx + 1) as u32;
        let inc = incomes[idx];
        let exp = expenses[idx];
        let bal = inc - exp;
        let sr = if inc.is_positive() {
            Some((bal.ratio_of(inc) * 100.0).round())
        } else {
            None
        };

        months[idx] = MonthTotal {
            month: m,
            income: inc,
            expenses: exp,
            balance: bal,
            savings_rate_pct: sr,
        };

        annual_income += inc;
        annual_expenses += exp;

        if inc.is_positive() || exp.is_positive() {
            active_months += 1;
            if best_net_month.map_or(true, |(_, best)| bal > best) {
                best_net_month = Some((m, bal));
            }
            if exp.is_positive() && highest_spend_month.map_or(true, |(_, high)| exp > high) {
                highest_spend_month = Some((m, exp));
            }
        }
    }

    let annual_balance = annual_income - annual_expenses;
    let annual_savings_rate_pct = if annual_income.is_positive() {
        Some((annual_balance.ratio_of(annual_income) * 100.0).round())
    } else {
        None
    };

    AnnualSummary {
        year,
        months,
        annual_income,
        annual_expenses,
        annual_balance,
        annual_savings_rate_pct,
        active_months,
        avg_monthly_income: annual_income.div_count(active_months),
        avg_monthly_spend: annual_expenses.div_count(active_months),
        best_net_month,
        highest_spend_month,
    }
}
