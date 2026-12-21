use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::knowledge::{EventLog, PlayerKnowledge};
use crate::pending::{PendingStack, StepCtx};
use crate::rng::Rng;
use crate::types::{
    CardDefId, CardInstId, CardStack, DEFAULT_BENCH_LIMIT, MAX_BENCH, NUM_PLAYERS, PRIZE_COUNT,
    PlayerId, SpecialConditions, TOTAL_CARDS,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardInst {
    pub def_id: CardDefId,
    pub owner: PlayerId,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrizeSlot {
    pub card: Option<CardInstId>,
    pub face_up: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Expiry {
    EndOfTurn { player: PlayerId, turns_remaining: u8 },
    WhileActive,
    UntilLeaveActiveOrEvolve { player: PlayerId, turns_remaining: u8 },
    WhileInPlay,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModifierKind {
    DamageReductionNextTurn(u16),
    PreventAttackDamageNextTurn,
    /// During the opponent's next turn, prevent attack damage at or below this amount.
    PreventAttackDamageAtMostNextTurn(u16),
    /// Player cannot attack during the opponent's next turn.
    CannotAttackNextTurn,
    /// Player's Pokémon with at most this many Energy cannot attack next turn.
    CannotAttackWithEnergyAtMostNextTurn(u8),
    /// Attacks used by this Pokémon cost this many more Colorless next turn.
    AttackCostSurchargeNextTurn(u8),
    /// This Pokémon's Retreat Cost is higher next turn.
    RetreatCostBonusNextTurn(u8),
    /// Prevent attack damage to your Future Pokémon from Pokémon ex next turn.
    PreventFutureDamageFromExNextTurn,
    /// Take this many extra Prize cards if this Pokémon is KO'd next turn.
    PrizeBonusNextTurn(u8),
    /// At the end of this Pokémon's owner's next turn, it is Knocked Out.
    DelayedKoNextTurn,
    /// At the end of this Pokémon's owner's next turn, place N counters on it.
    DelayedCountersNextTurn(u8),
    /// When damaged by an attack next turn, reflect the damage onto the attacker.
    ReflectDamageNextTurn,
    /// This Pokémon's Weakness is Colorless until the end of the attacker's next turn.
    WeaknessToColorlessNextTurn,
    /// Override the base damage of one of this Pokémon's attacks.
    AttackBaseDamageOverride { attack_idx: u8, amount: u16 },
    /// Attaching an Energy from hand to this Pokémon ends the turn.
    EnergyAttachEndsTurnNextTurn,
    /// This Pokémon cannot use the given attack during the next turn.
    AttackLockedNextTurn { attack_idx: u8 },
    AttackDamageBonus(i16),
    /// Attacks by this player's Pokémon do this much more damage to the
    /// opponent's Active ex/V Pokémon this turn (Kieran).
    AttackDamageBonusVsEx(i16),
    /// Cutiefly Fly Around: when this Pokémon would be damaged by an attack
    /// this turn, flip a coin and prevent the damage on heads.
    CoinFlipPreventDamageNextTurn,
    /// Lunala GX Moongeist Beam: this Pokémon cannot be healed this turn.
    CannotBeHealed,
    /// Dragonair Dragon's Wish: this player may attach any number of Energy
    /// cards from hand during their next turn.
    UnlimitedEnergyAttachments,
    CannotRetreat,
    CannotAttack,
    CannotPlayItems,
    CannotPlaySupporters,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimedModifier {
    pub kind: ModifierKind,
    pub expiry: Expiry,
    pub source_card: CardDefId,
}

impl Default for TimedModifier {
    fn default() -> Self {
        Self {
            kind: ModifierKind::CannotRetreat,
            expiry: Expiry::WhileActive,
            source_card: 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ModList<const N: usize> {
    items: [TimedModifier; N],
    len: u8,
}

impl<const N: usize> PartialEq for ModList<N> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}
impl<const N: usize> Eq for ModList<N> {}

impl<const N: usize> Default for ModList<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> ModList<N> {
    pub const fn new() -> Self {
        Self {
            items: [TimedModifier {
                kind: ModifierKind::CannotRetreat,
                expiry: Expiry::WhileActive,
                source_card: 0,
            }; N],
            len: 0,
        }
    }

    #[inline]
    pub fn as_slice(&self) -> &[TimedModifier] {
        &self.items[..self.len as usize]
    }

    #[inline]
    pub fn push(&mut self, m: TimedModifier) -> bool {
        let l = self.len as usize;
        if l >= N {
            return false;
        }
        self.items[l] = m;
        self.len += 1;
        true
    }

    pub fn retain<F: FnMut(&mut TimedModifier) -> bool>(&mut self, mut f: F) {
        let mut write = 0usize;
        let l = self.len as usize;
        for read in 0..l {
            if f(&mut self.items[read]) {
                self.items[write] = self.items[read];
                write += 1;
            }
        }
        self.len = write as u8;
    }

    #[inline]
    pub fn clear(&mut self) {
        self.len = 0;
    }

    pub fn tick_end_of_turn(&mut self, ending_player: PlayerId) {
        self.retain(|m| match &mut m.expiry {
            Expiry::EndOfTurn {
                player,
                turns_remaining,
            }
            | Expiry::UntilLeaveActiveOrEvolve {
                player,
                turns_remaining,
            } => {
                if *player == ending_player {
                    if *turns_remaining <= 1 {
                        return false;
                    }
                    *turns_remaining -= 1;
                }
                true
            }
            Expiry::WhileActive | Expiry::WhileInPlay => true,
        });
    }
}

impl<const N: usize> Serialize for ModList<N> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.as_slice().serialize(serializer)
    }
}

impl<'de, const N: usize> Deserialize<'de> for ModList<N> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let v = Vec::<TimedModifier>::deserialize(deserializer)?;
        if v.len() > N {
            return Err(serde::de::Error::custom("ModList capacity exceeded"));
        }
        let mut list = ModList::new();
        for m in v {
            list.push(m);
        }
        Ok(list)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PokemonSlot {
    pub pokemon_stack: CardStack<8>,
    pub energies: CardStack<60>,
    pub tools: CardStack<4>,
    pub damage: u16,
    pub conditions: SpecialConditions,
    pub poison_damage: u16,
    pub burn_damage: u16,
    pub played_turn: u16,
    pub ability_used_turn: u16,
    /// Turn on which this Pokémon was last healed (Miltank / Maractus conditions).
    #[serde(default)]
    pub healed_turn: u16,
    /// Turn on which this Pokémon last moved from the Bench to the Active Spot.
    #[serde(default)]
    pub moved_to_active_turn: u16,
    /// Last attack index used by this Pokémon (`0xFF` = none).
    #[serde(default)]
    pub last_attack: u8,
    /// Turn of that last attack.
    #[serde(default)]
    pub last_attack_turn: u16,
    pub modifiers: ModList<12>,
}

impl Default for PokemonSlot {
    fn default() -> Self {
        Self::empty()
    }
}

impl PokemonSlot {
    pub const fn empty() -> Self {
        Self {
            pokemon_stack: CardStack::new(),
            energies: CardStack::new(),
            tools: CardStack::new(),
            damage: 0,
            conditions: SpecialConditions(0),
            poison_damage: 10,
            burn_damage: 20,
            played_turn: 0,
            ability_used_turn: 0,
            healed_turn: 0,
            moved_to_active_turn: 0,
            last_attack: 0xFF,
            last_attack_turn: 0,
            modifiers: ModList::new(),
        }
    }

    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.pokemon_stack.is_empty()
    }

    #[inline]
    pub fn top_card(&self) -> Option<CardInstId> {
        self.pokemon_stack.top()
    }

    /// Invoked when a Pokémon leaves Active (retreat/switch) or evolves/devolves.
    pub fn clear_on_leave_active_or_evolve(&mut self) {
        self.conditions.clear();
        self.poison_damage = 10;
        self.burn_damage = 20;
        // "Healed this turn" is a property of the Pokémon that was healed; it
        // must not carry over to an evolution or a replacement.
        self.healed_turn = 0;
        self.modifiers.retain(|m| {
            !matches!(
                m.expiry,
                Expiry::WhileActive | Expiry::UntilLeaveActiveOrEvolve { .. }
            )
        });
    }

    pub fn reset_empty(&mut self) {
        *self = Self::empty();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerState {
    pub deck: CardStack<60>,
    pub hand: CardStack<60>,
    pub discard: CardStack<60>,
    pub lost_zone: CardStack<60>,
    pub prizes: [PrizeSlot; PRIZE_COUNT],
    pub active: PokemonSlot,
    pub bench: [PokemonSlot; MAX_BENCH],
    pub bench_limit: u8,
    pub playing_trainer: Option<CardInstId>,
    pub energy_attached_turn: u16,
    pub supporter_played_turn: u16,
    pub retreated_turn: u16,
    pub stadium_played_turn: u16,
    pub stadium_used_turn: u16,
    pub last_ko_turn: u16,
    pub once_per_turn_flags: u16,
    pub mulligans: u8,
    pub modifiers: ModList<16>,
    #[serde(default)]
    pub knowledge: PlayerKnowledge,
    /// Turn on which this player last revealed the opponent's hand (`u16::MAX` = never).
    #[serde(default = "default_never_turn")]
    pub revealed_opp_hand_turn: u16,
    /// Opponent Prize slot index last revealed (`0xFF` = none).
    #[serde(default = "default_revealed_prize")]
    pub revealed_opp_prize: u8,
    /// Turn of that Prize reveal (`u16::MAX` = never).
    #[serde(default = "default_never_turn")]
    pub revealed_opp_prize_turn: u16,
    /// Own face-down Prize cards this player has legally looked at (per slot).
    /// Observation only exposes a slot while it still holds the same card.
    #[serde(default)]
    pub own_prizes_seen: [Option<CardDefId>; PRIZE_COUNT],
    /// True once this player has used their one GX attack for the game.
    #[serde(default)]
    pub gx_used: bool,
}

impl Default for PlayerState {
    fn default() -> Self {
        Self::new()
    }
}

const fn default_revealed_prize() -> u8 {
    0xFF
}

const fn default_never_turn() -> u16 {
    u16::MAX
}

impl PlayerState {
    pub const fn new() -> Self {
        Self {
            deck: CardStack::new(),
            hand: CardStack::new(),
            discard: CardStack::new(),
            lost_zone: CardStack::new(),
            prizes: [PrizeSlot {
                card: None,
                face_up: false,
            }; PRIZE_COUNT],
            active: PokemonSlot::empty(),
            bench: [PokemonSlot::empty(); MAX_BENCH],
            bench_limit: DEFAULT_BENCH_LIMIT,
            playing_trainer: None,
            energy_attached_turn: 0,
            supporter_played_turn: 0,
            retreated_turn: 0,
            stadium_played_turn: 0,
            stadium_used_turn: 0,
            last_ko_turn: 0,
            once_per_turn_flags: 0,
            mulligans: 0,
            modifiers: ModList::new(),
            knowledge: PlayerKnowledge::new(),
            revealed_opp_hand_turn: u16::MAX,
            revealed_opp_prize: 0xFF,
            revealed_opp_prize_turn: u16::MAX,
            own_prizes_seen: [None; PRIZE_COUNT],
            gx_used: false,
        }
    }

    #[inline]
    pub fn bench_count(&self) -> usize {
        self.bench.iter().filter(|s| !s.is_empty()).count()
    }

    #[inline]
    pub fn first_empty_bench(&self) -> Option<usize> {
        if self.bench_count() >= (self.bench_limit as usize).min(MAX_BENCH) {
            return None;
        }
        for i in 0..MAX_BENCH {
            if self.bench[i].is_empty() {
                return Some(i);
            }
        }
        None
    }

    #[inline]
    pub fn prizes_left(&self) -> usize {
        self.prizes.iter().filter(|p| p.card.is_some()).count()
    }

    #[inline]
    pub fn has_any_pokemon_in_play(&self) -> bool {
        !self.active.is_empty() || self.bench_count() > 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GamePhase {
    Setup,
    PlayerTurn,
    Attack,
    BetweenTurns,
    Finished,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameOutcome {
    Winner(PlayerId),
    Draw,
    SuddenDeathNeeded,
}

mod cards_array_serde {
    use super::*;

    pub fn serialize<S: Serializer>(
        cards: &[CardInst; TOTAL_CARDS],
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        cards.as_slice().serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<[CardInst; TOTAL_CARDS], D::Error> {
        let v = Vec::<CardInst>::deserialize(deserializer)?;
        if v.len() != TOTAL_CARDS {
            return Err(serde::de::Error::custom("expected 120 CardInst entries"));
        }
        let mut arr = [CardInst::default(); TOTAL_CARDS];
        arr.copy_from_slice(&v);
        Ok(arr)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameState {
    #[serde(with = "cards_array_serde")]
    pub cards: [CardInst; TOTAL_CARDS],
    pub players: [PlayerState; NUM_PLAYERS],
    pub stadium: Option<(PlayerId, CardInstId)>,
    pub phase: GamePhase,
    pub turn: u16,
    pub active_player: PlayerId,
    pub first_player: PlayerId,
    pub winner: Option<GameOutcome>,
    pub rng: Rng,
    pub pending: PendingStack,
    pub step_ctx: StepCtx,
    pub ability_lock_counter: u32,
    #[serde(default)]
    pub event_log: EventLog,
    /// Player who declared the attack currently resolving (KO prize context).
    #[serde(default)]
    pub last_attacker: Option<PlayerId>,
    /// One-shot Prize delta queued by an `on_before_ko` trigger.
    #[serde(default)]
    pub pending_prize_bonus: i8,
    /// Festival Lead: the first attack KO'd the opponent; grant a second attack.
    #[serde(default)]
    pub extra_attack_pending: bool,
}
