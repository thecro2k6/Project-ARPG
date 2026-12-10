//! Pure Rust spatial targeting modes, aim resolution, and hit-volume geometry.
//!
//! Zero Bevy dependencies so directional cleaves, ground-targeted AoE bursts,
//! and telegraph geometry checks can be verified deterministically.

use std::f32::consts::PI;

use serde::{Deserialize, Serialize};

use crate::combat::CombatError;
use crate::movement::direction_to_yaw;
use crate::navigation::PlanarPoint;

/// Spatial targeting intent model for an action or skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TargetingMode {
    /// Aims toward the cursor direction (or facing fallback) without requiring a target entity.
    Directional,
    /// Places an area or effect at an explicit world-space ground position within `max_cast_range`.
    GroundTargeted,
    /// Resolves radially around the caster or an explicit area center.
    AreaRadius,
    /// Uses an optional selected entity as a convenience aim anchor while still validating spatial geometry.
    OptionalEntityTargeted,
}

/// Validated planar spatial strike geometry evaluated at action resolution time.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum AreaShape {
    /// Forward directional wedge extending `range` metres with half-angle `half_angle_radians`.
    MeleeSector {
        /// Maximum planar reach in metres (`> 0.0`).
        range: f32,
        /// Half-angle from facing forward in radians (`0.0 < half_angle <= PI`).
        half_angle_radians: f32,
    },
    /// Forward swept capsule/cleave extending `range` metres with half-width `half_width`.
    MeleeCapsule {
        /// Forward reach length in metres (`> 0.0`).
        range: f32,
        /// Lateral half-width radius around the forward segment in metres (`> 0.0`).
        half_width: f32,
    },
    /// Radial circle centered on the resolved impact origin (caster or ground target).
    Circle {
        /// Circle radius in metres (`> 0.0`).
        radius: f32,
    },
}

impl AreaShape {
    /// Validates that all geometric dimensions are finite and within valid bounds.
    pub fn validate(&self) -> Result<(), CombatError> {
        match *self {
            Self::MeleeSector {
                range,
                half_angle_radians,
            } => {
                if !range.is_finite() || range <= 0.0 {
                    return Err(CombatError::InvalidSkillConfig(
                        "MeleeSector range must be finite and greater than zero",
                    ));
                }
                if !half_angle_radians.is_finite()
                    || half_angle_radians <= 0.0
                    || half_angle_radians > PI
                {
                    return Err(CombatError::InvalidSkillConfig(
                        "MeleeSector half_angle_radians must be finite and in (0, PI]",
                    ));
                }
            }
            Self::MeleeCapsule { range, half_width } => {
                if !range.is_finite() || range <= 0.0 {
                    return Err(CombatError::InvalidSkillConfig(
                        "MeleeCapsule range must be finite and greater than zero",
                    ));
                }
                if !half_width.is_finite() || half_width <= 0.0 {
                    return Err(CombatError::InvalidSkillConfig(
                        "MeleeCapsule half_width must be finite and greater than zero",
                    ));
                }
            }
            Self::Circle { radius } => {
                if !radius.is_finite() || radius <= 0.0 {
                    return Err(CombatError::InvalidSkillConfig(
                        "Circle radius must be finite and greater than zero",
                    ));
                }
            }
        }
        Ok(())
    }

    /// Returns the maximum planar reach of this shape in metres from its origin.
    #[must_use]
    pub const fn max_reach(&self) -> f32 {
        match *self {
            Self::MeleeSector { range, .. } => range,
            Self::MeleeCapsule { range, half_width } => range + half_width,
            Self::Circle { radius } => radius,
        }
    }
}

/// Converts a right-handed Bevy `+Y` yaw angle in radians (`0.0` faces `-Z`)
/// back into a unit planar `(x, z)` direction vector.
#[must_use]
pub fn yaw_to_direction(yaw_radians: f32) -> PlanarPoint {
    if !yaw_radians.is_finite() {
        return PlanarPoint::new(0.0, -1.0);
    }
    PlanarPoint::new(-yaw_radians.sin(), -yaw_radians.cos())
}

