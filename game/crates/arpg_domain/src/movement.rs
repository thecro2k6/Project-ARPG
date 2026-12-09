//! Pure Rust planar movement kinematics, modifiers, and click-to-move contracts.
//!
//! Designed around responsive mouse-directed movement: scalar speed aligned
//! with the active path direction (no unconstrained 2D lateral inertia),
//! independent movement-speed and action-speed modifiers, overshoot-free arrival,
//! and throttled held-cursor retargeting.

use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};

use serde::{Deserialize, Serialize};

use crate::navigation::{DestinationResolution, GridCoord, NavGrid2d, PathResult, PlanarPoint};

/// Configurable provisional movement tuning parameters.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MovementConfig {
    /// Base travel speed in metres per second before multipliers.
    pub base_move_speed: f32,
    /// Acceleration ramp rate in metres per second squared.
    pub acceleration: f32,
    /// Deceleration rate in metres per second squared near final destination.
    pub deceleration: f32,
    /// Distance threshold in metres to snap cleanly to [`MovementPhase::Idle`].
    pub arrival_tolerance: f32,
    /// Distance threshold in metres to advance past an intermediate waypoint.
    pub waypoint_tolerance: f32,
    /// Facing turn rate in radians per second (shortest-arc yaw interpolation).
    pub turn_rate_rad_per_sec: f32,
    /// Maximum integration delta per tick in seconds.
    pub max_step_dt: f32,
    /// Minimum cursor ground delta within the same cell before updating the
    /// sub-cell destination while the move button is held.
    pub held_retarget_distance_threshold: f32,
}

impl Default for MovementConfig {
    fn default() -> Self {
        Self {
            base_move_speed: 3.7,
            acceleration: 80.0,
            deceleration: 120.0,
            arrival_tolerance: 0.10,
            waypoint_tolerance: 0.15,
            turn_rate_rad_per_sec: 18.0,
            max_step_dt: 0.05,
            held_retarget_distance_threshold: 0.15,
        }
    }
}

/// Separate multiplicative speed modifiers for locomotion and action execution.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MovementModifiers {
    /// Multiplicative modifier from movement-speed stats (defaults to `1.0`).
    pub movement_speed_multiplier: f32,
    /// Multiplicative modifier from action-speed stats (defaults to `1.0`).
    pub action_speed_multiplier: f32,
}

impl Default for MovementModifiers {
    fn default() -> Self {
        Self {
            movement_speed_multiplier: 1.0,
            action_speed_multiplier: 1.0,
        }
    }
}

impl MovementModifiers {
    /// Computes `base_move_speed * movement_speed_multiplier * action_speed_multiplier`,
    /// sanitizing non-finite or negative values to `0.0`.
    #[must_use]
    pub fn effective_speed(&self, config: &MovementConfig) -> f32 {
        let base = sanitize_non_negative(config.base_move_speed);
        let move_mult = sanitize_non_negative(self.movement_speed_multiplier);
        let action_mult = sanitize_non_negative(self.action_speed_multiplier);
        let result = base * move_mult * action_mult;
        if result.is_finite() && result > 0.0 {
            result
        } else {
            0.0
        }
    }
}

/// High-level movement state of the controlled character.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MovementPhase {
    /// Stationary with no active movement target.
    #[default]
    Idle,
    /// Actively following waypoints toward a resolved destination.
    Moving,
}

/// Result of processing a click or held-cursor retarget request.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RetargetOutcome {
    /// Target was outside bounds or unreachable; active route was preserved.
    IgnoredInvalidOrUnreachable,
    /// Target resolved within `arrival_tolerance` of the character; transitioned to `Idle`.
    ArrivedImmediate,
    /// Held cursor remained within `held_retarget_distance_threshold` of the active cell target.
    SkippedWithinThreshold,
    /// Target moved within the same cell and stayed in direct LOS; updated endpoint without A*.
    UpdatedSameCellLos(PlanarPoint),
    /// Computed a fresh A* path to the resolved walkable destination.
    ReplannedAstar(PlanarPoint),
}

