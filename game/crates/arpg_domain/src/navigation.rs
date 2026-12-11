//! Pure Rust 2D uniform-grid navigation, obstacle inflation, and A* pathfinding.
//!
//! This module is intentionally independent of Bevy and rendering so pathing,
//! obstacle clearance, reachability, and destination clamping can be tested
//! deterministically in isolation.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, VecDeque};
use std::fmt;

use serde::{Deserialize, Serialize};

/// Integer-scaled cost for cardinal grid steps (`1.0 * 1000`).
pub const COST_CARDINAL: u64 = 1_000;

/// Integer-scaled cost for diagonal grid steps (`sqrt(2) * 1000 ≈ 1414`).
pub const COST_DIAGONAL: u64 = 1_414;

/// A finite 2D point on the ground plane (`X`, `Z`) in world metres.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct PlanarPoint {
    /// World X coordinate in metres.
    pub x: f32,
    /// World Z coordinate in metres.
    pub z: f32,
}

impl PlanarPoint {
    /// Creates a new planar point.
    #[must_use]
    pub const fn new(x: f32, z: f32) -> Self {
        Self { x, z }
    }

    /// Returns `true` if both coordinates are finite.
    #[must_use]
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.z.is_finite()
    }

    /// Computes squared Euclidean distance between two points.
    #[must_use]
    pub fn distance_squared(self, other: Self) -> f32 {
        let dx = other.x - self.x;
        let dz = other.z - self.z;
        dx * dx + dz * dz
    }

    /// Computes Euclidean distance between two points.
    #[must_use]
    pub fn distance(self, other: Self) -> f32 {
        self.distance_squared(other).sqrt()
    }
}

/// Discrete coordinate inside a [`NavGrid2d`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct GridCoord {
    /// Column index (`0..width`).
    pub x: usize,
    /// Row index (`0..height`).
    pub z: usize,
}

impl GridCoord {
    /// Creates a grid coordinate.
    #[must_use]
    pub const fn new(x: usize, z: usize) -> Self {
        Self { x, z }
    }
}

/// Walkability state of a single grid cell after agent-radius obstacle inflation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NavCell {
    /// Cell center and clearance margin are free of static obstacles.
    Walkable,
    /// Cell is occupied by an inflated static obstacle.
    Blocked,
}

/// Static planar obstacle primitive baked into a [`NavGrid2d`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum ObstacleFootprint {
    /// Circular static obstacle on the ground plane.
    Circle {
        /// World-space center coordinate.
        center: PlanarPoint,
        /// Uninflated physical obstacle radius in metres.
        radius: f32,
    },
    /// Axis-aligned rectangular obstacle on the ground plane.
    Aabb {
        /// World-space center coordinate.
        center: PlanarPoint,
        /// Uninflated half-extents (`hx`, `hz`) in metres.
        half_extents: PlanarPoint,
    },
}

impl ObstacleFootprint {
    /// Returns `true` when `point` lies inside the obstacle footprint inflated
    /// by `agent_radius`.
    ///
    /// For [`ObstacleFootprint::Aabb`], this uses an exact rounded-corner Minkowski
    /// sum with a disk of radius `agent_radius` so narrow passages near box corners
    /// are not over-blocked.
    #[must_use]
    pub fn contains_inflated(self, point: PlanarPoint, agent_radius: f32) -> bool {
        if !point.is_finite() || !agent_radius.is_finite() || agent_radius < 0.0 {
            return true;
        }

        match self {
            Self::Circle { center, radius } => {
                if !center.is_finite() || !radius.is_finite() || radius < 0.0 {
                    return false;
                }
                let effective = radius + agent_radius;
                point.distance_squared(center) <= effective * effective
            }
            Self::Aabb {
                center,
                half_extents,
            } => {
                if !center.is_finite()
                    || !half_extents.is_finite()
                    || half_extents.x < 0.0
                    || half_extents.z < 0.0
                {
                    return false;
                }
                let dx = (point.x - center.x).abs() - half_extents.x;
                let dz = (point.z - center.z).abs() - half_extents.z;
                if dx <= 0.0 && dz <= 0.0 {
                    return true;
                }
                let outside_x = dx.max(0.0);
                let outside_z = dz.max(0.0);
                outside_x * outside_x + outside_z * outside_z <= agent_radius * agent_radius
            }
        }
    }
}

/// Configuration for building a [`NavGrid2d`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct NavGridConfig {
    /// Minimum world X boundary of the grid in metres.
    pub min_x: f32,
    /// Minimum world Z boundary of the grid in metres.
    pub min_z: f32,
    /// Number of grid columns along X.
    pub width: usize,
    /// Number of grid rows along Z.
    pub height: usize,
    /// Side length of each square grid cell in metres.
    pub cell_size: f32,
    /// Radius of the navigating agent used to inflate static obstacles.
    pub agent_radius: f32,
    /// Maximum search radius when clamping clicks inside obstacles.
    pub max_click_clamp_radius: f32,
}

impl NavGridConfig {
    /// Creates a centered square grid configuration covering `[-half_extent, +half_extent]`.
    pub fn square_centered(
        half_extent: f32,
        cell_size: f32,
        agent_radius: f32,
        max_click_clamp_radius: f32,
    ) -> Result<Self, NavError> {
        if !half_extent.is_finite() || half_extent <= 0.0 {
            return Err(NavError::InvalidConfig(
                "half_extent must be finite and positive",
            ));
        }
        if !cell_size.is_finite() || cell_size <= 0.0 {
            return Err(NavError::InvalidConfig(
                "cell_size must be finite and positive",
            ));
        }
        if !agent_radius.is_finite() || agent_radius < 0.0 {
            return Err(NavError::InvalidConfig(
                "agent_radius must be finite and non-negative",
            ));
        }
        if !max_click_clamp_radius.is_finite() || max_click_clamp_radius < 0.0 {
            return Err(NavError::InvalidConfig(
                "max_click_clamp_radius must be finite and non-negative",
            ));
        }

        let side_cells = ((half_extent * 2.0) / cell_size).round();
        if !side_cells.is_finite() || side_cells < 1.0 {
            return Err(NavError::InvalidConfig(
                "grid dimensions must contain at least one cell",
            ));
        }
        let dimension = side_cells as usize;

        Ok(Self {
            min_x: -half_extent,
            min_z: -half_extent,
            width: dimension,
            height: dimension,
            cell_size,
            agent_radius,
            max_click_clamp_radius,
        })
    }

