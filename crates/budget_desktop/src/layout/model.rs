use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// High-level sections (tabs) of the budget app that each own a declarative layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SectionId {
    Dashboard,
    Transactions,
    Categories,
    Reports,
}

impl SectionId {
    pub fn title(self) -> &'static str {
        match self {
            SectionId::Dashboard => "Home Dashboard",
            SectionId::Transactions => "Transactions",
            SectionId::Categories => "Categories & Budgets",
            SectionId::Reports => "Annual Reports",
        }
    }
}

/// Stable identifier for every declarative card across all app sections.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CardId {
    // Dashboard section
    DashboardIncome,
    DashboardExpenses,
    DashboardBalance,
    DashboardSpendingByCategory,
    DashboardBudgetHealth,
    DashboardRecentTransactions,

    // Transactions section
    TransactionsAddForm,
    TransactionsFilterSummary,
    TransactionsLedger,

    // Categories section
    CategoriesAddForm,
    CategoriesBudgetOverview,
    CategoriesList,

    // Reports section
    ReportsAnnualSummary,
    ReportsMonthlyChart,
    ReportsSavingsHighlights,
    ReportsMonthlyBreakdown,
}

/// Declarative column span for a card in the responsive grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CardSpan {
    /// Occupies 1 grid column.
    Single,
    /// Occupies 2 grid columns (clamped to active column count).
    Wide,
    /// Always spans the full width of the active grid.
    Full,
}

impl CardSpan {
    /// Resolves this declarative span against the current responsive column count.
    pub fn resolve(self, active_columns: usize) -> usize {
        let cols = active_columns.max(1);
        match self {
            CardSpan::Single => 1,
            CardSpan::Wide => 2.min(cols),
            CardSpan::Full => cols,
        }
    }

    /// Cycles to the next visibly distinct span for the active column count.
    pub fn cycle(self, active_columns: usize) -> Self {
        match active_columns {
            0 | 1 => match self {
                CardSpan::Single => CardSpan::Wide,
                CardSpan::Wide => CardSpan::Full,
                CardSpan::Full => CardSpan::Single,
            },
            2 => match self {
                CardSpan::Single => CardSpan::Full,
                CardSpan::Wide | CardSpan::Full => CardSpan::Single,
            },
            _ => match self {
                CardSpan::Single => CardSpan::Wide,
                CardSpan::Wide => CardSpan::Full,
                CardSpan::Full => CardSpan::Single,
            },
        }
    }

    pub fn short_label(self, active_columns: usize) -> &'static str {
        let cols = active_columns.max(1);
        match (self, cols) {
            (CardSpan::Full, _) => "Full",
            (CardSpan::Wide, 3..) => "2/3",
            (CardSpan::Wide, 2) => "Full",
            (CardSpan::Wide, _) => "2c*",
            (CardSpan::Single, 3..) => "1/3",
            (CardSpan::Single, 2) => "1/2",
            (CardSpan::Single, _) => "1/1",
        }
    }
}

/// Allows responsive auto-reflow or an explicit column count override.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColumnMode {
    Auto,
    Fixed(usize),
}

impl Default for ColumnMode {
    fn default() -> Self {
        ColumnMode::Auto
    }
}

/// Breakpoint configuration governing responsive reflow for a section.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ResponsiveBreakpoints {
    pub two_col_min_width: f32,
    pub three_col_min_width: f32,
    pub max_columns: usize,
    pub column_gap: f32,
    pub row_gap: f32,
}

impl Default for ResponsiveBreakpoints {
    fn default() -> Self {
        Self {
            two_col_min_width: 580.0,
            three_col_min_width: 940.0,
            max_columns: 3,
            column_gap: 14.0,
            row_gap: 14.0,
        }
    }
}

impl ResponsiveBreakpoints {
    /// Resolves how many columns are active for a given available width and column mode.
    pub fn resolve_columns(&self, available_width: f32, mode: ColumnMode) -> usize {
        let max_cols = self.max_columns.max(1);
        match mode {
            ColumnMode::Fixed(n) => n.clamp(1, max_cols),
            ColumnMode::Auto => {
                if available_width >= self.three_col_min_width && max_cols >= 3 {
                    3
                } else if available_width >= self.two_col_min_width && max_cols >= 2 {
                    2
                } else {
                    1
                }
            }
        }
    }

    pub fn tier_label(&self, active_columns: usize) -> &'static str {
        match active_columns {
            1 => "Compact",
            2 => "Medium",
            _ => "Wide",
        }
    }
}

