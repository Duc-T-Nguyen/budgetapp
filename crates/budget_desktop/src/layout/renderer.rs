use crate::layout::model::{CardId, CardSpec, ColumnMode, SectionLayout};
use crate::layout::physics::LayoutPhysics;
use crate::layout::reflow::SolvedGrid;
use eframe::egui;

/// Contextual metadata passed into each card's declarative body renderer.
#[derive(Debug, Clone, Copy)]
pub struct CardRenderContext {
    pub card_id: CardId,
    pub inner_width: f32,
    pub is_drag_preview: bool,
}

/// Explicit user-triggered actions produced by card controls or toolbar controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardAction {
    MoveEarlier(CardId),
    MoveLater(CardId),
    CycleSpan(CardId),
    TogglePin(CardId),
    ToggleCollapse(CardId),
    Hide(CardId),
    Show(CardId),
    SetColumnMode(ColumnMode),
    ResetLayout,
}

/// Renders a complete declarative section:
/// 1. Responsive layout toolbar (breakpoint tier, column mode, hidden card recovery, reset)
/// 2. Responsive reflow grid with spring-damper physics and explicit per-card controls
/// 3. Floating drag-and-drop overlay with live magnetic slot reordering
///
/// Returns `true` if the section's declarative `SectionLayout` was modified and should be persisted.
pub fn render_section_grid<F>(
    ui: &mut egui::Ui,
    layout: &mut SectionLayout,
    physics: &mut LayoutPhysics,
    mut render_body: F,
) -> bool
where
    F: FnMut(&mut egui::Ui, CardRenderContext),
{
    let ctx = ui.ctx().clone();
    let now = ctx.input(|i| i.time);
    let (dt, mut needs_repaint) = physics.begin_frame(layout.section, now);

    // Measure a single consistent grid width shared by the toolbar and scroll viewport
    // (accounting for the vertical scrollbar gutter so toolbar readout always matches).
    let grid_width = (ui.available_width() - 18.0).max(220.0);
    let initial_solved = SolvedGrid::solve(layout, grid_width);

    let mut actions: Vec<CardAction> = Vec::new();
    let mut layout_changed = false;

    // 1. Section layout toolbar
    render_section_toolbar(ui, layout, &initial_solved, &mut actions);
    ui.add_space(10.0);

    // 2. Process active pointer drag physics & live magnetic slot reordering
    let (pointer_pos, primary_down, escape_pressed) = ctx.input(|i| {
        (
            i.pointer.interact_pos().or_else(|| i.pointer.hover_pos()),
            i.pointer.primary_down(),
            i.key_pressed(egui::Key::Escape),
        )
    });

    let visible_slots_meta: Vec<(CardId, usize, bool)> = layout
        .cards
        .iter()
        .filter(|c| c.visible)
        .enumerate()
        .map(|(vis_idx, c)| (c.id, vis_idx, c.pinned))
        .collect();

    if let Some((dragged_id, target_vis_idx)) = physics.update_drag(
        pointer_pos,
        primary_down,
        escape_pressed,
        dt,
        now,
        &visible_slots_meta,
    ) {
        if layout.move_card_to_visible_index(dragged_id, target_vis_idx) {
            layout_changed = true;
            needs_repaint = true;
        }
    }

    if physics.active_drag().is_some() {
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        needs_repaint = true;
    }

    // Re-solve grid after any live drag reorder so the frame renders the updated slots immediately.
    let solved = SolvedGrid::solve(layout, grid_width);

    // 3. Scrollable responsive card grid
    let mut pending_drag_start: Option<(CardId, egui::Pos2, egui::Rect)> = None;

    egui::ScrollArea::vertical()
        .id_source(("section_layout_scroll", layout.section))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let solved = SolvedGrid::solve(layout, grid_width.min(ui.available_width().max(220.0)));

            if solved.rows.is_empty() {
                render_empty_section_placeholder(ui, &mut actions);
                return;
            }

            let grid_origin = ui.cursor().min;

            for row in &solved.rows {
                let row_top = ui.cursor().min.y;
                let row_left = ui.cursor().min.x;
                let mut max_row_height: f32 = 0.0;

                for slot in &row.slots {
                    let Some(card) = layout.card(slot.card_id).cloned() else {
                        continue;
                    };

                    let is_dragged = physics.is_card_actively_dragged(card.id);
                    let slot_min = egui::pos2(row_left + slot.x_offset, row_top);
                    let target_local =
                        egui::pos2(slot_min.x - grid_origin.x, slot_min.y - grid_origin.y);
                    let visual_offset =
                        physics.sync_slot_target(card.id, target_local, is_dragged);

                    if is_dragged {
                        let placeholder_height = physics
                            .active_drag()
                            .map(|d| d.card_size.y)
                            .unwrap_or(if card.collapsed { 44.0 } else { card.min_height });
                        let placeholder_rect = egui::Rect::from_min_size(
                            slot_min,
                            egui::vec2(slot.width, placeholder_height),
                        );
                        paint_drop_placeholder(ui, placeholder_rect, &card);
                        physics.record_slot_rect(card.id, placeholder_rect);
                        max_row_height = max_row_height.max(placeholder_height);
                        continue;
                    }

                    let visual_min = slot_min + visual_offset;
                    let child_max_rect =
                        egui::Rect::from_min_size(visual_min, egui::vec2(slot.width, 10_000.0));
                    let mut child_ui = ui.child_ui_with_id_source(
                        child_max_rect,
                        egui::Layout::top_down(egui::Align::LEFT),
                        ("card_slot", card.id),
                    );
                    child_ui.set_min_width(slot.width);
                    child_ui.set_max_width(slot.width);

                    let can_move_earlier = layout.can_move(card.id, -1);
                    let can_move_later = layout.can_move(card.id, 1);

                    let elevation_prev = physics
                        .motions
                        .get(&card.id)
                        .map(|m| m.elevation)
                        .unwrap_or(0.0);

                    let card_outcome = render_card_chrome(
                        &mut child_ui,
                        &card,
                        slot.width,
                        solved.active_columns,
                        can_move_earlier,
                        can_move_later,
                        elevation_prev,
                        false,
                        &mut actions,
                        &mut render_body,
                    );

                    let target_elevation = if card_outcome.hovered && physics.active_drag().is_none()
                    {
                        1.0
                    } else {
                        0.0
                    };
                    let (_, elev_anim) = physics.update_elevation(card.id, target_elevation, dt);
                    if elev_anim {
                        needs_repaint = true;
                    }

                    let actual_height = card_outcome.outer_rect.height();
                    let resting_rect = egui::Rect::from_min_size(
                        slot_min,
                        egui::vec2(slot.width, actual_height),
                    );
                    physics.record_slot_rect(card.id, resting_rect);
                    max_row_height = max_row_height.max(actual_height);

                    if card_outcome.drag_pressed && !card.pinned && physics.drag.is_none() {
                        if let Some(pos) = pointer_pos {
                            pending_drag_start = Some((card.id, pos, card_outcome.outer_rect));
                        }
                    }
                }

                // Advance scroll area cursor past this entire solved row.
                ui.allocate_space(egui::vec2(solved.available_width, max_row_height));
                ui.add_space(solved.row_gap);
            }
        });

    if let Some((card_id, pos, rect)) = pending_drag_start {
        physics.begin_potential_drag(layout.section, card_id, pos, rect);
    }

    // 4. Floating dragged card overlay (rendered in foreground with physics shadow)
    if let Some(drag) = physics.active_drag().cloned() {
        if let Some(card) = layout.card(drag.card_id).cloned() {
            let vel_x = drag.floating_vel.x;
            let vel_y = drag.floating_vel.y;

            egui::Area::new(egui::Id::new(("floating_drag_card", card.id)))
                .fixed_pos(drag.floating_pos)
                .order(egui::Order::Foreground)
                .interactable(false)
                .show(&ctx, |ui| {
                    ui.set_min_width(drag.card_size.x);
                    ui.set_max_width(drag.card_size.x);

                    let mut dummy_actions = Vec::new();
                    render_floating_drag_card(
                        ui,
                        &card,
                        drag.card_size.x,
                        egui::vec2(vel_x, vel_y),
                        &mut dummy_actions,
                        &mut render_body,
                    );
                });
        }
    }

    // 5. Apply explicit card & toolbar actions
    for action in actions {
        let changed = match action {
            CardAction::MoveEarlier(id) => layout.move_card_by(id, -1),
            CardAction::MoveLater(id) => layout.move_card_by(id, 1),
            CardAction::CycleSpan(id) => layout.cycle_span(id, solved.active_columns),
            CardAction::TogglePin(id) => layout.toggle_pin(id),
            CardAction::ToggleCollapse(id) => layout.toggle_collapse(id),
            CardAction::Hide(id) => layout.set_visible(id, false),
            CardAction::Show(id) => layout.set_visible(id, true),
            CardAction::SetColumnMode(mode) => {
                if layout.column_mode != mode {
                    layout.column_mode = mode;
                    true
                } else {
                    false
                }
            }
            CardAction::ResetLayout => {
                layout.reset_to_default();
                true
            }
        };
        if changed {
            layout_changed = true;
            needs_repaint = true;
        }
    }

    if needs_repaint || physics.is_animating() {
        ctx.request_repaint();
    }

    layout_changed
}

