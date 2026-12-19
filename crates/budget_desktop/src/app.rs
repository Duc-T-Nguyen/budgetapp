use crate::layout::{
    render_section_grid, CardRenderContext, LayoutPhysics, LayoutStore, SectionId,
};
use crate::ui;
use budget_core::domain::{current_year_month, today_iso};
use budget_core::{BudgetEngine, NewCategoryInput, NewTransactionInput, TransactionType};
use eframe::egui;

const LAYOUT_STATE_KEY: &str = "layouts_v1";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Dashboard,
    Transactions,
    Categories,
    Reports,
}

impl ActiveTab {
    pub fn section_id(self) -> SectionId {
        match self {
            ActiveTab::Dashboard => SectionId::Dashboard,
            ActiveTab::Transactions => SectionId::Transactions,
            ActiveTab::Categories => SectionId::Categories,
            ActiveTab::Reports => SectionId::Reports,
        }
    }
}

/// Thin desktop UI shell holding only transient UI/form state and delegating
/// all persistence, domain rules, and cached rollups to `budget_core::BudgetEngine`.
pub struct BudgetApp {
    pub engine: BudgetEngine,
    pub layouts: LayoutStore,
    pub layout_physics: LayoutPhysics,
    pub active_tab: ActiveTab,

    // Transaction form state
    pub form_type: TransactionType,
    pub form_amount: String,
    pub form_description: String,
    pub form_category_id: String,
    pub form_date: String,
    pub form_error: Option<String>,
    pub form_success: Option<String>,

    // Transaction filter state
    pub tx_search: String,
    pub tx_type_filter: Option<TransactionType>,

    // Category form & inline limit edit state
    pub cat_name: String,
    pub cat_limit: String,
    pub cat_error: Option<String>,
    pub cat_notice: Option<String>,
    pub editing_cat_limit_id: Option<String>,
    pub editing_cat_limit_input: String,
    pub cat_edit_error: Option<String>,

    // Active period filter
    pub filter_year: i32,
    pub filter_month: u32,
}

impl BudgetApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let engine = BudgetEngine::open_default()
            .or_else(|_| BudgetEngine::open_in_memory())
            .expect("initialize budget engine");

        let layouts = engine
            .load_ui_state(LAYOUT_STATE_KEY)
            .and_then(|json| LayoutStore::from_json_str(&json))
            .unwrap_or_default();

        let (year, month) = current_year_month();
        let first_cat_id = engine
            .categories()
            .first()
            .map(|c| c.id.clone())
            .unwrap_or_default();

        Self {
            engine,
            layouts,
            layout_physics: LayoutPhysics::default(),
            active_tab: ActiveTab::Dashboard,
            form_type: TransactionType::Expense,
            form_amount: String::new(),
            form_description: String::new(),
            form_category_id: first_cat_id,
            form_date: today_iso(),
            form_error: None,
            form_success: None,
            tx_search: String::new(),
            tx_type_filter: None,
            cat_name: String::new(),
            cat_limit: String::new(),
            cat_error: None,
            cat_notice: None,
            editing_cat_limit_id: None,
            editing_cat_limit_input: String::new(),
            cat_edit_error: None,
            filter_year: year,
            filter_month: month,
        }
    }

    pub fn render_section_layout<F>(
        &mut self,
        ui: &mut egui::Ui,
        section: SectionId,
        mut render_body: F,
    ) where
        F: FnMut(&mut Self, &mut egui::Ui, CardRenderContext),
    {
        let mut section_layout = self.layouts.get(section).clone();
        let mut physics = std::mem::take(&mut self.layout_physics);

        let changed = render_section_grid(ui, &mut section_layout, &mut physics, |ui, ctx| {
            render_body(self, ui, ctx);
        });

        self.layout_physics = physics;
        if changed {
            *self.layouts.get_mut(section) = section_layout;
            if let Ok(json) = self.layouts.to_json_pretty() {
                let _ = self.engine.save_ui_state(LAYOUT_STATE_KEY, &json);
            }
        }
    }

    pub fn submit_transaction(&mut self) {
        self.form_error = None;
        self.form_success = None;

        let res = self.engine.add_transaction(NewTransactionInput {
            transaction_type: self.form_type,
            amount_input: &self.form_amount,
            description: &self.form_description,
            category_id: &self.form_category_id,
            date_input: &self.form_date,
        });

        match res {
            Ok(_) => {
                self.form_amount.clear();
                self.form_description.clear();
                self.form_success = Some("Transaction saved successfully.".into());
            }
            Err(err) => {
                self.form_error = Some(err.to_string());
            }
        }
    }

    pub fn delete_transaction(&mut self, id: &str) {
        let _ = self.engine.delete_transaction(id);
    }

    pub fn reassign_transaction_category(&mut self, tx_id: &str, new_category_id: &str) {
        let _ = self
            .engine
            .reassign_transaction_category(tx_id, new_category_id);
    }

    pub fn add_category(&mut self) {
        self.cat_error = None;
        self.cat_notice = None;

        let res = self.engine.add_category(NewCategoryInput {
            name: &self.cat_name,
            limit_input: &self.cat_limit,
        });

        match res {
            Ok(cat) => {
                if self.form_category_id.is_empty() {
                    self.form_category_id = cat.id;
                }
                self.cat_name.clear();
                self.cat_limit.clear();
            }
            Err(err) => {
                self.cat_error = Some(err.to_string());
            }
        }
    }

    pub fn start_edit_category_limit(&mut self, category_id: &str) {
        self.cat_edit_error = None;
        self.editing_cat_limit_id = Some(category_id.to_string());
        self.editing_cat_limit_input = self
            .engine
            .category_by_id(category_id)
            .and_then(|c| c.budget_limit)
            .map(|limit| limit.format_input())
            .unwrap_or_default();
    }

    pub fn cancel_edit_category_limit(&mut self) {
        self.editing_cat_limit_id = None;
        self.editing_cat_limit_input.clear();
        self.cat_edit_error = None;
    }

    pub fn save_edited_category_limit(&mut self, category_id: &str) {
        self.cat_edit_error = None;
        match self
            .engine
            .update_category_limit_input(category_id, &self.editing_cat_limit_input)
        {
            Ok(_) => self.cancel_edit_category_limit(),
            Err(err) => self.cat_edit_error = Some(err.to_string()),
        }
    }

    pub fn clear_category_limit(&mut self, category_id: &str) {
        if self.engine.clear_category_limit(category_id).is_ok() {
            self.cancel_edit_category_limit();
        }
    }

    pub fn delete_category(&mut self, category_id: &str) {
        self.cat_error = None;
        self.cat_notice = None;

        match self.engine.delete_category(category_id) {
            Ok(reassigned) => {
                if self.editing_cat_limit_id.as_deref() == Some(category_id) {
                    self.cancel_edit_category_limit();
                }
                if self.form_category_id == category_id {
                    self.form_category_id = self
                        .engine
                        .categories()
                        .first()
                        .map(|c| c.id.clone())
                        .unwrap_or_default();
                }
                if reassigned > 0 {
                    self.cat_notice = Some(format!(
                        "Category deleted; {} transaction{} reassigned to fallback category.",
                        reassigned,
                        if reassigned == 1 { "" } else { "s" }
                    ));
                }
            }
            Err(err) => {
                self.cat_error = Some(err.to_string());
            }
        }
    }
}

impl eframe::App for BudgetApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ui::render(self, ctx);
    }
}
