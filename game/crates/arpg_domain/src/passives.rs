//! Pure Rust Phase 5 passive progression graph definitions and validation.
//!
//! Models a small, connected, cycle-free directed acyclic graph (DAG) of
//! passive nodes loaded from data-driven RON files.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::attributes::ProgressionStatModifiers;
use crate::ids::PassiveNodeId;
use crate::item::{ItemError, StatId, StatModifier};

/// Maximum valid passive point cost for a single authored passive node.
pub const MAX_PASSIVE_POINT_COST: u32 = 10;

/// Single data-driven passive progression node definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PassiveNodeDefinition {
    /// Stable node identifier (`passive.<name>`).
    pub id: PassiveNodeId,
    /// Human-readable display title shown in the progression UI.
    pub display_name: String,
    /// Concise effect and build flavor description.
    pub description: String,
    /// Number of passive skill points required to allocate this node (`>= 1`).
    pub point_cost: u32,
    /// Prerequisite passive nodes that must all be allocated first (`[]` = root node).
    pub prerequisites: Vec<PassiveNodeId>,
    /// Bounded stat modifiers granted while this node is allocated.
    pub modifiers: Vec<StatModifier>,
}

/// Errors produced when building or validating a [`PassiveCatalog`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PassiveGraphError {
    /// Catalog must contain at least one passive node.
    EmptyCatalog,
    /// Duplicate [`PassiveNodeId`] encountered.
    DuplicateNode(PassiveNodeId),
    /// Node metadata or modifiers failed field validation.
    InvalidNodeDefinition {
        /// Offending passive node ID.
        id: PassiveNodeId,
        /// Explanation of invalid field.
        reason: &'static str,
    },
    /// Node stat modifier failed item/stat bounds validation.
    InvalidModifier {
        /// Offending passive node ID.
        id: PassiveNodeId,
        /// Underlying modifier validation error.
        error: ItemError,
    },
    /// A node listed itself as a prerequisite.
    SelfPrerequisite(PassiveNodeId),
    /// A node listed the same prerequisite more than once.
    DuplicatePrerequisite {
        /// Node with duplicate prerequisite entry.
        node: PassiveNodeId,
        /// Repeated prerequisite ID.
        prerequisite: PassiveNodeId,
    },
    /// A node referenced an unknown prerequisite [`PassiveNodeId`].
    MissingPrerequisite {
        /// Dependent passive node.
        node: PassiveNodeId,
        /// Missing prerequisite ID.
        prerequisite: PassiveNodeId,
    },
    /// Prerequisite dependencies contain a directed cycle.
    CycleDetected(PassiveNodeId),
    /// Node is outside the single connected component containing the passive graph's first root.
    UnreachableNode(PassiveNodeId),
}

impl fmt::Display for PassiveGraphError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyCatalog => write!(f, "passive catalog cannot be empty"),
            Self::DuplicateNode(id) => write!(f, "duplicate passive node ID '{id}'"),
            Self::InvalidNodeDefinition { id, reason } => {
                write!(f, "invalid passive node '{id}': {reason}")
            }
            Self::InvalidModifier { id, error } => {
                write!(f, "invalid modifier on passive node '{id}': {error}")
            }
            Self::SelfPrerequisite(id) => {
                write!(
                    f,
                    "passive node '{id}' cannot list itself as a prerequisite"
                )
            }
            Self::DuplicatePrerequisite { node, prerequisite } => write!(
                f,
                "passive node '{node}' lists prerequisite '{prerequisite}' more than once"
            ),
            Self::MissingPrerequisite { node, prerequisite } => write!(
                f,
                "passive node '{node}' references unknown prerequisite '{prerequisite}'"
            ),
            Self::CycleDetected(id) => {
                write!(
                    f,
                    "passive graph contains a dependency cycle involving '{id}'"
                )
            }
            Self::UnreachableNode(id) => {
                write!(
                    f,
                    "passive node '{id}' is disconnected from the main passive graph"
                )
            }
        }
    }
}

impl std::error::Error for PassiveGraphError {}