fn render_section_toolbar(
    ui: &mut egui::Ui,
    layout: &SectionLayout,
    solved: &SolvedGrid,
    actions: &mut Vec<CardAction>,
) {
    let tier = layout.breakpoints.tier_label(solved.active_columns);
    let max_cols = layout.breakpoints.max_columns;

    egui::Frame::none()
        .fill(egui::Color32::from_rgb(26, 29, 34))
        .stroke(egui::Stroke::new(1.0, egui::Color32::from_gray(48)))
        .rounding(egui::Rounding::same(8.0))
        .inner_margin(egui::Margin::symmetric(10.0, 6.0))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(layout.section.title())
                        .size(13.5)
                        .strong()
                        .color(egui::Color32::from_gray(235)),
                );
                ui.add_space(4.0);

                // Responsive grid status pill
                egui::Frame::none()
                    .fill(egui::Color32::from_rgb(38, 52, 46))
                    .rounding(egui::Rounding::same(5.0))
                    .inner_margin(egui::Margin::symmetric(7.0, 2.0))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(format!(
                                "{} col{} · {} ({:.0}px)",
                                solved.active_columns,
                                if solved.active_columns == 1 { "" } else { "s" },
                                tier,
                                solved.available_width
                            ))
                            .size(11.5)
                            .strong()
                            .color(egui::Color32::from_rgb(120, 210, 155)),
                        );
                    });

                ui.add_space(6.0);

                // Column mode selector (Auto or explicit fixed override)
                ui.label(
                    egui::RichText::new("Grid:")
                        .size(11.5)
                        .color(egui::Color32::from_gray(150)),
                );

                let mut mode_btn = |ui: &mut egui::Ui, label: &str, mode: ColumnMode| {
                    let active = layout.column_mode == mode;
                    let btn = egui::Button::new(
                        egui::RichText::new(label)
                            .size(11.0)
                            .color(if active {
                                egui::Color32::WHITE
                            } else {
                                egui::Color32::from_gray(180)
                            }),
                    )
                    .fill(if active {
                        egui::Color32::from_rgb(56, 118, 84)
                    } else {
                        egui::Color32::from_gray(40)
                    })
                    .rounding(egui::Rounding::same(4.0))
                    .min_size(egui::vec2(26.0, 20.0));

                    if ui.add(btn).clicked() {
                        actions.push(CardAction::SetColumnMode(mode));
                    }
                };

                mode_btn(ui, "Auto", ColumnMode::Auto);
                for cols in 1..=max_cols {
                    let label = match cols {
                        1 => "1c",
                        2 => "2c",
                        _ => "3c",
                    };
                    mode_btn(ui, label, ColumnMode::Fixed(cols));
                }

                ui.add_space(8.0);

                // Cards visibility popover menu
                let hidden_count = layout.hidden_cards().len();
                let menu_label = if hidden_count > 0 {
                    format!("Cards ({} hidden) ▾", hidden_count)
                } else {
                    "Cards ▾".to_string()
                };

                ui.menu_button(
                    egui::RichText::new(menu_label)
                        .size(11.5)
                        .color(egui::Color32::from_gray(215)),
                    |ui| {
                        ui.set_min_width(180.0);
                        ui.label(
                            egui::RichText::new("Toggle section cards")
                                .size(11.0)
                                .color(egui::Color32::GRAY),
                        );
                        ui.separator();
                        for card in &layout.cards {
                            let mut vis = card.visible;
                            if ui.checkbox(&mut vis, &card.title).changed() {
                                if vis {
                                    actions.push(CardAction::Show(card.id));
                                } else {
                                    actions.push(CardAction::Hide(card.id));
                                }
                            }
                        }
                    },
                );

                // Quick restore pills for hidden cards
                for hidden in layout.hidden_cards() {
                    let btn = egui::Button::new(
                        egui::RichText::new(format!("+ {}", hidden.title))
                            .size(11.0)
                            .color(egui::Color32::from_rgb(160, 220, 185)),
                    )
                    .fill(egui::Color32::from_rgb(36, 56, 46))
                    .rounding(egui::Rounding::same(4.0))
                    .min_size(egui::vec2(0.0, 20.0));
                    if ui
                        .add(btn)
                        .on_hover_text("Restore hidden card to layout")
                        .clicked()
                    {
                        actions.push(CardAction::Show(hidden.id));
                    }
                }

                // Right-aligned Reset button + drag hint
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let reset_btn = egui::Button::new(
                        egui::RichText::new("Reset Layout")
                            .size(11.5)
                            .color(egui::Color32::from_gray(205)),
                    )
                    .fill(egui::Color32::from_gray(44))
                    .rounding(egui::Rounding::same(4.0))
                    .min_size(egui::vec2(76.0, 20.0));

                    if ui
                        .add(reset_btn)
                        .on_hover_text("Restore default card order, spans, and visibility")
                        .clicked()
                    {
                        actions.push(CardAction::ResetLayout);
                    }

                    ui.label(
                        egui::RichText::new("Drag header grip to reorder")
                            .size(11.0)
                            .color(egui::Color32::from_gray(115)),
                    );
                });
            });
        });
}

