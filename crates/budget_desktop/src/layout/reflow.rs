use crate::layout::model::{CardId, SectionLayout};

/// A single placed card slot within a solved responsive row.
#[derive(Debug, Clone, PartialEq)]
pub struct SolvedSlot {
    pub card_id: CardId,
    pub visible_index: usize,
    pub col_start: usize,
    pub col_span: usize,
    pub x_offset: f32,
    pub width: f32,
}

/// A horizontal row of slots packed by the responsive reflow solver.
#[derive(Debug, Clone, PartialEq)]
pub struct SolvedRow {
    pub row_index: usize,
    pub slots: Vec<SolvedSlot>,
}

/// Complete declarative responsive grid solution for a given viewport width.
#[derive(Debug, Clone, PartialEq)]
pub struct SolvedGrid {
    pub active_columns: usize,
    pub available_width: f32,
    pub column_width: f32,
    pub column_gap: f32,
    pub row_gap: f32,
    pub rows: Vec<SolvedRow>,
}

impl SolvedGrid {
    /// Deterministic responsive reflow solver.
    ///
    /// Packs visible cards in declarative order into rows according to the
    /// active column count and each card's resolved `CardSpan`.
    pub fn solve(layout: &SectionLayout, available_width: f32) -> Self {
        let clamped_width = available_width.max(220.0);
        let active_columns = layout
            .breakpoints
            .resolve_columns(clamped_width, layout.column_mode);
        let column_gap = layout.breakpoints.column_gap.max(0.0);
        let row_gap = layout.breakpoints.row_gap.max(0.0);

        let total_gap = column_gap * (active_columns.saturating_sub(1) as f32);
        let column_width = ((clamped_width - total_gap) / active_columns as f32).max(120.0);

        let mut rows: Vec<SolvedRow> = Vec::new();
        let mut current_slots: Vec<SolvedSlot> = Vec::new();
        let mut current_col: usize = 0;

        for (visible_index, card) in layout.cards.iter().filter(|c| c.visible).enumerate() {
            let span = card.span.resolve(active_columns);

            // Wrap to a new row if this card does not fit in the remaining columns.
            if current_col + span > active_columns && !current_slots.is_empty() {
                rows.push(SolvedRow {
                    row_index: rows.len(),
                    slots: std::mem::take(&mut current_slots),
                });
                current_col = 0;
            }

            let x_offset = current_col as f32 * (column_width + column_gap);
            let width = span as f32 * column_width
                + (span.saturating_sub(1) as f32) * column_gap;

            current_slots.push(SolvedSlot {
                card_id: card.id,
                visible_index,
                col_start: current_col,
                col_span: span,
                x_offset,
                width,
            });

            current_col += span;
            if current_col >= active_columns {
                rows.push(SolvedRow {
                    row_index: rows.len(),
                    slots: std::mem::take(&mut current_slots),
                });
                current_col = 0;
            }
        }

        if !current_slots.is_empty() {
            rows.push(SolvedRow {
                row_index: rows.len(),
                slots: current_slots,
            });
        }

        Self {
            active_columns,
            available_width: clamped_width,
            column_width,
            column_gap,
            row_gap,
            rows,
        }
    }

    #[cfg(test)]
    pub fn total_slots(&self) -> usize {
        self.rows.iter().map(|r| r.slots.len()).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::model::{CardSpan, ColumnMode, SectionId};

    #[test]
    fn dashboard_reflows_across_compact_medium_and_wide_breakpoints() {
        let layout = SectionLayout::default_for(SectionId::Dashboard);

        // Compact (< 580px): 1 column, 6 stacked rows
        let compact = SolvedGrid::solve(&layout, 480.0);
        assert_eq!(compact.active_columns, 1);
        assert_eq!(compact.rows.len(), 6);
        assert_eq!(compact.total_slots(), 6);
        for row in &compact.rows {
            assert_eq!(row.slots.len(), 1);
            assert!((row.slots[0].width - 480.0).abs() < 0.01);
        }

        // Medium (580..920px): 2 columns
        // Row 0: Income(1) + Expenses(1)
        // Row 1: Balance(1) (next card is Wide -> 2 cols, wraps!)
        // Row 2: Spending(2)
        // Row 3: BudgetHealth(1) (next card is Full -> 2 cols, wraps!)
        // Row 4: Recent(2)
        let medium = SolvedGrid::solve(&layout, 760.0);
        assert_eq!(medium.active_columns, 2);
        assert_eq!(medium.rows.len(), 5);
        assert_eq!(medium.rows[0].slots.len(), 2);
        assert_eq!(medium.rows[2].slots[0].col_span, 2);
        assert!((medium.rows[2].slots[0].width - 760.0).abs() < 0.01);

        // Wide (>= 920px): 3 columns
        // Row 0: Income(1) + Expenses(1) + Balance(1)
        // Row 1: Spending(2) + BudgetHealth(1)
        // Row 2: Recent(3)
        let wide = SolvedGrid::solve(&layout, 1080.0);
        assert_eq!(wide.active_columns, 3);
        assert_eq!(wide.rows.len(), 3);
        assert_eq!(wide.rows[0].slots.len(), 3);
        assert_eq!(wide.rows[1].slots.len(), 2);
        assert_eq!(wide.rows[1].slots[0].col_span, 2);
        assert_eq!(wide.rows[1].slots[1].col_span, 1);
        assert_eq!(wide.rows[2].slots[0].col_span, 3);

        // Verify wide row 1 widths + gap match available width exactly.
        let r1 = &wide.rows[1];
        let total_span_w = r1.slots[0].width + wide.column_gap + r1.slots[1].width;
        assert!((total_span_w - 1080.0).abs() < 0.05);
    }

    #[test]
    fn fixed_column_mode_and_hidden_cards_are_respected() {
        let mut layout = SectionLayout::default_for(SectionId::Dashboard);
        layout.column_mode = ColumnMode::Fixed(2);
        layout.set_visible(CardId::DashboardBalance, false);
        layout.card_mut(CardId::DashboardIncome).unwrap().span = CardSpan::Full;

        let solved = SolvedGrid::solve(&layout, 1200.0);
        assert_eq!(solved.active_columns, 2);
        assert_eq!(solved.total_slots(), 5);
        assert_eq!(solved.rows[0].slots.len(), 1);
        assert_eq!(solved.rows[0].slots[0].col_span, 2);
    }
}