    /// Validates all configuration parameters.
    pub fn validate(&self) -> Result<(), NavError> {
        if !self.min_x.is_finite() || !self.min_z.is_finite() {
            return Err(NavError::InvalidConfig("grid origin must be finite"));
        }
        if self.width == 0 || self.height == 0 {
            return Err(NavError::InvalidConfig(
                "grid width and height must be non-zero",
            ));
        }
        if !self.cell_size.is_finite() || self.cell_size <= 0.0 {
            return Err(NavError::InvalidConfig(
                "cell_size must be finite and positive",
            ));
        }
        if !self.agent_radius.is_finite() || self.agent_radius < 0.0 {
            return Err(NavError::InvalidConfig(
                "agent_radius must be finite and non-negative",
            ));
        }
        if !self.max_click_clamp_radius.is_finite() || self.max_click_clamp_radius < 0.0 {
            return Err(NavError::InvalidConfig(
                "max_click_clamp_radius must be finite and non-negative",
            ));
        }
        if !self.max_x().is_finite() || !self.max_z().is_finite() {
            return Err(NavError::InvalidConfig(
                "grid world bounds must remain finite",
            ));
        }
        Ok(())
    }

    /// Maximum world X coordinate covered by this grid.
    #[must_use]
    pub fn max_x(&self) -> f32 {
        self.min_x + (self.width as f32) * self.cell_size
    }

    /// Maximum world Z coordinate covered by this grid.
    #[must_use]
    pub fn max_z(&self) -> f32 {
        self.min_z + (self.height as f32) * self.cell_size
    }
}

/// Errors returned when constructing a [`NavGrid2d`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavError {
    /// Grid configuration contained invalid dimensions or non-finite values.
    InvalidConfig(&'static str),
    /// An obstacle footprint contained non-finite coordinates or invalid dimensions.
    InvalidObstacle(&'static str),
}

impl fmt::Display for NavError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(reason) => write!(f, "invalid navigation grid config: {reason}"),
            Self::InvalidObstacle(reason) => write!(f, "invalid navigation obstacle: {reason}"),
        }
    }
}

impl std::error::Error for NavError {}

/// Outcome of resolving a requested world-space ground click against a [`NavGrid2d`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DestinationResolution {
    /// Requested point is directly walkable and reachable from the agent.
    Exact {
        /// Resolved walkable world-space destination.
        point: PlanarPoint,
        /// Grid cell containing `point`.
        cell: GridCoord,
    },
    /// Requested point lay inside an inflated obstacle and was clamped to the
    /// nearest reachable walkable cell center within `max_click_clamp_radius`.
    Clamped {
        /// Clamped walkable world-space destination.
        point: PlanarPoint,
        /// Grid cell of the clamped destination.
        cell: GridCoord,
    },
    /// Requested point was non-finite or outside grid bounds.
    OutOfBounds,
    /// No reachable walkable destination existed within the clamp radius.
    Unreachable,
}

/// Outcome of computing a path between two world-space points.
#[derive(Debug, Clone, PartialEq)]
pub enum PathResult {
    /// A valid smoothed sequence of planar waypoints (does not include `start`,
    /// always ends at the target destination when non-trivial).
    Found(Vec<PlanarPoint>),
    /// Start or target could not reach a valid walkable route.
    Unreachable,
}

/// Deterministic row-major 2D uniform navigation grid with inflated static
/// obstacles and precomputed connected components.
#[derive(Debug, Clone)]
pub struct NavGrid2d {
    config: NavGridConfig,
    obstacles: Vec<ObstacleFootprint>,
    cells: Vec<NavCell>,
    components: Vec<u32>,
}

impl NavGrid2d {
    /// Builds a navigation grid from `config` and `obstacles`, inflating all
    /// obstacles by `config.agent_radius` and labeling connected components.
    pub fn new(config: NavGridConfig, obstacles: Vec<ObstacleFootprint>) -> Result<Self, NavError> {
        config.validate()?;
        for obstacle in &obstacles {
            match *obstacle {
                ObstacleFootprint::Circle { center, radius } => {
                    if !center.is_finite() || !radius.is_finite() || radius < 0.0 {
                        return Err(NavError::InvalidObstacle(
                            "circle center and radius must be finite; radius must be non-negative",
                        ));
                    }
                }
                ObstacleFootprint::Aabb {
                    center,
                    half_extents,
                } => {
                    if !center.is_finite()
                        || !half_extents.is_finite()
                        || half_extents.x < 0.0
                        || half_extents.z < 0.0
                    {
                        return Err(NavError::InvalidObstacle(
                            "AABB center and half-extents must be finite and non-negative",
                        ));
                    }
                }
            }
        }

        let total_cells = config
            .width
            .checked_mul(config.height)
            .ok_or(NavError::InvalidConfig("grid cell count overflowed"))?;

        let mut cells = vec![NavCell::Walkable; total_cells];
        for z in 0..config.height {
            for x in 0..config.width {
                let coord = GridCoord::new(x, z);
                let center = cell_center_for_config(&config, coord);
                let blocked = obstacles
                    .iter()
                    .any(|obstacle| obstacle.contains_inflated(center, config.agent_radius));
                if blocked {
                    cells[z * config.width + x] = NavCell::Blocked;
                }
            }
        }

        let components = compute_connected_components(config.width, config.height, &cells);

        Ok(Self {
            config,
            obstacles,
            cells,
            components,
        })
    }

