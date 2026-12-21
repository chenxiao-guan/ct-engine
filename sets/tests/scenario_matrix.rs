//! Deterministic per-card edge-board scenario matrix for every scripted card.
//!
//! For each scripted card (`card_def(id).script != 0`) this suite builds a
//! deterministic synthetic board (a "rich" fixture plus edge variants: damaged,
//! statused, empty/full bench, short/empty deck, small/big hand, endgame
//! prizes, mixed-type benches, stadium in play, ...), performs the card's
//! natural action, resolves prompts with a deterministic policy, and asserts
//! `check_invariants` at every step:
//!
//! * Trainer Item/Supporter -> play it from hand.
//! * Stadium -> play it, then use its once-per-turn effect where legal.
//! * Tool -> attach it to the Active Pokémon, then attack (including the TM
//!   Tool attack when present).
//! * Special Energy -> attach it, then attack.
//! * Pokémon -> every printed attack (several board variants), every
//!   activatable Ability, on-evolve Ability via a real evolution, and
//!   on-bench Ability via a real bench placement.
//!
//! Cards whose scripts are only reached through passive `query_*` /
//! trigger hooks (Tools, Special Energies, and passive Stadiums without a
//! once-per-turn action) have no action-hook activation slot: they are still
//! exercised on-board (attach / play / attack) and listed in the explicit
//! `HOOK_ONLY_*` ledger below so the coverage assertion stays exact.
//!
//! Run the coverage verification with:
//!   cargo test --release -p ct-sets --features coverage --test scenario_matrix -- --nocapture

use std::collections::BTreeSet;

use ct_core::action::Action;
use ct_core::cards::{
    card_def, CARD_AQUAFIN, CARD_BLAZEFOX, CARD_EMBERLING, CARD_FIRE_ENERGY, CARD_GRASS_ENERGY,
    CARD_PROBE_TERA_SHIELD, CARD_PSYCHIC_ENERGY, CARD_PYRODRAKE, CARD_TITAN_EX, CARD_VENOMBUG,
    CARD_WATER_ENERGY,
};
use ct_core::effect::{get_slot, get_slot_mut, query_max_hp};
use ct_core::invariants::check_invariants;
use ct_core::pending::PendingStep;
use ct_core::state::{GamePhase, GameState};
use ct_core::types::{
    CardDefId, CardFlags, CardKind, EnergyType, PlayerId, SlotRef, SpecialConditions, Stage,
    TrainerKind,
};
use ct_sets::coverage;
#[cfg(feature = "coverage")]
use ct_sets::coverage::HookKind;
use ct_sets::generated_cards::{
    CARD_ARTAZON, CARD_ARVEN, CARD_BOSS_ORDERS, CARD_BRAVERY_CHARM, CARD_BUDDY_BUDDY_POFFIN,
    CARD_CHARMANDER_OBF, CARD_CHARIZARD_EX_OBF, CARD_COUNTER_CATCHER, CARD_DARKNESS_ENERGY,
    CARD_DEFIANCE_BAND, CARD_DREEPY_TWM, CARD_EARTHEN_VESSEL, CARD_ENERGY_RETRIEVAL,
    CARD_FAIRY_ENERGY, CARD_FIGHTING_ENERGY, CARD_HEROS_CAPE, CARD_IONO, CARD_JUDGE, CARD_LIGHTNING_ENERGY,
    CARD_METAL_ENERGY, CARD_NEST_BALL, CARD_NIGHT_STRETCHER, CARD_PIDGEOT_EX_OBF, CARD_PIDGEY_OBF,
    CARD_PROFESSORS_RESEARCH, CARD_RAGING_BOLT_EX_TEF, CARD_RARE_CANDY, CARD_RESCUE_BOARD,
    CARD_SCREAM_TAIL_PAR, CARD_SLITHER_WING_PAR, CARD_SPARKLING_CRYSTAL, CARD_SUPER_ROD,
    CARD_SWITCH, CARD_ULTRA_BALL, NUM_STANDARD_CARDS,
};
use ct_sets::init_standard;

// ---------------------------------------------------------------------------
// Card ids referenced by targeted fixtures (not all are re-exported by
// `generated_cards`; values match the script shard constants).
// ---------------------------------------------------------------------------
const CARD_JET_ENERGY: CardDefId = 570;
const CARD_LEGACY_ENERGY: CardDefId = 1323;
const CARD_AIR_BALLOON: CardDefId = 2185;
const CARD_ANCIENT_BOOSTER_CAPSULE: CardDefId = 929;
const CARD_TOWN_STORE: CardDefId = 769;
const CARD_NEMONA: CardDefId = 364;
const CARD_NEMONAS_BACKPACK: CardDefId = 994;
const CARD_CHILL_TEASER_TOY: CardDefId = 1691;
const CARD_MARNIES_PURRLOIN: CardDefId = 2055;
const CARD_ANTIQUE_JAW_FOSSIL: CardDefId = 2783;
const CARD_MEGA_MAWILE_EX: CardDefId = 2464;
const CARD_TEAM_ROCKETS_ARIANA: CardDefId = 2095;
const CARD_SOLROCK: CardDefId = 668;
const CARD_DIPPLIN_TWM: CardDefId = 1174;
const CARD_UNFEZANT_BLK: CardDefId = 2179;

const P0: PlayerId = 0;
const P1: PlayerId = 1;

// ---------------------------------------------------------------------------
// Small state helpers (always preserve 120-card conservation).
// ---------------------------------------------------------------------------

fn take_card(g: &mut GameState, player: PlayerId, def: CardDefId) -> u8 {
    let cid = {
        let pl = &mut g.players[player as usize];
        if let Some(c) = pl.deck.pop() {
            c
        } else if let Some(c) = pl.lost_zone.pop() {
            c
        } else {
            panic!("no free card for player {player} to become #{def} {}", card_def(def).name);
        }
    };
    g.cards[cid as usize].def_id = def;
    cid
}

fn add_to_hand(g: &mut GameState, player: PlayerId, def: CardDefId) -> u8 {
    let cid = take_card(g, player, def);
    let pl = &mut g.players[player as usize];
    pl.hand.push(cid);
    (pl.hand.len() - 1) as u8
}

fn add_to_discard(g: &mut GameState, player: PlayerId, def: CardDefId) {
    let cid = take_card(g, player, def);
    g.players[player as usize].discard.push(cid);
}

fn basic_energy_for(et: EnergyType) -> CardDefId {
    match et {
        EnergyType::Grass => CARD_GRASS_ENERGY,
        EnergyType::Fire => CARD_FIRE_ENERGY,
        EnergyType::Water => CARD_WATER_ENERGY,
        EnergyType::Lightning => CARD_LIGHTNING_ENERGY,
        EnergyType::Psychic => CARD_PSYCHIC_ENERGY,
        EnergyType::Fighting => CARD_FIGHTING_ENERGY,
        EnergyType::Darkness => CARD_DARKNESS_ENERGY,
        EnergyType::Metal => CARD_METAL_ENERGY,
        EnergyType::Fairy => CARD_FAIRY_ENERGY,
        EnergyType::Dragon | EnergyType::Colorless => CARD_FIRE_ENERGY,
    }
}

const BASIC_TYPES: [EnergyType; 8] = [
    EnergyType::Grass,
    EnergyType::Fire,
    EnergyType::Water,
    EnergyType::Lightning,
    EnergyType::Psychic,
    EnergyType::Fighting,
    EnergyType::Darkness,
    EnergyType::Metal,
];

fn attach_basic(g: &mut GameState, player: PlayerId, slot: SlotRef, et: EnergyType) {
    let cid = take_card(g, player, basic_energy_for(et));
    get_slot_mut(g, player, slot).energies.push(cid);
}

fn attach_special(g: &mut GameState, player: PlayerId, slot: SlotRef, def: CardDefId) {
    let cid = take_card(g, player, def);
    get_slot_mut(g, player, slot).energies.push(cid);
}

fn attach_tool(g: &mut GameState, player: PlayerId, slot: SlotRef, def: CardDefId) {
    let cid = take_card(g, player, def);
    get_slot_mut(g, player, slot).tools.push(cid);
}

/// Move a slot's attached energies/tools out of play (to `player`'s discard),
/// resetting damage/conditions/modifiers. Keeps the Pokémon stack intact.
fn clear_slot_state(g: &mut GameState, player: PlayerId, slot: SlotRef) {
    let mut moved: Vec<u8> = Vec::new();
    {
        let s = get_slot_mut(g, player, slot);
        while let Some(c) = s.energies.pop() {
            moved.push(c);
        }
        while let Some(c) = s.tools.pop() {
            moved.push(c);
        }
        s.damage = 0;
        s.conditions = SpecialConditions(0);
        s.modifiers.clear();
        s.poison_damage = 10;
        s.burn_damage = 20;
        s.ability_used_turn = 0;
        s.healed_turn = 0;
        s.last_attack = 0xFF;
        s.last_attack_turn = 0;
        s.played_turn = 0;
    }
    for c in moved {
        g.players[player as usize].discard.push(c);
    }
}

/// Put `def` into the Active Spot (reusing the existing Active card instance).
fn set_active(g: &mut GameState, def: CardDefId) {
    clear_slot_state(g, P0, SlotRef::Active);
    let cid = g.players[P0 as usize]
        .active
        .top_card()
        .expect("P0 Active must be occupied");
    g.cards[cid as usize].def_id = def;
}

/// Put `def` into bench slot `b` (reusing the existing card when occupied,
/// otherwise moving a free card in).
fn set_bench(g: &mut GameState, player: PlayerId, b: u8, def: CardDefId) {
    let sref = SlotRef::Bench(b);
    if get_slot(g, player, sref).top_card().is_some() {
        clear_slot_state(g, player, sref);
        let cid = get_slot(g, player, sref).top_card().unwrap();
        g.cards[cid as usize].def_id = def;
    } else {
        let cid = take_card(g, player, def);
        let s = get_slot_mut(g, player, sref);
        s.pokemon_stack.push(cid);
    }
}

