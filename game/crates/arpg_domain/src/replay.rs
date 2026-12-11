//! Pure-domain Echo replay run lifecycle and entry-cost transaction.

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::ids::{ItemDefinitionId, ReplayRunId};
use crate::inventory::{Inventory, InventoryError};
use crate::item::{ItemCatalog, ItemCategory};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReplayRunStatus {
    Active,
    Completed,
    Failed,
    Abandoned,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayRun {
    pub id: ReplayRunId,
    pub seed: u64,
    pub status: ReplayRunStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayState {
    pub next_run_id: u64,
    pub completed_runs: u64,
    pub active_run: Option<ReplayRun>,
    pub last_run: Option<ReplayRun>,
    pub rewarded_runs: BTreeSet<ReplayRunId>,
}

impl Default for ReplayState {
    fn default() -> Self {
        Self {
            next_run_id: 1,
            completed_runs: 0,
            active_run: None,
            last_run: None,
            rewarded_runs: BTreeSet::new(),
        }
    }
}

impl ReplayState {
    /// Starts a replay and consumes its entry cost atomically with run identity allocation.
    pub fn start_run(
        &mut self,
        inventory: &mut Inventory,
        material_id: &ItemDefinitionId,
        catalog: &ItemCatalog,
        entry_cost: u32,
        campaign_seed: u64,
    ) -> Result<ReplayRun, ReplayError> {
        self.validate()?;
        if self.active_run.is_some() {
            return Err(ReplayError::RunAlreadyActive);
        }
        if entry_cost == 0 {
            return Err(ReplayError::InvalidEntryCost);
        }
        let material = catalog
            .item(material_id)
            .ok_or(ReplayError::InvalidEntryMaterial)?;
        if material.category != ItemCategory::Supply {
            return Err(ReplayError::InvalidEntryMaterial);
        }
        if inventory.quantity_of(material_id) < u64::from(entry_cost) {
            return Err(ReplayError::InsufficientEntryMaterial);
        }
        let id = ReplayRunId::new(self.next_run_id).map_err(|_| ReplayError::RunIdExhausted)?;
        let next = self
            .next_run_id
            .checked_add(1)
            .ok_or(ReplayError::RunIdExhausted)?;
        let seed = mix_replay_seed(campaign_seed, id.get());
        let run = ReplayRun {
            id,
            seed,
            status: ReplayRunStatus::Active,
        };
        let mut staged_inventory = inventory.clone();
        staged_inventory
            .consume_definition_quantity(material_id, entry_cost)
            .map_err(|error| match error {
                InventoryError::InsufficientQuantity { .. } => {
                    ReplayError::InsufficientEntryMaterial
                }
                other => ReplayError::Inventory(other),
            })?;
        *inventory = staged_inventory;
        self.next_run_id = next;
        self.active_run = Some(run.clone());
        Ok(run)
    }

    /// Prepares a reward before committing completion and its idempotency ledger.
    ///
    /// The closure must build its output in temporary/staged state and must not commit
    /// external mutations. If preparation fails, this ReplayState is unchanged. The
    /// returned reward value is committed by the caller only after this method succeeds.
    pub fn complete_run_transactionally<T, E>(
        &mut self,
        id: ReplayRunId,
        prepare_reward: impl FnOnce() -> Result<T, E>,
    ) -> Result<(bool, Option<T>), ReplayTransactionError<E>> {
        self.validate().map_err(ReplayTransactionError::Replay)?;
        if self.active_run.is_none()
            && self
                .last_run
                .as_ref()
                .is_some_and(|run| run.id == id && run.status == ReplayRunStatus::Completed)
        {
            return Ok((false, None));
        }
        let active = self
            .active_run
            .as_ref()
            .ok_or(ReplayTransactionError::Replay(ReplayError::NoActiveRun))?;
        if active.id != id {
            return Err(ReplayTransactionError::Replay(
                ReplayError::RunIdentityMismatch,
            ));
        }
        if active.status != ReplayRunStatus::Active {
            return Err(ReplayTransactionError::Replay(
                ReplayError::RunAlreadyResolved,
            ));
        }

        let reward = prepare_reward().map_err(ReplayTransactionError::Preparation)?;
        let mut staged = self.clone();
        let granted = staged
            .complete_run(id)
            .map_err(ReplayTransactionError::Replay)?;
        if !granted {
            return Err(ReplayTransactionError::Replay(
                ReplayError::InvalidSavedState,
            ));
        }
        *self = staged;
        Ok((true, Some(reward)))
    }

    /// Internal state transition used only after a reward payload has been prepared.
    fn complete_run(&mut self, id: ReplayRunId) -> Result<bool, ReplayError> {
        if self.active_run.is_none()
            && self
                .last_run
                .as_ref()
                .is_some_and(|run| run.id == id && run.status == ReplayRunStatus::Completed)
        {
            return Ok(false);
        }
        if self.completed_runs == u64::MAX {
            return Err(ReplayError::CounterExhausted);
        }
        let mut run = self.active_run.take().ok_or(ReplayError::NoActiveRun)?;
        if run.id != id {
            self.active_run = Some(run);
            return Err(ReplayError::RunIdentityMismatch);
        }
        if run.status != ReplayRunStatus::Active {
            self.active_run = Some(run);
            return Err(ReplayError::RunAlreadyResolved);
        }
        if !self.rewarded_runs.insert(id) {
            run.status = ReplayRunStatus::Completed;
            self.last_run = Some(run);
            return Ok(false);
        }
        run.status = ReplayRunStatus::Completed;
        self.completed_runs += 1;
        self.last_run = Some(run);
        Ok(true)
    }

    /// Fails the active run. Failed runs can never be rewarded or resumed.
    pub fn fail_run(&mut self, id: ReplayRunId) -> Result<(), ReplayError> {
        self.resolve_without_reward(id, ReplayRunStatus::Failed)
    }

    /// Abandons the active run. Entry cost is not refunded.
    pub fn abandon_run(&mut self, id: ReplayRunId) -> Result<(), ReplayError> {
        self.resolve_without_reward(id, ReplayRunStatus::Abandoned)
    }

    fn resolve_without_reward(
        &mut self,
        id: ReplayRunId,
        status: ReplayRunStatus,
    ) -> Result<(), ReplayError> {
        let mut run = self.active_run.take().ok_or(ReplayError::NoActiveRun)?;
        if run.id != id {
            self.active_run = Some(run);
            return Err(ReplayError::RunIdentityMismatch);
        }
        if run.status != ReplayRunStatus::Active {
            self.active_run = Some(run);
            return Err(ReplayError::RunAlreadyResolved);
        }
        run.status = status;
        self.last_run = Some(run);
        Ok(())
    }

    /// Validates persisted counters and run/reward relationships.
    pub fn validate(&self) -> Result<(), ReplayError> {
        if self.next_run_id == 0 {
            return Err(ReplayError::InvalidCounter);
        }
        if self.completed_runs != self.rewarded_runs.len() as u64 {
            return Err(ReplayError::InvalidSavedState);
        }
        if self
            .rewarded_runs
            .iter()
            .any(|id| id.get() >= self.next_run_id)
        {
            return Err(ReplayError::InvalidSavedState);
        }
        match (&self.active_run, &self.last_run) {
            (Some(active), previous) => {
                if active.status != ReplayRunStatus::Active
                    || active.id.get().checked_add(1) != Some(self.next_run_id)
                    || self.rewarded_runs.contains(&active.id)
                    || previous.as_ref().is_some_and(|last| active.id <= last.id)
                {
                    return Err(ReplayError::InvalidSavedState);
                }
            }
            (None, Some(last)) => {
                if last.status == ReplayRunStatus::Active
                    || last.id.get().checked_add(1) != Some(self.next_run_id)
                    || (last.status == ReplayRunStatus::Completed)
                        != self.rewarded_runs.contains(&last.id)
                    || self.rewarded_runs.iter().any(|id| *id > last.id)
                {
                    return Err(ReplayError::InvalidSavedState);
                }
            }
            (None, None)
                if self.next_run_id != 1
                    || self.completed_runs != 0
                    || !self.rewarded_runs.is_empty() =>
            {
                return Err(ReplayError::InvalidSavedState);
            }
            (None, None) => {}
        }
        Ok(())
    }
}

#[must_use]
pub const fn mix_replay_seed(campaign_seed: u64, sequence: u64) -> u64 {
    let mixed = campaign_seed ^ sequence.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    if mixed == 0 {
        0xD1B5_4A32_D192_ED03
    } else {
        mixed
    }
}

/// Failure from preparing or committing an Echo replay completion transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplayTransactionError<E> {
    /// Replay state rejected the completion.
    Replay(ReplayError),
    /// Reward preparation failed; replay state remains unchanged.
    Preparation(E),
}

impl<E: fmt::Display> fmt::Display for ReplayTransactionError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Replay(error) => write!(f, "{error}"),
            Self::Preparation(error) => write!(f, "replay reward preparation failed: {error}"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for ReplayTransactionError<E> {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplayError {
    InvalidCounter,
    InvalidSavedState,
    RunAlreadyActive,
    InvalidEntryCost,
    InvalidEntryMaterial,
    InsufficientEntryMaterial,
    RunIdExhausted,
    NoActiveRun,
    RunIdentityMismatch,
    RunAlreadyResolved,
    CounterExhausted,
    Inventory(InventoryError),
}
impl fmt::Display for ReplayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCounter => f.write_str("replay run counter must be non-zero"),
            Self::InvalidSavedState => f.write_str("saved replay state is inconsistent"),
            Self::RunAlreadyActive => f.write_str("an Echo replay is already active"),
            Self::InvalidEntryCost => f.write_str("replay entry cost must be positive"),
            Self::InvalidEntryMaterial => {
                f.write_str("replay entry material must be a known supply item")
            }
            Self::InsufficientEntryMaterial => {
                f.write_str("not enough Ashen Shards to enter the Echo")
            }
            Self::RunIdExhausted => f.write_str("replay run ID sequence exhausted"),
            Self::NoActiveRun => f.write_str("no Echo replay is active"),
            Self::RunIdentityMismatch => {
                f.write_str("replay run identity does not match the active run")
            }
            Self::RunAlreadyResolved => f.write_str("replay run is already resolved"),
            Self::CounterExhausted => f.write_str("completed replay counter exhausted"),
            Self::Inventory(error) => write!(f, "{error}"),
        }
    }
}
impl std::error::Error for ReplayError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::ItemInstanceId;
    use crate::item::{ItemCatalog, ItemInstance, ItemRarity};

    fn inventory_with_shards(
        catalog: &ItemCatalog,
        quantity: u32,
    ) -> Result<Inventory, ReplayError> {
        if quantity == 0 {
            return Ok(Inventory::default());
        }
        let definition = catalog
            .item(
                &ItemDefinitionId::parse("item.ashen_shard")
                    .map_err(|_| ReplayError::InvalidSavedState)?,
            )
            .ok_or(ReplayError::InvalidSavedState)?;
        let item = ItemInstance::new(
            ItemInstanceId::new(1).map_err(|_| ReplayError::InvalidSavedState)?,
            definition,
            ItemRarity::Normal,
            quantity,
            Vec::new(),
        )
        .map_err(|_| ReplayError::InvalidSavedState)?;
        let mut inventory = Inventory::default();
        inventory
            .add_item(item, catalog)
            .map_err(ReplayError::Inventory)?;
        Ok(inventory)
    }

    #[test]
    fn replay_entry_cost_and_run_id_are_committed_together() -> Result<(), ReplayError> {
        let mut state = ReplayState::default();
        let catalog = ItemCatalog::baseline_phase4();
        let mut inventory = inventory_with_shards(&catalog, 2)?;
        let material = ItemDefinitionId::parse("item.ashen_shard")
            .map_err(|_| ReplayError::InvalidSavedState)?;
        let run = state.start_run(&mut inventory, &material, &catalog, 1, 1234)?;
        assert_eq!(run.id.get(), 1);
        assert_eq!(inventory.quantity_of(&material), 1);
        assert_eq!(
            state.start_run(&mut inventory, &material, &catalog, 1, 1234),
            Err(ReplayError::RunAlreadyActive)
        );
        assert_eq!(inventory.quantity_of(&material), 1);
        Ok(())
    }

    #[test]
    fn completed_run_reward_is_idempotent_and_failure_never_rewards() -> Result<(), ReplayError> {
        let mut state = ReplayState::default();
        let catalog = ItemCatalog::baseline_phase4();
        let mut inventory = inventory_with_shards(&catalog, 2)?;
        let material = ItemDefinitionId::parse("item.ashen_shard")
            .map_err(|_| ReplayError::InvalidSavedState)?;
        let first = state.start_run(&mut inventory, &material, &catalog, 1, 1234)?;
        assert!(state.complete_run(first.id)?);
        assert!(!state.rewarded_runs.is_empty());
        assert!(state.validate().is_ok());
        let second = state.start_run(&mut inventory, &material, &catalog, 1, 1234)?;
        state.fail_run(second.id)?;
        assert!(!state.rewarded_runs.contains(&second.id));
        assert_eq!(state.completed_runs, 1);
        assert!(state.validate().is_ok());
        Ok(())
    }

    #[test]
    fn duplicate_completion_is_a_no_op_and_active_state_round_trips() -> Result<(), ReplayError> {
        let mut state = ReplayState::default();
        let catalog = ItemCatalog::baseline_phase4();
        let mut inventory = inventory_with_shards(&catalog, 1)?;
        let material = ItemDefinitionId::parse("item.ashen_shard")
            .map_err(|_| ReplayError::InvalidSavedState)?;
        let run = state.start_run(&mut inventory, &material, &catalog, 1, 777)?;
        let encoded = ron::ser::to_string(&state).map_err(|_| ReplayError::InvalidSavedState)?;
        let restored: ReplayState =
            ron::from_str(&encoded).map_err(|_| ReplayError::InvalidSavedState)?;
        assert_eq!(restored, state);
        assert!(state.complete_run(run.id)?);
        assert!(!state.complete_run(run.id)?);
        assert_eq!(state.completed_runs, 1);
        Ok(())
    }

    #[test]
    fn replay_validation_rejects_non_monotonic_last_run_and_reward_history()
    -> Result<(), ReplayError> {
        let mut state = ReplayState::default();
        let catalog = ItemCatalog::baseline_phase4();
        let mut inventory = inventory_with_shards(&catalog, 2)?;
        let material = ItemDefinitionId::parse("item.ashen_shard")
            .map_err(|_| ReplayError::InvalidSavedState)?;
        let first = state.start_run(&mut inventory, &material, &catalog, 1, 1)?;
        state.complete_run(first.id)?;
        let second = state.start_run(&mut inventory, &material, &catalog, 1, 1)?;
        state.fail_run(second.id)?;
        assert!(state.validate().is_ok());

        let mut corrupt = state.clone();
        corrupt.last_run = Some(ReplayRun {
            id: first.id,
            seed: first.seed,
            status: ReplayRunStatus::Failed,
        });
        assert_eq!(corrupt.validate(), Err(ReplayError::InvalidSavedState));

        let mut corrupt = state.clone();
        corrupt.next_run_id = corrupt.next_run_id.saturating_add(1);
        assert_eq!(corrupt.validate(), Err(ReplayError::InvalidSavedState));
        Ok(())
    }

    #[test]
    fn failed_reward_preparation_does_not_complete_or_claim_run() -> Result<(), ReplayError> {
        let mut state = ReplayState::default();
        let catalog = ItemCatalog::baseline_phase4();
        let mut inventory = inventory_with_shards(&catalog, 1)?;
        let material = ItemDefinitionId::parse("item.ashen_shard")
            .map_err(|_| ReplayError::InvalidSavedState)?;
        let run = state.start_run(&mut inventory, &material, &catalog, 1, 321)?;
        let before = state.clone();
        let result = state.complete_run_transactionally(run.id, || -> Result<(), &'static str> {
            Err("synthetic loot generation failure")
        });
        assert_eq!(
            result,
            Err(ReplayTransactionError::Preparation(
                "synthetic loot generation failure"
            ))
        );
        assert_eq!(state, before);
        assert!(state.active_run.is_some());
        assert!(!state.rewarded_runs.contains(&run.id));
        Ok(())
    }

    #[test]
    fn successful_reward_preparation_and_completion_commit_together() -> Result<(), ReplayError> {
        let mut state = ReplayState::default();
        let catalog = ItemCatalog::baseline_phase4();
        let mut inventory = inventory_with_shards(&catalog, 1)?;
        let material = ItemDefinitionId::parse("item.ashen_shard")
            .map_err(|_| ReplayError::InvalidSavedState)?;
        let run = state.start_run(&mut inventory, &material, &catalog, 1, 654)?;
        let (granted, staged_reward) = state
            .complete_run_transactionally(run.id, || Ok::<_, &'static str>("staged loot"))
            .map_err(|_| ReplayError::InvalidSavedState)?;
        assert!(granted);
        assert_eq!(staged_reward, Some("staged loot"));
        assert!(state.rewarded_runs.contains(&run.id));
        assert_eq!(state.completed_runs, 1);
        assert!(state.validate().is_ok());
        Ok(())
    }

    #[test]
    fn failed_entry_does_not_advance_sequence_or_consume_inventory() -> Result<(), ReplayError> {
        let mut state = ReplayState::default();
        let catalog = ItemCatalog::baseline_phase4();
        let mut inventory = inventory_with_shards(&catalog, 0)?;
        let before = inventory.clone();
        let material = ItemDefinitionId::parse("item.ashen_shard")
            .map_err(|_| ReplayError::InvalidSavedState)?;
        assert_eq!(
            state.start_run(&mut inventory, &material, &catalog, 1, 99),
            Err(ReplayError::InsufficientEntryMaterial)
        );
        assert_eq!(inventory, before);
        assert_eq!(state.next_run_id, 1);
        Ok(())
    }
}