    /// Returns the grid configuration.
    #[must_use]
    pub const fn config(&self) -> &NavGridConfig {
        &self.config
    }

    /// Returns the static obstacle footprints baked into this grid.
    #[must_use]
    pub fn obstacles(&self) -> &[ObstacleFootprint] {
        &self.obstacles
    }

    /// Returns the row-major index of `coord`, or `None` if out of bounds.
    #[must_use]
    pub fn cell_index(&self, coord: GridCoord) -> Option<usize> {
        if coord.x < self.config.width && coord.z < self.config.height {
            Some(coord.z * self.config.width + coord.x)
        } else {
            None
        }
    }

    /// Returns the walkability state of `coord`, or `None` if out of bounds.
    #[must_use]
    pub fn cell(&self, coord: GridCoord) -> Option<NavCell> {
        self.cell_index(coord).map(|idx| self.cells[idx])
    }

    /// Returns `true` if `coord` is in bounds and [`NavCell::Walkable`].
    #[must_use]
    pub fn is_cell_walkable(&self, coord: GridCoord) -> bool {
        self.cell(coord) == Some(NavCell::Walkable)
    }

    /// Returns the precomputed connected-component ID (`0` when blocked or out of bounds).
    #[must_use]
    pub fn component_id(&self, coord: GridCoord) -> u32 {
        self.cell_index(coord).map_or(0, |idx| self.components[idx])
    }

    /// Returns `true` if `point` is finite and lies within the grid world bounds.
    #[must_use]
    pub fn contains_world(&self, point: PlanarPoint) -> bool {
        point.is_finite()
            && point.x >= self.config.min_x
            && point.x <= self.config.max_x()
            && point.z >= self.config.min_z
            && point.z <= self.config.max_z()
    }

    /// Converts a world-space point into a [`GridCoord`], returning `None` for
    /// non-finite or out-of-bounds points.
    #[must_use]
    pub fn world_to_cell(&self, point: PlanarPoint) -> Option<GridCoord> {
        if !self.contains_world(point) {
            return None;
        }

        let gx = ((point.x - self.config.min_x) / self.config.cell_size).floor();
        let gz = ((point.z - self.config.min_z) / self.config.cell_size).floor();
        if !gx.is_finite() || !gz.is_finite() {
            return None;
        }

        let x = (gx.max(0.0) as usize).min(self.config.width - 1);
        let z = (gz.max(0.0) as usize).min(self.config.height - 1);
        Some(GridCoord::new(x, z))
    }

    /// Returns the world-space center of `coord`, or `None` if out of bounds.
    #[must_use]
    pub fn cell_center(&self, coord: GridCoord) -> Option<PlanarPoint> {
        if coord.x < self.config.width && coord.z < self.config.height {
            Some(cell_center_for_config(&self.config, coord))
        } else {
            None
        }
    }

    /// Returns `true` if `point` is inside bounds, in a [`NavCell::Walkable`]
    /// cell, and outside every inflated obstacle footprint.
    #[must_use]
    pub fn is_world_point_clear(&self, point: PlanarPoint) -> bool {
        let Some(coord) = self.world_to_cell(point) else {
            return false;
        };
        if !self.is_cell_walkable(coord) {
            return false;
        }
        !self
            .obstacles
            .iter()
            .any(|obstacle| obstacle.contains_inflated(point, self.config.agent_radius))
    }

    /// Alias for [`Self::is_world_point_clear`] used by save and campaign validators.
    #[must_use]
    pub fn is_world_walkable(&self, point: PlanarPoint) -> bool {
        self.is_world_point_clear(point)
    }

    /// Returns `Some(point)` when `point` is walkable, or clamps into grid bounds and finds
    /// the nearest clear walkable position (checking `max_click_clamp_radius` first, then full grid).
    #[must_use]
    pub fn clamp_or_find_nearest_walkable(&self, point: PlanarPoint) -> Option<PlanarPoint> {
        if self.is_world_point_clear(point) {
            return Some(point);
        }
        if !point.is_finite() {
            return None;
        }

        let eps = (self.config.cell_size * 0.1).max(1e-4);
        let max_x = self.config.min_x + (self.config.width as f32) * self.config.cell_size - eps;
        let max_z = self.config.min_z + (self.config.height as f32) * self.config.cell_size - eps;
        let clamped = PlanarPoint::new(
            point
                .x
                .clamp(self.config.min_x, max_x.max(self.config.min_x)),
            point
                .z
                .clamp(self.config.min_z, max_z.max(self.config.min_z)),
        );
        if self.is_world_point_clear(clamped) {
            return Some(clamped);
        }

        let max_radius_sq = self.config.max_click_clamp_radius * self.config.max_click_clamp_radius;
        let mut best_local: Option<(f32, usize, PlanarPoint)> = None;
        let mut best_global: Option<(f32, usize, PlanarPoint)> = None;

        for z in 0..self.config.height {
            for x in 0..self.config.width {
                let coord = GridCoord::new(x, z);
                if !self.is_cell_walkable(coord) {
                    continue;
                }
                let Some(center) = self.cell_center(coord) else {
                    continue;
                };
                if !self.is_world_point_clear(center) {
                    continue;
                }
                let Some(idx) = self.cell_index(coord) else {
                    continue;
                };
                let dist_sq = clamped.distance_squared(center);
                if dist_sq <= max_radius_sq {
                    let replace = match best_local {
                        None => true,
                        Some((best_d, best_i, _)) => {
                            dist_sq < best_d || (dist_sq == best_d && idx < best_i)
                        }
                    };
                    if replace {
                        best_local = Some((dist_sq, idx, center));
                    }
                }
                let replace_global = match best_global {
                    None => true,
                    Some((best_d, best_i, _)) => {
                        dist_sq < best_d || (dist_sq == best_d && idx < best_i)
                    }
                };
                if replace_global {
                    best_global = Some((dist_sq, idx, center));
                }
            }
        }

        best_local.or(best_global).map(|(_, _, center)| center)
    }