/// Move every card in `slot` (and its attachments) to `player`'s lost zone.
fn empty_slot_to_lost(g: &mut GameState, player: PlayerId, slot: SlotRef) {
    let mut moved: Vec<u8> = Vec::new();
    {
        let s = get_slot_mut(g, player, slot);
        while let Some(c) = s.pokemon_stack.pop() {
            moved.push(c);
        }
        while let Some(c) = s.energies.pop() {
            moved.push(c);
        }
        while let Some(c) = s.tools.pop() {
            moved.push(c);
        }
        s.damage = 0;
        s.conditions = SpecialConditions(0);
        s.modifiers.clear();
        s.ability_used_turn = 0;
        s.played_turn = 0;
    }
    for c in moved {
        g.players[player as usize].lost_zone.push(c);
    }
}

fn clear_bench(g: &mut GameState, player: PlayerId) {
    for b in 0..5u8 {
        empty_slot_to_lost(g, player, SlotRef::Bench(b));
    }
}

fn shrink_prizes(g: &mut GameState, player: PlayerId, keep: usize) {
    let mut to_lost: Vec<u8> = Vec::new();
    {
        let pl = &mut g.players[player as usize];
        let mut kept = 0usize;
        for slot in pl.prizes.iter_mut() {
            if slot.card.is_some() {
                if kept < keep {
                    kept += 1;
                } else {
                    to_lost.push(slot.card.take().unwrap());
                }
            }
        }
        for c in to_lost {
            pl.lost_zone.push(c);
        }
    }
}

fn keep_deck(g: &mut GameState, player: PlayerId, keep: usize) {
    let pl = &mut g.players[player as usize];
    while pl.deck.len() > keep {
        let c = pl.deck.pop().unwrap();
        pl.lost_zone.push(c);
    }
}

fn empty_hand(g: &mut GameState, player: PlayerId) {
    let pl = &mut g.players[player as usize];
    while let Some(c) = pl.hand.pop() {
        pl.lost_zone.push(c);
    }
}

fn fill_hand(g: &mut GameState, player: PlayerId, want: usize, filler: CardDefId) {
    let cur = g.players[player as usize].hand.len();
    for _ in cur..want {
        add_to_hand(g, player, filler);
    }
}

fn set_active_damage_near_ko(g: &mut GameState) {
    let max_hp = query_max_hp(g, P0, SlotRef::Active);
    let dmg = if max_hp > 30 { max_hp - 20 } else { max_hp / 2 };
    get_slot_mut(g, P0, SlotRef::Active).damage = dmg;
}

fn set_slot_damage_near_ko(g: &mut GameState, player: PlayerId, slot: SlotRef) {
    let max_hp = query_max_hp(g, player, slot);
    let dmg = if max_hp > 30 { max_hp - 20 } else { max_hp / 2 };
    get_slot_mut(g, player, slot).damage = dmg;
}

// ---------------------------------------------------------------------------
// Card lookup helpers for fixture construction.
// ---------------------------------------------------------------------------

/// First Basic Pokémon of `et` with no script and no Rule Box (so fixture
/// benches cannot accidentally dispatch scripts); falls back to any Basic.
fn basic_of_type(et: EnergyType) -> CardDefId {
    let mut fallback: Option<CardDefId> = None;
    for id in 15..NUM_STANDARD_CARDS as CardDefId {
        let d = card_def(id);
        if d.kind == CardKind::Pokemon && d.stage == Stage::Basic && d.energy_type == et {
            if fallback.is_none() {
                fallback = Some(id);
            }
            if d.script == 0 && !d.flags.contains(CardFlags::IS_RULE_BOX) {
                return id;
            }
        }
    }
    fallback.unwrap_or(CARD_TITAN_EX)
}

fn basic_with_flag(flag: CardFlags) -> CardDefId {
    for id in 15..NUM_STANDARD_CARDS as CardDefId {
        let d = card_def(id);
        if d.kind == CardKind::Pokemon
            && d.stage == Stage::Basic
            && d.flags.contains(flag)
            && !d.flags.contains(CardFlags::IS_RULE_BOX)
        {
            return id;
        }
    }
    for id in 15..NUM_STANDARD_CARDS as CardDefId {
        let d = card_def(id);
        if d.kind == CardKind::Pokemon && d.stage == Stage::Basic && d.flags.contains(flag) {
            return id;
        }
    }
    CARD_TITAN_EX
}

fn team_rocket_basic() -> CardDefId {
    for id in 15..NUM_STANDARD_CARDS as CardDefId {
        let d = card_def(id);
        if d.kind == CardKind::Pokemon
            && d.stage == Stage::Basic
            && d.flags.contains(CardFlags::IS_TEAM_ROCKET_POKEMON)
        {
            return id;
        }
    }
    CARD_EMBERLING
}

fn ns_basic() -> CardDefId {
    const NS: [CardDefId; 17] = [
        1797, 1798, 1820, 1835, 1867, 1868, 1869, 1874, 1875, 1876, 1887, 2343, 2351, 2624, 2625,
        2626, 2690,
    ];
    for &id in &NS {
        let d = card_def(id);
        if d.kind == CardKind::Pokemon && d.stage == Stage::Basic {
            return id;
        }
    }
    CARD_EMBERLING
}

// ---------------------------------------------------------------------------
// Rich fixture + variants.
// ---------------------------------------------------------------------------

fn rich_toolbox() -> Vec<CardDefId> {
    vec![
        CARD_EMBERLING,
        CARD_AQUAFIN,
        CARD_VENOMBUG,
        CARD_CHARMANDER_OBF,
        CARD_CHARIZARD_EX_OBF,
        CARD_PIDGEY_OBF,
        CARD_PIDGEOT_EX_OBF,
        CARD_DREEPY_TWM,
        CARD_BLAZEFOX,
        CARD_PYRODRAKE,
        CARD_NEST_BALL,
        CARD_ULTRA_BALL,
        CARD_SWITCH,
        CARD_RARE_CANDY,
        CARD_EARTHEN_VESSEL,
        CARD_BUDDY_BUDDY_POFFIN,
        CARD_ENERGY_RETRIEVAL,
        CARD_SUPER_ROD,
        CARD_NIGHT_STRETCHER,
        CARD_COUNTER_CATCHER,
        CARD_IONO,
        CARD_PROFESSORS_RESEARCH,
        CARD_ARVEN,
        CARD_BOSS_ORDERS,
        CARD_JUDGE,
        CARD_ARTAZON,
        CARD_DEFIANCE_BAND,
        CARD_BRAVERY_CHARM,
        CARD_RESCUE_BOARD,
        CARD_HEROS_CAPE,
        CARD_SPARKLING_CRYSTAL,
        CARD_RAGING_BOLT_EX_TEF,
        CARD_SLITHER_WING_PAR,
        CARD_SCREAM_TAIL_PAR,
        CARD_FIRE_ENERGY,
        CARD_WATER_ENERGY,
        CARD_GRASS_ENERGY,
        CARD_PSYCHIC_ENERGY,
        CARD_LIGHTNING_ENERGY,
        CARD_FIGHTING_ENERGY,
        CARD_DARKNESS_ENERGY,
        CARD_METAL_ENERGY,
        CARD_JET_ENERGY,
        CARD_LEGACY_ENERGY,
        CARD_MARNIES_PURRLOIN,
        CARD_ANTIQUE_JAW_FOSSIL,
        CARD_UNFEZANT_BLK,
        basic_of_type(EnergyType::Lightning),
        basic_of_type(EnergyType::Darkness),
    ]
}

fn rich_discard() -> Vec<CardDefId> {
    vec![
        CARD_GRASS_ENERGY,
        CARD_FIRE_ENERGY,
        CARD_WATER_ENERGY,
        CARD_LIGHTNING_ENERGY,
        CARD_PSYCHIC_ENERGY,
        CARD_FIGHTING_ENERGY,
        CARD_DARKNESS_ENERGY,
        CARD_METAL_ENERGY,
        CARD_CHARMANDER_OBF,
        CARD_AQUAFIN,
        CARD_PYRODRAKE,
        CARD_DREEPY_TWM,
        CARD_NEST_BALL,
        CARD_BOSS_ORDERS,
        CARD_NEMONA,
        CARD_NEMONAS_BACKPACK,
        CARD_AIR_BALLOON,
        CARD_TOWN_STORE,
        CARD_JET_ENERGY,
    ]
}

