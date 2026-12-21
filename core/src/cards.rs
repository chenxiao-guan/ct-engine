use std::sync::OnceLock;

use crate::state::GameState;
use crate::types::{
    CardDefId, CardFlags, CardKind, EnergyType, EventMask, PlayerId, SlotRef, Stage, TrainerKind,
    ZoneMask,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttackExtra {
    None,
    ApplyCondition(u8),
    CoinFlipCondition(u8),
    /// Flip a coin. If heads, add `bonus` damage.
    CoinFlipBonusDamage(u16),
    /// Flip a coin. If tails, this attack does nothing.
    CoinFlipOrNothing,
    /// Flip `flips` coins. Deal `per_heads` damage for each heads (replaces base damage).
    MultiCoinDamage { flips: u8, per_heads: u16 },
    /// Flip a coin until you get tails. Deal `per_heads` damage for each heads.
    FlipUntilTailsDamage(u16),
    /// This Pokémon also does `amount` damage to itself.
    SelfRecoil(u16),
    /// Heal `amount` damage from this Pokémon.
    HealSelf(u16),
    /// Draw `count` cards.
    DrawCards(u8),
    /// Discard `count` attached energies from this Pokémon.
    DiscardSelfEnergy(u8),
    /// Deal `bench_dmg` via PutDamage (blocked by Tera bench shield) to opponent's first bench slot.
    SnipeBenchDamage(u16),
    /// Place `counters` damage counters (10 HP each) via PutCounters (bypasses Tera shield) on opponent's first bench slot.
    SnipeBenchCounters(u16),
    /// Apply DamageReductionNextTurn(amount) on self until end of opponent's next turn or leaving Active / evolving.
    SelfDamageReductionNextTurn(u16),
    /// Defending Pokémon cannot retreat during opponent's next turn.
    CannotRetreatNextTurn,
    /// This Pokémon cannot attack during your next turn.
    CannotAttackNextTurn,
    /// Add `per_energy` for each Energy attached to this Pokémon.
    BonusPerSelfEnergy(u16),
    /// Add `per_energy` for each Energy attached to both Active Pokémon.
    BonusPerBothEnergy(u16),
    /// Add `per_bench` for each of your Benched Pokémon.
    BonusPerOwnBench(u16),
    /// Add `per_bench` for each of opponent's Benched Pokémon.
    BonusPerOppBench(u16),
    /// Add `per_counter` for each damage counter on this Pokémon.
    BonusPerSelfDamageCounter(u16),
    /// Add `per_counter` for each damage counter on opponent's Active Pokémon.
    BonusPerOppDamageCounter(u16),
    /// Add `per_prize` for each Prize card opponent has taken.
    BonusPerOppPrizeTaken(u16),
    /// Discard top `count` cards of opponent's deck.
    MillOpponentDeck(u8),
    /// Switch this Pokémon with 1 of your Benched Pokémon after attacking.
    SwitchSelfAfterAttack,
}

#[derive(Clone, Copy, Debug)]
pub struct AttackDef {
    pub name: &'static str,
    pub cost: &'static [EnergyType],
    pub damage: u16,
    /// True for a GX attack (Sun & Moon era): each player may use only one
    /// GX attack per game.
    pub is_gx: bool,
    pub extra: AttackExtra,
}

#[derive(Clone, Copy, Debug)]
pub struct CardDef {
    pub id: CardDefId,
    pub name_id: u16,
    pub name: &'static str,
    pub kind: CardKind,
    pub trainer_kind: Option<TrainerKind>,
    pub stage: Stage,
    pub evolves_from: Option<u16>,
    pub energy_type: EnergyType,
    pub hp: u16,
    pub weakness: Option<EnergyType>,
    pub resistance: Option<(EnergyType, u16)>,
    pub retreat_cost: u8,
    pub prize_value: u8,
    pub flags: CardFlags,
    pub attacks: &'static [AttackDef],
    pub listens: EventMask,
    pub zones: ZoneMask,
    pub script: u16,
}

/// Pure-data attack-cost adjustment produced by `ScriptHooks::query_attack_cost`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttackCostModifier {
    None,
    /// Waive up to `n` Energy requirements of any type.
    DiscountAny(u8),
    /// Remove up to `n` Colorless requirements.
    DiscountColorless(u8),
    /// Add `n` Colorless requirements.
    SurchargeColorless(u8),
    /// Replace the printed cost entirely.
    Override(&'static [EnergyType]),
}

/// Static function-pointer hooks registered by card-set crates (e.g. `ct-sets`).
/// Never stored in `GameState`: zero heap allocation, zero closures in state.
#[derive(Clone, Copy)]
pub struct ScriptHooks {
    pub can_play_trainer: fn(&GameState, PlayerId, CardDefId) -> bool,
    pub play_trainer: fn(&mut GameState, PlayerId, CardDefId),
    pub can_use_ability: fn(&GameState, PlayerId, SlotRef, CardDefId) -> bool,
    pub use_ability: fn(&mut GameState, PlayerId, SlotRef, CardDefId),
    pub on_evolve: fn(&mut GameState, PlayerId, SlotRef, CardDefId),
    pub on_bench: fn(&mut GameState, PlayerId, SlotRef, CardDefId),
    pub can_use_stadium: fn(&GameState, PlayerId, CardDefId) -> bool,
    pub use_stadium: fn(&mut GameState, PlayerId, CardDefId),
    /// Returns `true` if the script fully handled the attack (damage + extra effects).
    pub execute_attack: fn(&mut GameState, PlayerId, CardDefId, usize) -> bool,
    pub query_max_hp: fn(&GameState, PlayerId, SlotRef, u16) -> u16,
    pub query_bench_limit: fn(&GameState, PlayerId, u8) -> u8,
    pub query_retreat_cost: fn(&GameState, PlayerId, u8) -> u8,
    /// Adjust the cost of a specific attack (def id + attack index) for `player`.
    pub query_attack_cost: fn(&GameState, PlayerId, CardDefId, usize) -> AttackCostModifier,
    /// Global "can't play Item cards" lock (e.g. Tyranitar in the opponent's Active).
    pub query_cannot_play_items: fn(&GameState, PlayerId) -> bool,
    /// Extra evolution permission (same-turn / first-turn / stadium rules).
    pub query_can_evolve: fn(&GameState, PlayerId, SlotRef, CardDefId) -> bool,
    /// Per-attack legality (attack locks, energy thresholds).
    pub query_can_use_attack:
        fn(&GameState, PlayerId, SlotRef, CardDefId, usize) -> bool,
    /// Special-condition immunity by Ability.
    pub query_condition_immune: fn(&GameState, PlayerId, SlotRef, u8) -> bool,
    /// Global bench-placement trigger (any player, any source).
    pub on_bench_placed: fn(&mut GameState, PlayerId, SlotRef, CardDefId),
    /// Active <-> Bench switch trigger.
    pub on_switch: fn(&mut GameState, PlayerId, SlotRef, SlotRef),
    /// Effective Weakness for a slot (`None` = no Weakness).
    pub query_weakness:
        fn(&GameState, PlayerId, SlotRef, Option<EnergyType>) -> Option<EnergyType>,
    /// Prevent damage counters from being placed on a slot (Battle Cage etc.).
    pub query_prevent_counter_placement: fn(&GameState, PlayerId, SlotRef) -> bool,
    /// ACE SPEC cards cannot be played (Genesect).
    pub query_cannot_play_ace_spec: fn(&GameState, PlayerId) -> bool,
    /// Final incoming-damage adjustment that may use the RNG (coin-flip shields).
    pub on_incoming_damage_final: fn(&mut GameState, PlayerId, PlayerId, SlotRef, u16) -> u16,
    /// Second type for dual-type attackers (Scovillain ex).
    pub query_attack_extra_type:
        fn(&GameState, PlayerId, SlotRef) -> Option<EnergyType>,
    /// Pokémon cannot be returned to hand (Milotic).
    pub query_cannot_return_pokemon_to_hand: fn(&GameState, PlayerId, SlotRef) -> bool,
    /// Attack effects are prevented on this Pokémon (Charmeleon).
    pub query_prevent_attack_effects: fn(&GameState, PlayerId, SlotRef) -> bool,
    /// This Pokémon may use its previous evolutions' attacks (Relicanth).
    pub query_use_previous_attacks: fn(&GameState, PlayerId, SlotRef) -> bool,
    /// Deck discards are prevented for this player (Patrol Cap).
    pub query_prevent_deck_discard: fn(&GameState, PlayerId) -> bool,
    pub query_outgoing_damage_bonus: fn(&GameState, PlayerId, i16) -> i16,
    /// Incoming attack damage filter (Rigid Band, Full Metal Lab, Survival Brace, etc.). Returns `None` to prevent all damage.
    pub query_incoming_damage: fn(&GameState, PlayerId, PlayerId, SlotRef, u16) -> Option<u16>,
    /// Post-damage reaction hook (Rocky Helmet, Vengeful Punch, Spiky Energy, Lucky Helmet, etc.).
    pub on_after_damage: fn(&mut GameState, PlayerId, PlayerId, SlotRef, u16),
    /// Special Energy provider hook: adds to `(counts, any_count)` for a non-Basic Energy card.
    pub query_special_energy: fn(&GameState, &crate::state::PokemonSlot, CardDefId, &mut [u8; EnergyType::COUNT], &mut u8),
    /// Triggered immediately after attaching a non-Basic Energy card (e.g. Jet Energy switch).
    pub on_energy_attached: fn(&mut GameState, PlayerId, SlotRef, CardDefId),
    /// Prize count delta when `ko_slot` of `ko_owner` is Knocked Out (Iron Hands ex +1, Briar +1, Legacy Energy -1).
    pub query_ko_prize_delta: fn(&GameState, PlayerId, SlotRef) -> i8,
    /// Triggered right before `ko_slot` is discarded on KO (Exp. Share, Heavy Baton energy transfer).
    pub on_before_ko: fn(&mut GameState, PlayerId, SlotRef),
    /// Returns TM Tool attack cost slice if `player`'s Active has a usable TM Tool (slot 3 attack).
    pub query_tm_attack_cost: fn(&GameState, PlayerId) -> Option<&'static [EnergyType]>,
    /// Executes the TM Tool attack on `player`'s Active.
    pub execute_tm_attack: fn(&mut GameState, PlayerId),
    pub query_ability_locked: fn(&GameState, PlayerId, SlotRef) -> bool,
    /// Returns `true` if `stage2_def` can evolve from `basic_def` via Rare Candy.
    pub can_rare_candy_evolve: fn(&GameState, CardDefId, CardDefId) -> bool,
    /// Modifies a heal amount before it is applied (e.g. Legendary Trench doubles it).
    pub query_heal_amount: fn(&GameState, PlayerId, SlotRef, u16) -> u16,
    /// "At the end of your turn" triggers (state mutations only).
    pub on_end_turn: fn(&mut GameState, PlayerId),
    /// "During Pokémon Checkup" triggers (state mutations only, before SBA).
    pub on_checkup: fn(&mut GameState),
}

static REGISTERED_DB: OnceLock<&'static [CardDef]> = OnceLock::new();
static REGISTERED_HOOKS: OnceLock<ScriptHooks> = OnceLock::new();

/// Register a static card database (whose IDs 0..15 must match `BUILTIN_CARDS`) and optional script hooks.
/// Safe to call multiple times; subsequent calls are no-ops.
pub fn register_card_db(cards: &'static [CardDef], hooks: Option<ScriptHooks>) {
    let _ = REGISTERED_DB.set(cards);
    if let Some(h) = hooks {
        let _ = REGISTERED_HOOKS.set(h);
    }
}

#[inline]
pub fn script_hooks() -> Option<&'static ScriptHooks> {
    REGISTERED_HOOKS.get()
}

