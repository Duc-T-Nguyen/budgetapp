use crate::layout::model::{CardId, SectionId};
use eframe::egui;
use std::collections::HashMap;

/// Hooke's-law spring-damper tuning parameters.
#[derive(Debug, Clone, Copy)]
pub struct SpringParams {
    pub stiffness: f32,
    pub damping: f32,
}

impl SpringParams {
    /// Lively, slightly underdamped spring for card reflow and drop settling.
    pub const REFLOW: Self = Self {
        stiffness: 320.0,
        damping: 27.0,
    };

    /// Responsive spring for pointer-following dragged cards with subtle weight.
    pub const DRAG_FOLLOW: Self = Self {
        stiffness: 560.0,
        damping: 40.0,
    };

    /// Semi-implicit Euler integration with sub-stepping for stability.
    pub fn step_vec2(
        self,
        displacement: &mut egui::Vec2,
        velocity: &mut egui::Vec2,
        dt: f32,
    ) {
        let steps = if dt > 1.0 / 90.0 { 2 } else { 1 };
        let sub_dt = dt / steps as f32;

        for _ in 0..steps {
            let accel = -self.stiffness * (*displacement) - self.damping * (*velocity);
            *velocity += accel * sub_dt;
            *displacement += *velocity * sub_dt;
        }
    }
}

/// Ephemeral per-card motion state used for spring reflow and hover/lift elevation.
#[derive(Debug, Clone)]
pub struct CardMotion {
    /// Visual displacement from the card's current target layout slot.
    pub offset: egui::Vec2,
    /// Current spring velocity in logical points per second.
    pub velocity: egui::Vec2,
    /// Previous frame's target top-left in scroll-content local coordinates.
    pub last_target_local: Option<egui::Pos2>,
    /// Previous frame's resting slot rect in screen coordinates (used for drag hit-testing).
    pub last_slot_rect: Option<egui::Rect>,
    /// Smoothed elevation factor in `0.0..=1.0` (hover lift / drag lift).
    pub elevation: f32,
}

impl Default for CardMotion {
    fn default() -> Self {
        Self {
            offset: egui::Vec2::ZERO,
            velocity: egui::Vec2::ZERO,
            last_target_local: None,
            last_slot_rect: None,
            elevation: 0.0,
        }
    }
}

impl CardMotion {
    pub fn is_moving(&self) -> bool {
        self.offset.length_sq() > 0.16 || self.velocity.length_sq() > 2.25
    }

    pub fn snap_if_settled(&mut self) {
        if !self.is_moving() {
            self.offset = egui::Vec2::ZERO;
            self.velocity = egui::Vec2::ZERO;
        }
    }
}

/// Active pointer drag-and-drop session with spring-followed floating card physics.
#[derive(Debug, Clone)]
pub struct DragSession {
    pub section: SectionId,
    pub card_id: CardId,
    /// Pointer offset relative to the card's top-left corner at grab time.
    pub grab_offset: egui::Vec2,
    /// Screen-space dimensions of the card at grab time.
    pub card_size: egui::Vec2,
    /// Initial pointer position used to enforce the drag activation threshold.
    pub pointer_origin: egui::Pos2,
    /// Current spring-simulated top-left position of the floating card.
    pub floating_pos: egui::Pos2,
    /// Current floating velocity (used for visual tilt/shadow and drop momentum handoff).
    pub floating_vel: egui::Vec2,
    /// Becomes `true` once pointer drag exceeds the activation threshold.
    pub active: bool,
    /// Timestamp of last live reorder to provide hysteresis against rapid oscillation.
    pub last_swap_time: f64,
}

/// Manages spring-damper card reflow physics and pointer drag-and-drop state.
#[derive(Debug, Default)]
pub struct LayoutPhysics {
    pub motions: HashMap<CardId, CardMotion>,
    pub drag: Option<DragSession>,
    pub active_section: Option<SectionId>,
    last_frame_time: Option<f64>,
}