#[derive(Clone, Copy, PartialEq, Eq)]
enum VisitState {
    Visiting,
    Visited,
}

fn check_cycle_dfs(
    node_id: &PassiveNodeId,
    nodes: &BTreeMap<PassiveNodeId, PassiveNodeDefinition>,
    visit_state: &mut BTreeMap<PassiveNodeId, VisitState>,
) -> Result<(), PassiveGraphError> {
    if let Some(state) = visit_state.get(node_id) {
        return match state {
            VisitState::Visited => Ok(()),
            VisitState::Visiting => Err(PassiveGraphError::CycleDetected(node_id.clone())),
        };
    }

    visit_state.insert(node_id.clone(), VisitState::Visiting);
    if let Some(def) = nodes.get(node_id) {
        for prereq in &def.prerequisites {
            check_cycle_dfs(prereq, nodes, visit_state)?;
        }
    }
    visit_state.insert(node_id.clone(), VisitState::Visited);
    Ok(())
}

/// Validated catalog of connected passive progression nodes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PassiveCatalog {
    nodes: BTreeMap<PassiveNodeId, PassiveNodeDefinition>,
    ordered_ids: Vec<PassiveNodeId>,
    dependents: BTreeMap<PassiveNodeId, Vec<PassiveNodeId>>,
}

impl PassiveCatalog {
    /// Validates a set of [`PassiveNodeDefinition`] entries into a connected cycle-free DAG.
    pub fn new(definitions: Vec<PassiveNodeDefinition>) -> Result<Self, PassiveGraphError> {
        if definitions.is_empty() {
            return Err(PassiveGraphError::EmptyCatalog);
        }

        let mut nodes = BTreeMap::new();
        for def in definitions {
            if nodes.contains_key(&def.id) {
                return Err(PassiveGraphError::DuplicateNode(def.id));
            }
            if def.display_name.trim().is_empty() {
                return Err(PassiveGraphError::InvalidNodeDefinition {
                    id: def.id,
                    reason: "display_name must not be empty",
                });
            }
            if def.description.trim().is_empty() {
                return Err(PassiveGraphError::InvalidNodeDefinition {
                    id: def.id,
                    reason: "description must not be empty",
                });
            }
            if def.point_cost == 0 || def.point_cost > MAX_PASSIVE_POINT_COST {
                return Err(PassiveGraphError::InvalidNodeDefinition {
                    id: def.id,
                    reason: "point_cost must be within 1..=10",
                });
            }
            if def.modifiers.is_empty() {
                return Err(PassiveGraphError::InvalidNodeDefinition {
                    id: def.id,
                    reason: "passive node must grant at least one modifier",
                });
            }
            for modifier in &def.modifiers {
                if let Err(error) = modifier.validate() {
                    return Err(PassiveGraphError::InvalidModifier { id: def.id, error });
                }
            }

            nodes.insert(def.id.clone(), def);
        }

        // Validate prerequisites exist, are non-self, non-duplicate, and build reverse edges.
        let mut dependents: BTreeMap<PassiveNodeId, Vec<PassiveNodeId>> = BTreeMap::new();
        for (node_id, def) in &nodes {
            let mut seen_prereqs = BTreeSet::new();
            for prereq in &def.prerequisites {
                if prereq == node_id {
                    return Err(PassiveGraphError::SelfPrerequisite(node_id.clone()));
                }
                if !seen_prereqs.insert(prereq.clone()) {
                    return Err(PassiveGraphError::DuplicatePrerequisite {
                        node: node_id.clone(),
                        prerequisite: prereq.clone(),
                    });
                }
                if !nodes.contains_key(prereq) {
                    return Err(PassiveGraphError::MissingPrerequisite {
                        node: node_id.clone(),
                        prerequisite: prereq.clone(),
                    });
                }
                dependents
                    .entry(prereq.clone())
                    .or_default()
                    .push(node_id.clone());
            }
        }

        // Reject cycles via 3-color DFS across prerequisite edges.
        let mut visit_state: BTreeMap<PassiveNodeId, VisitState> = BTreeMap::new();
        for node_id in nodes.keys() {
            check_cycle_dfs(node_id, &nodes, &mut visit_state)?;
        }

        // Verify reachability from root nodes (`prerequisites.is_empty()`), building BFS level order.
        let mut ordered_ids = Vec::with_capacity(nodes.len());
        let mut reachable = BTreeSet::new();
        let mut queue = VecDeque::new();
        for (node_id, def) in &nodes {
            if def.prerequisites.is_empty() {
                reachable.insert(node_id.clone());
                queue.push_back(node_id.clone());
            }
        }

        while let Some(current) = queue.pop_front() {
            ordered_ids.push(current.clone());
            if let Some(children) = dependents.get(&current) {
                for child in children {
                    let Some(child_def) = nodes.get(child) else {
                        continue;
                    };
                    if child_def
                        .prerequisites
                        .iter()
                        .all(|p| reachable.contains(p))
                        && reachable.insert(child.clone())
                    {
                        queue.push_back(child.clone());
                    }
                }
            }
        }

        // Require one connected graph, not several individually valid root components.
        // Traverse prerequisite and dependent edges as an undirected graph from the first root.
        let Some(first_root) = nodes
            .iter()
            .find_map(|(id, def)| def.prerequisites.is_empty().then_some(id.clone()))
        else {
            // A finite acyclic graph with all references resolved must have a root.
            let Some(first_node) = nodes.keys().next().cloned() else {
                return Err(PassiveGraphError::EmptyCatalog);
            };
            return Err(PassiveGraphError::UnreachableNode(first_node));
        };
        let mut connected = BTreeSet::new();
        let mut component_queue = VecDeque::new();
        component_queue.push_back(first_root);
        while let Some(current) = component_queue.pop_front() {
            if !connected.insert(current.clone()) {
                continue;
            }
            if let Some(def) = nodes.get(&current) {
                for prerequisite in &def.prerequisites {
                    component_queue.push_back(prerequisite.clone());
                }
            }
            if let Some(children) = dependents.get(&current) {
                component_queue.extend(children.iter().cloned());
            }
        }
        for node_id in nodes.keys() {
            if !connected.contains(node_id) {
                return Err(PassiveGraphError::UnreachableNode(node_id.clone()));
            }
        }

        Ok(Self {
            nodes,
            ordered_ids,
            dependents,
        })
    }

