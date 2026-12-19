use crate::domain::{
    Category, DomainError, NewCategoryInput, NewTransactionInput, Transaction, TransactionType,
};
use crate::money::Money;
use crate::rollups::{AnnualSummary, MonthSummary, RollupCache};
use crate::storage::SqliteStore;
use chrono::NaiveDate;
use std::path::Path;

/// Result of filtering transactions by search query and optional type.
#[derive(Debug, Clone)]
pub struct FilteredTransactions {
    pub items: Vec<Transaction>,
    pub total_income: Money,
    pub total_expenses: Money,
    pub net: Money,
}

/// Shared application core combining SQLite WAL persistence, domain validation,
/// in-memory snapshot access, and O(1) version-stamped cached rollups.
///
/// Designed to be consumed directly by native desktop shells (`eframe`, Tauri)
/// or HTTP/API servers (`axum`) without duplicating business logic.
pub struct BudgetEngine {
    store: SqliteStore,
    categories: Vec<Category>,
    transactions: Vec<Transaction>,
    data_version: u64,
    rollups: RollupCache,
}

impl BudgetEngine {
    pub fn open_default() -> Result<Self, DomainError> {
        let store = SqliteStore::open_default()?;
        Self::from_store(store)
    }

    pub fn open_path(path: &Path) -> Result<Self, DomainError> {
        let mut store = SqliteStore::open_path(path)?;
        store.initialize_or_migrate(None, None)?;
        Self::from_store(store)
    }

    pub fn open_in_memory() -> Result<Self, DomainError> {
        let store = SqliteStore::open_in_memory()?;
        Self::from_store(store)
    }

    fn from_store(store: SqliteStore) -> Result<Self, DomainError> {
        let categories = store.load_categories()?;
        let transactions = store.load_transactions()?;
        Ok(Self {
            store,
            categories,
            transactions,
            data_version: 1,
            rollups: RollupCache::default(),
        })
    }

    fn refresh_snapshot(&mut self) -> Result<(), DomainError> {
        self.categories = self.store.load_categories()?;
        self.transactions = self.store.load_transactions()?;
        self.data_version = self.data_version.wrapping_add(1);
        Ok(())
    }

    pub fn db_path(&self) -> Option<&Path> {
        self.store.db_path()
    }

    pub fn data_version(&self) -> u64 {
        self.data_version
    }

    pub fn categories(&self) -> &[Category] {
        &self.categories
    }

    pub fn transactions(&self) -> &[Transaction] {
        &self.transactions
    }

    pub fn recent_transactions(&self, limit: usize) -> &[Transaction] {
        let end = limit.min(self.transactions.len());
        &self.transactions[..end]
    }

    pub fn category_by_id(&self, id: &str) -> Option<&Category> {
        self.categories.iter().find(|c| c.id == id)
    }

    pub fn category_by_name(&self, name: &str) -> Option<&Category> {
        self.categories
            .iter()
            .find(|c| c.name.eq_ignore_ascii_case(name.trim()))
    }

    pub fn month_summary(&mut self, year: i32, month: u32) -> &MonthSummary {
        self.rollups.month_summary(
            self.data_version,
            &self.categories,
            &self.transactions,
            year,
            month,
        )
    }

    pub fn annual_summary(&mut self, year: i32) -> &AnnualSummary {
        self.rollups
            .annual_summary(self.data_version, &self.transactions, year)
    }

    pub fn filter_transactions(
        &self,
        query: &str,
        tx_type: Option<TransactionType>,
    ) -> FilteredTransactions {
        let q = query.trim().to_lowercase();
        let mut items = Vec::new();
        let mut total_income = Money::ZERO;
        let mut total_expenses = Money::ZERO;

        for tx in &self.transactions {
            let type_ok = tx_type.map_or(true, |f| tx.transaction_type == f);
            let query_ok = q.is_empty()
                || tx.description.to_lowercase().contains(&q)
                || tx.category_name.to_lowercase().contains(&q);
            if type_ok && query_ok {
                match tx.transaction_type {
                    TransactionType::Income => total_income += tx.amount,
                    TransactionType::Expense => total_expenses += tx.amount,
                }
                items.push(tx.clone());
            }
        }

        FilteredTransactions {
            items,
            total_income,
            total_expenses,
            net: total_income - total_expenses,
        }
    }