    /// Resolves `requested` relative to `agent_pos`, clamping obstacle clicks
    /// deterministically within `max_click_clamp_radius` to the nearest reachable
    /// walkable cell.
    #[must_use]
    pub fn resolve_destination(
        &self,
        agent_pos: PlanarPoint,
        requested: PlanarPoint,
    ) -> DestinationResolution {
        if !self.contains_world(requested) {
            return DestinationResolution::OutOfBounds;
        }

        let Some(agent_cell) = self.find_start_walkable_cell(agent_pos) else {
            return DestinationResolution::Unreachable;
        };
        let agent_component = self.component_id(agent_cell);
        if agent_component == 0 {
            return DestinationResolution::Unreachable;
        }

        if let Some(target_cell) = self.world_to_cell(requested)
            && self.is_world_point_clear(requested)
            && self.component_id(target_cell) == agent_component
        {
            return DestinationResolution::Exact {
                point: requested,
                cell: target_cell,
            };
        }

        let Some(clamped_cell) = self.find_nearest_reachable_walkable(
            requested,
            agent_component,
            self.config.max_click_clamp_radius,
        ) else {
            return DestinationResolution::Unreachable;
        };

        let Some(clamped_point) = self.cell_center(clamped_cell) else {
            return DestinationResolution::Unreachable;
        };

        DestinationResolution::Clamped {
            point: clamped_point,
            cell: clamped_cell,
        }
    }

    /// Checks whether the straight grid segment between `a` and `b` stays
    /// entirely inside walkable cells using supercover line traversal.
    ///
    /// Whenever the line crosses an exact corner or diagonal, both orthogonal
    /// adjacent cells are checked so string-pulling never cuts corners.
    #[must_use]
    pub fn has_grid_line_of_sight(&self, a: GridCoord, b: GridCoord) -> bool {
        if !self.is_cell_walkable(a) || !self.is_cell_walkable(b) {
            return false;
        }

        let mut x = a.x as isize;
        let mut z = a.z as isize;
        let x1 = b.x as isize;
        let z1 = b.z as isize;

        let dx = (x1 - x).abs();
        let dz = (z1 - z).abs();
        let sx: isize = if x < x1 { 1 } else { -1 };
        let sz: isize = if z < z1 { 1 } else { -1 };

        let mut err = dx - dz;
        let steps = dx + dz;
        for _ in 0..=steps {
            if !self.is_signed_walkable(x, z) {
                return false;
            }
            if x == x1 && z == z1 {
                return true;
            }

            let e2 = 2 * err;
            if e2 > -dz && e2 < dx {
                // Crossing both axes cleanly requires both orthogonal corner cells
                // to be walkable (prevents diagonal corner cutting).
                if !self.is_signed_walkable(x + sx, z) || !self.is_signed_walkable(x, z + sz) {
                    return false;
                }
                err -= dz;
                err += dx;
                x += sx;
                z += sz;
            } else if e2 > -dz {
                err -= dz;
                x += sx;
            } else {
                err += dx;
                z += sz;
            }
        }

        self.is_signed_walkable(x1, z1)
    }

    /// Checks whether every sampled point along the straight world-space segment
    /// from `from` to `to` stays inside bounds and clear of inflated obstacles.
    #[must_use]
    pub fn is_world_segment_clear(&self, from: PlanarPoint, to: PlanarPoint) -> bool {
        if !from.is_finite() || !to.is_finite() || !self.is_world_point_clear(to) {
            return false;
        }
        let dist = from.distance(to);
        if !dist.is_finite() {
            return false;
        }
        let step_len = (self.config.cell_size * 0.5).max(0.05);
        let samples = (dist / step_len).ceil().max(1.0) as usize;
        for i in 1..=samples {
            let t = (i as f32) / (samples as f32);
            let sample =
                PlanarPoint::new(from.x + (to.x - from.x) * t, from.z + (to.z - from.z) * t);
            if !self.is_world_point_clear(sample) {
                return false;
            }
        }
        true
    }

    /// Checks whether the world-space segment from `from` to `to` has valid
    /// walkable line-of-sight on the grid and continuous obstacle clearance.
    #[must_use]
    pub fn has_world_line_of_sight(&self, from: PlanarPoint, to: PlanarPoint) -> bool {
        let Some(start_cell) = self.find_start_walkable_cell(from) else {
            return false;
        };
        let Some(end_cell) = self.world_to_cell(to) else {
            return false;
        };
        self.has_grid_line_of_sight(start_cell, end_cell) && self.is_world_segment_clear(from, to)
    }

    /// Finds a deterministic, obstacle-free, string-pulled path from `start`
    /// to `goal`.
    #[must_use]
    pub fn find_path(&self, start: PlanarPoint, goal: PlanarPoint) -> PathResult {
        let Some(start_cell) = self.find_start_walkable_cell(start) else {
            return PathResult::Unreachable;
        };
        let Some(goal_cell) = self.world_to_cell(goal) else {
            return PathResult::Unreachable;
        };
        if !self.is_world_point_clear(goal) {
            return PathResult::Unreachable;
        }

        let start_comp = self.component_id(start_cell);
        let goal_comp = self.component_id(goal_cell);
        if start_comp == 0 || start_comp != goal_comp {
            return PathResult::Unreachable;
        }

        if start_cell == goal_cell {
            if start.distance(goal) <= f32::EPSILON {
                return PathResult::Found(Vec::new());
            }
            return PathResult::Found(vec![goal]);
        }

        let Some(grid_path) = self.astar_cells(start_cell, goal_cell) else {
            return PathResult::Unreachable;
        };

        let waypoints = self.smooth_path(&grid_path, start, goal);
        PathResult::Found(waypoints)
    }