/// Declarative definition of a single card within a section layout.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CardSpec {
    pub id: CardId,
    pub title: String,
    pub accent: [u8; 3],
    pub span: CardSpan,
    pub collapsed: bool,
    pub visible: bool,
    pub pinned: bool,
    pub min_height: f32,
}

impl CardSpec {
    pub fn new(
        id: CardId,
        title: impl Into<String>,
        accent: [u8; 3],
        span: CardSpan,
        min_height: f32,
    ) -> Self {
        Self {
            id,
            title: title.into(),
            accent,
            span,
            collapsed: false,
            visible: true,
            pinned: false,
            min_height,
        }
    }
}

/// Declarative layout state for an entire section.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SectionLayout {
    pub section: SectionId,
    #[serde(default)]
    pub column_mode: ColumnMode,
    #[serde(default)]
    pub breakpoints: ResponsiveBreakpoints,
    pub cards: Vec<CardSpec>,
}

impl SectionLayout {
    pub fn default_for(section: SectionId) -> Self {
        let (breakpoints, cards) = match section {
            SectionId::Dashboard => (
                ResponsiveBreakpoints {
                    two_col_min_width: 580.0,
                    three_col_min_width: 920.0,
                    max_columns: 3,
                    column_gap: 14.0,
                    row_gap: 14.0,
                },
                vec![
                    CardSpec::new(
                        CardId::DashboardIncome,
                        "Total Income",
                        [80, 200, 120],
                        CardSpan::Single,
                        92.0,
                    ),
                    CardSpec::new(
                        CardId::DashboardExpenses,
                        "Total Expenses",
                        [220, 85, 85],
                        CardSpan::Single,
                        92.0,
                    ),
                    CardSpec::new(
                        CardId::DashboardBalance,
                        "Net Balance",
                        [80, 180, 220],
                        CardSpan::Single,
                        92.0,
                    ),
                    CardSpec::new(
                        CardId::DashboardSpendingByCategory,
                        "Spending by Category",
                        [230, 160, 60],
                        CardSpan::Wide,
                        180.0,
                    ),
                    CardSpec::new(
                        CardId::DashboardBudgetHealth,
                        "Budget Health",
                        [95, 205, 155],
                        CardSpan::Single,
                        180.0,
                    ),
                    CardSpec::new(
                        CardId::DashboardRecentTransactions,
                        "Recent Transactions",
                        [115, 160, 225],
                        CardSpan::Full,
                        150.0,
                    ),
                ],
            ),
            SectionId::Transactions => (
                ResponsiveBreakpoints {
                    two_col_min_width: 620.0,
                    three_col_min_width: 1020.0,
                    max_columns: 2,
                    column_gap: 14.0,
                    row_gap: 14.0,
                },
                vec![
                    CardSpec::new(
                        CardId::TransactionsAddForm,
                        "Add Transaction",
                        [80, 200, 120],
                        CardSpan::Single,
                        210.0,
                    ),
                    CardSpec::new(
                        CardId::TransactionsFilterSummary,
                        "Filter & Totals",
                        [80, 180, 220],
                        CardSpan::Single,
                        210.0,
                    ),
                    CardSpec::new(
                        CardId::TransactionsLedger,
                        "All Transactions",
                        [115, 160, 225],
                        CardSpan::Full,
                        250.0,
                    ),
                ],
            ),
            SectionId::Categories => (
                ResponsiveBreakpoints {
                    two_col_min_width: 620.0,
                    three_col_min_width: 1020.0,
                    max_columns: 2,
                    column_gap: 14.0,
                    row_gap: 14.0,
                },
                vec![
                    CardSpec::new(
                        CardId::CategoriesAddForm,
                        "Add New Category",
                        [80, 200, 120],
                        CardSpan::Single,
                        170.0,
                    ),
                    CardSpec::new(
                        CardId::CategoriesBudgetOverview,
                        "Monthly Budget Allocation",
                        [230, 160, 60],
                        CardSpan::Single,
                        170.0,
                    ),
                    CardSpec::new(
                        CardId::CategoriesList,
                        "All Categories",
                        [150, 130, 225],
                        CardSpan::Full,
                        240.0,
                    ),
                ],
            ),
            SectionId::Reports => (
                ResponsiveBreakpoints {
                    two_col_min_width: 600.0,
                    three_col_min_width: 960.0,
                    max_columns: 3,
                    column_gap: 14.0,
                    row_gap: 14.0,
                },
                vec![
                    CardSpec::new(
                        CardId::ReportsAnnualSummary,
                        "Annual Overview",
                        [80, 180, 220],
                        CardSpan::Full,
                        92.0,
                    ),
                    CardSpec::new(
                        CardId::ReportsMonthlyChart,
                        "Monthly Income vs Expenses",
                        [80, 200, 120],
                        CardSpan::Wide,
                        215.0,
                    ),
                    CardSpec::new(
                        CardId::ReportsSavingsHighlights,
                        "Savings Highlights",
                        [230, 160, 60],
                        CardSpan::Single,
                        215.0,
                    ),
                    CardSpec::new(
                        CardId::ReportsMonthlyBreakdown,
                        "Monthly Breakdown",
                        [115, 160, 225],
                        CardSpan::Full,
                        260.0,
                    ),
                ],
            ),
        };

        Self {
            section,
            column_mode: ColumnMode::Auto,
            breakpoints,
            cards,
        }
    }