    pub fn add_transaction(
        &mut self,
        input: NewTransactionInput<'_>,
    ) -> Result<Transaction, DomainError> {
        let amount = Money::parse_positive_dollars(input.amount_input)?;
        let description = input.description.trim();
        if description.is_empty() {
            return Err(DomainError::EmptyDescription);
        }
        if input.category_id.trim().is_empty() {
            return Err(DomainError::MissingCategory);
        }
        let date = NaiveDate::parse_from_str(input.date_input.trim(), "%Y-%m-%d")
            .map_err(|_| DomainError::InvalidDate)?;

        let created = self.store.insert_transaction(
            input.transaction_type,
            amount,
            description,
            input.category_id,
            date,
        )?;
        self.refresh_snapshot()?;
        Ok(created)
    }

    pub fn delete_transaction(&mut self, id: &str) -> Result<bool, DomainError> {
        let removed = self.store.delete_transaction(id)?;
        if removed {
            self.refresh_snapshot()?;
        }
        Ok(removed)
    }

    pub fn reassign_transaction_category(
        &mut self,
        tx_id: &str,
        new_category_id: &str,
    ) -> Result<bool, DomainError> {
        let updated = self
            .store
            .update_transaction_category(tx_id, new_category_id)?;
        if updated {
            self.refresh_snapshot()?;
        }
        Ok(updated)
    }

    pub fn add_category(&mut self, input: NewCategoryInput<'_>) -> Result<Category, DomainError> {
        let name = input.name.trim();
        if name.is_empty() {
            return Err(DomainError::EmptyCategoryName);
        }
        let limit = Money::parse_optional_limit(input.limit_input)?;
        let created = self.store.insert_category(name, limit)?;
        self.refresh_snapshot()?;
        Ok(created)
    }

    pub fn update_category_limit_input(
        &mut self,
        category_id: &str,
        limit_input: &str,
    ) -> Result<Option<Money>, DomainError> {
        let parsed = Money::parse_optional_limit(limit_input)?;
        self.store.update_category_limit(category_id, parsed)?;
        self.refresh_snapshot()?;
        Ok(parsed)
    }

    pub fn clear_category_limit(&mut self, category_id: &str) -> Result<(), DomainError> {
        self.store.update_category_limit(category_id, None)?;
        self.refresh_snapshot()?;
        Ok(())
    }

    /// Deletes a category, atomically reassigning any of its transactions to a fallback
    /// category (`Other` or first remaining category). Returns reassigned count.
    pub fn delete_category(&mut self, category_id: &str) -> Result<usize, DomainError> {
        let reassigned = self.store.delete_category(category_id)?;
        self.refresh_snapshot()?;
        Ok(reassigned)
    }

    pub fn load_ui_state(&self, key: &str) -> Option<String> {
        self.store.load_ui_state(key).ok().flatten()
    }