/// Result of advancing planar movement by one frame step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepOutcome {
    /// Character was already idle.
    Idle,
    /// Character remains moving along the route.
    Moving,
    /// Character arrived at the final destination and transitioned to `Idle`.
    Arrived,
    /// Effective speed was zero; character paused without clearing its route.
    HaltedZeroSpeed,
    /// A candidate step intersected a blocked cell and halted before penetration.
    BlockedNeedsReplan,
}

/// Deterministic planar locomotion state using scalar speed aligned to the
/// active movement segment (zero unconstrained 2D lateral momentum).
#[derive(Debug, Clone, PartialEq)]
pub struct PlanarMovementState {
    /// Current phase (`Idle` or `Moving`).
    pub phase: MovementPhase,
    /// World-space planar coordinate `(x, z)` anchored at `y = 0`.
    pub position: PlanarPoint,
    /// Scalar speed along [`Self::active_direction`] in metres per second.
    pub current_speed: f32,
    /// Normalized `(x, z)` direction of the active path segment, if moving.
    pub active_direction: Option<PlanarPoint>,
    /// Current facing yaw around `+Y` in radians (`0.0` faces `-Z`).
    pub facing_yaw: f32,
    /// Remaining smoothed waypoints leading to [`Self::final_destination`].
    pub waypoints: VecDeque<PlanarPoint>,
    /// Final resolved walkable destination, if any.
    pub final_destination: Option<PlanarPoint>,
    /// Grid cell containing [`Self::final_destination`], if any.
    pub target_cell: Option<GridCoord>,
}

impl PlanarMovementState {
    /// Creates an idle state at `spawn_position` with `facing_yaw` (radians, `0.0` faces `-Z`).
    #[must_use]
    pub fn new(spawn_position: PlanarPoint, facing_yaw: f32) -> Self {
        let safe_pos = if spawn_position.is_finite() {
            spawn_position
        } else {
            PlanarPoint::new(0.0, 0.0)
        };
        let safe_yaw = if facing_yaw.is_finite() {
            wrap_angle(facing_yaw)
        } else {
            0.0
        };
        Self {
            phase: MovementPhase::Idle,
            position: safe_pos,
            current_speed: 0.0,
            active_direction: None,
            facing_yaw: safe_yaw,
            waypoints: VecDeque::new(),
            final_destination: None,
            target_cell: None,
        }
    }

    /// Returns the instantaneous planar velocity vector (`active_direction * current_speed`).
    #[must_use]
    pub fn velocity(&self) -> PlanarPoint {
        match (self.phase, self.active_direction) {
            (MovementPhase::Moving, Some(dir)) if self.current_speed > 0.0 => {
                PlanarPoint::new(dir.x * self.current_speed, dir.z * self.current_speed)
            }
            _ => PlanarPoint::new(0.0, 0.0),
        }
    }

    /// Immediately clears movement state to [`MovementPhase::Idle`].
    pub fn stop(&mut self) {
        self.phase = MovementPhase::Idle;
        self.current_speed = 0.0;
        self.active_direction = None;
        self.waypoints.clear();
        self.final_destination = None;
        self.target_cell = None;
    }

    /// Applies a newly planned route, discarding any lateral/opposing velocity
    /// component relative to the new segment direction.
    pub fn set_route(
        &mut self,
        final_destination: PlanarPoint,
        target_cell: GridCoord,
        waypoints: Vec<PlanarPoint>,
        config: &MovementConfig,
    ) {
        if !final_destination.is_finite() || waypoints.is_empty() {
            self.stop();
            return;
        }

        let arrival_tol = sanitize_non_negative(config.arrival_tolerance);
        if self.position.distance(final_destination) <= arrival_tol {
            self.stop();
            return;
        }

        let Some(first) = waypoints.first().copied() else {
            self.stop();
            return;
        };
        let Some(new_dir) = normalized_direction(self.position, first) else {
            self.stop();
            return;
        };

        self.reorient_scalar_speed(new_dir);
        self.waypoints = VecDeque::from(waypoints);
        self.final_destination = Some(final_destination);
        self.target_cell = Some(target_cell);
        self.phase = MovementPhase::Moving;
    }