    pub fn visible_cards(&self) -> Vec<&CardSpec> {
        self.cards.iter().filter(|c| c.visible).collect()
    }

    pub fn hidden_cards(&self) -> Vec<&CardSpec> {
        self.cards.iter().filter(|c| !c.visible).collect()
    }

    pub fn card(&self, id: CardId) -> Option<&CardSpec> {
        self.cards.iter().find(|c| c.id == id)
    }

    pub fn card_mut(&mut self, id: CardId) -> Option<&mut CardSpec> {
        self.cards.iter_mut().find(|c| c.id == id)
    }

    #[cfg(test)]
    pub fn visible_index_of(&self, id: CardId) -> Option<usize> {
        self.cards
            .iter()
            .filter(|c| c.visible)
            .position(|c| c.id == id)
    }

    pub fn can_move(&self, id: CardId, delta: isize) -> bool {
        let Some(card) = self.card(id) else {
            return false;
        };
        if !card.visible || card.pinned {
            return false;
        }
        let unpinned_ids: Vec<CardId> = self
            .cards
            .iter()
            .filter(|c| c.visible && !c.pinned)
            .map(|c| c.id)
            .collect();
        let Some(pos) = unpinned_ids.iter().position(|&cid| cid == id) else {
            return false;
        };
        let target = pos as isize + delta;
        target >= 0 && (target as usize) < unpinned_ids.len()
    }

    /// Moves a visible, unpinned card by `delta` steps among unpinned slots,
    /// leaving every pinned card anchored at its exact visible index.
    pub fn move_card_by(&mut self, id: CardId, delta: isize) -> bool {
        if delta == 0 || !self.can_move(id, delta) {
            return false;
        }
        let visible: Vec<CardSpec> = self.cards.iter().filter(|c| c.visible).cloned().collect();
        let hidden: Vec<CardSpec> = self.cards.iter().filter(|c| !c.visible).cloned().collect();

        let mut pinned_slots: Vec<(usize, CardSpec)> = Vec::new();
        let mut unpinned: Vec<CardSpec> = Vec::new();
        for (idx, card) in visible.into_iter().enumerate() {
            if card.pinned {
                pinned_slots.push((idx, card));
            } else {
                unpinned.push(card);
            }
        }

        let Some(old_idx) = unpinned.iter().position(|c| c.id == id) else {
            return false;
        };
        let new_idx = (old_idx as isize + delta).clamp(0, (unpinned.len() - 1) as isize) as usize;
        if old_idx == new_idx {
            return false;
        }

        let moved = unpinned.remove(old_idx);
        unpinned.insert(new_idx, moved);

        self.rebuild_card_list(pinned_slots, unpinned, hidden);
        true
    }