// Built-in M1 CardDefIds (10 vanilla/rules cards + 5 mechanism probe cards).
pub const CARD_FIRE_ENERGY: CardDefId = 0;
pub const CARD_WATER_ENERGY: CardDefId = 1;
pub const CARD_GRASS_ENERGY: CardDefId = 2;
pub const CARD_PSYCHIC_ENERGY: CardDefId = 3;
pub const CARD_EMBERLING: CardDefId = 4;
pub const CARD_BLAZEFOX: CardDefId = 5;
pub const CARD_PYRODRAKE: CardDefId = 6;
pub const CARD_AQUAFIN: CardDefId = 7;
pub const CARD_VENOMBUG: CardDefId = 8;
pub const CARD_TITAN_EX: CardDefId = 9;

// 5 Mechanism Probe Cards
pub const CARD_PROBE_HP_STADIUM: CardDefId = 10;
pub const CARD_PROBE_DISCARD_DRAW: CardDefId = 11;
pub const CARD_PROBE_TERA_SHIELD: CardDefId = 12;
pub const CARD_PROBE_GUARD_SHELL: CardDefId = 13;
pub const CARD_PROBE_BENCH8_STADIUM: CardDefId = 14;

pub const NUM_BUILTIN_CARDS: usize = 15;

use crate::types::SpecialConditions as SC;