    /// Resolves a cursor ground target against `grid`, throttling redundant A*
    /// queries while the move button is held.
    pub fn retarget_with_grid(
        &mut self,
        grid: &NavGrid2d,
        requested: PlanarPoint,
        config: &MovementConfig,
        is_held: bool,
    ) -> RetargetOutcome {
        let (resolved_point, resolved_cell) = match grid.resolve_destination(self.position, requested)
        {
            DestinationResolution::Exact { point, cell }
            | DestinationResolution::Clamped { point, cell } => (point, cell),
            DestinationResolution::OutOfBounds | DestinationResolution::Unreachable => {
                return RetargetOutcome::IgnoredInvalidOrUnreachable;
            }
        };

        let arrival_tol = sanitize_non_negative(config.arrival_tolerance);
        if self.position.distance(resolved_point) <= arrival_tol {
            self.stop();
            return RetargetOutcome::ArrivedImmediate;
        }

        if is_held
            && self.phase == MovementPhase::Moving
            && self.target_cell == Some(resolved_cell)
        {
            let threshold = sanitize_non_negative(config.held_retarget_distance_threshold);
            if let Some(current_dest) = self.final_destination
                && current_dest.distance(resolved_point) < threshold
            {
                return RetargetOutcome::SkippedWithinThreshold;
            }

            let anchor = if self.waypoints.len() >= 2 {
                self.waypoints[self.waypoints.len() - 2]
            } else {
                self.position
            };
            if grid.has_world_line_of_sight(anchor, resolved_point) {
                if let Some(last_wp) = self.waypoints.back_mut() {
                    *last_wp = resolved_point;
                } else {
                    self.waypoints.push_back(resolved_point);
                }
                self.final_destination = Some(resolved_point);
                if self.waypoints.len() == 1
                    && let Some(new_dir) = normalized_direction(self.position, resolved_point)
                {
                    self.reorient_scalar_speed(new_dir);
                }
                return RetargetOutcome::UpdatedSameCellLos(resolved_point);
            }
        }

        match grid.find_path(self.position, resolved_point) {
            PathResult::Found(waypoints) => {
                self.set_route(resolved_point, resolved_cell, waypoints, config);
                if self.phase == MovementPhase::Idle {
                    RetargetOutcome::ArrivedImmediate
                } else {
                    RetargetOutcome::ReplannedAstar(resolved_point)
                }
            }
            PathResult::Unreachable => RetargetOutcome::IgnoredInvalidOrUnreachable,
        }
    }