/// Base rich fixture: P0's turn 2, both sides have an Active + 2 Benched
/// Pokémon, P0 has basic resources in hand/discard/deck, P0 leads on prizes,
/// P0 KO'd something last turn, and P1's Active holds a Tool + Special Energy.
fn build_rich() -> GameState {
    let toolbox = rich_toolbox();
    let mut d0 = [CARD_FIRE_ENERGY; 60];
    for (i, slot) in d0.iter_mut().enumerate() {
        *slot = toolbox[i % toolbox.len()];
    }
    // Opening hand (drawn in index order): Active, two bench Basics, 4 hand cards.
    d0[0] = CARD_EMBERLING;
    d0[1] = CARD_AQUAFIN;
    d0[2] = CARD_VENOMBUG;
    d0[3] = CARD_FIRE_ENERGY;
    d0[4] = CARD_PSYCHIC_ENERGY;
    d0[5] = CARD_CHARMANDER_OBF;
    d0[6] = CARD_CHARIZARD_EX_OBF;
    // Explicit post-setup remaining deck (indices 33..60; setup draws 0..6,
    // prizes take 7..12, the Active Energy attachment pops 13 and the rich
    // discard filler pops 14..32). Keeping the real targets at 43..60 means
    // hand injection (one pop) and the mixed-bench fixtures (eight pops) cannot
    // strip the only Fire / Darkness Energy or Mega ex out of the deck.
    let filler = [CARD_FIRE_ENERGY, CARD_WATER_ENERGY, CARD_GRASS_ENERGY];
    for (k, slot) in d0[13..60].iter_mut().enumerate() {
        *slot = filler[k % filler.len()];
    }
    d0[33] = CARD_FIRE_ENERGY;
    d0[34] = CARD_WATER_ENERGY;
    d0[35] = CARD_GRASS_ENERGY;
    d0[36] = CARD_LIGHTNING_ENERGY;
    d0[37] = CARD_PSYCHIC_ENERGY;
    d0[38] = CARD_FIGHTING_ENERGY;
    d0[39] = CARD_METAL_ENERGY;
    d0[40] = CARD_FIRE_ENERGY;
    d0[41] = CARD_WATER_ENERGY;
    d0[42] = CARD_FIRE_ENERGY;
    d0[43] = CARD_DARKNESS_ENERGY;
    d0[44] = CARD_MEGA_MAWILE_EX;
    d0[45] = CARD_BLAZEFOX;
    d0[46] = CARD_PYRODRAKE;
    d0[47] = CARD_PIDGEOT_EX_OBF;
    d0[48] = CARD_PIDGEY_OBF;
    d0[49] = CARD_CHARIZARD_EX_OBF;
    d0[50] = CARD_CHARMANDER_OBF;
    d0[51] = CARD_NEST_BALL;
    d0[52] = CARD_BOSS_ORDERS;
    d0[53] = CARD_AIR_BALLOON;
    d0[54] = CARD_ANTIQUE_JAW_FOSSIL;
    d0[55] = CARD_UNFEZANT_BLK;
    d0[56] = CARD_MARNIES_PURRLOIN;
    d0[57] = basic_of_type(EnergyType::Lightning);
    d0[58] = CARD_AQUAFIN;
    d0[59] = CARD_DREEPY_TWM;

    let mut d1 = [CARD_FIRE_ENERGY; 60];
    for (i, slot) in d1.iter_mut().enumerate() {
        *slot = toolbox[(i + 5) % toolbox.len()];
    }
    d1[0] = CARD_TITAN_EX;
    d1[1] = CARD_AQUAFIN;
    d1[2] = CARD_VENOMBUG;
    d1[3] = CARD_CHARMANDER_OBF;
    d1[4] = CARD_NEST_BALL;
    d1[5] = CARD_FIRE_ENERGY;
    d1[6] = CARD_BOSS_ORDERS;

    let mut g = GameState::new_with_fixed_order(d0, d1, 1, 9001);
    // Setup stack order (top first): Active0, Active1, Bench0, Bench1.
    g.step(Action::SelectHand(0)).unwrap(); // P0 active
    g.step(Action::SelectHand(0)).unwrap(); // P1 active
    g.step(Action::SelectHand(0)).unwrap(); // P0 bench 0
    g.step(Action::SelectHand(0)).unwrap(); // P0 bench 1
    g.step(Action::EndOrDone).unwrap(); // P0 bench done
    g.step(Action::SelectHand(0)).unwrap(); // P1 bench 0
    g.step(Action::SelectHand(0)).unwrap(); // P1 bench 1
    g.step(Action::EndOrDone).unwrap(); // P1 bench done
    // P1 (first player) passes turn 1 -> P0's turn 2.
    g.step(Action::EndOrDone).unwrap();
    assert_eq!(g.phase, GamePhase::PlayerTurn);
    assert_eq!(g.active_player, P0);
    assert_eq!(g.turn, 2);

    // Normalize the draw on turn 2 so P0 starts the fixture with exactly the
    // four planned hand cards.
    while g.players[P0 as usize].hand.len() > 4 {
        let c = g.players[P0 as usize].hand.pop().unwrap();
        g.players[P0 as usize].lost_zone.push(c);
    }
    while g.players[P1 as usize].hand.len() > 4 {
        let c = g.players[P1 as usize].hand.pop().unwrap();
        g.players[P1 as usize].lost_zone.push(c);
    }

    // P0 Active holds one Fire Energy so "has Energy in play" checks pass.
    attach_basic(&mut g, P0, SlotRef::Active, EnergyType::Fire);
    // P1 Active holds a Special Energy and a harmless Tool (Air Balloon) so
    // Energy-removal / Tool-removal / "opponent has tool or special energy"
    // checks have a target.
    attach_special(&mut g, P1, SlotRef::Active, CARD_JET_ENERGY);
    attach_tool(&mut g, P1, SlotRef::Active, CARD_AIR_BALLOON);

    for def in rich_discard() {
        add_to_discard(&mut g, P0, def);
    }
    add_to_discard(&mut g, P1, CARD_FIRE_ENERGY);
    add_to_discard(&mut g, P1, CARD_NEST_BALL);

    // P0 leads on prizes (P0 6, P1 4); P0 took a KO last turn.
    shrink_prizes(&mut g, P1, 4);
    g.players[P0 as usize].last_ko_turn = 1;
    g
}

/// All boards used by the generic scenario drivers.
struct Boards {
    rich: GameState,
    damaged: GameState,
    statused: GameState,
    no_bench: GameState,
    no_opp_bench: GameState,
    full_bench: GameState,
    short_deck: GameState,
    empty_deck: GameState,
    solo_hand: GameState,
    small_hand: GameState,
    big_hand: GameState,
    energy_hand: GameState,
    endgame: GameState,
    mix_a: GameState,
    mix_b: GameState,
    stadium: GameState,
    supporter_played: GameState,
    supporter_damaged: GameState,
    water_board: GameState,
    psychic_board: GameState,
    rare_candy_ready: GameState,
    rare_candy_damaged: GameState,
}

impl Boards {
    fn build() -> Self {
        let rich = build_rich();

        // --- damaged ---
        let mut damaged = rich.clone();
        // Active / Bench damage. The Active damage is recomputed per card
        // after `set_active`; this baseline keeps trainer fixtures damaged too.
        attach_basic(&mut damaged, P0, SlotRef::Active, EnergyType::Water);
        attach_basic(&mut damaged, P0, SlotRef::Active, EnergyType::Grass);
        set_active_damage_near_ko(&mut damaged);
        set_slot_damage_near_ko(&mut damaged, P0, SlotRef::Bench(0));
        get_slot_mut(&mut damaged, P1, SlotRef::Active).damage = 20;

        // --- statused ---
        let mut statused = rich.clone();
        get_slot_mut(&mut statused, P0, SlotRef::Active)
            .conditions
            .apply(SpecialConditions::POISONED);
        get_slot_mut(&mut statused, P1, SlotRef::Active)
            .conditions
            .apply(SpecialConditions::POISONED);

        // --- no_bench (both sides) ---
        let mut no_bench = rich.clone();
        clear_bench(&mut no_bench, P0);
        clear_bench(&mut no_bench, P1);

        // --- no_opp_bench ---
        let mut no_opp_bench = rich.clone();
        clear_bench(&mut no_opp_bench, P1);

        // --- full_bench (5 each) ---
        let mut full_bench = rich.clone();
        for b in 2..5u8 {
            set_bench(&mut full_bench, P0, b, basic_of_type(EnergyType::Water));
            set_bench(&mut full_bench, P1, b, basic_of_type(EnergyType::Water));
        }

        // --- short_deck ---
        let mut short_deck = rich.clone();
        keep_deck(&mut short_deck, P0, 2);
        keep_deck(&mut short_deck, P1, 2);

        // --- empty_deck ---
        let mut empty_deck = rich.clone();
        keep_deck(&mut empty_deck, P0, 0);
        keep_deck(&mut empty_deck, P1, 0);

        // --- solo_hand (empty before the card under test is added) ---
        let mut solo_hand = rich.clone();
        empty_hand(&mut solo_hand, P0);

        // --- small_hand (1 card before the card under test is added) ---
        let mut small_hand = rich.clone();
        while small_hand.players[P0 as usize].hand.len() > 1 {
            let c = small_hand.players[P0 as usize].hand.pop().unwrap();
            small_hand.players[P0 as usize].lost_zone.push(c);
        }

        // --- big_hand ---
        let mut big_hand = rich.clone();
        fill_hand(&mut big_hand, P0, 8, CARD_FIRE_ENERGY);
        fill_hand(&mut big_hand, P1, 8, CARD_FIRE_ENERGY);

        // --- energy_hand (one of each Basic Energy in hand) ---
        let mut energy_hand = rich.clone();
        empty_hand(&mut energy_hand, P0);
        for et in BASIC_TYPES {
            add_to_hand(&mut energy_hand, P0, basic_energy_for(et));
        }

        // --- endgame (P0 2 prizes, P1 1 prize) ---
        let mut endgame = rich.clone();
        shrink_prizes(&mut endgame, P0, 2);
        shrink_prizes(&mut endgame, P1, 1);

        // --- mix_a: five bench types Fire/Water/Grass/Psychic/Lightning ---
        let mix_a_types = [
            EnergyType::Fire,
            EnergyType::Water,
            EnergyType::Grass,
            EnergyType::Psychic,
            EnergyType::Lightning,
        ];
        let mut mix_a = rich.clone();
        for (b, et) in mix_a_types.iter().enumerate() {
            let def = basic_of_type(*et);
            set_bench(&mut mix_a, P0, b as u8, def);
            attach_basic(&mut mix_a, P0, SlotRef::Bench(b as u8), *et);
        }

        // --- mix_b: Darkness/Metal/Fighting/Colorless/Dragon ---
        let mix_b_types = [
            EnergyType::Darkness,
            EnergyType::Metal,
            EnergyType::Fighting,
            EnergyType::Colorless,
            EnergyType::Dragon,
        ];
        let mut mix_b = rich.clone();
        for (b, et) in mix_b_types.iter().enumerate() {
            let def = basic_of_type(*et);
            set_bench(&mut mix_b, P0, b as u8, def);
            attach_basic(&mut mix_b, P0, SlotRef::Bench(b as u8), *et);
        }

        // --- stadium: Town Store in play ---
        let mut stadium = rich.clone();
        let cid = take_card(&mut stadium, P0, CARD_TOWN_STORE);
        stadium.stadium = Some((P0, cid));

        // --- supporter_played: a Team Rocket Supporter was played this turn ---
        let mut supporter_played = rich.clone();
        let tr = take_card(&mut supporter_played, P0, CARD_TEAM_ROCKETS_ARIANA);
        supporter_played.players[P0 as usize].playing_trainer = Some(tr);
        supporter_played.players[P0 as usize].supporter_played_turn = 2;

        // --- supporter_damaged: supporter played + own damage (Community Center) ---
        let mut supporter_damaged = supporter_played.clone();
        set_active_damage_near_ko(&mut supporter_damaged);

        // --- water_board: Water Active + Water Bench (Surfing Beach) ---
        let mut water_board = rich.clone();
        set_active(&mut water_board, CARD_AQUAFIN);
        for b in 0..2u8 {
            set_bench(&mut water_board, P0, b, CARD_AQUAFIN);
        }
        attach_basic(&mut water_board, P0, SlotRef::Active, EnergyType::Water);
        empty_hand(&mut water_board, P0);
        add_to_hand(&mut water_board, P0, CARD_FIRE_ENERGY);

        // --- psychic_board: many Psychic Pokémon, tiny hand (Mystery Garden) ---
        let mut psychic_board = rich.clone();
        let psy = basic_of_type(EnergyType::Psychic);
        set_active(&mut psychic_board, psy);
        for b in 0..5u8 {
            set_bench(&mut psychic_board, P0, b, psy);
            attach_basic(&mut psychic_board, P0, SlotRef::Bench(b), EnergyType::Psychic);
        }
        empty_hand(&mut psychic_board, P0);
        add_to_hand(&mut psychic_board, P0, CARD_FIRE_ENERGY);

        // --- rare_candy_ready: turn 3, Charmander in play + Charizard ex in hand ---
        let mut rare_candy_ready = rich.clone();
        // Advance to turn 3 (P0 ends turn 2, P1 ends turn 2).
        rare_candy_ready.step(Action::EndOrDone).unwrap();
        rare_candy_ready.step(Action::EndOrDone).unwrap();
        assert_eq!(rare_candy_ready.active_player, P0);
        assert!(rare_candy_ready.turn > 2, "Rare Candy needs turn > 2");
        rare_candy_ready.players[P0 as usize].last_ko_turn = rare_candy_ready.turn - 1;
        set_active(&mut rare_candy_ready, CARD_CHARMANDER_OBF);
        // Ensure Charizard ex is in hand (base fixture already has one, but the
        // two turn draws may have moved cards around; keep at least one).
        let has_charizard = rare_candy_ready.players[P0 as usize]
            .hand
            .as_slice()
            .iter()
            .any(|&c| card_def(rare_candy_ready.cards[c as usize].def_id).id == CARD_CHARIZARD_EX_OBF);
        if !has_charizard {
            add_to_hand(&mut rare_candy_ready, P0, CARD_CHARIZARD_EX_OBF);
        }
        // Trim hand size back to a small, predictable set: charmander/charizard + energy.
        while rare_candy_ready.players[P0 as usize].hand.len() > 4 {
            let c = rare_candy_ready.players[P0 as usize].hand.pop().unwrap();
            rare_candy_ready.players[P0 as usize].lost_zone.push(c);
        }
        let mut rare_candy_damaged = rare_candy_ready.clone();
        set_active_damage_near_ko(&mut rare_candy_damaged);

        Self {
            rich,
            damaged,
            statused,
            no_bench,
            no_opp_bench,
            full_bench,
            short_deck,
            empty_deck,
            solo_hand,
            small_hand,
            big_hand,
            energy_hand,
            endgame,
            mix_a,
            mix_b,
            stadium,
            supporter_played,
            supporter_damaged,
            water_board,
            psychic_board,
            rare_candy_ready,
            rare_candy_damaged,
        }
    }