fn render_empty_section_placeholder(ui: &mut egui::Ui, actions: &mut Vec<CardAction>) {
    egui::Frame::none()
        .fill(egui::Color32::from_rgb(30, 33, 39))
        .stroke(egui::Stroke::new(1.0, egui::Color32::from_gray(55)))
        .rounding(egui::Rounding::same(10.0))
        .inner_margin(egui::Margin::same(24.0))
        .show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.label(
                    egui::RichText::new("All cards in this section are hidden.")
                        .size(14.0)
                        .color(egui::Color32::GRAY),
                );
                ui.add_space(10.0);
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new("Restore Default Cards")
                                .size(13.0)
                                .strong(),
                        )
                        .fill(egui::Color32::from_rgb(60, 130, 90)),
                    )
                    .clicked()
                {
                    actions.push(CardAction::ResetLayout);
                }
            });
        });
}

struct CardOutcome {
    outer_rect: egui::Rect,
    hovered: bool,
    drag_pressed: bool,
}

#[allow(clippy::too_many_arguments)]
fn render_card_chrome<F>(
    ui: &mut egui::Ui,
    card: &CardSpec,
    slot_width: f32,
    active_columns: usize,
    can_move_earlier: bool,
    can_move_later: bool,
    elevation: f32,
    is_drag_preview: bool,
    actions: &mut Vec<CardAction>,
    render_body: &mut F,
) -> CardOutcome
where
    F: FnMut(&mut egui::Ui, CardRenderContext),
{
    let accent = egui::Color32::from_rgb(card.accent[0], card.accent[1], card.accent[2]);
    let border_color = if is_drag_preview {
        accent
    } else if card.pinned {
        egui::Color32::from_rgb(
            (72.0 + 35.0 * elevation) as u8,
            (96.0 + 35.0 * elevation) as u8,
            (84.0 + 30.0 * elevation) as u8,
        )
    } else {
        let base = 52.0 + 28.0 * elevation;
        egui::Color32::from_gray(base as u8)
    };

    let bg_fill = egui::Color32::from_rgb(
        (31.0 + 4.0 * elevation) as u8,
        (34.0 + 4.0 * elevation) as u8,
        (40.0 + 5.0 * elevation) as u8,
    );

    let shadow = if is_drag_preview {
        egui::epaint::Shadow {
            offset: egui::vec2(0.0, 12.0),
            blur: 22.0,
            spread: 2.0,
            color: egui::Color32::from_black_alpha(135),
        }
    } else {
        egui::epaint::Shadow {
            offset: egui::vec2(0.0, 2.0 + 3.0 * elevation),
            blur: 6.0 + 6.0 * elevation,
            spread: 0.0,
            color: egui::Color32::from_black_alpha((45.0 + 35.0 * elevation) as u8),
        }
    };

    let mut drag_pressed = false;
    let inner_margin = 12.0;
    let inner_width = (slot_width - inner_margin * 2.0).max(100.0);

    let frame_resp = egui::Frame::none()
        .fill(bg_fill)
        .stroke(egui::Stroke::new(
            if is_drag_preview { 1.75 } else { 1.0 },
            border_color,
        ))
        .rounding(egui::Rounding::same(10.0))
        .shadow(shadow)
        .inner_margin(egui::Margin::same(inner_margin))
        .show(ui, |ui| {
            ui.set_min_width(inner_width);
            ui.set_max_width(inner_width);

            // Header bar: drag handle + title + explicit card controls
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;

                // Painted 6-dot drag grip
                let (grip_rect, grip_resp) =
                    ui.allocate_exact_size(egui::vec2(14.0, 22.0), egui::Sense::click_and_drag());
                paint_drag_grip(ui, grip_rect, card.pinned, grip_resp.hovered());

                if !card.pinned {
                    if grip_resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                    }
                    if grip_resp.is_pointer_button_down_on() {
                        drag_pressed = true;
                    }
                } else {
                    grip_resp.on_hover_text("Card is pinned — unpin to drag or reorder");
                }

                // Accent dot + draggable title area
                let (dot_rect, _) =
                    ui.allocate_exact_size(egui::vec2(8.0, 22.0), egui::Sense::hover());
                ui.painter().circle_filled(dot_rect.center(), 3.5, accent);

                let title_resp = ui.add(
                    egui::Label::new(
                        egui::RichText::new(&card.title)
                            .size(14.0)
                            .strong()
                            .color(egui::Color32::from_gray(238)),
                    )
                    .sense(egui::Sense::click_and_drag()),
                );
                if !card.pinned {
                    if title_resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                    }
                    if title_resp.is_pointer_button_down_on() {
                        drag_pressed = true;
                    }
                }

                if card.pinned {
                    egui::Frame::none()
                        .fill(egui::Color32::from_rgb(44, 70, 58))
                        .rounding(egui::Rounding::same(4.0))
                        .inner_margin(egui::Margin::symmetric(5.0, 1.0))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new("PIN")
                                    .size(9.5)
                                    .strong()
                                    .color(egui::Color32::from_rgb(130, 215, 165)),
                            );
                        });
                }

                // Right-aligned explicit card controls
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;

                    // Hide card button
                    if card_icon_btn(ui, "×", true, false, "Hide card").clicked() {
                        actions.push(CardAction::Hide(card.id));
                    }

                    // Collapse / expand toggle
                    let collapse_icon = if card.collapsed { "▸" } else { "▾" };
                    let collapse_tip = if card.collapsed {
                        "Expand card"
                    } else {
                        "Collapse card"
                    };
                    if card_icon_btn(ui, collapse_icon, true, card.collapsed, collapse_tip)
                        .clicked()
                    {
                        actions.push(CardAction::ToggleCollapse(card.id));
                    }

                    // Pin / unpin toggle
                    let pin_tip = if card.pinned {
                        "Unpin card (allow drag & reorder)"
                    } else {
                        "Pin card in place"
                    };
                    if card_icon_btn(ui, "Pin", true, card.pinned, pin_tip).clicked() {
                        actions.push(CardAction::TogglePin(card.id));
                    }

                    // Declarative span cycle button
                    let span_label = card.span.short_label(active_columns);
                    if card_icon_btn(
                        ui,
                        span_label,
                        true,
                        false,
                        "Cycle card column width span",
                    )
                    .clicked()
                    {
                        actions.push(CardAction::CycleSpan(card.id));
                    }

                    // Move later / earlier explicit reorder buttons
                    if card_icon_btn(ui, "▶", can_move_later, false, "Move card later").clicked() {
                        actions.push(CardAction::MoveLater(card.id));
                    }
                    if card_icon_btn(ui, "◀", can_move_earlier, false, "Move card earlier")
                        .clicked()
                    {
                        actions.push(CardAction::MoveEarlier(card.id));
                    }
                });
            });

            if !card.collapsed {
                ui.add_space(6.0);
                let sep_rect = ui.available_rect_before_wrap();
                ui.painter().hline(
                    sep_rect.min.x..=sep_rect.min.x + inner_width,
                    sep_rect.min.y,
                    egui::Stroke::new(1.0, egui::Color32::from_gray(46)),
                );
                ui.add_space(8.0);

                // Card body
                let body_start_y = ui.cursor().min.y;
                render_body(
                    ui,
                    CardRenderContext {
                        card_id: card.id,
                        inner_width,
                        is_drag_preview,
                    },
                );
                let used_body_height = ui.cursor().min.y - body_start_y;
                let target_body_min = (card.min_height - 54.0).max(0.0);
                if used_body_height < target_body_min {
                    ui.add_space(target_body_min - used_body_height);
                }
            }
        });

    // Subtle top accent highlight strip along top border
    let top_rect = frame_resp.response.rect;
    let strip = egui::Rect::from_min_max(
        egui::pos2(top_rect.min.x + 12.0, top_rect.min.y),
        egui::pos2(top_rect.max.x - 12.0, top_rect.min.y + 2.5),
    );
    ui.painter().rect_filled(
        strip,
        egui::Rounding::same(2.0),
        if is_drag_preview {
            accent
        } else {
            accent.linear_multiply(0.75)
        },
    );

    CardOutcome {
        outer_rect: frame_resp.response.rect,
        hovered: frame_resp.response.hovered(),
        drag_pressed,
    }
}