    /// Advances movement by `dt_seconds` using a clamped time budget across one
    /// or more waypoints, keeping all steps clear of obstacles in `grid`.
    pub fn step(
        &mut self,
        dt_seconds: f32,
        config: &MovementConfig,
        modifiers: &MovementModifiers,
        grid: Option<&NavGrid2d>,
    ) -> StepOutcome {
        if self.phase != MovementPhase::Moving || self.waypoints.is_empty() {
            self.stop();
            return StepOutcome::Idle;
        }

        if !dt_seconds.is_finite() || dt_seconds <= 0.0 {
            return StepOutcome::Moving;
        }

        let max_dt = sanitize_positive_or(config.max_step_dt, 0.05);
        let mut remaining_dt = dt_seconds.min(max_dt);

        let target_speed = modifiers.effective_speed(config);
        if target_speed <= 0.0 {
            self.current_speed = 0.0;
            return StepOutcome::HaltedZeroSpeed;
        }

        let accel = sanitize_positive_or(config.acceleration, 80.0);
        let decel = sanitize_positive_or(config.deceleration, 120.0);
        let arrival_tol = sanitize_non_negative(config.arrival_tolerance);
        let waypoint_tol = sanitize_non_negative(config.waypoint_tolerance);
        let turn_rate = sanitize_non_negative(config.turn_rate_rad_per_sec);

        let max_segments = self.waypoints.len().saturating_add(2);

        for _ in 0..max_segments {
            if remaining_dt <= 1e-6 {
                break;
            }
            let Some(target) = self.waypoints.front().copied() else {
                self.stop();
                return StepOutcome::Arrived;
            };

            let is_final = self.waypoints.len() == 1;
            let dist = self.position.distance(target);

            if !is_final && dist <= waypoint_tol {
                self.waypoints.pop_front();
                if let Some(next_wp) = self.waypoints.front().copied()
                    && let Some(next_dir) = normalized_direction(self.position, next_wp)
                {
                    self.reorient_scalar_speed(next_dir);
                }
                continue;
            }

            if is_final && dist <= arrival_tol {
                if grid.is_none_or(|g| g.is_world_point_clear(target)) {
                    self.position = target;
                }
                self.stop();
                return StepOutcome::Arrived;
            }

            let Some(dir) = normalized_direction(self.position, target) else {
                self.waypoints.pop_front();
                continue;
            };
            self.reorient_scalar_speed(dir);

            let desired_speed = if is_final {
                let brake_dist = (target_speed * target_speed) / (2.0 * decel);
                if dist <= brake_dist {
                    let arrival_floor = (0.5 * target_speed).max(arrival_tol / max_dt);
                    let ramp_down = (2.0 * decel * dist).sqrt().max(arrival_floor);
                    ramp_down.min(target_speed)
                } else {
                    target_speed
                }
            } else {
                target_speed
            };

            self.current_speed = approach_scalar(
                self.current_speed,
                desired_speed,
                accel,
                decel,
                remaining_dt,
            );

            let step_speed = self.current_speed;
            if step_speed <= 1e-6 {
                break;
            }

            let step_dist = step_speed * remaining_dt;
            let desired_yaw = direction_to_yaw(dir);

            if step_dist >= dist {
                let segment_clear =
                    grid.is_none_or(|g| g.has_world_line_of_sight(self.position, target));
                if !segment_clear {
                    self.current_speed = 0.0;
                    return StepOutcome::BlockedNeedsReplan;
                }

                let consumed_dt = (dist / step_speed).min(remaining_dt);
                self.facing_yaw =
                    rotate_towards_yaw(self.facing_yaw, desired_yaw, turn_rate * consumed_dt);
                self.position = target;
                remaining_dt = (remaining_dt - consumed_dt).max(0.0);
                self.waypoints.pop_front();

                if is_final {
                    self.stop();
                    return StepOutcome::Arrived;
                }

                if let Some(next_wp) = self.waypoints.front().copied()
                    && let Some(next_dir) = normalized_direction(self.position, next_wp)
                {
                    self.reorient_scalar_speed(next_dir);
                }
            } else {
                let candidate = PlanarPoint::new(
                    self.position.x + dir.x * step_dist,
                    self.position.z + dir.z * step_dist,
                );
                let segment_clear =
                    grid.is_none_or(|g| g.is_world_segment_clear(self.position, candidate));

                if segment_clear {
                    self.facing_yaw =
                        rotate_towards_yaw(self.facing_yaw, desired_yaw, turn_rate * remaining_dt);
                    self.position = candidate;
                    remaining_dt = 0.0;

                    if is_final && self.position.distance(target) <= arrival_tol {
                        if grid.is_none_or(|g| g.is_world_point_clear(target)) {
                            self.position = target;
                        }
                        self.stop();
                        return StepOutcome::Arrived;
                    }
                } else if let Some(nav_grid) = grid
                    && let Some(slid) = try_axis_slide(nav_grid, self.position, candidate)
                {
                    self.facing_yaw =
                        rotate_towards_yaw(self.facing_yaw, desired_yaw, turn_rate * remaining_dt);
                    self.position = slid;
                    self.current_speed = 0.0;
                    return StepOutcome::BlockedNeedsReplan;
                } else {
                    self.current_speed = 0.0;
                    return StepOutcome::BlockedNeedsReplan;
                }
            }
        }

        StepOutcome::Moving
    }