    fn generic_trainer_boards(&self) -> Vec<(&'static str, &GameState)> {
        vec![
            ("rich", &self.rich),
            ("damaged", &self.damaged),
            ("statused", &self.statused),
            ("no_bench", &self.no_bench),
            ("no_opp_bench", &self.no_opp_bench),
            ("full_bench", &self.full_bench),
            ("endgame", &self.endgame),
            ("solo_hand", &self.solo_hand),
            ("small_hand", &self.small_hand),
            ("big_hand", &self.big_hand),
            ("energy_hand", &self.energy_hand),
            ("mix_a", &self.mix_a),
            ("mix_b", &self.mix_b),
            ("stadium", &self.stadium),
        ]
    }

    fn generic_stadium_boards(&self) -> Vec<(&'static str, &GameState)> {
        vec![
            ("rich", &self.rich),
            ("damaged", &self.damaged),
            ("statused", &self.statused),
            ("no_bench", &self.no_bench),
            ("energy_hand", &self.energy_hand),
            ("stadium", &self.stadium),
            ("supporter_played", &self.supporter_played),
            ("supporter_damaged", &self.supporter_damaged),
            ("water_board", &self.water_board),
            ("psychic_board", &self.psychic_board),
        ]
    }

    fn generic_ability_boards(&self) -> Vec<(&'static str, &GameState)> {
        vec![
            ("rich", &self.rich),
            ("damaged", &self.damaged),
            ("statused", &self.statused),
            ("energy_hand", &self.energy_hand),
            ("small_hand", &self.small_hand),
            ("solo_hand", &self.solo_hand),
            ("stadium", &self.stadium),
            ("mix_a", &self.mix_a),
            ("mix_b", &self.mix_b),
            ("no_bench", &self.no_bench),
            ("full_bench", &self.full_bench),
            ("short_deck", &self.short_deck),
        ]
    }

    fn generic_attack_boards(&self) -> Vec<(&'static str, &GameState)> {
        vec![
            ("rich", &self.rich),
            ("damaged", &self.damaged),
            ("statused", &self.statused),
            ("no_bench", &self.no_bench),
            ("full_bench", &self.full_bench),
            ("short_deck", &self.short_deck),
            ("empty_deck", &self.empty_deck),
        ]
    }
}

// ---------------------------------------------------------------------------
// Deterministic prompt resolution.
// ---------------------------------------------------------------------------

fn is_optional_prompt(step: PendingStep) -> bool {
    // Pending steps whose legal mask includes EndOrDone (i.e. the player may
    // stop early). Mandatory steps must be satisfied before the game advances.
    matches!(
        step,
        PendingStep::SearchDeck { allow_fail_to_find: true, .. }
            | PendingStep::SearchDiscard { allow_done: true, .. }
            | PendingStep::SearchTopDeck { .. }
            | PendingStep::OpponentTopToBench { .. }
            | PendingStep::DiscardHandFiltered { allow_done: true, .. }
            | PendingStep::DiscardHandForDamage { allow_done: true, .. }
            | PendingStep::AttachHandEnergy { allow_done: true, .. }
            | PendingStep::DiscardEnergyForDamage { allow_done: true, .. }
            | PendingStep::MoveDamageTarget { .. }
            | PendingStep::DiscardBasicEnergyFromPlay { .. }
            | PendingStep::ChooseOpponentHandCard { allow_done: true, .. }
            | PendingStep::HandToDeck { .. }
            | PendingStep::DiscardFromTop { .. }
            | PendingStep::TopCardToBottom { .. }
            | PendingStep::ShuffleOwnerDeck { .. }
            | PendingStep::MoveCountersToActive { .. }
            | PendingStep::ChooseRevealedAttack { .. }
            | PendingStep::ChooseRevealedAttackIndex { .. }
            | PendingStep::MoveEnergyAny { .. }
            | PendingStep::MoveEnergyChoice { allow_done: true, .. }
            | PendingStep::MoveOpponentEnergyChoice { allow_done: true, .. }
            | PendingStep::MoveDamageAny { .. }
            | PendingStep::EvolveFromDeckChoose { .. }
            | PendingStep::RevealHandPokemonForDamage { .. }
            | PendingStep::ShuffleBenchToDeck { allow_done: true, .. }
            | PendingStep::MultiTargetDamage { .. }
            | PendingStep::ChooseAttachedEnergyToHand { .. }
    )
}

/// Resolve all interactive prompts after an action with a deterministic policy:
/// choose the first legal non-`EndOrDone` action; for optional steps that repeat
/// (or optional `MoveEnergyAny` loops), stop with `EndOrDone` after the first
/// choice. Asserts invariants after every step.
fn resolve_prompts(
    g: &mut GameState,
    card: CardDefId,
    scenario: &str,
    max_steps: usize,
) -> Result<usize, String> {
    let mut taken: Vec<PendingStep> = Vec::new();
    let mut steps = 0usize;
    while let Some(top) = g.pending.top() {
        if g.is_over() {
            break;
        }
        if steps >= max_steps {
            return Err(format!(
                "prompt resolution exceeded {max_steps} steps (card #{card} {}, scenario {scenario}, pending {top:?})",
                card_def(card).name
            ));
        }
        let mask = g.legal_mask();
        let end_ok = mask[Action::EndOrDone.encode()];
        let mut first_non_end: Option<usize> = None;
        for (idx, &ok) in mask.iter().enumerate() {
            if ok && idx != Action::EndOrDone.encode() {
                first_non_end = Some(idx);
                break;
            }
        }
        let seen = taken.iter().filter(|s| **s == top).count();
        let choose = if end_ok {
            if is_optional_prompt(top) && seen >= 1 {
                Action::EndOrDone.encode()
            } else if let Some(idx) = first_non_end {
                taken.push(top);
                idx
            } else {
                Action::EndOrDone.encode()
            }
        } else if let Some(idx) = first_non_end {
            if seen > 64 {
                return Err(format!(
                    "mandatory prompt {top:?} repeated {} times (card #{card} {}, scenario {scenario})",
                    seen, card_def(card).name
                ));
            }
            taken.push(top);
            idx
        } else {
            return Err(format!(
                "no legal action for pending {top:?} (card #{card} {}, scenario {scenario})",
                card_def(card).name
            ));
        };
        let action = Action::decode(choose).expect("legal action index decodes");
        g.step_index(choose).map_err(|e| {
            format!(
                "prompt action {action:?} failed on {top:?}: {e} (card #{card} {}, scenario {scenario})",
                card_def(card).name
            )
        })?;
        check_invariants(g).map_err(|e| {
            format!(
                "invariant failed after prompt {action:?} (card #{card} {}, scenario {scenario}): {e}",
                card_def(card).name
            )
        })?;
        steps += 1;
    }
    Ok(steps)
}

// ---------------------------------------------------------------------------
// Scenario execution helpers.
// ---------------------------------------------------------------------------

#[derive(Default)]
struct RunStats {
    /// Cards for which at least one natural action was legal and executed.
    attempted: BTreeSet<CardDefId>,
    scenarios: u64,
    legal_actions: u64,
    invariant_checks: u64,
    steps: u64,
}