fn render_floating_drag_card<F>(
    ui: &mut egui::Ui,
    card: &CardSpec,
    card_width: f32,
    velocity: egui::Vec2,
    actions: &mut Vec<CardAction>,
    render_body: &mut F,
) where
    F: FnMut(&mut egui::Ui, CardRenderContext),
{
    // Subtle velocity-reactive shadow offset to reinforce physical weight while dragging.
    let dynamic_offset = egui::vec2(
        (-velocity.x * 0.008).clamp(-10.0, 10.0),
        (12.0 - velocity.y * 0.006).clamp(6.0, 20.0),
    );

    let accent = egui::Color32::from_rgb(card.accent[0], card.accent[1], card.accent[2]);
    let inner_margin = 12.0;
    let inner_width = (card_width - inner_margin * 2.0).max(100.0);

    let frame_resp = egui::Frame::none()
        .fill(egui::Color32::from_rgb(38, 42, 50))
        .stroke(egui::Stroke::new(2.0, accent))
        .rounding(egui::Rounding::same(10.0))
        .shadow(egui::epaint::Shadow {
            offset: dynamic_offset,
            blur: 24.0,
            spread: 2.0,
            color: egui::Color32::from_black_alpha(145),
        })
        .inner_margin(egui::Margin::same(inner_margin))
        .show(ui, |ui| {
            ui.set_min_width(inner_width);
            ui.set_max_width(inner_width);

            ui.horizontal(|ui| {
                let (grip_rect, _) =
                    ui.allocate_exact_size(egui::vec2(14.0, 22.0), egui::Sense::hover());
                paint_drag_grip(ui, grip_rect, false, true);

                let (dot_rect, _) =
                    ui.allocate_exact_size(egui::vec2(8.0, 22.0), egui::Sense::hover());
                ui.painter().circle_filled(dot_rect.center(), 3.5, accent);

                ui.label(
                    egui::RichText::new(&card.title)
                        .size(14.0)
                        .strong()
                        .color(egui::Color32::WHITE),
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new("Dragging…")
                            .size(11.0)
                            .color(accent),
                    );
                });
            });

            if !card.collapsed {
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(6.0);
                let _ = actions;
                ui.add_enabled_ui(false, |ui| {
                    render_body(
                        ui,
                        CardRenderContext {
                            card_id: card.id,
                            inner_width,
                            is_drag_preview: true,
                        },
                    );
                });
            }
        });

    let top_rect = frame_resp.response.rect;
    let strip = egui::Rect::from_min_max(
        egui::pos2(top_rect.min.x + 12.0, top_rect.min.y),
        egui::pos2(top_rect.max.x - 12.0, top_rect.min.y + 3.0),
    );
    ui.painter()
        .rect_filled(strip, egui::Rounding::same(2.0), accent);
}