impl LayoutPhysics {
    pub const DRAG_THRESHOLD_PX: f32 = 6.0;
    pub const SWAP_COOLDOWN_SEC: f64 = 0.085;
    const MAX_INJECTED_OFFSET: f32 = 1200.0;

    /// Advances all card springs and elevation transitions for the current frame.
    /// Returns `(dt, needs_repaint)`.
    pub fn begin_frame(&mut self, section: SectionId, now: f64) -> (f32, bool) {
        if self.active_section != Some(section)
            || self.drag.as_ref().is_some_and(|d| d.section != section)
        {
            self.drag = None;
            self.active_section = Some(section);
        }

        let dt = match self.last_frame_time {
            Some(prev) => ((now - prev) as f32).clamp(1.0 / 240.0, 1.0 / 30.0),
            None => 1.0 / 60.0,
        };
        self.last_frame_time = Some(now);

        let mut any_animating = false;

        for motion in self.motions.values_mut() {
            if motion.is_moving() {
                SpringParams::REFLOW.step_vec2(&mut motion.offset, &mut motion.velocity, dt);
                motion.snap_if_settled();
                if motion.is_moving() {
                    any_animating = true;
                }
            }
        }

        if let Some(drag) = &self.drag {
            if drag.active {
                any_animating = true;
            }
        }

        (dt, any_animating)
    }

    /// Synchronizes a card's solved local target position with its motion state.
    ///
    /// When a card's target position shifts (due to drag reorder, button reorder,
    /// span resize, sibling collapse, or responsive viewport reflow), the delta is
    /// injected into `offset` so the card smoothly springs to its new home.
    pub fn sync_slot_target(
        &mut self,
        card_id: CardId,
        target_local: egui::Pos2,
        is_actively_dragged: bool,
    ) -> egui::Vec2 {
        let motion = self.motions.entry(card_id).or_default();

        if !is_actively_dragged {
            if let Some(prev_local) = motion.last_target_local {
                let delta = prev_local - target_local;
                if delta.length_sq() > 0.25 {
                    let next_offset = motion.offset + delta;
                    let len = next_offset.length();
                    motion.offset = if len > Self::MAX_INJECTED_OFFSET {
                        next_offset * (Self::MAX_INJECTED_OFFSET / len)
                    } else {
                        next_offset
                    };
                }
            }
        }

        motion.last_target_local = Some(target_local);
        if is_actively_dragged {
            egui::Vec2::ZERO
        } else {
            motion.offset
        }
    }

    /// Records the screen-space resting rect of a card slot for hit-testing and drag pickup.
    pub fn record_slot_rect(&mut self, card_id: CardId, rect: egui::Rect) {
        let motion = self.motions.entry(card_id).or_default();
        motion.last_slot_rect = Some(rect);
    }

    /// Smoothly updates a card's hover/drag elevation value (`0.0..=1.0`).
    pub fn update_elevation(&mut self, card_id: CardId, target: f32, dt: f32) -> (f32, bool) {
        let motion = self.motions.entry(card_id).or_default();
        let speed = 14.0;
        let diff = target - motion.elevation;
        if diff.abs() < 0.01 {
            motion.elevation = target;
            (motion.elevation, false)
        } else {
            motion.elevation += diff * (speed * dt).min(1.0);
            (motion.elevation, true)
        }
    }

    /// Starts a potential drag session when the user presses on a card's drag handle or header.
    pub fn begin_potential_drag(
        &mut self,
        section: SectionId,
        card_id: CardId,
        pointer_pos: egui::Pos2,
        card_rect: egui::Rect,
    ) {
        self.drag = Some(DragSession {
            section,
            card_id,
            grab_offset: pointer_pos - card_rect.min,
            card_size: card_rect.size(),
            pointer_origin: pointer_pos,
            floating_pos: card_rect.min,
            floating_vel: egui::Vec2::ZERO,
            active: false,
            last_swap_time: 0.0,
        });
    }

