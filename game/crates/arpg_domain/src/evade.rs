//! Pure Rust grid-validated active Evade/dodge displacement logic.
//!
//! Evade moves strictly along walkable [`NavGrid2d`] space without crossing
//! blocked cells or teleporting through obstacles, and models damage-avoidance
//! policy explicitly (`grants_invulnerability: false` by default).

use serde::{Deserialize, Serialize};

use crate::combat::{CombatError, sanitize_combat_dt};
use crate::navigation::{NavGrid2d, PlanarPoint};
use crate::targeting::normalize_planar;

/// Validated configuration for an active Evade action.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EvadeSpec {
    /// Requested planar dash distance in metres (`> 0.0`).
    pub distance: f32,
    /// Whether this evade grants damage invulnerability frames during its active window.
    ///
    /// Phase 3 configures this explicitly to `false`: players avoid telegraphed strikes
    /// by physically leaving the telegraphed geometry before resolution.
    pub grants_invulnerability: bool,
}

impl EvadeSpec {
    /// Validates evade parameters for finiteness and positive distance.
    pub fn validate(&self) -> Result<(), CombatError> {
        if !self.distance.is_finite() || self.distance <= 0.0 {
            return Err(CombatError::InvalidSkillConfig(
                "EvadeSpec distance must be finite and greater than zero",
            ));
        }
        Ok(())
    }
}

/// Grid-clamped evade trajectory computed when the Evade active window starts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EvadePlan {
    /// Normalized `(x, z)` evade direction.
    pub direction: PlanarPoint,
    /// Walkable origin at Evade initiation.
    pub start: PlanarPoint,
    /// Furthest clear walkable endpoint along `direction` up to requested distance.
    pub end: PlanarPoint,
    /// Actual traversable distance (`0.0..=requested_distance`).
    pub planned_distance: f32,
}

/// Active runtime progress of an in-flight Evade dash.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EvadeRuntime {
    /// Planned grid-safe trajectory.
    pub plan: EvadePlan,
    /// Total active dash duration in seconds (`> 0.0`).
    pub active_duration: f32,
    /// Elapsed active dash time in seconds (`0.0..=active_duration`).
    pub elapsed: f32,
    /// Explicit damage-avoidance flag copied from [`EvadeSpec`].
    pub grants_invulnerability: bool,
}

impl EvadeRuntime {
    /// Constructs a runtime evade tracker from a grid-validated [`EvadePlan`].
    #[must_use]
    pub fn from_plan(plan: EvadePlan, active_duration: f32, grants_invulnerability: bool) -> Self {
        let safe_duration = if active_duration.is_finite() && active_duration > 0.0 {
            active_duration
        } else {
            0.01
        };
        Self {
            plan,
            active_duration: safe_duration,
            elapsed: 0.0,
            grants_invulnerability,
        }
    }
}

/// Computes a grid-validated evade endpoint by marching continuously from `start` along
/// `direction` in fine steps, stopping cleanly before any blocked cell or zone boundary.
///
/// Never crosses obstacles or teleports onto an unwalkable cell.
#[must_use]
pub fn compute_evade_plan(
    grid: &NavGrid2d,
    start: PlanarPoint,
    direction: PlanarPoint,
    requested_distance: f32,
) -> EvadePlan {
    let fallback_dir =
        normalize_planar(direction.x, direction.z).unwrap_or(PlanarPoint::new(0.0, -1.0));
    if !start.is_finite()
        || !requested_distance.is_finite()
        || requested_distance <= 0.0
        || !grid.is_world_point_clear(start)
    {
        return EvadePlan {
            direction: fallback_dir,
            start,
            end: start,
            planned_distance: 0.0,
        };
    }

    let step_len = (grid.config().cell_size * 0.2).clamp(0.05, 0.125);
    let steps = (requested_distance / step_len).ceil().max(1.0) as usize;
    let mut last_clear = start;
    let mut traveled = 0.0;

    for idx in 1..=steps {
        let dist = (idx as f32 * step_len).min(requested_distance);
        let candidate = PlanarPoint::new(
            start.x + fallback_dir.x * dist,
            start.z + fallback_dir.z * dist,
        );
        if !grid.is_world_point_clear(candidate)
            || !grid.is_world_segment_clear(last_clear, candidate)
        {
            break;
        }
        last_clear = candidate;
        traveled = dist;
    }

    EvadePlan {
        direction: fallback_dir,
        start,
        end: last_clear,
        planned_distance: traveled,
    }
}