fn paint_drop_placeholder(ui: &mut egui::Ui, rect: egui::Rect, card: &CardSpec) {
    let accent = egui::Color32::from_rgb(card.accent[0], card.accent[1], card.accent[2]);
    let fill = egui::Color32::from_rgba_unmultiplied(card.accent[0], card.accent[1], card.accent[2], 24);
    let stroke_color =
        egui::Color32::from_rgba_unmultiplied(card.accent[0], card.accent[1], card.accent[2], 165);

    let painter = ui.painter();
    painter.rect_filled(rect, egui::Rounding::same(10.0), fill);

    // Draw dashed border around the drop slot
    paint_dashed_rect(painter, rect.shrink(1.0), 8.0, 5.0, egui::Stroke::new(1.6, stroke_color));

    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        format!("Drop here · {}", card.title),
        egui::FontId::proportional(13.0),
        accent,
    );
}

fn paint_dashed_rect(
    painter: &egui::Painter,
    rect: egui::Rect,
    dash_len: f32,
    gap_len: f32,
    stroke: egui::Stroke,
) {
    let corners = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
    ];
    for edge in 0..4 {
        let a = corners[edge];
        let b = corners[(edge + 1) % 4];
        let delta = b - a;
        let total = delta.length();
        if total <= 0.1 {
            continue;
        }
        let dir = delta / total;
        let mut t = 0.0;
        while t < total {
            let end = (t + dash_len).min(total);
            painter.line_segment([a + dir * t, a + dir * end], stroke);
            t += dash_len + gap_len;
        }
    }
}