    pub fn save_ui_state(&self, key: &str, json_value: &str) -> Result<(), DomainError> {
        self.store.save_ui_state(key, json_value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sqlite_crud_exact_cents_and_category_reassignment() {
        let mut engine = BudgetEngine::open_in_memory().expect("open in-memory db");
        let food_id = engine.category_by_name("Food").unwrap().id.clone();
        let transport_id = engine.category_by_name("Transport").unwrap().id.clone();
        let salary_id = engine.category_by_name("Salary").unwrap().id.clone();

        let tx1 = engine
            .add_transaction(NewTransactionInput {
                transaction_type: TransactionType::Expense,
                amount_input: "12.10",
                description: "Lunch".into(),
                category_id: &food_id,
                date_input: "2026-07-10",
            })
            .unwrap();
        let _tx2 = engine
            .add_transaction(NewTransactionInput {
                transaction_type: TransactionType::Expense,
                amount_input: "0.20",
                description: "Tip".into(),
                category_id: &food_id,
                date_input: "2026-07-11",
            })
            .unwrap();
        let _tx3 = engine
            .add_transaction(NewTransactionInput {
                transaction_type: TransactionType::Income,
                amount_input: "3000",
                description: "Paycheck".into(),
                category_id: &salary_id,
                date_input: "2026-07-01",
            })
            .unwrap();

        // Exact integer cent sum: 1210 + 20 = 1230 ($12.30)
        {
            let m = engine.month_summary(2026, 7);
            assert_eq!(m.income, Money::from_dollars(3000));
            assert_eq!(m.expenses, Money::from_cents(1230));
            assert_eq!(m.balance, Money::from_cents(298_770));
            assert_eq!(m.spending_by_category.len(), 1);
            assert_eq!(m.spending_by_category[0].category_name, "Food");
        }

        // Reassign tx1 to Transport and verify rollup cache invalidates automatically
        assert!(engine
            .reassign_transaction_category(&tx1.id, &transport_id)
            .unwrap());
        let m = engine.month_summary(2026, 7);
        assert_eq!(m.spending_by_category.len(), 2);
        assert_eq!(m.spending_by_category[0].category_name, "Transport");
        assert_eq!(m.spending_by_category[0].spent, Money::from_cents(1210));
    }

    #[test]
    fn category_limit_updates_and_atomic_delete_reassignment() {
        let mut engine = BudgetEngine::open_in_memory().expect("open in-memory db");
        let custom = engine
            .add_category(NewCategoryInput {
                name: "Coffee",
                limit_input: "50",
            })
            .unwrap();
        assert_eq!(custom.budget_limit, Some(Money::from_dollars(50)));

        // Update limit and trigger over-budget alert
        engine
            .add_transaction(NewTransactionInput {
                transaction_type: TransactionType::Expense,
                amount_input: "65.00",
                description: "Espresso beans".into(),
                category_id: &custom.id,
                date_input: "2026-08-05",
            })
            .unwrap();
        assert!(engine
            .month_summary(2026, 8)
            .budget_alerts
            .iter()
            .any(|a| a.category_name == "Coffee" && a.over_budget));

        // Raise limit -> alert clears
        let updated = engine
            .update_category_limit_input(&custom.id, "100")
            .unwrap();
        assert_eq!(updated, Some(Money::from_dollars(100)));
        assert!(engine.month_summary(2026, 8).budget_alerts.is_empty());

        // Clear limit -> None
        engine.clear_category_limit(&custom.id).unwrap();
        assert_eq!(engine.category_by_id(&custom.id).unwrap().budget_limit, None);

        // Deleting Coffee reassigns its transaction to Other (preserving FK integrity!)
        let reassigned = engine.delete_category(&custom.id).unwrap();
        assert_eq!(reassigned, 1);
        assert_eq!(engine.transactions()[0].category_name, "Other");
    }

    #[test]
    fn cached_rollups_avoid_redundant_recomputation_until_mutated() {
        let mut engine = BudgetEngine::open_in_memory().expect("open in-memory db");
        let food_id = engine.category_by_name("Food").unwrap().id.clone();

        let _ = engine.month_summary(2026, 5);
        let _ = engine.month_summary(2026, 5);
        let _ = engine.month_summary(2026, 5);
        assert_eq!(engine.rollups.compute_count, 1);

        let _ = engine.annual_summary(2026);
        let _ = engine.annual_summary(2026);
        assert_eq!(engine.rollups.compute_count, 2);

        // Mutating bumps data_version and invalidates cached rollups
        engine
            .add_transaction(NewTransactionInput {
                transaction_type: TransactionType::Expense,
                amount_input: "25.00",
                description: "Groceries".into(),
                category_id: &food_id,
                date_input: "2026-05-12",
            })
            .unwrap();

        let m = engine.month_summary(2026, 5);
        assert_eq!(m.expenses, Money::from_dollars(25));
        assert_eq!(engine.rollups.compute_count, 3);
    }

    #[test]
    fn legacy_data_json_auto_migrates_into_sqlite() {
        let tmp = std::env::temp_dir().join(format!(
            "budget_core_migration_test_{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&tmp).unwrap();
        let db_path = tmp.join("budget.db");
        let legacy_json = tmp.join("data.json");

        std::fs::write(
            &legacy_json,
            r#"{
                "categories": [
                    { "name": "Groceries", "budget_limit": 450.0 }
                ],
                "transactions": [
                    {
                        "id": "legacy-tx-1",
                        "transaction_type": "Expense",
                        "amount": 84.25,
                        "description": "Trader Joes",
                        "category": "Groceries",
                        "date": "2026-04-02"
                    }
                ]
            }"#,
        )
        .unwrap();

        let mut store = SqliteStore::open_path(&db_path).unwrap();
        store
            .initialize_or_migrate(Some(&legacy_json), None)
            .unwrap();
        let mut engine = BudgetEngine::from_store(store).unwrap();

        assert_eq!(engine.categories().len(), 1);
        assert_eq!(engine.categories()[0].name, "Groceries");
        assert_eq!(
            engine.categories()[0].budget_limit,
            Some(Money::from_dollars(450))
        );
        assert_eq!(engine.transactions().len(), 1);
        assert_eq!(engine.transactions()[0].amount, Money::from_cents(8425));
        assert_eq!(engine.month_summary(2026, 4).expenses, Money::from_cents(8425));

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