    /// Constructs the baseline 7-node Phase 5 passive graph used by unit/save tests.
    #[must_use]
    pub fn baseline_phase5() -> Self {
        let defs = vec![
            PassiveNodeDefinition {
                id: static_passive_id("passive.battle_origin"),
                display_name: "Battle Origin".to_owned(),
                description: "Foundational combat conditioning at the start of the passive path."
                    .to_owned(),
                point_cost: 1,
                prerequisites: Vec::new(),
                modifiers: vec![
                    StatModifier {
                        stat: StatId::MaxHealthBonus,
                        value: 10.0,
                    },
                    StatModifier {
                        stat: StatId::FlatStrikeDamage,
                        value: 1.0,
                    },
                ],
            },
            PassiveNodeDefinition {
                id: static_passive_id("passive.heavy_impact"),
                display_name: "Heavy Impact".to_owned(),
                description: "Channels decisive force behind melee and AoE strikes.".to_owned(),
                point_cost: 1,
                prerequisites: vec![static_passive_id("passive.battle_origin")],
                modifiers: vec![
                    StatModifier {
                        stat: StatId::FlatStrikeDamage,
                        value: 2.5,
                    },
                    StatModifier {
                        stat: StatId::PercentStrikeDamage,
                        value: 0.10,
                    },
                ],
            },
            PassiveNodeDefinition {
                id: static_passive_id("passive.keen_edge"),
                display_name: "Keen Edge".to_owned(),
                description: "Sharpens follow-through and offensive strike scaling.".to_owned(),
                point_cost: 1,
                prerequisites: vec![static_passive_id("passive.heavy_impact")],
                modifiers: vec![
                    StatModifier {
                        stat: StatId::PercentStrikeDamage,
                        value: 0.15,
                    },
                    StatModifier {
                        stat: StatId::ActionSpeedPercent,
                        value: 0.05,
                    },
                ],
            },
            PassiveNodeDefinition {
                id: static_passive_id("passive.iron_constitution"),
                display_name: "Iron Constitution".to_owned(),
                description: "Bolsters maximum vitality to withstand heavy enemy telegraphs."
                    .to_owned(),
                point_cost: 1,
                prerequisites: vec![static_passive_id("passive.battle_origin")],
                modifiers: vec![StatModifier {
                    stat: StatId::MaxHealthBonus,
                    value: 24.0,
                }],
            },
            PassiveNodeDefinition {
                id: static_passive_id("passive.unyielding_frame"),
                display_name: "Unyielding Frame".to_owned(),
                description: "Hardens posture and durability while retaining offensive leverage."
                    .to_owned(),
                point_cost: 1,
                prerequisites: vec![static_passive_id("passive.iron_constitution")],
                modifiers: vec![
                    StatModifier {
                        stat: StatId::MaxHealthBonus,
                        value: 36.0,
                    },
                    StatModifier {
                        stat: StatId::PercentStrikeDamage,
                        value: 0.08,
                    },
                ],
            },
            PassiveNodeDefinition {
                id: static_passive_id("passive.fleet_footwork"),
                display_name: "Fleet Footwork".to_owned(),
                description: "Improves repositioning speed and responsiveness during combat."
                    .to_owned(),
                point_cost: 1,
                prerequisites: vec![static_passive_id("passive.battle_origin")],
                modifiers: vec![
                    StatModifier {
                        stat: StatId::MovementSpeedPercent,
                        value: 0.10,
                    },
                    StatModifier {
                        stat: StatId::ActionSpeedPercent,
                        value: 0.04,
                    },
                ],
            },
            PassiveNodeDefinition {
                id: static_passive_id("passive.combat_tempo"),
                display_name: "Combat Tempo".to_owned(),
                description: "Unites footwork and strike power for rapid committed execution."
                    .to_owned(),
                point_cost: 1,
                prerequisites: vec![
                    static_passive_id("passive.fleet_footwork"),
                    static_passive_id("passive.heavy_impact"),
                ],
                modifiers: vec![
                    StatModifier {
                        stat: StatId::ActionSpeedPercent,
                        value: 0.10,
                    },
                    StatModifier {
                        stat: StatId::FlatStrikeDamage,
                        value: 2.0,
                    },
                ],
            },
        ];

        match Self::new(defs) {
            Ok(catalog) => catalog,
            Err(err) => panic!("built-in Phase 5 passive catalog must be valid: {err}"),
        }
    }