impl RunStats {
    fn note_check(&mut self) {
        self.invariant_checks += 1;
    }
}

fn check_inv(g: &GameState, stats: &mut RunStats, card: CardDefId, scenario: &str) -> Result<(), String> {
    stats.note_check();
    check_invariants(g).map_err(|e| {
        format!(
            "invariant failed (card #{card} {}, scenario {scenario}): {e}",
            card_def(card).name
        )
    })
}

/// Execute `action` if legal, then resolve prompts and verify invariants.
/// Returns `Ok(true)` when the action was legal and executed, `Ok(false)` when
/// it was illegal on this board. Errors are hard failures and are appended to
/// `errors` by the caller.
fn try_action(
    g: &mut GameState,
    action: Action,
    card: CardDefId,
    scenario: &str,
    stats: &mut RunStats,
    errors: &mut Vec<String>,
) -> bool {
    if g.is_over() {
        return false;
    }
    let mask = g.legal_mask();
    if !mask[action.encode()] {
        return false;
    }
    stats.scenarios += 1;
    stats.legal_actions += 1;
    stats.attempted.insert(card);
    if let Err(e) = g.step(action) {
        errors.push(format!(
            "step failed on {action:?}: {e} (card #{card} {}, scenario {scenario})",
            card_def(card).name
        ));
        return true;
    }
    if let Err(e) = check_inv(g, stats, card, scenario) {
        errors.push(e);
        return true;
    }
    match resolve_prompts(g, card, scenario, 160) {
        Ok(n) => {
            stats.steps += 1 + n as u64;
        }
        Err(e) => errors.push(e),
    }
    true
}

/// Place the card in a fresh hand slot and play it with `SelectHand`.
fn play_trainer_from_hand(
    template: &GameState,
    card: CardDefId,
    name: &str,
    stats: &mut RunStats,
    errors: &mut Vec<String>,
) -> bool {
    let mut g = template.clone();
    let idx = add_to_hand(&mut g, P0, card);
    let scenario = format!("{name}/play");
    try_action(
        &mut g,
        Action::SelectHand(idx),
        card,
        &scenario,
        stats,
        errors,
    )
}

// ---------------------------------------------------------------------------
// Per-kind runners.
// ---------------------------------------------------------------------------

fn run_trainer(
    boards: &Boards,
    card: CardDefId,
    stats: &mut RunStats,
    errors: &mut Vec<String>,
) -> bool {
    let def = card_def(card);
    match def.trainer_kind {
        Some(TrainerKind::Item) | Some(TrainerKind::Supporter) => {
            let mut any_legal = false;
            for (name, board) in boards.generic_trainer_boards() {
                if play_trainer_from_hand(board, card, name, stats, errors) {
                    any_legal = true;
                }
            }
            if card == CARD_RARE_CANDY {
                if play_trainer_from_hand(&boards.rare_candy_ready, card, "rare_candy_ready", stats, errors) {
                    any_legal = true;
                }
            }
            if !any_legal {
                // Targeted fixture for narrow legality cards that no generic
                // board satisfies.
                for (name, board) in targeted_trainer_boards(boards, card) {
                    if play_trainer_from_hand(&board, card, name, stats, errors) {
                        any_legal = true;
                    }
                }
            }
            any_legal
        }
        Some(TrainerKind::Stadium) => run_stadium(boards, card, stats, errors),
        Some(TrainerKind::Tool) => run_tool(boards, card, stats, errors),
        None => false,
    }
}