    /// Resolves a world click and calculates a path in one step.
    #[must_use]
    pub fn plan_to_click(
        &self,
        agent_pos: PlanarPoint,
        requested: PlanarPoint,
    ) -> Option<(PlanarPoint, GridCoord, Vec<PlanarPoint>)> {
        let resolved_point;
        let resolved_cell;
        match self.resolve_destination(agent_pos, requested) {
            DestinationResolution::Exact { point, cell }
            | DestinationResolution::Clamped { point, cell } => {
                resolved_point = point;
                resolved_cell = cell;
            }
            DestinationResolution::OutOfBounds | DestinationResolution::Unreachable => {
                return None;
            }
        }

        match self.find_path(agent_pos, resolved_point) {
            PathResult::Found(waypoints) => Some((resolved_point, resolved_cell, waypoints)),
            PathResult::Unreachable => None,
        }
    }

    fn find_start_walkable_cell(&self, pos: PlanarPoint) -> Option<GridCoord> {
        let cell = self.world_to_cell(pos)?;
        if self.is_cell_walkable(cell) {
            return Some(cell);
        }

        // Recover if numerical drift placed the agent on a blocked cell border.
        let mut best: Option<(f32, usize, GridCoord)> = None;
        for dz in -1_isize..=1 {
            for dx in -1_isize..=1 {
                if dx == 0 && dz == 0 {
                    continue;
                }
                let nx = cell.x as isize + dx;
                let nz = cell.z as isize + dz;
                if let Some(neighbor) = self.signed_to_coord(nx, nz)
                    && self.is_cell_walkable(neighbor)
                    && let Some(center) = self.cell_center(neighbor)
                    && let Some(idx) = self.cell_index(neighbor)
                {
                    let dist_sq = pos.distance_squared(center);
                    let replace = match best {
                        None => true,
                        Some((best_dist, best_idx, _)) => {
                            dist_sq < best_dist || (dist_sq == best_dist && idx < best_idx)
                        }
                    };
                    if replace {
                        best = Some((dist_sq, idx, neighbor));
                    }
                }
            }
        }

        best.map(|(_, _, coord)| coord)
    }

    fn find_nearest_reachable_walkable(
        &self,
        requested: PlanarPoint,
        required_component: u32,
        max_radius: f32,
    ) -> Option<GridCoord> {
        let origin = self.world_to_cell(requested)?;
        let max_radius_sq = max_radius * max_radius;
        let cell_radius = (max_radius / self.config.cell_size).ceil() as isize + 1;

        let mut best: Option<(f32, usize, GridCoord)> = None;
        for dz in -cell_radius..=cell_radius {
            for dx in -cell_radius..=cell_radius {
                let nx = origin.x as isize + dx;
                let nz = origin.z as isize + dz;
                let Some(candidate) = self.signed_to_coord(nx, nz) else {
                    continue;
                };
                if !self.is_cell_walkable(candidate)
                    || self.component_id(candidate) != required_component
                {
                    continue;
                }
                let Some(center) = self.cell_center(candidate) else {
                    continue;
                };
                let dist_sq = requested.distance_squared(center);
                if dist_sq > max_radius_sq {
                    continue;
                }
                let Some(idx) = self.cell_index(candidate) else {
                    continue;
                };
                let replace = match best {
                    None => true,
                    Some((best_dist, best_idx, _)) => {
                        dist_sq < best_dist || (dist_sq == best_dist && idx < best_idx)
                    }
                };
                if replace {
                    best = Some((dist_sq, idx, candidate));
                }
            }
        }

        best.map(|(_, _, coord)| coord)
    }

    fn astar_cells(&self, start: GridCoord, goal: GridCoord) -> Option<Vec<GridCoord>> {
        let total = self.cells.len();
        let start_idx = self.cell_index(start)?;
        let goal_idx = self.cell_index(goal)?;

        let mut g_scores = vec![u64::MAX; total];
        let mut came_from = vec![usize::MAX; total];
        let mut closed = vec![false; total];
        let mut open = BinaryHeap::new();

        g_scores[start_idx] = 0;
        let start_h = octile_heuristic(start, goal);
        open.push(OpenNode {
            f_cost: start_h,
            h_cost: start_h,
            cell_index: start_idx,
            g_cost: 0,
        });

        while let Some(current) = open.pop() {
            if current.cell_index == goal_idx {
                return Some(reconstruct_cell_path(
                    self.config.width,
                    &came_from,
                    start_idx,
                    goal_idx,
                ));
            }
            if closed[current.cell_index] {
                continue;
            }
            closed[current.cell_index] = true;

            let cur_coord = index_to_coord(self.config.width, current.cell_index);
            for (dx, dz, step_cost) in NEIGHBORS {
                let nx = cur_coord.x as isize + dx;
                let nz = cur_coord.z as isize + dz;
                let Some(neighbor) = self.signed_to_coord(nx, nz) else {
                    continue;
                };
                if !self.is_cell_walkable(neighbor) {
                    continue;
                }

                // Strictly forbid diagonal corner cutting.
                if dx != 0
                    && dz != 0
                    && (!self.is_signed_walkable(cur_coord.x as isize + dx, cur_coord.z as isize)
                        || !self
                            .is_signed_walkable(cur_coord.x as isize, cur_coord.z as isize + dz))
                {
                    continue;
                }

                let Some(neighbor_idx) = self.cell_index(neighbor) else {
                    continue;
                };
                if closed[neighbor_idx] {
                    continue;
                }

                let tentative_g = current.g_cost.saturating_add(step_cost);
                if tentative_g < g_scores[neighbor_idx] {
                    g_scores[neighbor_idx] = tentative_g;
                    came_from[neighbor_idx] = current.cell_index;
                    let h = octile_heuristic(neighbor, goal);
                    open.push(OpenNode {
                        f_cost: tentative_g.saturating_add(h),
                        h_cost: h,
                        cell_index: neighbor_idx,
                        g_cost: tentative_g,
                    });
                }
            }
        }

        None
    }