    /// Returns `true` when the catalog contains zero nodes.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Returns the total number of passive nodes in the catalog.
    #[must_use]
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Looks up a passive node definition by [`PassiveNodeId`].
    #[must_use]
    pub fn get(&self, id: &PassiveNodeId) -> Option<&PassiveNodeDefinition> {
        self.nodes.get(id)
    }

    /// Returns the IDs of all nodes that list `id` as a direct prerequisite.
    #[must_use]
    pub fn dependents_of(&self, id: &PassiveNodeId) -> &[PassiveNodeId] {
        self.dependents.get(id).map_or(&[], Vec::as_slice)
    }

    /// Returns all passive node definitions in root-first topological display order.
    pub fn iter_ordered(&self) -> impl Iterator<Item = &PassiveNodeDefinition> {
        self.ordered_ids.iter().filter_map(|id| self.nodes.get(id))
    }

    /// Aggregates [`ProgressionStatModifiers`] contributed by `allocated` passive node IDs.
    #[must_use]
    pub fn aggregate_modifiers(
        &self,
        allocated: &BTreeSet<PassiveNodeId>,
    ) -> ProgressionStatModifiers {
        let mut mods = ProgressionStatModifiers::default();
        for id in allocated {
            let Some(def) = self.nodes.get(id) else {
                continue;
            };
            for modifier in &def.modifiers {
                mods.apply_modifier(*modifier);
            }
        }
        mods
    }
}