    /// Moves a visible, unpinned card to the requested target visible slot index,
    /// keeping pinned cards locked at their exact visible indices.
    pub fn move_card_to_visible_index(&mut self, id: CardId, target_visible_idx: usize) -> bool {
        let Some(card) = self.card(id) else {
            return false;
        };
        if !card.visible || card.pinned {
            return false;
        }

        let visible: Vec<CardSpec> = self.cards.iter().filter(|c| c.visible).cloned().collect();
        let hidden: Vec<CardSpec> = self.cards.iter().filter(|c| !c.visible).cloned().collect();
        let total_visible = visible.len();
        if total_visible <= 1 {
            return false;
        }

        let clamped_target = target_visible_idx.min(total_visible - 1);
        let mut pinned_slots: Vec<(usize, CardSpec)> = Vec::new();
        let mut unpinned: Vec<CardSpec> = Vec::new();
        let mut unpinned_visible_indices: Vec<usize> = Vec::new();

        for (idx, card) in visible.into_iter().enumerate() {
            if card.pinned {
                pinned_slots.push((idx, card));
            } else {
                unpinned_visible_indices.push(idx);
                unpinned.push(card);
            }
        }

        let Some(old_unpinned_idx) = unpinned.iter().position(|c| c.id == id) else {
            return false;
        };

        // Find the closest unpinned slot index corresponding to `clamped_target`.
        let new_unpinned_idx = unpinned_visible_indices
            .iter()
            .enumerate()
            .min_by_key(|(_, &vis_idx)| vis_idx.abs_diff(clamped_target))
            .map(|(u_idx, _)| u_idx)
            .unwrap_or(old_unpinned_idx);

        if old_unpinned_idx == new_unpinned_idx {
            return false;
        }

        let moved = unpinned.remove(old_unpinned_idx);
        unpinned.insert(new_unpinned_idx, moved);

        self.rebuild_card_list(pinned_slots, unpinned, hidden);
        true
    }

    fn rebuild_card_list(
        &mut self,
        pinned_slots: Vec<(usize, CardSpec)>,
        unpinned: Vec<CardSpec>,
        hidden: Vec<CardSpec>,
    ) {
        let total_visible = pinned_slots.len() + unpinned.len();
        let mut pinned_map: HashMap<usize, CardSpec> = pinned_slots.into_iter().collect();
        let mut unpinned_iter = unpinned.into_iter();
        let mut rebuilt = Vec::with_capacity(total_visible + hidden.len());

        for idx in 0..total_visible {
            if let Some(pinned) = pinned_map.remove(&idx) {
                rebuilt.push(pinned);
            } else if let Some(card) = unpinned_iter.next() {
                rebuilt.push(card);
            }
        }
        rebuilt.extend(unpinned_iter);
        rebuilt.extend(hidden);
        self.cards = rebuilt;
    }

    pub fn cycle_span(&mut self, id: CardId, active_columns: usize) -> bool {
        if let Some(card) = self.card_mut(id) {
            let next = card.span.cycle(active_columns);
            if next != card.span {
                card.span = next;
                return true;
            }
        }
        false
    }

    pub fn toggle_collapse(&mut self, id: CardId) -> bool {
        if let Some(card) = self.card_mut(id) {
            card.collapsed = !card.collapsed;
            return true;
        }
        false
    }

    pub fn toggle_pin(&mut self, id: CardId) -> bool {
        if let Some(card) = self.card_mut(id) {
            card.pinned = !card.pinned;
            return true;
        }
        false
    }

    pub fn set_visible(&mut self, id: CardId, visible: bool) -> bool {
        if let Some(card) = self.card_mut(id) {
            if card.visible != visible {
                card.visible = visible;
                return true;
            }
        }
        false
    }

    pub fn reset_to_default(&mut self) {
        *self = Self::default_for(self.section);
    }

    /// Ensures any newly introduced cards from defaults are appended and invalid ones pruned,
    /// while preserving user-customized order, spans, collapsed/pinned/visible flags.
    pub fn reconcile_with_defaults(&mut self) {
        let defaults = Self::default_for(self.section);
        let valid_ids: Vec<CardId> = defaults.cards.iter().map(|c| c.id).collect();
        self.cards.retain(|c| valid_ids.contains(&c.id));

        for default_card in defaults.cards {
            if !self.cards.iter().any(|c| c.id == default_card.id) {
                self.cards.push(default_card);
            }
        }
    }
}

/// Persistent collection of declarative section layouts for the entire application.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutStore {
    pub dashboard: SectionLayout,
    pub transactions: SectionLayout,
    pub categories: SectionLayout,
    pub reports: SectionLayout,
}

impl Default for LayoutStore {
    fn default() -> Self {
        Self {
            dashboard: SectionLayout::default_for(SectionId::Dashboard),
            transactions: SectionLayout::default_for(SectionId::Transactions),
            categories: SectionLayout::default_for(SectionId::Categories),
            reports: SectionLayout::default_for(SectionId::Reports),
        }
    }
}

impl LayoutStore {
    pub fn get(&self, section: SectionId) -> &SectionLayout {
        match section {
            SectionId::Dashboard => &self.dashboard,
            SectionId::Transactions => &self.transactions,
            SectionId::Categories => &self.categories,
            SectionId::Reports => &self.reports,
        }
    }