static ATK_EMBERLING: [AttackDef; 1] = [AttackDef {
    name: "Ember Tap",
    cost: &[EnergyType::Fire],
    damage: 30,
    is_gx: false,
    extra: AttackExtra::None,
}];

static ATK_BLAZEFOX: [AttackDef; 1] = [AttackDef {
    name: "Singe",
    cost: &[EnergyType::Fire, EnergyType::Colorless],
    damage: 60,
    is_gx: false,
    extra: AttackExtra::ApplyCondition(SC::BURNED),
}];

static ATK_PYRODRAKE: [AttackDef; 1] = [AttackDef {
    name: "Inferno Fang",
    cost: &[EnergyType::Fire, EnergyType::Fire, EnergyType::Colorless],
    damage: 120,
    is_gx: false,
    extra: AttackExtra::None,
}];

static ATK_AQUAFIN: [AttackDef; 1] = [AttackDef {
    name: "Lullaby Splash",
    cost: &[EnergyType::Water],
    damage: 30,
    is_gx: false,
    extra: AttackExtra::ApplyCondition(SC::ASLEEP),
}];

static ATK_VENOMBUG: [AttackDef; 2] = [
    AttackDef {
        name: "Poison Sting",
        cost: &[EnergyType::Grass],
        damage: 20,
        is_gx: false,
        extra: AttackExtra::ApplyCondition(SC::POISONED),
    },
    AttackDef {
        name: "Dizzy Spore",
        cost: &[EnergyType::Grass, EnergyType::Colorless],
        damage: 30,
        is_gx: false,
        extra: AttackExtra::ApplyCondition(SC::CONFUSED),
    },
];