    /// Advances an active or pending drag session using pointer state.
    ///
    /// Returns `Some((card_id, target_visible_index))` if the dragged card crossed
    /// into another card's drop zone and should reorder live.
    pub fn update_drag(
        &mut self,
        pointer_pos: Option<egui::Pos2>,
        primary_down: bool,
        escape_pressed: bool,
        dt: f32,
        now: f64,
        visible_slots: &[(CardId, usize, bool)], // (card_id, visible_index, pinned)
    ) -> Option<(CardId, usize)> {
        if escape_pressed {
            self.cancel_drag();
            return None;
        }

        if !primary_down {
            self.finish_drag();
            return None;
        }

        let Some(pointer) = pointer_pos else {
            return None;
        };

        let drag = self.drag.as_mut()?;

        if !drag.active {
            if pointer.distance(drag.pointer_origin) >= Self::DRAG_THRESHOLD_PX {
                drag.active = true;
                drag.floating_pos = pointer - drag.grab_offset;
                drag.floating_vel = egui::Vec2::ZERO;
            } else {
                return None;
            }
        }

        // Spring-follow the pointer for natural physical weight.
        let target_pos = pointer - drag.grab_offset;
        let mut displacement = drag.floating_pos - target_pos;
        SpringParams::DRAG_FOLLOW.step_vec2(&mut displacement, &mut drag.floating_vel, dt);
        drag.floating_pos = target_pos + displacement;

        // Enforce cooldown hysteresis before triggering another reorder.
        if now - drag.last_swap_time < Self::SWAP_COOLDOWN_SEC {
            return None;
        }

        let dragged_id = drag.card_id;
        let drag_center = drag.floating_pos + drag.card_size * 0.5;
        let probe_point = egui::pos2(
            drag_center.x.lerp(pointer.x, 0.35),
            drag_center.y.lerp(pointer.y, 0.35),
        );

        let mut target_index: Option<usize> = None;
        let mut min_top: Option<(f32, usize)> = None;
        let mut max_bottom: Option<(f32, usize)> = None;

        for &(candidate_id, vis_idx, pinned) in visible_slots {
            if pinned {
                continue;
            }
            let Some(rect) = self
                .motions
                .get(&candidate_id)
                .and_then(|m| m.last_slot_rect)
            else {
                continue;
            };

            if min_top.map_or(true, |(y, _)| rect.min.y < y) {
                min_top = Some((rect.min.y, vis_idx));
            }
            if max_bottom.map_or(true, |(y, _)| rect.max.y > y) {
                max_bottom = Some((rect.max.y, vis_idx));
            }

            if candidate_id == dragged_id {
                continue;
            }

            // Shrink slightly to create a dead-zone border that prevents edge jitter.
            let hit_rect = rect.shrink2(egui::vec2(
                (rect.width() * 0.08).min(12.0),
                (rect.height() * 0.12).min(12.0),
            ));

            if hit_rect.contains(probe_point) {
                target_index = Some(vis_idx);
                break;
            }
        }

        // Allow overshooting above the top row or below the bottom row to drop at ends.
        if target_index.is_none() {
            if let Some((top_y, first_idx)) = min_top {
                if probe_point.y < top_y - 8.0 {
                    target_index = Some(first_idx);
                }
            }
            if let Some((bot_y, last_idx)) = max_bottom {
                if probe_point.y > bot_y + 8.0 {
                    target_index = Some(last_idx);
                }
            }
        }

        if let Some(new_idx) = target_index {
            drag.last_swap_time = now;
            return Some((dragged_id, new_idx));
        }

        None
    }

    /// Completes the drag session and hands off floating position & velocity into the
    /// card's spring motion so it physically settles into its drop slot.
    pub fn finish_drag(&mut self) {
        if let Some(drag) = self.drag.take() {
            if drag.active {
                let motion = self.motions.entry(drag.card_id).or_default();
                if let Some(slot_rect) = motion.last_slot_rect {
                    motion.offset = drag.floating_pos - slot_rect.min;
                    // Preserve a fraction of pointer momentum for tactile settling.
                    motion.velocity = drag.floating_vel * 0.45;
                }
            }
        }
    }