fn static_passive_id(raw: &str) -> PassiveNodeId {
    match PassiveNodeId::parse(raw) {
        Ok(id) => id,
        Err(err) => panic!("invalid built-in passive ID '{raw}': {err}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(
        id: &str,
        prereqs: &[&str],
        stat: StatId,
        value: f32,
    ) -> Result<PassiveNodeDefinition, crate::ids::IdError> {
        let parsed_prereqs = prereqs
            .iter()
            .map(|p| PassiveNodeId::parse(*p))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(PassiveNodeDefinition {
            id: PassiveNodeId::parse(id)?,
            display_name: format!("Node {id}"),
            description: "Test passive node.".to_owned(),
            point_cost: 1,
            prerequisites: parsed_prereqs,
            modifiers: vec![StatModifier { stat, value }],
        })
    }

    #[test]
    fn baseline_phase5_catalog_validates_all_seven_connected_nodes() {
        let catalog = PassiveCatalog::baseline_phase5();
        assert_eq!(catalog.len(), 7);
        let ordered: Vec<_> = catalog.iter_ordered().map(|d| d.id.as_str()).collect();
        assert_eq!(ordered[0], "passive.battle_origin");
        assert!(ordered.contains(&"passive.combat_tempo"));
    }

    #[test]
    fn passive_catalog_rejects_duplicates_missing_prereqs_cycles_and_unreachable_nodes()
    -> Result<(), crate::ids::IdError> {
        assert_eq!(
            PassiveCatalog::new(Vec::new()),
            Err(PassiveGraphError::EmptyCatalog)
        );

        let root = node("passive.root", &[], StatId::MaxHealthBonus, 10.0)?;
        assert_eq!(
            PassiveCatalog::new(vec![root.clone(), root.clone()]),
            Err(PassiveGraphError::DuplicateNode(root.id.clone()))
        );

        let disconnected = node("passive.second_root", &[], StatId::FlatStrikeDamage, 1.0)?;
        assert!(matches!(
            PassiveCatalog::new(vec![root.clone(), disconnected]),
            Err(PassiveGraphError::UnreachableNode(_))
        ));

        let missing = node(
            "passive.branch",
            &["passive.unknown"],
            StatId::FlatStrikeDamage,
            1.0,
        )?;
        assert!(matches!(
            PassiveCatalog::new(vec![root.clone(), missing]),
            Err(PassiveGraphError::MissingPrerequisite { .. })
        ));

        let self_ref = node(
            "passive.self_loop",
            &["passive.self_loop"],
            StatId::FlatStrikeDamage,
            1.0,
        )?;
        assert!(matches!(
            PassiveCatalog::new(vec![root.clone(), self_ref]),
            Err(PassiveGraphError::SelfPrerequisite(_))
        ));

        let cycle_a = node(
            "passive.cycle_a",
            &["passive.cycle_b"],
            StatId::FlatStrikeDamage,
            1.0,
        )?;
        let cycle_b = node(
            "passive.cycle_b",
            &["passive.cycle_a"],
            StatId::MaxHealthBonus,
            5.0,
        )?;
        assert!(matches!(
            PassiveCatalog::new(vec![root.clone(), cycle_a, cycle_b]),
            Err(PassiveGraphError::CycleDetected(_))
        ));

        // Disconnected branch that has no cycle (Wait: if no root reaches it via non-empty prereqs,
        // e.g. mutual cycle was caught above; an unrooted node without prereqs IS a root, while
        // a node whose prereqs form a 2-node DAG where one prereq is invalid or missing triggers
        // MissingPrerequisite/CycleDetected; what if an isolated valid node requires another
        // node that IS in a cycle? Caught by CycleDetected!). Let's also verify invalid modifiers.
        let bad_mod = node("passive.nan", &[], StatId::FlatStrikeDamage, f32::NAN)?;
        assert!(matches!(
            PassiveCatalog::new(vec![bad_mod]),
            Err(PassiveGraphError::InvalidModifier { .. })
        ));
        Ok(())
    }
}