static ATK_TITAN_EX: [AttackDef; 2] = [
    AttackDef {
        name: "Stun Slam",
        cost: &[EnergyType::Colorless, EnergyType::Colorless],
        damage: 90,
        is_gx: false,
        extra: AttackExtra::CoinFlipCondition(SC::PARALYZED),
    },
    AttackDef {
        name: "Colossus Blow",
        cost: &[
            EnergyType::Colorless,
            EnergyType::Colorless,
            EnergyType::Colorless,
        ],
        damage: 150,
        is_gx: false,
        extra: AttackExtra::None,
    },
];

static ATK_TERA_SHIELD: [AttackDef; 2] = [
    AttackDef {
        name: "Prism Snipe",
        cost: &[EnergyType::Colorless],
        damage: 40,
        is_gx: false,
        extra: AttackExtra::SnipeBenchDamage(20),
    },
    AttackDef {
        name: "Phantom Counters",
        cost: &[EnergyType::Colorless],
        damage: 20,
        is_gx: false,
        extra: AttackExtra::SnipeBenchCounters(2),
    },
];

static ATK_GUARD_SHELL: [AttackDef; 1] = [AttackDef {
    name: "Iron Guard",
    cost: &[EnergyType::Colorless],
    damage: 30,
    is_gx: false,
    extra: AttackExtra::SelfDamageReductionNextTurn(30),
}];