/// Normalizes a planar `(dx, dz)` vector, returning `None` for zero or non-finite inputs.
#[must_use]
pub fn normalize_planar(dx: f32, dz: f32) -> Option<PlanarPoint> {
    if !dx.is_finite() || !dz.is_finite() {
        return None;
    }
    let len_sq = dx * dx + dz * dz;
    if !len_sq.is_finite() || len_sq <= 1e-8 {
        return None;
    }
    let inv = 1.0 / len_sq.sqrt();
    Some(PlanarPoint::new(dx * inv, dz * inv))
}

/// Resolves a unit planar aim direction for a directional action:
/// 1. Explicit cursor aim point relative to `actor_pos`, if finite and non-coincident.
/// 2. Optional selected target position relative to `actor_pos`, if provided.
/// 3. Fallback direction from `fallback_yaw`.
#[must_use]
pub fn resolve_aim_direction(
    actor_pos: PlanarPoint,
    cursor_aim: Option<PlanarPoint>,
    selected_target_pos: Option<PlanarPoint>,
    fallback_yaw: f32,
) -> PlanarPoint {
    if actor_pos.is_finite() {
        if let Some(cursor) = cursor_aim
            && cursor.is_finite()
            && let Some(dir) = normalize_planar(cursor.x - actor_pos.x, cursor.z - actor_pos.z)
        {
            return dir;
        }
        if let Some(target) = selected_target_pos
            && target.is_finite()
            && let Some(dir) = normalize_planar(target.x - actor_pos.x, target.z - actor_pos.z)
        {
            return dir;
        }
    }
    yaw_to_direction(fallback_yaw)
}

/// Resolves a ground-targeted world point clamped to `max_cast_range` from `actor_pos`.
///
/// When `cursor_aim` is absent or non-finite, projects along `fallback_yaw` up to
/// `min(3.5, max_cast_range)`.
#[must_use]
pub fn resolve_ground_target(
    actor_pos: PlanarPoint,
    cursor_aim: Option<PlanarPoint>,
    max_cast_range: f32,
    fallback_yaw: f32,
) -> PlanarPoint {
    let safe_actor = if actor_pos.is_finite() {
        actor_pos
    } else {
        PlanarPoint::new(0.0, 0.0)
    };
    let safe_range = if max_cast_range.is_finite() && max_cast_range > 0.0 {
        max_cast_range
    } else {
        0.0
    };

    if let Some(cursor) = cursor_aim
        && cursor.is_finite()
    {
        let dx = cursor.x - safe_actor.x;
        let dz = cursor.z - safe_actor.z;
        let dist_sq = dx * dx + dz * dz;
        if dist_sq <= safe_range * safe_range {
            return cursor;
        }
        if let Some(dir) = normalize_planar(dx, dz) {
            return PlanarPoint::new(
                safe_actor.x + dir.x * safe_range,
                safe_actor.z + dir.z * safe_range,
            );
        }
    }

    let forward = yaw_to_direction(fallback_yaw);
    let fallback_dist = safe_range.min(3.5);
    PlanarPoint::new(
        safe_actor.x + forward.x * fallback_dist,
        safe_actor.z + forward.z * fallback_dist,
    )
}