    fn smooth_path(
        &self,
        grid_path: &[GridCoord],
        start: PlanarPoint,
        goal: PlanarPoint,
    ) -> Vec<PlanarPoint> {
        if grid_path.is_empty() {
            return Vec::new();
        }
        if grid_path.len() == 1 {
            return if start.distance(goal) > f32::EPSILON {
                vec![goal]
            } else {
                Vec::new()
            };
        }

        let mut smoothed = Vec::new();
        let mut anchor_idx = 0_usize;
        let mut anchor_world = start;

        while anchor_idx + 1 < grid_path.len() {
            let mut furthest = anchor_idx + 1;

            for candidate_idx in (anchor_idx + 2)..grid_path.len() {
                let candidate_world = if candidate_idx == grid_path.len() - 1 {
                    goal
                } else if let Some(center) = self.cell_center(grid_path[candidate_idx]) {
                    center
                } else {
                    continue;
                };

                if self.has_world_line_of_sight(anchor_world, candidate_world) {
                    furthest = candidate_idx;
                }
            }

            if furthest == grid_path.len() - 1 {
                if self.has_world_line_of_sight(anchor_world, goal) {
                    smoothed.push(goal);
                } else if let Some(last_center) = self.cell_center(grid_path[furthest]) {
                    smoothed.push(last_center);
                    if last_center.distance(goal) > f32::EPSILON {
                        smoothed.push(goal);
                    }
                }
                break;
            }

            if let Some(waypoint) = self.cell_center(grid_path[furthest]) {
                smoothed.push(waypoint);
                anchor_world = waypoint;
            }
            anchor_idx = furthest;
        }

        if smoothed.is_empty() && start.distance(goal) > f32::EPSILON {
            smoothed.push(goal);
        }

        smoothed
    }

    fn signed_to_coord(&self, x: isize, z: isize) -> Option<GridCoord> {
        if x < 0 || z < 0 {
            return None;
        }
        let ux = x as usize;
        let uz = z as usize;
        if ux < self.config.width && uz < self.config.height {
            Some(GridCoord::new(ux, uz))
        } else {
            None
        }
    }

    fn is_signed_walkable(&self, x: isize, z: isize) -> bool {
        self.signed_to_coord(x, z)
            .is_some_and(|coord| self.is_cell_walkable(coord))
    }
}

const NEIGHBORS: [(isize, isize, u64); 8] = [
    (0, -1, COST_CARDINAL),
    (1, 0, COST_CARDINAL),
    (0, 1, COST_CARDINAL),
    (-1, 0, COST_CARDINAL),
    (1, -1, COST_DIAGONAL),
    (1, 1, COST_DIAGONAL),
    (-1, 1, COST_DIAGONAL),
    (-1, -1, COST_DIAGONAL),
];

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
struct OpenNode {
    f_cost: u64,
    h_cost: u64,
    cell_index: usize,
    g_cost: u64,
}

impl Ord for OpenNode {
    fn cmp(&self, other: &Self) -> Ordering {
        // Reverse order for min-heap behavior via BinaryHeap, with explicit
        // deterministic tie-breaking on (f_cost, h_cost, cell_index).
        other
            .f_cost
            .cmp(&self.f_cost)
            .then_with(|| other.h_cost.cmp(&self.h_cost))
            .then_with(|| other.cell_index.cmp(&self.cell_index))
    }
}

impl PartialOrd for OpenNode {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn octile_heuristic(a: GridCoord, b: GridCoord) -> u64 {
    let dx = a.x.abs_diff(b.x) as u64;
    let dz = a.z.abs_diff(b.z) as u64;
    let min_d = dx.min(dz);
    let max_d = dx.max(dz);
    COST_DIAGONAL * min_d + COST_CARDINAL * (max_d - min_d)
}

fn cell_center_for_config(config: &NavGridConfig, coord: GridCoord) -> PlanarPoint {
    PlanarPoint::new(
        config.min_x + (coord.x as f32 + 0.5) * config.cell_size,
        config.min_z + (coord.z as f32 + 0.5) * config.cell_size,
    )
}

fn index_to_coord(width: usize, index: usize) -> GridCoord {
    GridCoord::new(index % width, index / width)
}

fn reconstruct_cell_path(
    width: usize,
    came_from: &[usize],
    start_idx: usize,
    goal_idx: usize,
) -> Vec<GridCoord> {
    let mut rev_path = Vec::new();
    let mut cur = goal_idx;
    rev_path.push(index_to_coord(width, cur));

    while cur != start_idx {
        let prev = came_from[cur];
        if prev == usize::MAX {
            break;
        }
        cur = prev;
        rev_path.push(index_to_coord(width, cur));
    }

    rev_path.reverse();
    rev_path
}

fn compute_connected_components(width: usize, height: usize, cells: &[NavCell]) -> Vec<u32> {
    let mut components = vec![0_u32; cells.len()];
    let mut next_id = 1_u32;
    let mut queue = VecDeque::new();

    for start_idx in 0..cells.len() {
        if cells[start_idx] != NavCell::Walkable || components[start_idx] != 0 {
            continue;
        }

        let comp_id = next_id;
        next_id = next_id.saturating_add(1);
        components[start_idx] = comp_id;
        queue.push_back(start_idx);

        while let Some(idx) = queue.pop_front() {
            let coord = index_to_coord(width, idx);
            for (dx, dz, _) in NEIGHBORS {
                let nx = coord.x as isize + dx;
                let nz = coord.z as isize + dz;
                if nx < 0 || nz < 0 {
                    continue;
                }
                let ux = nx as usize;
                let uz = nz as usize;
                if ux >= width || uz >= height {
                    continue;
                }
                let n_idx = uz * width + ux;
                if cells[n_idx] != NavCell::Walkable || components[n_idx] != 0 {
                    continue;
                }

                // Match A* connectivity: diagonals require both orthogonal cells walkable.
                if dx != 0 && dz != 0 {
                    let adj_x = (coord.z * width) + ux;
                    let adj_z = (uz * width) + coord.x;
                    if cells[adj_x] != NavCell::Walkable || cells[adj_z] != NavCell::Walkable {
                        continue;
                    }
                }

                components[n_idx] = comp_id;
                queue.push_back(n_idx);
            }
        }
    }

    components
}

#[cfg(test)]
mod tests {
    use super::*;