    fn reorient_scalar_speed(&mut self, new_dir: PlanarPoint) {
        if let Some(prev_dir) = self.active_direction {
            let dot = prev_dir.x * new_dir.x + prev_dir.z * new_dir.z;
            self.current_speed = dot.max(0.0) * self.current_speed;
        }
        self.active_direction = Some(new_dir);
    }
}

/// Converts a unit planar `(x, z)` direction into a right-handed Bevy `+Y` yaw
/// angle in radians (`0.0` faces `-Z`).
#[must_use]
pub fn direction_to_yaw(dir: PlanarPoint) -> f32 {
    if !dir.is_finite() || (dir.x == 0.0 && dir.z == 0.0) {
        return 0.0;
    }
    (-dir.x).atan2(-dir.z)
}

fn try_axis_slide(
    grid: &NavGrid2d,
    from: PlanarPoint,
    candidate: PlanarPoint,
) -> Option<PlanarPoint> {
    let slide_x = PlanarPoint::new(candidate.x, from.z);
    if slide_x.distance(from) > 1e-5 && grid.is_world_segment_clear(from, slide_x) {
        return Some(slide_x);
    }
    let slide_z = PlanarPoint::new(from.x, candidate.z);
    if slide_z.distance(from) > 1e-5 && grid.is_world_segment_clear(from, slide_z) {
        return Some(slide_z);
    }
    None
}

fn normalized_direction(from: PlanarPoint, to: PlanarPoint) -> Option<PlanarPoint> {
    if !from.is_finite() || !to.is_finite() {
        return None;
    }
    let dx = to.x - from.x;
    let dz = to.z - from.z;
    let len = (dx * dx + dz * dz).sqrt();
    if !len.is_finite() || len <= 1e-6 {
        return None;
    }
    Some(PlanarPoint::new(dx / len, dz / len))
}

fn approach_scalar(current: f32, target: f32, accel: f32, decel: f32, dt: f32) -> f32 {
    if !current.is_finite() {
        return 0.0;
    }
    if current < target {
        (current + accel * dt).min(target)
    } else {
        (current - decel * dt).max(target)
    }
}

fn rotate_towards_yaw(current: f32, target: f32, max_delta: f32) -> f32 {
    if !current.is_finite() || !target.is_finite() || !max_delta.is_finite() {
        return 0.0;
    }
    let delta = wrap_angle(target - current);
    if delta.abs() <= max_delta {
        wrap_angle(target)
    } else {
        wrap_angle(current + delta.signum() * max_delta)
    }
}

fn wrap_angle(angle: f32) -> f32 {
    let mut wrapped = (angle + PI).rem_euclid(TAU) - PI;
    if wrapped <= -PI {
        wrapped += TAU;
    }
    wrapped
}

fn sanitize_non_negative(value: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        0.0
    }
}