/// Evaluates whether `shape` anchored at `(origin, facing_yaw)` hits a circular target
/// body centered at `target_center` with radius `target_radius`.
#[must_use]
pub fn shape_hits_target(
    origin: PlanarPoint,
    facing_yaw: f32,
    target_center: PlanarPoint,
    target_radius: f32,
    shape: AreaShape,
) -> bool {
    if !origin.is_finite()
        || !facing_yaw.is_finite()
        || !target_center.is_finite()
        || !target_radius.is_finite()
        || target_radius < 0.0
        || shape.validate().is_err()
    {
        return false;
    }

    let forward = yaw_to_direction(facing_yaw);
    match shape {
        AreaShape::Circle { radius } => {
            let reach = radius + target_radius;
            origin.distance_squared(target_center) <= reach * reach
        }
        AreaShape::MeleeSector {
            range,
            half_angle_radians,
        } => {
            let dx = target_center.x - origin.x;
            let dz = target_center.z - origin.z;
            let dist_sq = dx * dx + dz * dz;
            let max_reach = range + target_radius;
            if dist_sq > max_reach * max_reach {
                return false;
            }
            let dist = dist_sq.sqrt();
            // Point-blank overlap right on top of caster always connects.
            if dist <= 0.25 {
                return true;
            }
            let cos_angle = (dx * forward.x + dz * forward.z) / dist;
            cos_angle >= half_angle_radians.cos() - 1e-4
        }
        AreaShape::MeleeCapsule { range, half_width } => {
            let end = PlanarPoint::new(origin.x + forward.x * range, origin.z + forward.z * range);
            let dist_sq = distance_point_to_segment_sq(target_center, origin, end);
            let hit_radius = half_width + target_radius;
            dist_sq <= hit_radius * hit_radius
        }
    }
}

/// Computes the yaw angle toward a planar point from `origin`, preserving `current_yaw`
/// when coincident or non-finite.
#[must_use]
pub fn yaw_toward_point(origin: PlanarPoint, target: PlanarPoint, current_yaw: f32) -> f32 {
    if let Some(dir) = normalize_planar(target.x - origin.x, target.z - origin.z) {
        direction_to_yaw(dir)
    } else if current_yaw.is_finite() {
        current_yaw
    } else {
        0.0
    }
}