pub static BUILTIN_CARDS: [CardDef; NUM_BUILTIN_CARDS] = [
    CardDef {
        id: CARD_FIRE_ENERGY,
        name_id: CARD_FIRE_ENERGY,
        name: "Basic Fire Energy",
        kind: CardKind::Energy,
        trainer_kind: None,
        stage: Stage::Basic,
        evolves_from: None,
        energy_type: EnergyType::Fire,
        hp: 0,
        weakness: None,
        resistance: None,
        retreat_cost: 0,
        prize_value: 0,
        flags: CardFlags::IS_BASIC_ENERGY,
        attacks: &[],
        listens: EventMask::NONE,
        zones: ZoneMask::NONE,
        script: 0,
    },
    CardDef {
        id: CARD_WATER_ENERGY,
        name_id: CARD_WATER_ENERGY,
        name: "Basic Water Energy",
        kind: CardKind::Energy,
        trainer_kind: None,
        stage: Stage::Basic,
        evolves_from: None,
        energy_type: EnergyType::Water,
        hp: 0,
        weakness: None,
        resistance: None,
        retreat_cost: 0,
        prize_value: 0,
        flags: CardFlags::IS_BASIC_ENERGY,
        attacks: &[],
        listens: EventMask::NONE,
        zones: ZoneMask::NONE,
        script: 0,
    },
    CardDef {
        id: CARD_GRASS_ENERGY,
        name_id: CARD_GRASS_ENERGY,
        name: "Basic Grass Energy",
        kind: CardKind::Energy,
        trainer_kind: None,
        stage: Stage::Basic,
        evolves_from: None,
        energy_type: EnergyType::Grass,
        hp: 0,
        weakness: None,
        resistance: None,
        retreat_cost: 0,
        prize_value: 0,
        flags: CardFlags::IS_BASIC_ENERGY,
        attacks: &[],
        listens: EventMask::NONE,
        zones: ZoneMask::NONE,
        script: 0,
    },
    CardDef {
        id: CARD_PSYCHIC_ENERGY,
        name_id: CARD_PSYCHIC_ENERGY,
        name: "Basic Psychic Energy",
        kind: CardKind::Energy,
        trainer_kind: None,
        stage: Stage::Basic,
        evolves_from: None,
        energy_type: EnergyType::Psychic,
        hp: 0,
        weakness: None,
        resistance: None,
        retreat_cost: 0,
        prize_value: 0,
        flags: CardFlags::IS_BASIC_ENERGY,
        attacks: &[],
        listens: EventMask::NONE,
        zones: ZoneMask::NONE,
        script: 0,
    },
    CardDef {
        id: CARD_EMBERLING,
        name_id: CARD_EMBERLING,
        name: "Emberling",
        kind: CardKind::Pokemon,
        trainer_kind: None,
        stage: Stage::Basic,
        evolves_from: None,
        energy_type: EnergyType::Fire,
        hp: 70,
        weakness: Some(EnergyType::Water),
        resistance: None,
        retreat_cost: 1,
        prize_value: 1,
        flags: CardFlags::NONE,
        attacks: &ATK_EMBERLING,
        listens: EventMask::NONE,
        zones: ZoneMask::NONE,
        script: 0,
    },
    CardDef {
        id: CARD_BLAZEFOX,
        name_id: CARD_BLAZEFOX,
        name: "Blazefox",
        kind: CardKind::Pokemon,
        trainer_kind: None,
        stage: Stage::Stage1,
        evolves_from: Some(CARD_EMBERLING),
        energy_type: EnergyType::Fire,
        hp: 110,
        weakness: Some(EnergyType::Water),
        resistance: None,
        retreat_cost: 1,
        prize_value: 1,
        flags: CardFlags::NONE,
        attacks: &ATK_BLAZEFOX,
        listens: EventMask::NONE,
        zones: ZoneMask::NONE,
        script: 0,
    },
    CardDef {
        id: CARD_PYRODRAKE,
        name_id: CARD_PYRODRAKE,
        name: "Pyrodrake",
        kind: CardKind::Pokemon,
        trainer_kind: None,
        stage: Stage::Stage2,
        evolves_from: Some(CARD_BLAZEFOX),
        energy_type: EnergyType::Fire,
        hp: 160,
        weakness: Some(EnergyType::Water),
        resistance: None,
        retreat_cost: 2,
        prize_value: 1,
        flags: CardFlags::NONE,
        attacks: &ATK_PYRODRAKE,
        listens: EventMask::NONE,
        zones: ZoneMask::NONE,
        script: 0,
    },
    CardDef {
        id: CARD_AQUAFIN,
        name_id: CARD_AQUAFIN,
        name: "Aquafin",
        kind: CardKind::Pokemon,
        trainer_kind: None,
        stage: Stage::Basic,
        evolves_from: None,
        energy_type: EnergyType::Water,
        hp: 70,
        weakness: Some(EnergyType::Grass),
        resistance: None,
        retreat_cost: 1,
        prize_value: 1,
        flags: CardFlags::NONE,
        attacks: &ATK_AQUAFIN,
        listens: EventMask::NONE,
        zones: ZoneMask::NONE,
        script: 0,
    },
    CardDef {
        id: CARD_VENOMBUG,
        name_id: CARD_VENOMBUG,
        name: "Venombug",
        kind: CardKind::Pokemon,
        trainer_kind: None,
        stage: Stage::Basic,
        evolves_from: None,
        energy_type: EnergyType::Grass,
        hp: 60,
        weakness: Some(EnergyType::Fire),
        resistance: Some((EnergyType::Water, 30)),
        retreat_cost: 1,
        prize_value: 1,
        flags: CardFlags::NONE,
        attacks: &ATK_VENOMBUG,
        listens: EventMask::NONE,
        zones: ZoneMask::NONE,
        script: 0,
    },
    CardDef {
        id: CARD_TITAN_EX,
        name_id: CARD_TITAN_EX,
        name: "Titan ex",
        kind: CardKind::Pokemon,
        trainer_kind: None,
        stage: Stage::Basic,
        evolves_from: None,
        energy_type: EnergyType::Colorless,
        hp: 220,
        weakness: Some(EnergyType::Psychic),
        resistance: None,
        retreat_cost: 2,
        prize_value: 2,
        flags: CardFlags::IS_EX.union(CardFlags::IS_RULE_BOX),
        attacks: &ATK_TITAN_EX,
        listens: EventMask::NONE,
        zones: ZoneMask::NONE,
        script: 0,
    },
    // Probe 1: Stadium giving +50 HP to all Basic Pokémon
    CardDef {
        id: CARD_PROBE_HP_STADIUM,
        name_id: CARD_PROBE_HP_STADIUM,
        name: "Probe: Vitality Stadium",
        kind: CardKind::Trainer,
        trainer_kind: Some(TrainerKind::Stadium),
        stage: Stage::Basic,
        evolves_from: None,
        energy_type: EnergyType::Colorless,
        hp: 0,
        weakness: None,
        resistance: None,
        retreat_cost: 0,
        prize_value: 0,
        flags: CardFlags::NONE,
        attacks: &[],
        listens: EventMask::CHECK_HP,
        zones: ZoneMask::STADIUM,
        script: 0,
    },
    // Probe 2: Item — discard 2 cards from hand, then draw 2 cards
    CardDef {
        id: CARD_PROBE_DISCARD_DRAW,
        name_id: CARD_PROBE_DISCARD_DRAW,
        name: "Probe: Cycle Kit",
        kind: CardKind::Trainer,
        trainer_kind: Some(TrainerKind::Item),
        stage: Stage::Basic,
        evolves_from: None,
        energy_type: EnergyType::Colorless,
        hp: 0,
        weakness: None,
        resistance: None,
        retreat_cost: 0,
        prize_value: 0,
        flags: CardFlags::NONE,
        attacks: &[],
        listens: EventMask::NONE,
        zones: ZoneMask::NONE,
        script: 0,
    },
    // Probe 3: Tera Pokémon — prevents attack PutDamage while on Bench
    CardDef {
        id: CARD_PROBE_TERA_SHIELD,
        name_id: CARD_PROBE_TERA_SHIELD,
        name: "Probe: Tera Shieldling",
        kind: CardKind::Pokemon,
        trainer_kind: None,
        stage: Stage::Basic,
        evolves_from: None,
        energy_type: EnergyType::Psychic,
        hp: 90,
        weakness: None,
        resistance: None,
        retreat_cost: 1,
        prize_value: 1,
        flags: CardFlags::IS_TERA,
        attacks: &ATK_TERA_SHIELD,
        listens: EventMask::PUT_DAMAGE,
        zones: ZoneMask::BENCH,
        script: 0,
    },
    // Probe 4: Guard Shell — Attack grants -30 incoming damage next turn (clears on bench/evolve)
    CardDef {
        id: CARD_PROBE_GUARD_SHELL,
        name_id: CARD_PROBE_GUARD_SHELL,
        name: "Probe: Guard Shell",
        kind: CardKind::Pokemon,
        trainer_kind: None,
        stage: Stage::Basic,
        evolves_from: None,
        energy_type: EnergyType::Metal,
        hp: 100,
        weakness: Some(EnergyType::Fire),
        resistance: Some((EnergyType::Grass, 30)),
        retreat_cost: 2,
        prize_value: 1,
        flags: CardFlags::NONE,
        attacks: &ATK_GUARD_SHELL,
        listens: EventMask::NONE,
        zones: ZoneMask::NONE,
        script: 0,
    },
    // Probe 5: Expanded Arena Stadium — raises bench limit to 8 for both players
    CardDef {
        id: CARD_PROBE_BENCH8_STADIUM,
        name_id: CARD_PROBE_BENCH8_STADIUM,
        name: "Probe: Expanded Arena",
        kind: CardKind::Trainer,
        trainer_kind: Some(TrainerKind::Stadium),
        stage: Stage::Basic,
        evolves_from: None,
        energy_type: EnergyType::Colorless,
        hp: 0,
        weakness: None,
        resistance: None,
        retreat_cost: 0,
        prize_value: 0,
        flags: CardFlags::NONE,
        attacks: &[],
        listens: EventMask::CHECK_BENCH_LIMIT,
        zones: ZoneMask::STADIUM,
        script: 0,
    },
];