fn paint_drag_grip(ui: &egui::Ui, rect: egui::Rect, pinned: bool, hovered: bool) {
    let color = if pinned {
        egui::Color32::from_gray(65)
    } else if hovered {
        egui::Color32::from_gray(225)
    } else {
        egui::Color32::from_gray(130)
    };

    let cx = rect.center().x;
    let cy = rect.center().y;
    let dx = 2.6;
    let dy = 4.2;

    for row in -1..=1 {
        for col in [-1.0_f32, 1.0_f32] {
            let p = egui::pos2(cx + col * dx, cy + row as f32 * dy);
            ui.painter().circle_filled(p, 1.35, color);
        }
    }
}

fn card_icon_btn(
    ui: &mut egui::Ui,
    label: &str,
    enabled: bool,
    active: bool,
    tooltip: &str,
) -> egui::Response {
    let text_color = if !enabled {
        egui::Color32::from_gray(82)
    } else if active {
        egui::Color32::from_rgb(130, 220, 165)
    } else {
        egui::Color32::from_gray(195)
    };

    let fill = if !enabled {
        egui::Color32::from_gray(36)
    } else if active {
        egui::Color32::from_rgb(44, 74, 58)
    } else {
        egui::Color32::from_gray(46)
    };

    let btn = egui::Button::new(egui::RichText::new(label).size(10.5).color(text_color))
        .fill(fill)
        .rounding(egui::Rounding::same(4.0))
        .min_size(egui::vec2(20.0, 20.0));

    ui.add_enabled(enabled, btn).on_hover_text(tooltip)
}