/// Advances an active [`EvadeRuntime`] by clamped `dt_seconds`, verifying grid segment
/// clearance on every step so the combatant never enters blocked geometry.
#[must_use]
pub fn step_evade_runtime(
    runtime: &mut EvadeRuntime,
    current_pos: PlanarPoint,
    dt_seconds: f32,
    grid: &NavGrid2d,
) -> PlanarPoint {
    if !current_pos.is_finite() {
        return runtime.plan.start;
    }

    let dt = sanitize_combat_dt(dt_seconds);
    if dt <= 0.0 || runtime.plan.planned_distance <= 1e-5 {
        runtime.elapsed = (runtime.elapsed + dt).min(runtime.active_duration);
        return current_pos;
    }

    runtime.elapsed = (runtime.elapsed + dt).min(runtime.active_duration);
    let progress = (runtime.elapsed / runtime.active_duration).clamp(0.0, 1.0);
    let candidate = PlanarPoint::new(
        runtime.plan.start.x + (runtime.plan.end.x - runtime.plan.start.x) * progress,
        runtime.plan.start.z + (runtime.plan.end.z - runtime.plan.start.z) * progress,
    );

    if grid.is_world_point_clear(candidate) && grid.is_world_segment_clear(current_pos, candidate) {
        candidate
    } else {
        current_pos
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::navigation::{NavError, NavGridConfig, ObstacleFootprint};

    fn courtyard_grid() -> Result<NavGrid2d, NavError> {
        let cfg = NavGridConfig::square_centered(32.0, 0.50, 0.45, 4.0)?;
        let obstacles = vec![
            ObstacleFootprint::Circle {
                center: PlanarPoint::new(0.0, 0.0),
                radius: 1.35,
            },
            ObstacleFootprint::Aabb {
                center: PlanarPoint::new(7.5, 7.5),
                half_extents: PlanarPoint::new(0.55, 0.55),
            },
        ];
        NavGrid2d::new(cfg, obstacles)
    }

    #[test]
    fn open_evade_covers_requested_distance_smoothly_along_grid() -> Result<(), NavError> {
        let grid = courtyard_grid()?;
        let start = PlanarPoint::new(0.0, 4.0);
        let plan = compute_evade_plan(&grid, start, PlanarPoint::new(1.0, 0.0), 4.2);
        assert!((plan.planned_distance - 4.2).abs() < 1e-4);
        assert!((plan.end.x - 4.2).abs() < 1e-4);
        assert!((plan.end.z - 4.0).abs() < 1e-4);

        let mut runtime = EvadeRuntime::from_plan(plan, 0.22, false);
        assert!(!runtime.grants_invulnerability);
        let mut pos = start;
        for _ in 0..20 {
            pos = step_evade_runtime(&mut runtime, pos, 1.0 / 60.0, &grid);
            assert!(grid.is_world_point_clear(pos));
        }
        assert!((pos.x - 4.2).abs() < 1e-4);
        Ok(())
    }

    #[test]
    fn evade_stops_before_blocked_obstacle_and_never_teleports_across() -> Result<(), NavError> {
        let grid = courtyard_grid()?;
        // Start just south of central plinth at (0.0, 3.0), evading straight north (-Z) toward (0.0, -3.0).
        // Plinth radius 1.35 + agent_radius 0.45 = 1.80 -> cannot pass through Z in [-1.80, +1.80].
        let start = PlanarPoint::new(0.0, 3.0);
        let plan = compute_evade_plan(&grid, start, PlanarPoint::new(0.0, -1.0), 6.0);
        assert!(plan.planned_distance < 2.0);
        assert!(plan.end.z > 1.75);
        assert!(grid.is_world_point_clear(plan.end));
        assert!(grid.is_world_segment_clear(start, plan.end));

        // Out-of-bounds evade clamps cleanly at zone edge instead of leaving bounds.
        let edge_start = PlanarPoint::new(30.5, 0.0);
        let edge_plan = compute_evade_plan(&grid, edge_start, PlanarPoint::new(1.0, 0.0), 5.0);
        assert!(grid.contains_world(edge_plan.end));
        assert!(edge_plan.end.x <= 32.0);
        Ok(())
    }

    #[test]
    fn evade_preserves_direction_stability_and_handles_blocked_start() -> Result<(), NavError> {
        let grid = courtyard_grid()?;
        let blocked_plan = compute_evade_plan(
            &grid,
            PlanarPoint::new(0.0, 0.0),
            PlanarPoint::new(1.0, 0.0),
            4.2,
        );
        assert_eq!(blocked_plan.planned_distance, 0.0);

        let start = PlanarPoint::new(-4.0, 4.0);
        let dir = PlanarPoint::new(1.0, 1.0);
        let plan = compute_evade_plan(&grid, start, dir, 4.2);
        let mut rt = EvadeRuntime::from_plan(plan, 0.22, false);
        let mut pos = start;
        for _ in 0..10 {
            let next = step_evade_runtime(&mut rt, pos, 0.02, &grid);
            let dx = next.x - pos.x;
            let dz = next.z - pos.z;
            if dx * dx + dz * dz > 1e-8 {
                assert!((dx - dz).abs() < 1e-4, "evade direction must remain stable");
            }
            pos = next;
        }
        Ok(())
    }
}
