use crate::domain::{
    default_seed_categories, Category, DomainError, Transaction, TransactionType,
};
use crate::money::Money;
use chrono::{Local, NaiveDate};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use uuid::Uuid;

const SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS schema_meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS categories (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE COLLATE NOCASE,
    budget_limit_cents INTEGER CHECK (budget_limit_cents IS NULL OR budget_limit_cents > 0),
    sort_order INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS transactions (
    id TEXT PRIMARY KEY,
    tx_type TEXT NOT NULL CHECK (tx_type IN ('income', 'expense')),
    amount_cents INTEGER NOT NULL CHECK (amount_cents > 0),
    description TEXT NOT NULL,
    category_id TEXT NOT NULL REFERENCES categories(id) ON UPDATE CASCADE ON DELETE RESTRICT,
    tx_date TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_transactions_date ON transactions(tx_date DESC);
CREATE INDEX IF NOT EXISTS idx_transactions_type_date ON transactions(tx_type, tx_date);
CREATE INDEX IF NOT EXISTS idx_transactions_category ON transactions(category_id);

CREATE TABLE IF NOT EXISTS ui_state (
    key TEXT PRIMARY KEY,
    json_value TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
"#;

/// Embedded SQLite (WAL mode) persistence layer for `budget_core`.
pub struct SqliteStore {
    conn: Connection,
    db_path: Option<PathBuf>,
}

impl SqliteStore {
    /// Opens the default application SQLite database at
    /// `<data_dir>/budget_app/budget.db`, automatically migrating legacy `data.json`
    /// and `layouts.json` on first launch if present.
    pub fn open_default() -> Result<Self, DomainError> {
        let dir = Self::default_app_dir();
        std::fs::create_dir_all(&dir).map_err(|e| DomainError::Storage(e.to_string()))?;
        let db_path = dir.join("budget.db");
        let legacy_data = dir.join("data.json");
        let legacy_layouts = dir.join("layouts.json");

        let mut store = Self::open_path(&db_path)?;
        store.initialize_or_migrate(Some(&legacy_data), Some(&legacy_layouts))?;
        Ok(store)
    }

    /// Opens or creates a SQLite database at a specific filesystem path.
    pub fn open_path(path: &Path) -> Result<Self, DomainError> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| DomainError::Storage(e.to_string()))?;
            }
        }
        let conn = Connection::open(path).map_err(map_sql_err)?;
        let store = Self {
            conn,
            db_path: Some(path.to_path_buf()),
        };
        store.configure_and_migrate_schema()?;
        Ok(store)
    }

    /// Opens an isolated in-memory SQLite database seeded with default categories (for tests).
    pub fn open_in_memory() -> Result<Self, DomainError> {
        let conn = Connection::open_in_memory().map_err(map_sql_err)?;
        let mut store = Self {
            conn,
            db_path: None,
        };
        store.configure_and_migrate_schema()?;
        store.initialize_or_migrate(None, None)?;
        Ok(store)
    }

    pub fn db_path(&self) -> Option<&Path> {
        self.db_path.as_deref()
    }

    pub fn default_app_dir() -> PathBuf {
        let mut path = dirs_next::data_dir().unwrap_or_else(|| PathBuf::from("."));
        path.push("budget_app");
        path
    }

    fn configure_and_migrate_schema(&self) -> Result<(), DomainError> {
        self.conn
            .execute_batch(
                "PRAGMA journal_mode = WAL;
                 PRAGMA synchronous = NORMAL;
                 PRAGMA foreign_keys = ON;
                 PRAGMA busy_timeout = 5000;",
            )
            .map_err(map_sql_err)?;
        self.conn.execute_batch(SCHEMA_SQL).map_err(map_sql_err)?;
        Ok(())
    }

    /// Runs once per fresh database: imports legacy `data.json` if present,
    /// otherwise seeds default categories. Also imports legacy `layouts.json` into `ui_state`.
    pub fn initialize_or_migrate(
        &mut self,
        legacy_data_json: Option<&Path>,
        legacy_layouts_json: Option<&Path>,
    ) -> Result<(), DomainError> {
        let initialized: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM schema_meta WHERE key = 'initialized'",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(map_sql_err)?;

        if initialized.is_none() {
            let mut imported = false;
            if let Some(json_path) = legacy_data_json {
                if json_path.exists() {
                    if let Ok(contents) = std::fs::read_to_string(json_path) {
                        if let Ok(legacy) = serde_json::from_str::<LegacyAppData>(&contents) {
                            self.import_legacy_data(legacy)?;
                            imported = true;
                        }
                    }
                }
            }

            if !imported {
                self.seed_default_categories()?;
            }

            self.conn
                .execute(
                    "INSERT OR REPLACE INTO schema_meta (key, value) VALUES ('initialized', '1')",
                    [],
                )
                .map_err(map_sql_err)?;
        }

        // One-time import of legacy layouts.json into ui_state table if not already present.
        if let Some(layouts_path) = legacy_layouts_json {
            let has_layouts = self.load_ui_state("layouts_v1")?.is_some();
            if !has_layouts && layouts_path.exists() {
                if let Ok(contents) = std::fs::read_to_string(layouts_path) {
                    let _ = self.save_ui_state("layouts_v1", &contents);
                }
            }
        }

        Ok(())
    }

    fn seed_default_categories(&mut self) -> Result<(), DomainError> {
        let tx = self.conn.transaction().map_err(map_sql_err)?;
        for (idx, (name, limit)) in default_seed_categories().into_iter().enumerate() {
            let id = Uuid::new_v4().to_string();
            tx.execute(
                "INSERT OR IGNORE INTO categories (id, name, budget_limit_cents, sort_order)
                 VALUES (?1, ?2, ?3, ?4)",
                params![id, name, limit.map(Money::cents), idx as i64],
            )
            .map_err(map_sql_err)?;
        }
        tx.commit().map_err(map_sql_err)?;
        Ok(())
    }

    fn import_legacy_data(&mut self, legacy: LegacyAppData) -> Result<(), DomainError> {
        let tx = self.conn.transaction().map_err(map_sql_err)?;
        let mut name_to_id: HashMap<String, String> = HashMap::new();
        let mut next_order: i64 = 0;

        for cat in legacy.categories {
            let trimmed = cat.name.trim();
            if trimmed.is_empty() {
                continue;
            }
            let key = trimmed.to_lowercase();
            if name_to_id.contains_key(&key) {
                continue;
            }
            let id = Uuid::new_v4().to_string();
            let limit_cents = cat
                .budget_limit
                .and_then(Money::from_dollars_f64)
                .filter(|m| m.is_positive())
                .map(Money::cents);

            tx.execute(
                "INSERT INTO categories (id, name, budget_limit_cents, sort_order)
                 VALUES (?1, ?2, ?3, ?4)",
                params![id, trimmed, limit_cents, next_order],
            )
            .map_err(map_sql_err)?;
            name_to_id.insert(key, id);
            next_order += 1;
        }

        if name_to_id.is_empty() {
            for (name, limit) in default_seed_categories() {
                let id = Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO categories (id, name, budget_limit_cents, sort_order)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![id, name, limit.map(Money::cents), next_order],
                )
                .map_err(map_sql_err)?;
                name_to_id.insert(name.to_lowercase(), id);
                next_order += 1;
            }
        }

        for legacy_tx in legacy.transactions {
            let Some(money) = Money::from_dollars_f64(legacy_tx.amount).filter(|m| m.is_positive())
            else {
                continue;
            };
            let cat_name = {
                let t = legacy_tx.category.trim();
                if t.is_empty() {
                    "Other"
                } else {
                    t
                }
            };
            let key = cat_name.to_lowercase();
            let cat_id = if let Some(existing) = name_to_id.get(&key) {
                existing.clone()
            } else {
                let new_id = Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO categories (id, name, budget_limit_cents, sort_order)
                     VALUES (?1, ?2, NULL, ?3)",
                    params![new_id, cat_name, next_order],
                )
                .map_err(map_sql_err)?;
                name_to_id.insert(key, new_id.clone());
                next_order += 1;
                new_id
            };

            let tx_id = if legacy_tx.id.trim().is_empty() {
                Uuid::new_v4().to_string()
            } else {
                legacy_tx.id
            };

            tx.execute(
                "INSERT OR IGNORE INTO transactions
                 (id, tx_type, amount_cents, description, category_id, tx_date)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    tx_id,
                    legacy_tx.transaction_type.as_db_str(),
                    money.cents(),
                    legacy_tx.description.trim(),
                    cat_id,
                    legacy_tx.date.format("%Y-%m-%d").to_string(),
                ],
            )
            .map_err(map_sql_err)?;
        }

        tx.commit().map_err(map_sql_err)?;
        Ok(())
    }

    pub fn load_categories(&self) -> Result<Vec<Category>, DomainError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, budget_limit_cents
                 FROM categories
                 ORDER BY sort_order ASC, name COLLATE NOCASE ASC",
            )
            .map_err(map_sql_err)?;

        let rows = stmt
            .query_map([], |row| {
                let limit_cents: Option<i64> = row.get(2)?;
                Ok(Category {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    budget_limit: limit_cents.map(Money::from_cents),
                })
            })
            .map_err(map_sql_err)?;

        let mut categories = Vec::new();
        for row in rows {
            categories.push(row.map_err(map_sql_err)?);
        }
        Ok(categories)
    }

    pub fn load_transactions(&self) -> Result<Vec<Transaction>, DomainError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT t.id, t.tx_type, t.amount_cents, t.description,
                        t.category_id, c.name, t.tx_date
                 FROM transactions t
                 JOIN categories c ON c.id = t.category_id
                 ORDER BY t.tx_date DESC, t.rowid DESC",
            )
            .map_err(map_sql_err)?;

        let rows = stmt
            .query_map([], |row| {
                let tx_type_raw: String = row.get(1)?;
                let amount_cents: i64 = row.get(2)?;
                let date_raw: String = row.get(6)?;
                let tx_type = TransactionType::from_db_str(&tx_type_raw)
                    .unwrap_or(TransactionType::Expense);
                let date = NaiveDate::parse_from_str(&date_raw, "%Y-%m-%d")
                    .unwrap_or_else(|_| Local::now().date_naive());

                Ok(Transaction {
                    id: row.get(0)?,
                    transaction_type: tx_type,
                    amount: Money::from_cents(amount_cents),
                    description: row.get(3)?,
                    category_id: row.get(4)?,
                    category_name: row.get(5)?,
                    date,
                })
            })
            .map_err(map_sql_err)?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(map_sql_err)?);
        }
        Ok(out)
    }

    pub fn insert_transaction(
        &self,
        tx_type: TransactionType,
        amount: Money,
        description: &str,
        category_id: &str,
        date: NaiveDate,
    ) -> Result<Transaction, DomainError> {
        let category_name: String = self
            .conn
            .query_row(
                "SELECT name FROM categories WHERE id = ?1",
                params![category_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(map_sql_err)?
            .ok_or(DomainError::MissingCategory)?;

        let id = Uuid::new_v4().to_string();
        let date_str = date.format("%Y-%m-%d").to_string();
        self.conn
            .execute(
                "INSERT INTO transactions (id, tx_type, amount_cents, description, category_id, tx_date)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    id,
                    tx_type.as_db_str(),
                    amount.cents(),
                    description,
                    category_id,
                    date_str,
                ],
            )
            .map_err(map_sql_err)?;

        Ok(Transaction {
            id,
            transaction_type: tx_type,
            amount,
            description: description.to_string(),
            category_id: category_id.to_string(),
            category_name,
            date,
        })
    }

    pub fn delete_transaction(&self, id: &str) -> Result<bool, DomainError> {
        let affected = self
            .conn
            .execute("DELETE FROM transactions WHERE id = ?1", params![id])
            .map_err(map_sql_err)?;
        Ok(affected > 0)
    }

    pub fn update_transaction_category(
        &self,
        tx_id: &str,
        new_category_id: &str,
    ) -> Result<bool, DomainError> {
        let exists: Option<i64> = self
            .conn
            .query_row(
                "SELECT 1 FROM categories WHERE id = ?1",
                params![new_category_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(map_sql_err)?;

        if exists.is_none() {
            return Err(DomainError::MissingCategory);
        }

        let affected = self
            .conn
            .execute(
                "UPDATE transactions SET category_id = ?1 WHERE id = ?2 AND category_id != ?1",
                params![new_category_id, tx_id],
            )
            .map_err(map_sql_err)?;
        Ok(affected > 0)
    }

    pub fn insert_category(
        &self,
        name: &str,
        budget_limit: Option<Money>,
    ) -> Result<Category, DomainError> {
        let duplicate: Option<String> = self
            .conn
            .query_row(
                "SELECT name FROM categories WHERE name = ?1 COLLATE NOCASE",
                params![name],
                |row| row.get(0),
            )
            .optional()
            .map_err(map_sql_err)?;

        if duplicate.is_some() {
            return Err(DomainError::DuplicateCategory(name.to_string()));
        }

        let next_order: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(MAX(sort_order) + 1, 0) FROM categories",
                [],
                |row| row.get(0),
            )
            .map_err(map_sql_err)?;

        let id = Uuid::new_v4().to_string();
        self.conn
            .execute(
                "INSERT INTO categories (id, name, budget_limit_cents, sort_order)
                 VALUES (?1, ?2, ?3, ?4)",
                params![id, name, budget_limit.map(Money::cents), next_order],
            )
            .map_err(map_sql_err)?;

        Ok(Category {
            id,
            name: name.to_string(),
            budget_limit,
        })
    }

    pub fn update_category_limit(
        &self,
        category_id: &str,
        new_limit: Option<Money>,
    ) -> Result<bool, DomainError> {
        let affected = self
            .conn
            .execute(
                "UPDATE categories SET budget_limit_cents = ?1 WHERE id = ?2",
                params![new_limit.map(Money::cents), category_id],
            )
            .map_err(map_sql_err)?;
        if affected == 0 {
            return Err(DomainError::NotFound("Category"));
        }
        Ok(true)
    }

    /// Atomically deletes a category. Any transactions referencing it are reassigned
    /// to `"Other"` (or the first remaining category) so foreign-key integrity is preserved.
    /// Returns the number of reassigned transactions.
    pub fn delete_category(&mut self, category_id: &str) -> Result<usize, DomainError> {
        let tx = self.conn.transaction().map_err(map_sql_err)?;

        let tx_count: i64 = tx
            .query_row(
                "SELECT COUNT(*) FROM transactions WHERE category_id = ?1",
                params![category_id],
                |row| row.get(0),
            )
            .map_err(map_sql_err)?;

        let mut reassigned = 0usize;
        if tx_count > 0 {
            let fallback_id: Option<String> = tx
                .query_row(
                    "SELECT id FROM categories
                     WHERE id != ?1
                     ORDER BY CASE WHEN LOWER(name) = 'other' THEN 0 ELSE 1 END, sort_order ASC
                     LIMIT 1",
                    params![category_id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(map_sql_err)?;

            let Some(target_id) = fallback_id else {
                return Err(DomainError::CannotDeleteLastUsedCategory);
            };

            reassigned = tx
                .execute(
                    "UPDATE transactions SET category_id = ?1 WHERE category_id = ?2",
                    params![target_id, category_id],
                )
                .map_err(map_sql_err)?;
        }

        let deleted = tx
            .execute("DELETE FROM categories WHERE id = ?1", params![category_id])
            .map_err(map_sql_err)?;
        if deleted == 0 {
            return Err(DomainError::NotFound("Category"));
        }

        tx.commit().map_err(map_sql_err)?;
        Ok(reassigned)
    }

    pub fn load_ui_state(&self, key: &str) -> Result<Option<String>, DomainError> {
        self.conn
            .query_row(
                "SELECT json_value FROM ui_state WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()
            .map_err(map_sql_err)
    }

    pub fn save_ui_state(&self, key: &str, json_value: &str) -> Result<(), DomainError> {
        let now = Local::now().to_rfc3339();
        self.conn
            .execute(
                "INSERT OR REPLACE INTO ui_state (key, json_value, updated_at)
                 VALUES (?1, ?2, ?3)",
                params![key, json_value, now],
            )
            .map_err(map_sql_err)?;
        Ok(())
    }
}

fn map_sql_err(err: rusqlite::Error) -> DomainError {
    DomainError::Storage(err.to_string())
}

#[derive(Debug, Deserialize)]
struct LegacyTransaction {
    id: String,
    transaction_type: TransactionType,
    amount: f64,
    description: String,
    category: String,
    date: NaiveDate,
}

#[derive(Debug, Deserialize)]
struct LegacyCategory {
    name: String,
    budget_limit: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct LegacyAppData {
    #[serde(default)]
    transactions: Vec<LegacyTransaction>,
    #[serde(default)]
    categories: Vec<LegacyCategory>,
}