fn run_stadium(
    boards: &Boards,
    card: CardDefId,
    stats: &mut RunStats,
    errors: &mut Vec<String>,
) -> bool {
    let mut placed = false;
    let mut used = false;
    let mut trials: Vec<(&'static str, &GameState)> = boards.generic_stadium_boards();
    let targeted = targeted_trainer_boards(boards, card);
    for (name, board) in targeted.iter() {
        trials.push((name, board));
    }
    for (name, board) in trials {
        let mut g = board.clone();
        let idx = add_to_hand(&mut g, P0, card);
        let scenario = format!("{name}/play_stadium");
        if !try_action(
            &mut g,
            Action::SelectHand(idx),
            card,
            &scenario,
            stats,
            errors,
        ) {
            continue;
        }
        placed = true;
        // Both players may now use the Stadium's once-per-turn effect.
        if !g.is_over() {
            let scenario = format!("{name}/use_stadium");
            if try_action(&mut g, Action::UseStadium, card, &scenario, stats, errors) {
                used = true;
            }
        }
        // Drive one attack afterwards so passive Stadium query hooks (bench
        // limit, HP, retreat, damage modifiers) are reached as well.
        if !g.is_over() && g.active_player == P0 {
            let scenario = format!("{name}/stadium_attack");
            let _ = try_action(&mut g, Action::Attack(0), card, &scenario, stats, errors);
        }
    }
    let _ = used;
    placed
}

fn run_tool(
    boards: &Boards,
    card: CardDefId,
    stats: &mut RunStats,
    errors: &mut Vec<String>,
) -> bool {
    let candidates: [(&'static str, &GameState); 2] =
        [("rich", &boards.rich), ("damaged", &boards.damaged)];
    let mut placed = false;
    let is_tm = card_def(card).flags.contains(CardFlags::IS_TM_TOOL);
    for (name, board) in candidates {
        let mut g = board.clone();
        // Ensure the Active can pay any TM attack / normal attack cost.
        for et in BASIC_TYPES {
            attach_basic(&mut g, P0, SlotRef::Active, et);
        }
        let idx = add_to_hand(&mut g, P0, card);
        let scenario = format!("{name}/attach_tool");
        if !try_action(
            &mut g,
            Action::PlayHandOnSlot {
                hand_idx: idx,
                slot_idx: 0,
            },
            card,
            &scenario,
            stats,
            errors,
        ) {
            continue;
        }
        placed = true;
        // Drive an attack so passive/reactive Tool hooks are reached. For TM
        // Tools the relevant path is the slot-3 TM attack.
        if is_tm && !g.is_over() {
            let scenario = format!("{name}/tm_attack");
            let _ = try_action(&mut g, Action::Attack(3), card, &scenario, stats, errors);
        }
        if !g.is_over() {
            let scenario = format!("{name}/tool_attack");
            let _ = try_action(&mut g, Action::Attack(0), card, &scenario, stats, errors);
        }
    }
    placed
}

fn run_energy(
    boards: &Boards,
    card: CardDefId,
    stats: &mut RunStats,
    errors: &mut Vec<String>,
) -> bool {
    let candidates: [(&'static str, &GameState); 3] = [
        ("rich", &boards.rich),
        ("damaged", &boards.damaged),
        ("no_bench", &boards.no_bench),
    ];
    let mut attached = false;
    for (name, board) in candidates {
        let mut g = board.clone();
        let idx = add_to_hand(&mut g, P0, card);
        let scenario = format!("{name}/attach_energy");
        if !try_action(
            &mut g,
            Action::PlayHandOnSlot {
                hand_idx: idx,
                slot_idx: 0,
            },
            card,
            &scenario,
            stats,
            errors,
        ) {
            continue;
        }
        attached = true;
        // Attack so the special Energy's provision / query hooks are exercised.
        let scenario = format!("{name}/energy_attack");
        let _ = try_action(&mut g, Action::Attack(0), card, &scenario, stats, errors);
    }
    attached
}

/// Attach enough Energy to `slot` to pay `cost` (and one of every Basic type so
/// type-conditional attack text is reachable).
fn attach_attack_energy(g: &mut GameState, slot: SlotRef, cost: &[EnergyType]) {
    let mut have = [0u8; EnergyType::COUNT];
    for et in BASIC_TYPES {
        attach_basic(g, P0, slot, et);
        have[et.idx()] += 1;
    }
    for &et in cost {
        if et == EnergyType::Colorless {
            continue;
        }
        let want = cost.iter().filter(|&&c| c == et).count() as u8;
        while have[et.idx()] < want {
            attach_basic(g, P0, slot, et);
            have[et.idx()] += 1;
        }
    }
}

fn run_attacks(
    boards: &Boards,
    card: CardDefId,
    stats: &mut RunStats,
    errors: &mut Vec<String>,
) -> bool {
    let def = card_def(card);
    if def.attacks.is_empty() {
        return false;
    }
    let mut any_legal = false;
    let variants = boards.generic_attack_boards();
    for attack_idx in 0..def.attacks.len() {
        let cost = def.attacks[attack_idx].cost;
        for (name, board) in &variants {
            let mut g = (*board).clone();
            set_active(&mut g, card);
            attach_attack_energy(&mut g, SlotRef::Active, cost);
            if *name == "damaged" {
                set_active_damage_near_ko(&mut g);
            }
            let scenario = format!("{name}/attack{attack_idx}");
            if try_action(
                &mut g,
                Action::Attack(attack_idx as u8),
                card,
                &scenario,
                stats,
                errors,
            ) {
                any_legal = true;
            }
        }
    }
    // A few attacks are only legal on special boards (e.g. requiring a
    // particular Stadium/condition); try targeted boards as a fallback.
    if !any_legal {
        for (name, board) in targeted_trainer_boards(boards, card) {
            for attack_idx in 0..def.attacks.len() {
                let mut g = board.clone();
                set_active(&mut g, card);
                attach_attack_energy(&mut g, SlotRef::Active, def.attacks[attack_idx].cost);
                let scenario = format!("{name}/attack{attack_idx}");
                if try_action(
                    &mut g,
                    Action::Attack(attack_idx as u8),
                    card,
                    &scenario,
                    stats,
                    errors,
                ) {
                    any_legal = true;
                }
            }
        }
    }
    any_legal
}

fn run_ability(
    boards: &Boards,
    card: CardDefId,
    stats: &mut RunStats,
    errors: &mut Vec<String>,
) -> bool {
    let mut any_legal = false;
    let variants = boards.generic_ability_boards();
    for (name, board) in variants {
        for on_bench in [false, true] {
            let mut g = board.clone();
            let slot_ref;
            let slot_idx;
            if on_bench {
                // Put the card on the first bench slot (some Abilities only
                // work from the Bench). Ensure the slot is occupied.
                set_bench(&mut g, P0, 0, card);
                slot_ref = SlotRef::Bench(0);
                slot_idx = 1u8;
            } else {
                set_active(&mut g, card);
                slot_ref = SlotRef::Active;
                slot_idx = 0u8;
            }
            // Rainbow Energy on the card so type/energy-gated Abilities are legal.
            for et in BASIC_TYPES {
                attach_basic(&mut g, P0, slot_ref, et);
            }
            if name == "damaged" {
                set_slot_damage_near_ko(&mut g, P0, slot_ref);
            }
            if name == "rich" && card == 893 {
                // Brute Bonnet's Toxic Powder requires the Ancient Booster
                // Energy Capsule Tool attached to itself.
                attach_tool(&mut g, P0, slot_ref, CARD_ANCIENT_BOOSTER_CAPSULE);
            }
            let scenario = format!("{name}/ability_{}", if on_bench { "bench" } else { "active" });
            if try_action(
                &mut g,
                Action::UseAbility(slot_idx),
                card,
                &scenario,
                stats,
                errors,
            ) {
                any_legal = true;
            }
        }
    }
    if !any_legal {
        let mut targeted = targeted_ability_boards(boards, card);
        targeted.extend(targeted_trainer_boards(boards, card));
        for (name, board) in targeted {
            for on_bench in [false, true] {
                let mut g = board.clone();
                let (slot_ref, slot_idx) = if on_bench {
                    set_bench(&mut g, P0, 0, card);
                    (SlotRef::Bench(0), 1u8)
                } else {
                    set_active(&mut g, card);
                    (SlotRef::Active, 0u8)
                };
                for et in BASIC_TYPES {
                    attach_basic(&mut g, P0, slot_ref, et);
                }
                let scenario = format!(
                    "{name}/ability_{}",
                    if on_bench { "bench" } else { "active" }
                );
                if try_action(
                    &mut g,
                    Action::UseAbility(slot_idx),
                    card,
                    &scenario,
                    stats,
                    errors,
                ) {
                    any_legal = true;
                }
            }
        }
    }
    any_legal
}

fn find_pre_evolution(target: CardDefId) -> Option<CardDefId> {
    let def = card_def(target);
    let from = def.evolves_from?;
    let want_stage = match def.stage {
        Stage::Stage2 => Some(Stage::Stage1),
        Stage::Stage1 => Some(Stage::Basic),
        Stage::Basic => None,
    };
    let mut fallback = None;
    for id in 15..NUM_STANDARD_CARDS as CardDefId {
        let d = card_def(id);
        if d.kind == CardKind::Pokemon && d.name_id == from {
            if want_stage.is_none() || Some(d.stage) == want_stage {
                return Some(id);
            }
            if fallback.is_none() {
                fallback = Some(id);
            }
        }
    }
    fallback
}

fn run_evolve(
    boards: &Boards,
    card: CardDefId,
    stats: &mut RunStats,
    errors: &mut Vec<String>,
) -> bool {
    let Some(pre) = find_pre_evolution(card) else {
        return false;
    };
    let mut any_legal = false;
    // Evolution is only legal at turn > 2 (`can_evolve_slot` / mask rule), so
    // use the late-turn fixture (P0's turn 4) for every on-evolve Ability.
    let variants: [(&'static str, &GameState); 2] = [
        ("late_turn", &boards.rare_candy_ready),
        ("late_turn_damaged", &boards.rare_candy_damaged),
    ];
    for (name, board) in variants {
        let mut g = board.clone();
        set_active(&mut g, pre);
        let hand_idx = add_to_hand(&mut g, P0, card);
        if name == "late_turn_damaged" {
            set_active_damage_near_ko(&mut g);
        }
        let scenario = format!("{name}/evolve_into");
        if try_action(
            &mut g,
            Action::PlayHandOnSlot {
                hand_idx,
                slot_idx: 0,
            },
            card,
            &scenario,
            stats,
            errors,
        ) {
            any_legal = true;
        }
    }
    any_legal
}

fn run_bench_ability(
    boards: &Boards,
    card: CardDefId,
    stats: &mut RunStats,
    errors: &mut Vec<String>,
) -> bool {
    let mut any_legal = false;
    let variants: [(&'static str, &GameState); 3] = [
        ("rich", &boards.rich),
        ("damaged", &boards.damaged),
        ("statused", &boards.statused),
    ];
    for (name, board) in variants {
        let mut g = board.clone();
        let hand_idx = add_to_hand(&mut g, P0, card);
        // Playing a Basic Pokémon from hand benched it; prefer the dedicated
        // bench-placement action when legal.
        let scenario = format!("{name}/bench_place");
        let action = if g.legal_mask()[Action::SelectHand(hand_idx).encode()] {
            Action::SelectHand(hand_idx)
        } else {
            continue;
        };
        if try_action(&mut g, action, card, &scenario, stats, errors) {
            any_legal = true;
        }
    }
    any_legal
}

fn set_deck_bottom(g: &mut GameState, player: PlayerId, def: CardDefId) {
    let cid = {
        let pl = &g.players[player as usize];
        pl.deck.get(0)
    };
    if let Some(cid) = cid {
        g.cards[cid as usize].def_id = def;
    } else {
        let cid = take_card(g, player, def);
        g.players[player as usize].deck.push(cid);
    }
}

fn find_evolution_of(card: CardDefId) -> Option<CardDefId> {
    let name = card_def(card).name_id;
    for id in 15..NUM_STANDARD_CARDS as CardDefId {
        let d = card_def(id);
        if d.kind == CardKind::Pokemon && d.evolves_from == Some(name) {
            return Some(id);
        }
    }
    None
}

fn find_basic_pokemon_by_name_prefix(prefix: &str) -> Option<CardDefId> {
    for id in 15..NUM_STANDARD_CARDS as CardDefId {
        let d = card_def(id);
        if d.kind == CardKind::Pokemon && d.stage == Stage::Basic && d.name.starts_with(prefix) {
            return Some(id);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Targeted fixtures for narrow legality conditions
// ---------------------------------------------------------------------------
fn targeted_trainer_boards(
    boards: &Boards,
    card: CardDefId,
) -> Vec<(&'static str, GameState)> {
    let mut out: Vec<(&'static str, GameState)> = Vec::new();
    let mut add = |name: &'static str, g: GameState| out.push((name, g));

    // Team Rocket's Ariana: all own Pokémon in play are Team Rocket's.
    if card == CARD_TEAM_ROCKETS_ARIANA {
        let mut g = boards.rich.clone();
        let tr = team_rocket_basic();
        set_active(&mut g, tr);
        set_bench(&mut g, P0, 0, tr);
        set_bench(&mut g, P0, 1, tr);
        add("tr_board", g);
    }
    // Team Rocket's Giovanni: TR Active + TR Bench.
    if card == 2098 {
        let mut g = boards.rich.clone();
        let tr = team_rocket_basic();
        set_active(&mut g, tr);
        set_bench(&mut g, P0, 0, tr);
        add("tr_board", g);
    }
    // Dragon Elixir: Dragon Active with damage.
    if card == 1697 {
        let mut g = boards.rich.clone();
        let dragon = basic_of_type(EnergyType::Dragon);
        set_active(&mut g, dragon);
        attach_basic(&mut g, P0, SlotRef::Active, EnergyType::Dragon);
        set_active_damage_near_ko(&mut g);
        add("dragon_damaged", g);
    }
    // Wally's Compassion: damaged Mega Evolution Pokémon.
    if card == 2497 {
        let mut g = boards.rich.clone();
        set_active(&mut g, CARD_MEGA_MAWILE_EX);
        set_slot_damage_near_ko(&mut g, P0, SlotRef::Active);
        add("damaged_mega", g);
    }
    // Jacinthe: damaged Psychic Pokémon.
    if card == 2788 {
        let mut g = boards.rich.clone();
        let psy = basic_of_type(EnergyType::Psychic);
        set_bench(&mut g, P0, 0, psy);
        set_slot_damage_near_ko(&mut g, P0, SlotRef::Bench(0));
        add("damaged_psychic", g);
    }
    // Jett: opponent has a Mega Evolution Pokémon ex in play.
    if card == 2961 {
        let mut g = boards.rich.clone();
        set_bench(&mut g, P1, 0, CARD_MEGA_MAWILE_EX);
        add("mega_opp", g);
    }
    // Rosa's Encouragement: own Stage 2 in play (discard energy + prize lead in rich).
    if card == 2792 {
        let mut g = boards.rich.clone();
        set_bench(&mut g, P0, 1, CARD_PYRODRAKE);
        add("stage2_in_play", g);
    }
    // Awakening Drum / Professor Sada's Vitality: own Ancient Pokémon in play.
    if card == 1136 || card == 940 {
        let mut g = boards.rich.clone();
        set_bench(&mut g, P0, 0, CARD_SLITHER_WING_PAR);
        add("ancient_in_play", g);
    }
    // Reboot Pod: own Future Pokémon in play.
    if card == 1152 {
        let mut g = boards.rich.clone();
        let fut = basic_with_flag(CardFlags::IS_FUTURE);
        set_bench(&mut g, P0, 0, fut);
        add("future_in_play", g);
    }
    // Glass Trumpet: Tera in play + benched Colorless + basic Energy in discard.
    if card == 1518 {
        let mut g = boards.rich.clone();
        set_bench(&mut g, P0, 0, CARD_PROBE_TERA_SHIELD);
        set_bench(&mut g, P0, 1, basic_of_type(EnergyType::Colorless));
        add("tera_colorless", g);
    }
    // N's PP Up: benched N's Pokémon + basic Energy in discard.
    if card == 1921 {
        let mut g = boards.rich.clone();
        set_bench(&mut g, P0, 0, ns_basic());
        add("ns_bench", g);
    }
    // Clemont's Quick Wit: damaged Lightning Pokémon.
    if card == 1692 {
        let mut g = boards.rich.clone();
        let lig = basic_of_type(EnergyType::Lightning);
        set_bench(&mut g, P0, 0, lig);
        set_slot_damage_near_ko(&mut g, P0, SlotRef::Bench(0));
        attach_basic(&mut g, P0, SlotRef::Bench(0), EnergyType::Lightning);
        add("lightning_damaged", g);
    }
    // Strange Timepiece: own evolved Psychic Pokémon.
    if card == 2495 {
        let mut g = boards.rich.clone();
        let psy = basic_of_type(EnergyType::Psychic);
        // Put a two-card stack on the Bench with a Psychic top card.
        set_bench(&mut g, P0, 1, psy);
        let cid = take_card(&mut g, P0, psy);
        get_slot_mut(&mut g, P0, SlotRef::Bench(1)).pokemon_stack.push(cid);
        add("evolved_psychic", g);
    }
    out
}

// ---------------------------------------------------------------------------
// Targeted Ability fixtures (conditions that no generic board can satisfy)
// ---------------------------------------------------------------------------
fn targeted_ability_boards(boards: &Boards, card: CardDefId) -> Vec<(&'static str, GameState)> {
    let mut out: Vec<(&'static str, GameState)> = Vec::new();
    let mut push = |name: &'static str, g: GameState| out.push((name, g));

    // Deck-content conditions (the generic run attaches eight Energy from the
    // top of the deck, so the required card is pinned at the bottom of the
    // pile, where it cannot be consumed).
    match card {
        3267 => {
            // Shiinotic Illuminate: a Grass Pokémon must be in the deck.
            let mut g = boards.rich.clone();
            set_deck_bottom(&mut g, P0, CARD_VENOMBUG);
            push("deck_grass_pokemon", g);
        }
        3297 => {
            // Wishiwashi Cowardice: cannot be used on the first turn or the
            // turn it was put into play; use the late-turn fixture.
            push("late_turn", boards.rare_candy_ready.clone());
        }
        260 | 265 | 2638 | 3306 => {
            let mut g = boards.rich.clone();
            set_deck_bottom(&mut g, P0, CARD_LIGHTNING_ENERGY);
            push("deck_lightning", g);
        }
        385 => {
            let mut g = boards.rich.clone();
            set_deck_bottom(&mut g, P0, CARD_GRASS_ENERGY);
            push("deck_grass", g);
        }
        441 => {
            let mut g = boards.rich.clone();
            set_deck_bottom(&mut g, P0, CARD_WATER_ENERGY);
            push("deck_water", g);
        }
        1013 => {
            let mut g = boards.rich.clone();
            set_deck_bottom(&mut g, P0, CARD_TOWN_STORE);
            push("deck_stadium", g);
        }
        1958 => {
            let mut g = boards.rich.clone();
            set_deck_bottom(&mut g, P0, 2090); // Ethan's Adventure
            push("deck_ethans_adventure", g);
        }
        2070 => {
            let mut g = boards.rich.clone();
            set_deck_bottom(&mut g, P0, CARD_METAL_ENERGY);
            push("deck_metal_or_psychic", g);
        }
        2751 => {
            let mut g = boards.rich.clone();
            set_deck_bottom(&mut g, P0, CARD_PSYCHIC_ENERGY);
            push("deck_psychic", g);
        }
        3170 => {
            let mut g = boards.rich.clone();
            set_deck_bottom(&mut g, P0, CARD_METAL_ENERGY);
            push("deck_metal", g);
        }
        _ => {}
    }

    match card {
        // Oricorio (PAL 33): Active must be a damaged Evolution Pokémon while
        // Oricorio itself sits on the Bench.
        413 => {
            let mut g = boards.rich.clone();
            set_active(&mut g, CARD_BLAZEFOX);
            set_active_damage_near_ko(&mut g);
            push("evolved_active_damaged", g);
        }
        // Thwackey: Active must be a Festival Lead Pokémon (Dipplin).
        1171 => {
            let mut g = boards.rich.clone();
            set_active(&mut g, CARD_DIPPLIN_TWM);
            push("festival_active", g);
        }
        // Meowstic: opponent has a Bench and Chill Teaser Toy is in hand.
        1610 => {
            let mut g = boards.rich.clone();
            add_to_hand(&mut g, P0, CARD_CHILL_TEASER_TOY);
            push("hand_toy", g);
        }
        // Lunatone: Solrock in play + Basic Fighting Energy in hand.
        2444 => {
            let mut g = boards.rich.clone();
            set_bench(&mut g, P0, 1, CARD_SOLROCK);
            add_to_hand(&mut g, P0, CARD_FIGHTING_ENERGY);
            push("solrock_and_fighting", g);
        }
        // Ludicolo: Grass Mega Evolution ex in play + damaged own Pokémon.
        2504 => {
            let mut g = boards.rich.clone();
            set_bench(&mut g, P0, 0, CARD_AQUAFIN);
            set_slot_damage_near_ko(&mut g, P0, SlotRef::Bench(0));
            set_bench(&mut g, P0, 1, 2373); // Mega Venusaur ex (Grass)
            push("mega_grass_and_damage", g);
        }
        // Oricorio ex: Fire Mega Evolution ex in play + Fire Energy in hand +
        // Fire Pokémon on the Bench.
        2515 => {
            let mut g = boards.rich.clone();
            set_bench(&mut g, P0, 0, 2392); // Mega Camerupt ex (Fire)
            set_bench(&mut g, P0, 1, CARD_EMBERLING);
            add_to_hand(&mut g, P0, CARD_FIRE_ENERGY);
            push("mega_fire_and_fire_bench", g);
        }
        // Linoone: it must be on the Bench and a Mega Evolution ex must be in play.
        2579 => {
            let mut g = boards.rich.clone();
            set_active(&mut g, CARD_MEGA_MAWILE_EX);
            push("mega_in_play", g);
        }
        // Larry's Komala: on the Bench, any Basic Energy in hand, and a
        // "Larry's" Pokémon is Active.
        2705 => {
            let mut g = boards.rich.clone();
            let larry = find_basic_pokemon_by_name_prefix("Larry's")
                .unwrap_or(CARD_EMBERLING);
            set_active(&mut g, larry);
            add_to_hand(&mut g, P0, CARD_FIRE_ENERGY);
            push("larry_active", g);
        }
        // Phantump: turn > 2 and an evolving card for Phantump is in hand.
        2834 => {
            let mut g = boards.rare_candy_ready.clone();
            if let Some(evo) = find_evolution_of(card) {
                add_to_hand(&mut g, P0, evo);
            }
            push("phantump_hand_evolving", g);
        }
        // Archeops: opponent must have an evolved Pokémon in play (stack len 2).
        2240 => {
            let mut g = boards.rich.clone();
            let cid = take_card(&mut g, P1, CARD_TITAN_EX);
            get_slot_mut(&mut g, P1, SlotRef::Active).pokemon_stack.push(cid);
            push("opp_evolved_active", g);
        }
        // Legendary birds trio: all three must be in play; the tested one is
        // moved to the Active spot by the runner and the other two stay Benched.
        3076 | 3083 | 3120 => {
            let (a, b, c) = match card {
                3076 => (3076u16, 3083u16, 3120u16), // Moltres -> Articuno, Zapdos
                3083 => (3083u16, 3076u16, 3120u16), // Articuno -> Moltres, Zapdos
                _ => (3120u16, 3076u16, 3083u16),    // Zapdos -> Moltres, Articuno
            };
            let _ = a;
            let mut g = boards.rich.clone();
            set_bench(&mut g, P0, 0, b);
            set_bench(&mut g, P0, 1, c);
            empty_hand(&mut g, P0);
            for et in BASIC_TYPES {
                add_to_hand(&mut g, P0, basic_energy_for(et));
            }
            push("legendary_birds", g);
            let _ = a;
        }
        _ => {}
    }
    out
}

// ---------------------------------------------------------------------------
// Ledger: scripted cards that provably have no action-hook activation path.
// ---------------------------------------------------------------------------

/// Scripted Tools: the engine attaches Tools directly when played from hand
/// (`PlayHandOnSlot`), never through `play_trainer`/`use_stadium`/etc. Their
/// scripts run only through passive `query_*`/react hooks (or the TM attack
/// hook for Technical Machines). They are still exercised on-board by
/// `run_tool` (attach + attack) and never expected in the six hook counters.
fn is_hook_only_tool(card: CardDefId) -> bool {
    let d = card_def(card);
    d.kind == CardKind::Trainer && d.trainer_kind == Some(TrainerKind::Tool) && d.script != 0
}

/// Scripted Special Energies: attached directly by the engine; scripts run
/// through `query_special_energy` / `on_energy_attached`. Exercised on-board by
/// `run_energy` (attach + attack).
fn is_hook_only_energy(card: CardDefId) -> bool {
    let d = card_def(card);
    d.kind == CardKind::Energy
        && !d.flags.contains(CardFlags::IS_BASIC_ENERGY)
        && d.script != 0
}

/// Fossil Dolls are scripted Items that the engine plays directly onto the
/// Bench as 60-HP Basic Pokémon (`play_trainer_from_hand` short-circuits on
/// `IS_FOSSIL_DOLL` before the script hook). They are exercised by `run_trainer`
/// (played onto the Bench) but never enter `play_trainer`.
fn is_hook_only_fossil(card: CardDefId) -> bool {
    let d = card_def(card);
    d.kind == CardKind::Trainer
        && d.trainer_kind == Some(TrainerKind::Item)
        && d.flags.contains(CardFlags::IS_FOSSIL_DOLL)
        && d.script != 0
}

/// Passive Stadiums have no once-per-turn `use_stadium` / `can_use_stadium`
/// branch: their scripts run through passive query/trigger hooks (bench limit,
/// HP, retreat, damage, prize delta, ...). They are exercised on-board by
/// `run_stadium` (played into the Stadium zone) and by the attack drivers, but
/// they never call the Stadium action hook. This ledger is exhaustive and
/// checked for staleness: if a Stadium gains a once-per-turn action, the test
/// fails until it is removed from the list.
const PASSIVE_STADIUMS: &[CardDefId] = &[
    351,  // Beach Court
    362,  // Mesagoza
    554,  // Calamitous Snowy Mountain
    555,  // Calamitous Wasteland
    566,  // Practice Studio
    766,  // Pokémon League Headquarters
    1143, // Full Metal Lab
    1150, // Perilous Jungle
    1309, // Jamming Tower
    1383, // Neutralization Zone
    1514, // Area Zero Underdepths
    1702, // Gravity Mountain
    1705, // Lively Stadium
    1920, // N's Castle
    1922, // Postwick
    2091, // Granite Cave
    2104, // Team Rocket's Watchtower
    2293, // Paradise Resort
    2485, // Forest of Vitality
    2494, // Risky Ruins
    2582, // Battle Cage
    2585, // Dizzying Valley
    2710, // Nighttime Mine
    2871, // Ange Floette
    3059, // Legendary Pyroduct
    3060, // Legendary Summit
    3061, // Legendary Trench
];

fn is_hook_only_stadium(card: CardDefId) -> bool {
    let d = card_def(card);
    d.kind == CardKind::Trainer
        && d.trainer_kind == Some(TrainerKind::Stadium)
        && d.script != 0
        && PASSIVE_STADIUMS.contains(&card)
}

// ---------------------------------------------------------------------------
// Main matrix.
// ---------------------------------------------------------------------------

struct MatrixReport {
    stats: RunStats,
    errors: Vec<String>,
    hook_only: Vec<CardDefId>,
    action_cards: Vec<CardDefId>,
}

fn run_matrix() -> MatrixReport {
    init_standard();
    coverage::reset();
    let boards = Boards::build();

    let scripted: Vec<CardDefId> = coverage::scripted_card_ids();
    let mut stats = RunStats::default();
    let mut errors: Vec<String> = Vec::new();
    let mut hook_only: Vec<CardDefId> = Vec::new();
    let mut action_cards: Vec<CardDefId> = Vec::new();

    for card in scripted {
        let def = card_def(card);
        let mut attempted = false;
        match def.kind {
            CardKind::Trainer => match def.trainer_kind {
                Some(TrainerKind::Item) | Some(TrainerKind::Supporter) => {
                    attempted = run_trainer(&boards, card, &mut stats, &mut errors);
                }
                Some(TrainerKind::Stadium) => {
                    attempted = run_stadium(&boards, card, &mut stats, &mut errors);
                }
                Some(TrainerKind::Tool) => {
                    attempted = run_tool(&boards, card, &mut stats, &mut errors);
                }
                None => {}
            },
            CardKind::Energy => {
                attempted = run_energy(&boards, card, &mut stats, &mut errors);
            }
            CardKind::Pokemon => {
                let has_attack = !def.attacks.is_empty();
                let has_active_ability = def.flags.contains(CardFlags::HAS_ACTIVE_ABILITY);
                let has_evolve_ability = def.flags.contains(CardFlags::HAS_ON_EVOLVE_ABILITY);
                let has_bench_ability = def.flags.contains(CardFlags::HAS_ON_BENCH_ABILITY);
                if has_attack {
                    attempted |= run_attacks(&boards, card, &mut stats, &mut errors);
                }
                if has_active_ability {
                    attempted |= run_ability(&boards, card, &mut stats, &mut errors);
                }
                if has_evolve_ability {
                    attempted |= run_evolve(&boards, card, &mut stats, &mut errors);
                }
                if has_bench_ability {
                    attempted |= run_bench_ability(&boards, card, &mut stats, &mut errors);
                }

            }
        }
        if is_hook_only_tool(card)
            || is_hook_only_energy(card)
            || is_hook_only_fossil(card)
            || is_hook_only_stadium(card)
        {
            hook_only.push(card);
        } else {
            action_cards.push(card);
        }
        let _ = attempted;
    }

    MatrixReport {
        stats,
        errors,
        hook_only,
        action_cards,
    }
}

#[test]
fn scenario_matrix_invariants_and_activation() {
    let report = run_matrix();

    println!(
        "scenario matrix: {} scripted cards | {} action cards | {} hook-only (ledger) | {} legal actions across {} scenarios | {} invariant checks | {} steps",
        coverage::scripted_card_ids().len(),
        report.action_cards.len(),
        report.hook_only.len(),
        report.stats.legal_actions,
        report.stats.scenarios,
        report.stats.invariant_checks,
        report.stats.steps,
    );

    // Every scenario failure is a hard test failure (this part needs no
    // `coverage` feature).
    assert!(
        report.errors.is_empty(),
        "scenario matrix found {} invariant/step/prompt failures:\n{}",
        report.errors.len(),
        report.errors.join("\n")
    );

    // 1) Every action-capable scripted card must have had at least one legal
    //    natural action executed on one of its boards.
    let not_attempted: Vec<CardDefId> = report
        .action_cards
        .iter()
        .copied()
        .filter(|c| !report.stats.attempted.contains(c))
        .collect();
    if !not_attempted.is_empty() {
        let mut lines = Vec::new();
        for id in &not_attempted {
            let d = card_def(*id);
            lines.push(format!("  #{id:<5} {:<28} [{:?}]", d.name, d.kind));
        }
        panic!(
            "{} action-capable scripted cards were never legally attempted:\n{}",
            not_attempted.len(),
            lines.join("\n")
        );
    }

    // 2) Ledger cards are exercised on-board (attach / play / attack) even
    //    though they have no action-hook activation slot.
    let ledger_unattempted: Vec<CardDefId> = report
        .hook_only
        .iter()
        .copied()
        .filter(|c| !report.stats.attempted.contains(c))
        .collect();
    if !ledger_unattempted.is_empty() {
        let mut lines = Vec::new();
        for id in &ledger_unattempted {
            let d = card_def(*id);
            lines.push(format!("  #{id:<5} {:<28}", d.name));
        }
        panic!(
            "{} hook-only ledger cards were never exercised on-board:\n{}",
            ledger_unattempted.len(),
            lines.join("\n")
        );
    }

    // 3) With `coverage` enabled, verify hook activation exactly.
    #[cfg(feature = "coverage")]
    {
        let sum = coverage::summary();
        let never = coverage::never_activated_scripted_card_ids();
        let never_set: BTreeSet<CardDefId> = never.iter().copied().collect();
        let hook_only_set: BTreeSet<CardDefId> = report.hook_only.iter().copied().collect();

        println!(
            "coverage: {}/{} activated ({:.1}%), {} never activated",
            sum.activated,
            sum.scripted_total,
            if sum.scripted_total > 0 {
                100.0 * sum.activated as f64 / sum.scripted_total as f64
            } else {
                0.0
            },
            sum.never,
        );
        let mut per_kind = String::new();
        for kind in HookKind::ALL {
            let idx = kind.index();
            per_kind.push_str(&format!(
                "{}={}/{} ",
                kind.label(),
                sum.per_kind[idx],
                sum.per_kind_cards[idx]
            ));
        }
        println!("per-kind events/distinct: {per_kind}");
        let (mut tools, mut energies, mut fossils, mut stadiums) = (0usize, 0usize, 0usize, 0usize);
        for &id in &report.hook_only {
            if is_hook_only_tool(id) {
                tools += 1;
            } else if is_hook_only_energy(id) {
                energies += 1;
            } else if is_hook_only_fossil(id) {
                fossils += 1;
            } else if is_hook_only_stadium(id) {
                stadiums += 1;
            }
        }
        println!(
            "never-activated ledger: {tools} tools + {energies} special energies + {fossils} fossil dolls + {stadiums} passive stadiums = {}",
            report.hook_only.len()
        );

        // 3a) Every expected action hook must actually fire for its card.
        let mut missing_hooks: Vec<String> = Vec::new();
        for &id in &report.action_cards {
            let def = card_def(id);
            let mut expected: Vec<HookKind> = Vec::new();
            match def.kind {
                CardKind::Trainer => match def.trainer_kind {
                    Some(TrainerKind::Item) | Some(TrainerKind::Supporter) => {
                        expected.push(HookKind::Trainer)
                    }
                    Some(TrainerKind::Stadium) => expected.push(HookKind::Stadium),
                    _ => {}
                },
                CardKind::Pokemon => {
                    if !def.attacks.is_empty() {
                        expected.push(HookKind::Attack);
                    }
                    if def.flags.contains(CardFlags::HAS_ACTIVE_ABILITY) {
                        expected.push(HookKind::Ability);
                    }
                    if def.flags.contains(CardFlags::HAS_ON_EVOLVE_ABILITY) {
                        expected.push(HookKind::Evolve);
                    }
                    if def.flags.contains(CardFlags::HAS_ON_BENCH_ABILITY) {
                        expected.push(HookKind::Bench);
                    }
                }
                CardKind::Energy => {}
            }
            let counts = coverage::card_counts(id);
            for kind in expected {
                if counts[kind.index()] == 0 {
                    missing_hooks.push(format!(
                        "  #{id:<5} {:<28} expected {} hook, got counts={counts:?}",
                        def.name,
                        kind.label()
                    ));
                }
            }
        }
        assert!(
            missing_hooks.is_empty(),
            "{} expected hook activations were not reached:\n{}",
            missing_hooks.len(),
            missing_hooks.join("\n")
        );

        // 3b) The exact never-activated set must equal the documented ledger.
        let unexpected: Vec<CardDefId> = never
            .iter()
            .copied()
            .filter(|c| !hook_only_set.contains(c))
            .collect();
        let stale: Vec<CardDefId> = hook_only_set
            .iter()
            .copied()
            .filter(|c| !never_set.contains(c))
            .collect();
        if !unexpected.is_empty() || !stale.is_empty() {
            let mut lines = Vec::new();
            for id in &unexpected {
                let d = card_def(*id);
                lines.push(format!("  NEVER but not in ledger: #{id} {}", d.name));
            }
            for id in &stale {
                let d = card_def(*id);
                lines.push(format!("  LEDGERED but activated: #{id} {}", d.name));
            }
            panic!(
                "never-activated set diverges from hook-only ledger ({} unexpected, {} stale):\n{}",
                unexpected.len(),
                stale.len(),
                lines.join("\n")
            );
        }
        assert!(sum.activated > 0, "coverage recorded no activations");
    }
    #[cfg(not(feature = "coverage"))]
    {
        println!(
            "note: built without `--features coverage`; invariants and on-board attempts were verified, \
             but hook activation was not. Re-run with `cargo test --release -p ct-sets --features coverage --test scenario_matrix -- --nocapture`."
        );
    }
}