    fn courtyard_config() -> Result<NavGridConfig, NavError> {
        NavGridConfig::square_centered(32.0, 0.50, 0.45, 4.0)
    }

    #[test]
    fn invalid_obstacle_footprints_are_rejected_instead_of_ignored() -> Result<(), NavError> {
        let cfg = courtyard_config()?;
        let invalid = [
            ObstacleFootprint::Circle {
                center: PlanarPoint::new(f32::NAN, 0.0),
                radius: 1.0,
            },
            ObstacleFootprint::Circle {
                center: PlanarPoint::new(0.0, 0.0),
                radius: f32::INFINITY,
            },
            ObstacleFootprint::Circle {
                center: PlanarPoint::new(0.0, 0.0),
                radius: -0.1,
            },
            ObstacleFootprint::Aabb {
                center: PlanarPoint::new(0.0, 0.0),
                half_extents: PlanarPoint::new(1.0, f32::NAN),
            },
            ObstacleFootprint::Aabb {
                center: PlanarPoint::new(0.0, 0.0),
                half_extents: PlanarPoint::new(-0.1, 1.0),
            },
        ];

        for obstacle in invalid {
            assert!(matches!(
                NavGrid2d::new(cfg, vec![obstacle]),
                Err(NavError::InvalidObstacle(_))
            ));
        }
        Ok(())
    }

    #[test]
    fn grid_coordinate_conversion_and_bounds() -> Result<(), NavError> {
        let grid = NavGrid2d::new(courtyard_config()?, Vec::new())?;
        assert_eq!(grid.config().width, 128);
        assert_eq!(grid.config().height, 128);

        assert_eq!(
            grid.world_to_cell(PlanarPoint::new(-32.0, -32.0)),
            Some(GridCoord::new(0, 0))
        );
        assert_eq!(
            grid.world_to_cell(PlanarPoint::new(32.0, 32.0)),
            Some(GridCoord::new(127, 127))
        );
        assert_eq!(
            grid.world_to_cell(PlanarPoint::new(0.0, 0.0)),
            Some(GridCoord::new(64, 64))
        );
        assert!(grid.world_to_cell(PlanarPoint::new(-32.01, 0.0)).is_none());
        assert!(grid.world_to_cell(PlanarPoint::new(0.0, 32.01)).is_none());
        assert!(
            grid.world_to_cell(PlanarPoint::new(f32::NAN, 0.0))
                .is_none()
        );
        assert!(
            grid.world_to_cell(PlanarPoint::new(0.0, f32::INFINITY))
                .is_none()
        );
        Ok(())
    }

    #[test]
    fn circle_and_aabb_rounded_corner_inflation() -> Result<(), NavError> {
        let obstacles = vec![
            ObstacleFootprint::Circle {
                center: PlanarPoint::new(0.0, 0.0),
                radius: 1.35,
            },
            ObstacleFootprint::Aabb {
                center: PlanarPoint::new(7.35, 7.35),
                half_extents: PlanarPoint::new(0.55, 0.55),
            },
        ];
        let grid = NavGrid2d::new(courtyard_config()?, obstacles)?;

        // Plinth radius 1.35 + agent 0.45 = 1.80 -> (1.75, 0) blocked, (2.25, 0) walkable.
        assert!(!grid.is_world_point_clear(PlanarPoint::new(1.75, 0.0)));
        assert!(grid.is_world_point_clear(PlanarPoint::new(2.25, 0.0)));

        // AABB at (7.35, 7.35) with half-extent 0.55: box edge at 7.90; containing cell center (8.25, 8.25):
        // dx = 0.35, dz = 0.35 => sqrt(0.35^2 + 0.35^2) = 0.495 > 0.45 -> clear!
        // Meanwhile square inflation would falsely block (8.40, 8.40).
        assert!(grid.is_world_point_clear(PlanarPoint::new(8.40, 8.40)));
        assert!(!grid.is_world_point_clear(PlanarPoint::new(8.25, 7.5)));
        Ok(())
    }

    #[test]
    fn astar_is_deterministic_and_avoids_diagonal_corner_cutting() -> Result<(), NavError> {
        let cfg = NavGridConfig {
            min_x: 0.0,
            min_z: 0.0,
            width: 5,
            height: 5,
            cell_size: 1.0,
            agent_radius: 0.0,
            max_click_clamp_radius: 4.0,
        };
        // Block (2, 1) and (1, 2) so diagonal (1, 1) -> (2, 2) cannot cut the corner.
        let obstacles = vec![
            ObstacleFootprint::Aabb {
                center: PlanarPoint::new(2.5, 1.5),
                half_extents: PlanarPoint::new(0.25, 0.25),
            },
            ObstacleFootprint::Aabb {
                center: PlanarPoint::new(1.5, 2.5),
                half_extents: PlanarPoint::new(0.25, 0.25),
            },
        ];
        let grid = NavGrid2d::new(cfg, obstacles)?;
        assert!(!grid.has_grid_line_of_sight(GridCoord::new(1, 1), GridCoord::new(2, 2)));

        let path_a = grid.astar_cells(GridCoord::new(1, 1), GridCoord::new(2, 2));
        let path_b = grid.astar_cells(GridCoord::new(1, 1), GridCoord::new(2, 2));
        assert!(path_a.is_some());
        assert_eq!(path_a, path_b);

        if let Some(cells) = path_a {
            // Cannot jump straight from (1, 1) to (2, 2); must detour around blocked cells.
            assert!(cells.len() > 2);
            for cell in cells {
                assert!(grid.is_cell_walkable(cell));
            }
        }
        Ok(())
    }