#[inline]
pub fn all_card_defs() -> &'static [CardDef] {
    if let Some(db) = REGISTERED_DB.get() {
        db
    } else {
        &BUILTIN_CARDS
    }
}

#[inline]
pub fn card_def(id: CardDefId) -> &'static CardDef {
    &all_card_defs()[id as usize]
}

/// Build a legal 60-card vanilla fire/ex test deck.
pub fn sample_fire_deck() -> [CardDefId; 60] {
    let mut d = [CARD_FIRE_ENERGY; 60];
    for slot in &mut d[0..8] {
        *slot = CARD_EMBERLING;
    }
    for slot in &mut d[8..14] {
        *slot = CARD_BLAZEFOX;
    }
    for slot in &mut d[14..18] {
        *slot = CARD_PYRODRAKE;
    }
    for slot in &mut d[18..22] {
        *slot = CARD_TITAN_EX;
    }
    for slot in &mut d[22..26] {
        *slot = CARD_PROBE_GUARD_SHELL;
    }
    for slot in &mut d[26..30] {
        *slot = CARD_PROBE_DISCARD_DRAW;
    }
    for slot in &mut d[30..34] {
        *slot = CARD_PROBE_HP_STADIUM;
    }
    for slot in &mut d[34..38] {
        *slot = CARD_PROBE_BENCH8_STADIUM;
    }
    // 38..60 = 22 Fire Energies
    d
}

/// Build a legal 60-card water/grass/tera test deck.
pub fn sample_water_grass_deck() -> [CardDefId; 60] {
    let mut d = [CARD_WATER_ENERGY; 60];
    for slot in &mut d[0..8] {
        *slot = CARD_AQUAFIN;
    }
    for slot in &mut d[8..16] {
        *slot = CARD_VENOMBUG;
    }
    for slot in &mut d[16..20] {
        *slot = CARD_PROBE_TERA_SHIELD;
    }
    for slot in &mut d[20..24] {
        *slot = CARD_TITAN_EX;
    }
    for slot in &mut d[24..28] {
        *slot = CARD_PROBE_DISCARD_DRAW;
    }
    for slot in &mut d[28..32] {
        *slot = CARD_PROBE_BENCH8_STADIUM;
    }
    for slot in &mut d[32..46] {
        *slot = CARD_WATER_ENERGY;
    }
    for slot in &mut d[46..60] {
        *slot = CARD_GRASS_ENERGY;
    }
    d
}