fn sanitize_positive_or(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        fallback
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::navigation::{NavError, NavGridConfig, ObstacleFootprint};

    fn open_grid() -> Result<NavGrid2d, NavError> {
        let cfg = NavGridConfig::square_centered(32.0, 0.50, 0.45, 4.0)?;
        NavGrid2d::new(cfg, Vec::new())
    }

    #[test]
    fn short_click_moves_and_arrives_without_overshoot() -> Result<(), NavError> {
        let grid = open_grid()?;
        let cfg = MovementConfig::default();
        let mods = MovementModifiers::default();
        let mut state = PlanarMovementState::new(PlanarPoint::new(0.0, 0.0), 0.0);
        let goal = PlanarPoint::new(5.0, 0.0);

        let outcome = state.retarget_with_grid(&grid, goal, &cfg, false);
        assert_eq!(outcome, RetargetOutcome::ReplannedAstar(goal));
        assert_eq!(state.phase, MovementPhase::Moving);

        for _ in 0..120 {
            let step = state.step(1.0 / 60.0, &cfg, &mods, Some(&grid));
            assert!(state.position.x <= goal.x + 1e-5, "must never overshoot X");
            if step == StepOutcome::Arrived {
                break;
            }
        }

        assert_eq!(state.phase, MovementPhase::Idle);
        assert_eq!(state.position, goal);
        assert_eq!(state.current_speed, 0.0);
        assert!(state.final_destination.is_none());
        Ok(())
    }

    #[test]
    fn rapid_180_degree_retarget_drops_opposing_momentum_immediately() -> Result<(), NavError> {
        let grid = open_grid()?;
        let cfg = MovementConfig::default();
        let mods = MovementModifiers::default();
        let mut state = PlanarMovementState::new(PlanarPoint::new(0.0, 0.0), 0.0);

        // Build full speed heading +X.
        state.retarget_with_grid(&grid, PlanarPoint::new(15.0, 0.0), &cfg, false);
        for _ in 0..15 {
            state.step(1.0 / 60.0, &cfg, &mods, Some(&grid));
        }
        assert!(state.current_speed > 3.0);
        let x_before_flip = state.position.x;

        // Immediately retarget 180 degrees behind (-X).
        state.retarget_with_grid(&grid, PlanarPoint::new(-10.0, 0.0), &cfg, false);
        assert_eq!(state.current_speed, 0.0);
        assert_eq!(state.velocity(), PlanarPoint::new(0.0, 0.0));

        // Next tick must immediately move backward toward -X with zero forward drift.
        state.step(1.0 / 60.0, &cfg, &mods, Some(&grid));
        assert!(state.position.x < x_before_flip);
        assert!(state.position.z.abs() < 1e-6);
        Ok(())
    }

    #[test]
    fn waypoint_distance_budget_carries_remaining_frame_distance() -> Result<(), NavError> {
        let grid = open_grid()?;
        let cfg = MovementConfig::default();
        let mods = MovementModifiers::default();
        let mut state = PlanarMovementState::new(PlanarPoint::new(0.0, 0.0), 0.0);

        // Two collinear segments: (0,0) -> (0.05,0) -> (5.0,0).
        // With dt = 0.05 and max speed, first segment finishes early and remaining budget advances onto second.
        state.set_route(
            PlanarPoint::new(5.0, 0.0),
            GridCoord::new(74, 64),
            vec![PlanarPoint::new(0.05, 0.0), PlanarPoint::new(5.0, 0.0)],
            &cfg,
        );
        state.current_speed = 3.7;
        let outcome = state.step(0.05, &cfg, &mods, Some(&grid));
        assert_eq!(outcome, StepOutcome::Moving);
        assert!(state.position.x > 0.10);
        assert_eq!(state.waypoints.len(), 1);
        Ok(())
    }

    #[test]
    fn large_frame_delta_is_clamped_and_never_overshoots() -> Result<(), NavError> {
        let grid = open_grid()?;
        let cfg = MovementConfig::default();
        let mods = MovementModifiers::default();
        let mut state = PlanarMovementState::new(PlanarPoint::new(0.0, 0.0), 0.0);

        let goal = PlanarPoint::new(10.0, 0.0);
        state.retarget_with_grid(&grid, goal, &cfg, false);

        // Simulate 10 second stall; max_step_dt = 0.05s caps movement to <= 3.7 * 0.05 = 0.185m.
        let outcome = state.step(10.0, &cfg, &mods, Some(&grid));
        assert_eq!(outcome, StepOutcome::Moving);
        assert!(state.position.x <= 3.7 * 0.05 + 1e-5);

        // Non-finite or negative deltas must keep position unchanged and finite.
        let pos_before_invalid_dt = state.position;
        assert_eq!(
            state.step(f32::NAN, &cfg, &mods, Some(&grid)),
            StepOutcome::Moving
        );
        assert_eq!(state.position, pos_before_invalid_dt);
        assert_eq!(
            state.step(-0.1, &cfg, &mods, Some(&grid)),
            StepOutcome::Moving
        );
        assert_eq!(state.position, pos_before_invalid_dt);

        // Large delta close to destination snaps cleanly without overshooting past goal.
        state.position = PlanarPoint::new(9.90, 0.0);
        let arrive = state.step(5.0, &cfg, &mods, Some(&grid));
        assert_eq!(arrive, StepOutcome::Arrived);
        assert_eq!(state.position, goal);
        Ok(())
    }

    #[test]
    fn independent_movement_and_action_multipliers_and_zero_speed_safety() -> Result<(), NavError> {
        let grid = open_grid()?;
        let cfg = MovementConfig::default();
        let mut state = PlanarMovementState::new(PlanarPoint::new(0.0, 0.0), 0.0);
        let goal = PlanarPoint::new(10.0, 0.0);
        state.retarget_with_grid(&grid, goal, &cfg, false);

        let haste_mods = MovementModifiers {
            movement_speed_multiplier: 1.5,
            action_speed_multiplier: 1.2,
        };
        assert!((haste_mods.effective_speed(&cfg) - (3.7 * 1.5 * 1.2)).abs() < 1e-5);

        let frozen_mods = MovementModifiers {
            movement_speed_multiplier: 1.5,
            action_speed_multiplier: 0.0,
        };
        let pos_before = state.position;
        assert_eq!(
            state.step(0.016, &cfg, &frozen_mods, Some(&grid)),
            StepOutcome::HaltedZeroSpeed
        );
        assert_eq!(state.position, pos_before);
        assert_eq!(state.final_destination, Some(goal));
        assert_eq!(state.phase, MovementPhase::Moving);

        let nan_mods = MovementModifiers {
            movement_speed_multiplier: f32::NAN,
            action_speed_multiplier: -2.0,
        };
        assert_eq!(nan_mods.effective_speed(&cfg), 0.0);
        Ok(())
    }

    #[test]
    fn held_cursor_throttles_same_cell_retargeting() -> Result<(), NavError> {
        let obstacles = vec![ObstacleFootprint::Aabb {
            center: PlanarPoint::new(0.0, 5.0),
            half_extents: PlanarPoint::new(1.0, 1.0),
        }];
        let cfg_grid = NavGridConfig::square_centered(32.0, 0.50, 0.45, 4.0)?;
        let grid = NavGrid2d::new(cfg_grid, obstacles)?;
        let cfg = MovementConfig::default();
        let mut state = PlanarMovementState::new(PlanarPoint::new(0.0, 0.0), 0.0);

        let first_click = PlanarPoint::new(4.10, 4.10);
        assert_eq!(
            state.retarget_with_grid(&grid, first_click, &cfg, false),
            RetargetOutcome::ReplannedAstar(first_click)
        );

        // Small cursor jitter inside threshold and same cell -> skipped!
        let micro_jitter = PlanarPoint::new(4.15, 4.15);
        assert_eq!(
            state.retarget_with_grid(&grid, micro_jitter, &cfg, true),
            RetargetOutcome::SkippedWithinThreshold
        );

        // Larger sub-cell move within the same cell (4.0..4.5, 4.0..4.5) -> LOS endpoint update without A*.
        let same_cell_shift = PlanarPoint::new(4.40, 4.40);
        assert_eq!(
            state.retarget_with_grid(&grid, same_cell_shift, &cfg, true),
            RetargetOutcome::UpdatedSameCellLos(same_cell_shift)
        );
        assert_eq!(state.final_destination, Some(same_cell_shift));

        // Crossing into another cell triggers A*.
        let next_cell = PlanarPoint::new(5.25, 5.25);
        assert_eq!(
            state.retarget_with_grid(&grid, next_cell, &cfg, true),
            RetargetOutcome::ReplannedAstar(next_cell)
        );
        Ok(())
    }

    #[test]
    fn direction_to_yaw_matches_bevy_neg_z_forward() {
        assert!((direction_to_yaw(PlanarPoint::new(0.0, -1.0)) - 0.0).abs() < 1e-5);
        assert!(
            (direction_to_yaw(PlanarPoint::new(1.0, 0.0)) + std::f32::consts::FRAC_PI_2).abs()
                < 1e-5
        );
        assert!(
            (direction_to_yaw(PlanarPoint::new(-1.0, 0.0)) - std::f32::consts::FRAC_PI_2).abs()
                < 1e-5
        );
    }
}