    #[test]
    fn string_pulling_routes_around_pillar_without_clipping() -> Result<(), NavError> {
        let obstacles = vec![ObstacleFootprint::Aabb {
            center: PlanarPoint::new(7.5, 7.5),
            half_extents: PlanarPoint::new(0.55, 0.55),
        }];
        let grid = NavGrid2d::new(courtyard_config()?, obstacles)?;
        let start = PlanarPoint::new(4.25, 7.25);
        let goal = PlanarPoint::new(10.75, 7.75);

        let result = grid.find_path(start, goal);
        let PathResult::Found(waypoints) = result else {
            panic!("expected path around pillar");
        };
        assert!(!waypoints.is_empty());
        assert_eq!(waypoints.last().copied(), Some(goal));

        // Every intermediate waypoint and segment must have clear grid LOS.
        let mut prev = start;
        for wp in waypoints {
            assert!(grid.is_world_point_clear(wp));
            assert!(grid.has_world_line_of_sight(prev, wp));
            prev = wp;
        }
        Ok(())
    }

    #[test]
    fn narrow_passage_remains_traversable() -> Result<(), NavError> {
        // Two walls separated by a 1.60m clear gap centered on X = 0.0:
        // Left wall occupies [-10.0, -0.80], right wall occupies [+0.80, +10.0].
        // With cell_size = 0.50 and agent_radius = 0.45, clear lane stays walkable.
        let obstacles = vec![
            ObstacleFootprint::Aabb {
                center: PlanarPoint::new(-5.4, 0.0),
                half_extents: PlanarPoint::new(4.6, 0.5),
            },
            ObstacleFootprint::Aabb {
                center: PlanarPoint::new(5.4, 0.0),
                half_extents: PlanarPoint::new(4.6, 0.5),
            },
        ];
        let grid = NavGrid2d::new(courtyard_config()?, obstacles)?;
        let start = PlanarPoint::new(0.25, -4.25);
        let goal = PlanarPoint::new(0.25, 4.25);

        let PathResult::Found(waypoints) = grid.find_path(start, goal) else {
            panic!("expected narrow passage to be navigable");
        };
        assert_eq!(waypoints.last().copied(), Some(goal));
        Ok(())
    }

    #[test]
    fn blocked_click_clamps_to_nearest_reachable_walkable_cell() -> Result<(), NavError> {
        let obstacles = vec![ObstacleFootprint::Circle {
            center: PlanarPoint::new(0.0, 0.0),
            radius: 1.35,
        }];
        let grid = NavGrid2d::new(courtyard_config()?, obstacles)?;
        let agent = PlanarPoint::new(0.0, 4.0);
        let inside_plinth = PlanarPoint::new(0.2, 0.6);

        let resolved = grid.resolve_destination(agent, inside_plinth);
        match resolved {
            DestinationResolution::Clamped { point, cell } => {
                assert!(grid.is_cell_walkable(cell));
                assert!(grid.is_world_point_clear(point));
                assert!(point.distance(inside_plinth) <= 4.0);
            }
            other => panic!("expected Clamped destination, got {other:?}"),
        }
        Ok(())
    }

    #[test]
    fn disconnected_region_is_reported_unreachable() -> Result<(), NavError> {
        // Wall spanning full Z extent at X = 0 splits courtyard into two disconnected halves.
        let obstacles = vec![ObstacleFootprint::Aabb {
            center: PlanarPoint::new(0.0, 0.0),
            half_extents: PlanarPoint::new(1.0, 32.0),
        }];
        let grid = NavGrid2d::new(courtyard_config()?, obstacles)?;
        let left_agent = PlanarPoint::new(-6.25, 0.25);
        let right_target = PlanarPoint::new(8.25, 0.25);

        assert_eq!(
            grid.resolve_destination(left_agent, right_target),
            DestinationResolution::Unreachable
        );
        assert_eq!(
            grid.find_path(left_agent, right_target),
            PathResult::Unreachable
        );
        Ok(())
    }

    #[test]
    fn supercover_line_of_sight_detects_grazing_obstacles() -> Result<(), NavError> {
        let obstacles = vec![ObstacleFootprint::Circle {
            center: PlanarPoint::new(0.0, 0.0),
            radius: 1.35,
        }];
        let grid = NavGrid2d::new(courtyard_config()?, obstacles)?;

        // Segment crossing through central plinth must report blocked LOS.
        assert!(
            !grid.has_world_line_of_sight(
                PlanarPoint::new(-3.25, -3.25),
                PlanarPoint::new(3.25, 3.25),
            )
        );

        // Open diagonal completely south of the plinth must report clear grid and world LOS.
        assert!(
            grid.has_world_line_of_sight(
                PlanarPoint::new(-3.25, 3.25),
                PlanarPoint::new(3.25, 3.25),
            )
        );
        Ok(())
    }

    #[test]
    fn clamp_or_find_nearest_walkable_handles_blocked_oob_and_nan_points() -> Result<(), NavError> {
        let obstacles = vec![ObstacleFootprint::Circle {
            center: PlanarPoint::new(0.0, 0.0),
            radius: 1.35,
        }];
        let grid = NavGrid2d::new(courtyard_config()?, obstacles)?;

        assert!(grid.is_world_walkable(PlanarPoint::new(0.0, 3.5)));
        assert!(!grid.is_world_walkable(PlanarPoint::new(0.0, 0.0)));
        assert_eq!(
            grid.clamp_or_find_nearest_walkable(PlanarPoint::new(0.0, 3.5)),
            Some(PlanarPoint::new(0.0, 3.5))
        );

        let recovered_center = grid.clamp_or_find_nearest_walkable(PlanarPoint::new(0.0, 0.0));
        assert!(recovered_center.is_some_and(|p| grid.is_world_walkable(p)));

        let recovered_oob = grid.clamp_or_find_nearest_walkable(PlanarPoint::new(100.0, -100.0));
        assert!(recovered_oob.is_some_and(|p| grid.is_world_walkable(p)));
        assert!(
            grid.clamp_or_find_nearest_walkable(PlanarPoint::new(f32::NAN, 0.0))
                .is_none()
        );
        Ok(())
    }
}