    pub fn get_mut(&mut self, section: SectionId) -> &mut SectionLayout {
        match section {
            SectionId::Dashboard => &mut self.dashboard,
            SectionId::Transactions => &mut self.transactions,
            SectionId::Categories => &mut self.categories,
            SectionId::Reports => &mut self.reports,
        }
    }

    pub fn reconcile_all(&mut self) {
        self.dashboard.reconcile_with_defaults();
        self.transactions.reconcile_with_defaults();
        self.categories.reconcile_with_defaults();
        self.reports.reconcile_with_defaults();
    }

    pub fn from_json_str(contents: &str) -> Option<Self> {
        let mut store = serde_json::from_str::<Self>(contents).ok()?;
        store.reconcile_all();
        Some(store)
    }

    pub fn to_json_pretty(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_layouts_cover_all_sections_with_unique_cards() {
        let store = LayoutStore::default();
        for section in [
            SectionId::Dashboard,
            SectionId::Transactions,
            SectionId::Categories,
            SectionId::Reports,
        ] {
            let layout = store.get(section);
            assert!(!layout.cards.is_empty());
            let mut ids = std::collections::HashSet::new();
            for card in &layout.cards {
                assert!(ids.insert(card.id), "duplicate card id {:?}", card.id);
                assert!(card.visible);
                assert!(!card.collapsed);
                assert!(!card.pinned);
            }
        }
    }

    #[test]
    fn pinned_card_stays_anchored_during_reordering() {
        let mut layout = SectionLayout::default_for(SectionId::Dashboard);
        // Initial visible order: [Income(0), Expenses(1), Balance(2), Spending(3), Health(4), Recent(5)]
        assert!(layout.toggle_pin(CardId::DashboardExpenses));
        assert!(!layout.can_move(CardId::DashboardExpenses, 1));
        assert!(!layout.move_card_by(CardId::DashboardExpenses, 1));

        // Moving Income(0) right should jump past pinned Expenses(1) into index 2.
        assert!(layout.move_card_by(CardId::DashboardIncome, 1));
        assert_eq!(layout.visible_index_of(CardId::DashboardBalance), Some(0));
        assert_eq!(layout.visible_index_of(CardId::DashboardExpenses), Some(1));
        assert_eq!(layout.visible_index_of(CardId::DashboardIncome), Some(2));

        // Dragging Recent(5) to index 0 keeps Expenses pinned at index 1.
        assert!(layout.move_card_to_visible_index(CardId::DashboardRecentTransactions, 0));
        assert_eq!(
            layout.visible_index_of(CardId::DashboardRecentTransactions),
            Some(0)
        );
        assert_eq!(layout.visible_index_of(CardId::DashboardExpenses), Some(1));
    }

    #[test]
    fn explicit_card_controls_mutate_and_reset() {
        let mut layout = SectionLayout::default_for(SectionId::Transactions);
        assert!(layout.cycle_span(CardId::TransactionsAddForm, 2));
        assert_eq!(
            layout.card(CardId::TransactionsAddForm).unwrap().span,
            CardSpan::Full
        );

        assert!(layout.toggle_collapse(CardId::TransactionsLedger));
        assert!(layout.card(CardId::TransactionsLedger).unwrap().collapsed);

        assert!(layout.set_visible(CardId::TransactionsFilterSummary, false));
        assert_eq!(layout.visible_cards().len(), 2);
        assert_eq!(layout.hidden_cards().len(), 1);

        layout.reset_to_default();
        assert_eq!(layout.visible_cards().len(), 3);
        assert!(!layout.card(CardId::TransactionsLedger).unwrap().collapsed);
        assert_eq!(
            layout.card(CardId::TransactionsAddForm).unwrap().span,
            CardSpan::Single
        );
    }

    #[test]
    fn serde_roundtrip_and_reconcile_restores_missing_cards() {
        let mut store = LayoutStore::default();
        store.dashboard.toggle_collapse(CardId::DashboardBalance);
        store.dashboard.cards.retain(|c| c.id != CardId::DashboardBudgetHealth);

        let json = serde_json::to_string(&store).expect("serialize layout store");
        let mut loaded: LayoutStore = serde_json::from_str(&json).expect("deserialize layout store");
        loaded.reconcile_all();

        assert!(loaded.dashboard.card(CardId::DashboardBalance).unwrap().collapsed);
        assert!(loaded.dashboard.card(CardId::DashboardBudgetHealth).is_some());
    }
}
