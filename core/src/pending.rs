use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::types::{CardDefId, CardInstId, CardStack, PlayerId};

/// Explicit, pure-data continuation steps (zero closures, 100% Clone & Serialize).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PendingStep {
    SetupChooseActive {
        player: PlayerId,
    },
    SetupChooseBench {
        player: PlayerId,
    },
    SetupMulliganDraw {
        player: PlayerId,
        max_draw: u8,
    },
    /// Player must discard `remaining` cards from hand (one per step).
    DiscardHand {
        player: PlayerId,
        remaining: u8,
    },
    /// Automatic step: draw `count` cards for `player` (no deck-out loss on effect draw).
    DrawCards {
        player: PlayerId,
        count: u8,
    },
    /// Player must discard `remaining` attached energies from Active to pay retreat cost,
    /// then swap Active with `bench_idx`.
    DiscardRetreatEnergy {
        player: PlayerId,
        bench_idx: u8,
        remaining: u8,
    },
    /// Forced bench shrink when `bench_limit` drops (e.g. Area Zero / Probe 5 leaves play).
    DiscardBenchToLimit {
        player: PlayerId,
        target_limit: u8,
    },
    /// Player chooses `remaining` face-down/face-up prize slots to add to hand.
    ChoosePrizes {
        player: PlayerId,
        remaining: u8,
    },
    /// Player must promote a Benched Pokémon to Active.
    PromoteActive {
        player: PlayerId,
    },
    /// Automatic step: run SBA check_state loop.
    RunCheckState,
    /// Automatic step: execute BetweenTurns checkup and advance to next turn.
    FinishEndTurn,
}

impl PendingStep {
    #[inline]
    pub const fn is_automatic(self) -> bool {
        matches!(
            self,
            PendingStep::DrawCards { .. }
                | PendingStep::RunCheckState
                | PendingStep::FinishEndTurn
        )
    }

    #[inline]
    pub const fn acting_player(self) -> Option<PlayerId> {
        match self {
            PendingStep::SetupChooseActive { player }
            | PendingStep::SetupChooseBench { player }
            | PendingStep::SetupMulliganDraw { player, .. }
            | PendingStep::DiscardHand { player, .. }
            | PendingStep::DiscardRetreatEnergy { player, .. }
            | PendingStep::DiscardBenchToLimit { player, .. }
            | PendingStep::ChoosePrizes { player, .. }
            | PendingStep::PromoteActive { player } => Some(player),
            PendingStep::DrawCards { .. }
            | PendingStep::RunCheckState
            | PendingStep::FinishEndTurn => None,
        }
    }
}

pub const MAX_PENDING: usize = 16;

#[derive(Clone, Copy, Debug)]
pub struct PendingStack {
    items: [PendingStep; MAX_PENDING],
    len: u8,
}

impl PartialEq for PendingStack {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}
impl Eq for PendingStack {}

impl Default for PendingStack {
    fn default() -> Self {
        Self::new()
    }
}

impl PendingStack {
    pub const fn new() -> Self {
        Self {
            items: [PendingStep::RunCheckState; MAX_PENDING],
            len: 0,
        }
    }

    #[inline]
    pub const fn len(&self) -> usize {
        self.len as usize
    }

    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    #[inline]
    pub fn top(&self) -> Option<PendingStep> {
        if self.len == 0 {
            None
        } else {
            Some(self.items[(self.len - 1) as usize])
        }
    }

    #[inline]
    pub fn top_mut(&mut self) -> Option<&mut PendingStep> {
        if self.len == 0 {
            None
        } else {
            Some(&mut self.items[(self.len - 1) as usize])
        }
    }

    #[inline]
    pub fn push(&mut self, step: PendingStep) -> bool {
        let l = self.len as usize;
        if l >= MAX_PENDING {
            return false;
        }
        self.items[l] = step;
        self.len += 1;
        true
    }

    #[inline]
    pub fn pop(&mut self) -> Option<PendingStep> {
        if self.len == 0 {
            return None;
        }
        self.len -= 1;
        Some(self.items[self.len as usize])
    }

    #[inline]
    pub fn as_slice(&self) -> &[PendingStep] {
        &self.items[..self.len as usize]
    }

    #[inline]
    pub fn clear(&mut self) {
        self.len = 0;
    }
}

impl Serialize for PendingStack {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.as_slice().serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for PendingStack {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let v = Vec::<PendingStep>::deserialize(deserializer)?;
        if v.len() > MAX_PENDING {
            return Err(serde::de::Error::custom("PendingStack capacity exceeded"));
        }
        let mut stack = PendingStack::new();
        for s in v {
            stack.push(s);
        }
        Ok(stack)
    }
}

/// Shared scratchpad carrying selections across chained PendingSteps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepCtx {
    pub source_card: Option<CardDefId>,
    pub selected: CardStack<16>,
    pub last_count: u8,
}

impl StepCtx {
    pub fn reset(&mut self) {
        self.source_card = None;
        self.selected.clear();
        self.last_count = 0;
    }

    pub fn push_selected(&mut self, id: CardInstId) {
        self.selected.push(id);
    }
}