    pub fn cancel_drag(&mut self) {
        self.finish_drag();
    }

    pub fn active_drag(&self) -> Option<&DragSession> {
        self.drag.as_ref().filter(|d| d.active)
    }

    pub fn is_card_actively_dragged(&self, id: CardId) -> bool {
        self.drag.as_ref().is_some_and(|d| d.active && d.card_id == id)
    }

    pub fn is_animating(&self) -> bool {
        self.drag.as_ref().is_some_and(|d| d.active)
            || self.motions.values().any(|m| m.is_moving())
    }
}

trait ScalarLerp {
    fn lerp(self, other: Self, t: Self) -> Self;
}

impl ScalarLerp for f32 {
    fn lerp(self, other: Self, t: Self) -> Self {
        self + (other - self) * t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_reflow_converges_cleanly_to_rest() {
        let mut physics = LayoutPhysics::default();
        physics.begin_frame(SectionId::Dashboard, 0.0);

        // First sync establishes baseline local slot position.
        let initial = physics.sync_slot_target(CardId::DashboardIncome, egui::pos2(0.0, 0.0), false);
        assert_eq!(initial, egui::Vec2::ZERO);

        // Slot reflows to a new position: delta (old - new) is injected into visual offset.
        let displaced =
            physics.sync_slot_target(CardId::DashboardIncome, egui::pos2(240.0, 120.0), false);
        assert!((displaced.x + 240.0).abs() < 0.01);
        assert!((displaced.y + 120.0).abs() < 0.01);
        assert!(physics.is_animating());

        // Advance simulation ~1.5 seconds at 60fps: spring should converge and stop animating.
        let mut t = 0.0;
        for _ in 0..100 {
            t += 1.0 / 60.0;
            physics.begin_frame(SectionId::Dashboard, t);
        }
        assert!(!physics.is_animating());
        assert_eq!(
            physics.motions.get(&CardId::DashboardIncome).unwrap().offset,
            egui::Vec2::ZERO
        );
    }

    #[test]
    fn pointer_drag_threshold_live_reorder_and_momentum_handoff() {
        let mut physics = LayoutPhysics::default();
        let rect_a = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(200.0, 100.0));
        let rect_b = egui::Rect::from_min_size(egui::pos2(220.0, 0.0), egui::vec2(200.0, 100.0));
        physics.record_slot_rect(CardId::DashboardIncome, rect_a);
        physics.record_slot_rect(CardId::DashboardExpenses, rect_b);

        let slots = [
            (CardId::DashboardIncome, 0, false),
            (CardId::DashboardExpenses, 1, false),
        ];

        // Grab card A at (50, 20)
        physics.begin_potential_drag(
            SectionId::Dashboard,
            CardId::DashboardIncome,
            egui::pos2(50.0, 20.0),
            rect_a,
        );

        // Small jitter (< 6px) must NOT activate drag.
        let r = physics.update_drag(Some(egui::pos2(53.0, 22.0)), true, false, 1.0 / 60.0, 1.0, &slots);
        assert!(r.is_none());
        assert!(physics.active_drag().is_none());

        // Move across into card B's interior -> activates drag and triggers reorder to index 1.
        let r = physics.update_drag(
            Some(egui::pos2(280.0, 40.0)),
            true,
            false,
            1.0 / 60.0,
            1.1,
            &slots,
        );
        assert!(physics.active_drag().is_some());
        assert_eq!(r, Some((CardId::DashboardIncome, 1)));

        // Releasing transfers offset/velocity into CardMotion for smooth settling.
        physics.record_slot_rect(CardId::DashboardIncome, rect_b);
        let r_end = physics.update_drag(
            Some(egui::pos2(280.0, 40.0)),
            false,
            false,
            1.0 / 60.0,
            1.2,
            &slots,
        );
        assert!(r_end.is_none());
        assert!(physics.active_drag().is_none());
        assert!(physics.motions.get(&CardId::DashboardIncome).unwrap().is_moving());
    }
}