fn distance_point_to_segment_sq(p: PlanarPoint, a: PlanarPoint, b: PlanarPoint) -> f32 {
    let ab_x = b.x - a.x;
    let ab_z = b.z - a.z;
    let ap_x = p.x - a.x;
    let ap_z = p.z - a.z;
    let len_sq = ab_x * ab_x + ab_z * ab_z;
    if len_sq <= 1e-8 {
        return ap_x * ap_x + ap_z * ap_z;
    }
    let t = ((ap_x * ab_x + ap_z * ab_z) / len_sq).clamp(0.0, 1.0);
    let closest_x = a.x + ab_x * t;
    let closest_z = a.z + ab_z * t;
    let dx = p.x - closest_x;
    let dz = p.z - closest_z;
    dx * dx + dz * dz
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yaw_direction_roundtrip_matches_bevy_neg_z_forward() {
        for dir in [
            PlanarPoint::new(0.0, -1.0),
            PlanarPoint::new(1.0, 0.0),
            PlanarPoint::new(0.0, 1.0),
            PlanarPoint::new(-1.0, 0.0),
        ] {
            let yaw = direction_to_yaw(dir);
            let back = yaw_to_direction(yaw);
            assert!((back.x - dir.x).abs() < 1e-5);
            assert!((back.z - dir.z).abs() < 1e-5);
        }
    }

    #[test]
    fn melee_sector_checks_range_and_cone_angle() {
        let sector = AreaShape::MeleeSector {
            range: 2.1,
            half_angle_radians: 55.0_f32.to_radians(),
        };
        let origin = PlanarPoint::new(0.0, 0.0);
        // Facing -Z (yaw = 0.0)
        assert!(shape_hits_target(
            origin,
            0.0,
            PlanarPoint::new(0.0, -1.8),
            0.35,
            sector
        ));
        // 90 deg to the right (+X) at 1.5m must miss a 55 deg half-angle sector.
        assert!(!shape_hits_target(
            origin,
            0.0,
            PlanarPoint::new(1.5, 0.0),
            0.35,
            sector
        ));
        // Behind (+Z) must miss.
        assert!(!shape_hits_target(
            origin,
            0.0,
            PlanarPoint::new(0.0, 1.5),
            0.35,
            sector
        ));
        // Out of range straight ahead must miss.
        assert!(!shape_hits_target(
            origin,
            0.0,
            PlanarPoint::new(0.0, -3.0),
            0.35,
            sector
        ));
    }

    #[test]
    fn melee_capsule_checks_forward_swept_width_and_length() {
        let capsule = AreaShape::MeleeCapsule {
            range: 2.7,
            half_width: 0.75,
        };
        let origin = PlanarPoint::new(0.0, 0.0);
        // Directly in front near tip.
        assert!(shape_hits_target(
            origin,
            0.0,
            PlanarPoint::new(0.4, -2.5),
            0.35,
            capsule
        ));
        // Far lateral offset must miss.
        assert!(!shape_hits_target(
            origin,
            0.0,
            PlanarPoint::new(1.5, -1.5),
            0.35,
            capsule
        ));
        // Behind beyond capsule radius must miss.
        assert!(!shape_hits_target(
            origin,
            0.0,
            PlanarPoint::new(0.0, 1.5),
            0.35,
            capsule
        ));
    }

    #[test]
    fn circle_and_ground_target_clamp_behave_deterministically() {
        let actor = PlanarPoint::new(0.0, 0.0);
        let target = resolve_ground_target(actor, Some(PlanarPoint::new(0.0, -20.0)), 7.5, 0.0);
        assert!((target.x - 0.0).abs() < 1e-5);
        assert!((target.z + 7.5).abs() < 1e-5);

        let circle = AreaShape::Circle { radius: 2.2 };
        assert!(shape_hits_target(
            target,
            0.0,
            PlanarPoint::new(1.5, -7.5),
            0.35,
            circle
        ));
        assert!(!shape_hits_target(
            target,
            0.0,
            PlanarPoint::new(3.5, -7.5),
            0.35,
            circle
        ));
    }

    #[test]
    fn area_shape_rejects_invalid_and_non_finite_dimensions() {
        assert!(
            AreaShape::Circle { radius: 0.0 }.validate().is_err()
                && AreaShape::Circle { radius: f32::NAN }.validate().is_err()
        );
        assert!(
            AreaShape::MeleeSector {
                range: 2.0,
                half_angle_radians: 0.0,
            }
            .validate()
            .is_err()
        );
        assert!(
            AreaShape::MeleeCapsule {
                range: -1.0,
                half_width: 0.5,
            }
            .validate()
            .is_err()
        );
    }

    #[test]
    fn directional_aim_precedence_and_optional_entity_range_validation() {
        let actor = PlanarPoint::new(0.0, 0.0);
        let cursor = Some(PlanarPoint::new(3.0, 0.0));
        let selected = Some(PlanarPoint::new(0.0, 4.0));

        // Explicit cursor overrides optional selected entity and fallback yaw.
        let dir_cursor = resolve_aim_direction(actor, cursor, selected, 0.0);
        assert!((dir_cursor.x - 1.0).abs() < 1e-5 && dir_cursor.z.abs() < 1e-5);

        // Absent cursor falls back to optional selected entity before facing yaw.
        let dir_selected = resolve_aim_direction(actor, None, selected, 0.0);
        assert!(dir_selected.x.abs() < 1e-5 && (dir_selected.z - 1.0).abs() < 1e-5);

        // Absent both falls back to actor facing yaw (0.0 -> -Z).
        let dir_fallback = resolve_aim_direction(actor, None, None, 0.0);
        assert!(dir_fallback.x.abs() < 1e-5 && (dir_fallback.z + 1.0).abs() < 1e-5);

        // Previously selected entity moving out of melee sector before active window misses.
        let sector = AreaShape::MeleeSector {
            range: 2.1,
            half_angle_radians: 55.0_f32.to_radians(),
        };
        assert!(!shape_hits_target(
            actor,
            direction_to_yaw(dir_selected),
            PlanarPoint::new(0.0, 4.0),
            0.35,
            sector
        ));
    }
}
