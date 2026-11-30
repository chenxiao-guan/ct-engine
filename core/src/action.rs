use serde::{Deserialize, Serialize};

use crate::types::{DECK_SIZE, MAX_BENCH, MAX_SLOTS, PRIZE_COUNT};

pub const MAX_ATTACKS: usize = 4; // 0..3 = Pokémon attacks, 3 = TM Tool attack
pub const MAX_ENERGY_SELECT: usize = 20;
pub const MAX_MULLIGAN_DRAW_SELECT: usize = 16; // 0..=15

pub const A_END_OR_DONE: usize = 0;
pub const A_ATTACK: usize = 1;
pub const A_RETREAT: usize = A_ATTACK + MAX_ATTACKS; // 4..12
pub const A_SELECT_BENCH: usize = A_RETREAT + MAX_BENCH; // 12..20
pub const A_SELECT_PRIZE: usize = A_SELECT_BENCH + MAX_BENCH; // 20..26
pub const A_SELECT_ENERGY: usize = A_SELECT_PRIZE + PRIZE_COUNT; // 26..46
pub const A_SELECT_NUMBER: usize = A_SELECT_ENERGY + MAX_ENERGY_SELECT; // 46..62
pub const A_SELECT_HAND: usize = A_SELECT_NUMBER + MAX_MULLIGAN_DRAW_SELECT; // 62..122
pub const A_PLAY_HAND_ON_SLOT: usize = A_SELECT_HAND + DECK_SIZE; // 122..662
pub const A_USE_ABILITY: usize = A_PLAY_HAND_ON_SLOT + DECK_SIZE * MAX_SLOTS; // 662..671
pub const A_USE_STADIUM: usize = A_USE_ABILITY + MAX_SLOTS; // 671
pub const A_SELECT_SLOT: usize = A_USE_STADIUM + 1; // 672..681
pub const A_SELECT_DECK: usize = A_SELECT_SLOT + MAX_SLOTS; // 681..741
pub const A_SELECT_DISCARD: usize = A_SELECT_DECK + DECK_SIZE; // 741..801
pub const N_ACTIONS: usize = A_SELECT_DISCARD + DECK_SIZE; // 801

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Action {
    /// End turn during PlayerTurn, or confirm done / fail-to-find during optional PendingSteps.
    EndOrDone,
    /// Use attack `idx` (0..3) of Active Pokémon.
    Attack(u8),
    /// Retreat Active Pokémon to bench slot `bench_idx` (0..8).
    RetreatToBench(u8),
    /// Select bench slot `bench_idx` (0..8) for PromoteActive, DiscardBenchToLimit, or GustSwitch.
    SelectBench(u8),
    /// Select prize slot `prize_idx` (0..6) for ChoosePrizes.
    SelectPrize(u8),
    /// Select attached energy index `energy_idx` (0..20) on Active for DiscardRetreatEnergy.
    SelectActiveEnergy(u8),
    /// Select count `n` (0..16) for SetupMulliganDraw.
    SelectNumber(u8),
    /// Select hand index `hand_idx` (0..60):
    /// - SetupChooseActive / SetupChooseBench / DiscardHand / ChooseHandCard
    /// - PlayerTurn: play Basic Pokémon to bench, or play Trainer (Item/Supporter/Stadium)
    SelectHand(u8),
    /// Play hand index `hand_idx` (0..60) onto board `slot_idx` (0 = Active, 1..=8 = Bench):
    /// - Attach Basic Energy from hand
    /// - Attach Pokémon Tool from hand
    /// - Evolve a Pokémon in that slot
    PlayHandOnSlot { hand_idx: u8, slot_idx: u8 },
    /// Activate an Ability on own Pokémon at `slot_idx` (0 = Active, 1..=8 = Bench).
    UseAbility(u8),
    /// Activate the once-per-turn effect of the Stadium in play.
    UseStadium,
    /// Select a board slot `slot_idx` (0 = Active, 1..=8 = Bench) for targeted PendingSteps.
    SelectSlot(u8),
    /// Select a card at `deck_idx` (0..60) during SearchDeck or LookTopDeckPick.
    SelectDeck(u8),
    /// Select a card at `discard_idx` (0..60) during SearchDiscard.
    SelectDiscard(u8),
}

impl Action {
    #[inline]
    pub const fn encode(self) -> usize {
        match self {
            Action::EndOrDone => A_END_OR_DONE,
            Action::Attack(i) => A_ATTACK + i as usize,
            Action::RetreatToBench(b) => A_RETREAT + b as usize,
            Action::SelectBench(b) => A_SELECT_BENCH + b as usize,
            Action::SelectPrize(p) => A_SELECT_PRIZE + p as usize,
            Action::SelectActiveEnergy(e) => A_SELECT_ENERGY + e as usize,
            Action::SelectNumber(n) => A_SELECT_NUMBER + n as usize,
            Action::SelectHand(h) => A_SELECT_HAND + h as usize,
            Action::PlayHandOnSlot { hand_idx, slot_idx } => {
                A_PLAY_HAND_ON_SLOT + (hand_idx as usize) * MAX_SLOTS + (slot_idx as usize)
            }
            Action::UseAbility(s) => A_USE_ABILITY + s as usize,
            Action::UseStadium => A_USE_STADIUM,
            Action::SelectSlot(s) => A_SELECT_SLOT + s as usize,
            Action::SelectDeck(d) => A_SELECT_DECK + d as usize,
            Action::SelectDiscard(d) => A_SELECT_DISCARD + d as usize,
        }
    }

    #[inline]
    pub const fn decode(idx: usize) -> Option<Self> {
        if idx == A_END_OR_DONE {
            Some(Action::EndOrDone)
        } else if idx < A_RETREAT {
            Some(Action::Attack((idx - A_ATTACK) as u8))
        } else if idx < A_SELECT_BENCH {
            Some(Action::RetreatToBench((idx - A_RETREAT) as u8))
        } else if idx < A_SELECT_PRIZE {
            Some(Action::SelectBench((idx - A_SELECT_BENCH) as u8))
        } else if idx < A_SELECT_ENERGY {
            Some(Action::SelectPrize((idx - A_SELECT_PRIZE) as u8))
        } else if idx < A_SELECT_NUMBER {
            Some(Action::SelectActiveEnergy((idx - A_SELECT_ENERGY) as u8))
        } else if idx < A_SELECT_HAND {
            Some(Action::SelectNumber((idx - A_SELECT_NUMBER) as u8))
        } else if idx < A_PLAY_HAND_ON_SLOT {
            Some(Action::SelectHand((idx - A_SELECT_HAND) as u8))
        } else if idx < A_USE_ABILITY {
            let k = idx - A_PLAY_HAND_ON_SLOT;
            Some(Action::PlayHandOnSlot {
                hand_idx: (k / MAX_SLOTS) as u8,
                slot_idx: (k % MAX_SLOTS) as u8,
            })
        } else if idx < A_USE_STADIUM {
            Some(Action::UseAbility((idx - A_USE_ABILITY) as u8))
        } else if idx == A_USE_STADIUM {
            Some(Action::UseStadium)
        } else if idx < A_SELECT_DECK {
            Some(Action::SelectSlot((idx - A_SELECT_SLOT) as u8))
        } else if idx < A_SELECT_DISCARD {
            Some(Action::SelectDeck((idx - A_SELECT_DECK) as u8))
        } else if idx < N_ACTIONS {
            Some(Action::SelectDiscard((idx - A_SELECT_DISCARD) as u8))
        } else {
            None
        }
    }
}
