//! Deterministic tests for the Sun & Moon base set (SUM) historical pilot:
//! data/ID pipeline, Fairy type + Basic Fairy Energy, GX rule box / GX attacks,
//! special energies, Trainers, and representative SUM scripts/hooks.

use ct_core::action::Action;
use ct_core::cards::{
    card_def, CARD_EMBERLING, CARD_FIRE_ENERGY, CARD_GRASS_ENERGY, CARD_PSYCHIC_ENERGY,
};
use ct_core::effect::{get_slot, get_slot_mut, heal_slot, query_retreat_cost};
use ct_core::pending::{CardFilter, PendingStep};
use ct_core::state::{GamePhase, GameState};
use ct_core::types::{
    CardDefId, CardFlags, EnergyType, PlayerId, SlotRef, SpecialConditions as SC,
};
use ct_sets::decks::{lookup_print, parse_ptcgl_decklist};
use ct_sets::generated_cards::{CARD_FAIRY_ENERGY, CARD_METAL_ENERGY, NUM_STANDARD_CARDS};
use ct_sets::init_standard;

const P0: PlayerId = 0;
const P1: PlayerId = 1;

// Sun & Moon base set (SUM) CardDefIds used by these tests.
const SUM_SPINDA: CardDefId = 3233;
const SUM_TAUROS_GX: CardDefId = 3231;
const SUM_EEVEE: CardDefId = 3232;
const SUM_DECIDUEYE_GX: CardDefId = 3247;
const SUM_HAU: CardDefId = 3248;
const SUM_LILLIE: CardDefId = 3250;
const SUM_POISON_BARB: CardDefId = 3251;
const SUM_PROFESSOR_KUKUI: CardDefId = 3252;
const SUM_ROTOM_DEX: CardDefId = 3254;
const SUM_TEAM_SKULL_GRUNT: CardDefId = 3255;
const SUM_DOUBLE_COLORLESS: CardDefId = 3257;
const SUM_RAINBOW_ENERGY: CardDefId = 3258;
const SUM_LUNALA_GX: CardDefId = 3263;
const SUM_SOLGALEO_GX: CardDefId = 3265;
const SUM_SHIINOTIC: CardDefId = 3267;
const SUM_BIG_MALASADA: CardDefId = 3246;
const SUM_WISHIWASHI: CardDefId = 3297;
const SUM_ARAQUANID: CardDefId = 3299;
const SUM_PYUKUMUKU: CardDefId = 3300;
const SUM_TOXAPEX: CardDefId = 3317;
const SUM_PALOSSAND: CardDefId = 3329;
const SUM_ALOLAN_DUGTRIO: CardDefId = 3341;
const SUM_SNUBBULL: CardDefId = 3344;
const SUM_GRANBULL: CardDefId = 3345;
const SUM_CUTIEFLY: CardDefId = 3346;
const SUM_RIBOMBEE: CardDefId = 3347;

fn finish_setup(g: &mut GameState) {
    let mut guard = 0;
    while g.phase == GamePhase::Setup && guard < 200 {
        guard += 1;
        let mask = g.legal_mask();
        if mask[Action::EndOrDone.encode()] {
            g.step(Action::EndOrDone).unwrap();
        } else {
            let idx = mask.iter().position(|&b| b).expect("setup deadlock");
            g.step_index(idx).unwrap();
        }
    }
    assert_eq!(g.phase, GamePhase::PlayerTurn);
}

fn started(p0_active: CardDefId, p1_active: CardDefId, seed: u64) -> GameState {
    let mut d0 = [CARD_FIRE_ENERGY; 60];
    d0[0] = CARD_EMBERLING;
    d0[1] = CARD_EMBERLING;
    let mut d1 = [CARD_FIRE_ENERGY; 60];
    d1[0] = CARD_EMBERLING;
    d1[1] = CARD_EMBERLING;
    let mut g = GameState::new_with_fixed_order(d0, d1, 1, seed);
    finish_setup(&mut g);
    // P1 is the first player and passes turn 1 -> P0 starts turn 2.
    g.step(Action::EndOrDone).unwrap();
    assert_eq!(g.active_player, P0);
    assert_eq!(g.turn, 2);
    set_active(&mut g, P0, p0_active);
    set_active(&mut g, P1, p1_active);
    g
}

fn set_active(g: &mut GameState, player: PlayerId, def: CardDefId) {
    let cid = g.players[player as usize]
        .active
        .top_card()
        .expect("active must exist");
    g.cards[cid as usize].def_id = def;
}

fn clear_hand(g: &mut GameState, player: PlayerId) {
    while let Some(c) = g.players[player as usize].hand.pop() {
        g.players[player as usize].lost_zone.push(c);
    }
}

fn add_hand(g: &mut GameState, player: PlayerId, def: CardDefId) -> u8 {
    let cid = g.players[player as usize].deck.pop().expect("deck empty");
    g.cards[cid as usize].def_id = def;
    let pl = &mut g.players[player as usize];
    pl.hand.push(cid);
    (pl.hand.len() - 1) as u8
}

fn add_energy(g: &mut GameState, player: PlayerId, slot: SlotRef, def: CardDefId) {
    let cid = g.players[player as usize].deck.pop().expect("deck empty");
    g.cards[cid as usize].def_id = def;
    get_slot_mut(g, player, slot).energies.push(cid);
}

fn add_tool(g: &mut GameState, player: PlayerId, slot: SlotRef, def: CardDefId) {
    let cid = g.players[player as usize].deck.pop().expect("deck empty");
    g.cards[cid as usize].def_id = def;
    get_slot_mut(g, player, slot).tools.push(cid);
}

fn add_bench(g: &mut GameState, player: PlayerId, def: CardDefId) {
    let cid = g.players[player as usize].deck.pop().expect("deck empty");
    g.cards[cid as usize].def_id = def;
    let b = g.players[player as usize]
        .first_empty_bench()
        .expect("bench full");
    let slot = &mut g.players[player as usize].bench[b];
    slot.pokemon_stack.push(cid);
    slot.played_turn = 0;
}

fn energy_count(ids: &[u8], g: &GameState, def: CardDefId) -> usize {
    ids.iter()
        .filter(|&&c| g.cards[c as usize].def_id == def)
        .count()
}

#[test]
fn sum_pipeline_marks_fairy_and_gx_metadata() {
    init_standard();
    assert_eq!(NUM_STANDARD_CARDS, 3354);

    // SUM print lookup + legacy A-mark rotation flag + Basic Fairy Energy.
    assert_eq!(lookup_print("SUM", "172"), Some(CARD_FAIRY_ENERGY));
    assert_eq!(lookup_print("SUM", "12"), Some(SUM_DECIDUEYE_GX));
    let fairy = card_def(CARD_FAIRY_ENERGY);
    assert_eq!(fairy.energy_type, EnergyType::Fairy);
    assert!(fairy.flags.contains(CardFlags::IS_BASIC_ENERGY));
    assert!(fairy.flags.contains(CardFlags::IS_ROTATED));

    for id in [SUM_SNUBBULL, SUM_GRANBULL, SUM_CUTIEFLY, SUM_RIBOMBEE] {
        assert_eq!(card_def(id).energy_type, EnergyType::Fairy);
    }

    // 11 unique GX Pokémon: 2 prizes, GX + Rule Box flags, not modern ex.
    let gx_ids = [
        3231u16, 3242, 3247, 3259, 3260, 3262, 3263, 3264, 3265, 3279, 3295,
    ];
    for id in gx_ids {
        let def = card_def(id);
        assert_eq!(def.prize_value, 2, "{}", def.name);
        assert!(def.flags.contains(CardFlags::IS_GX), "{}", def.name);
        assert!(def.flags.contains(CardFlags::IS_RULE_BOX), "{}", def.name);
        assert!(!def.flags.contains(CardFlags::IS_EX), "{}", def.name);
        assert!(
            def.attacks.iter().any(|a| a.is_gx),
            "{} should have a GX attack",
            def.name
        );
    }
    assert!(card_def(SUM_DECIDUEYE_GX).attacks[1].is_gx);

    // PTCGL decklist importer recognizes the new Basic Fairy Energy name and print.
    let mut deck = String::new();
    for _ in 0..60 {
        deck.push_str("1 Basic {Y} Energy SUM 172\n");
    }
    let parsed = parse_ptcgl_decklist(&deck).expect("fairy deck should parse");
    assert_eq!(parsed[0], CARD_FAIRY_ENERGY);
}

#[test]
fn sum_fairy_and_special_energy_provision() {
    init_standard();

    // Basic Fairy Energy pays a printed Fairy cost (Snubbull Reckless Charge).
    let mut g = started(SUM_SNUBBULL, CARD_EMBERLING, 2);
    add_energy(&mut g, P0, SlotRef::Active, CARD_FAIRY_ENERGY);
    assert!(
        g.legal_mask()[Action::Attack(0).encode()],
        "Basic Fairy Energy must pay a Fairy attack cost"
    );

    // Double Colorless Energy provides two Colorless (Tauros GX Horn Attack CC).
    let mut g = started(SUM_TAUROS_GX, CARD_EMBERLING, 3);
    add_energy(&mut g, P0, SlotRef::Active, SUM_DOUBLE_COLORLESS);
    assert!(
        g.legal_mask()[Action::Attack(1).encode()],
        "Double Colorless Energy must pay CC"
    );
    let mut g = started(SUM_TAUROS_GX, CARD_EMBERLING, 4);
    add_energy(&mut g, P0, SlotRef::Active, CARD_FIRE_ENERGY);
    assert!(
        !g.legal_mask()[Action::Attack(1).encode()],
        "one single Energy cannot pay CC"
    );

    // Rainbow Energy provides one Energy of any type (Snubbull Fairy cost).
    let mut g = started(SUM_SNUBBULL, CARD_EMBERLING, 5);
    add_energy(&mut g, P0, SlotRef::Active, SUM_RAINBOW_ENERGY);
    assert!(
        g.legal_mask()[Action::Attack(0).encode()],
        "Rainbow Energy must pay a single Fairy cost"
    );

    // Attaching Rainbow Energy from hand puts 1 damage counter on that Pokémon.
    let mut g = started(CARD_EMBERLING, CARD_EMBERLING, 6);
    let h = add_hand(&mut g, P0, SUM_RAINBOW_ENERGY);
    g.step(Action::PlayHandOnSlot {
        hand_idx: h,
        slot_idx: 0,
    })
    .unwrap();
    assert_eq!(g.players[P0 as usize].active.damage, 10);
    assert_eq!(g.players[P0 as usize].active.energies.len(), 1);
}

#[test]
fn gx_attack_once_per_game_and_gx_prizes() {
    init_standard();

    // Using a GX attack consumes this player's one-per-game GX attack.
    let mut g = started(SUM_TAUROS_GX, CARD_EMBERLING, 7);
    add_energy(&mut g, P0, SlotRef::Active, CARD_FIRE_ENERGY);
    add_energy(&mut g, P0, SlotRef::Active, CARD_FIRE_ENERGY);
    assert!(g.legal_mask()[Action::Attack(2).encode()]);
    g.step(Action::Attack(2)).unwrap();
    assert!(g.players[P0 as usize].gx_used);
    // Finish P1's turn and get back to P0's next turn.
    while g.active_player != P0 {
        g.step(Action::EndOrDone).unwrap();
    }
    assert!(!g.legal_mask()[Action::Attack(2).encode()], "GX attack used twice");
    assert!(g.legal_mask()[Action::Attack(1).encode()], "non-GX attack must remain legal");

    // KOing a Pokémon-GX awards 2 Prizes (Solgaleo GX Sunsteel Strike 230 vs Tauros GX 180).
    let mut g = started(SUM_SOLGALEO_GX, SUM_TAUROS_GX, 8);
    add_bench(&mut g, P1, CARD_EMBERLING);
    for _ in 0..3 {
        add_energy(&mut g, P0, SlotRef::Active, CARD_METAL_ENERGY);
    }
    assert!(g.legal_mask()[Action::Attack(0).encode()]);
    g.step(Action::Attack(0)).unwrap();
    let mut guard = 0;
    while g.players[P0 as usize].prizes_left() > 4 && guard < 20 {
        guard += 1;
        let mask = g.legal_mask();
        let idx = mask.iter().position(|&b| b).expect("expected prize prompt");
        g.step_index(idx).unwrap();
    }
    assert_eq!(g.players[P0 as usize].prizes_left(), 4, "GX KO must award 2 Prizes");
}

#[test]
fn sum_trainers_and_choice_effects() {
    init_standard();

    // Hau: draw 3.
    let mut g = started(CARD_EMBERLING, CARD_EMBERLING, 11);
    clear_hand(&mut g, P0);
    let deck_before = g.players[P0 as usize].deck.len();
    let h = add_hand(&mut g, P0, SUM_HAU);
    g.step(Action::SelectHand(h)).unwrap();
    assert_eq!(g.players[P0 as usize].hand.len(), 3);
    assert_eq!(g.players[P0 as usize].deck.len(), deck_before - 4);

    // Lillie: first turn draws until 8 in hand (P0's first turn is turn 2 here).
    let mut g = started(CARD_EMBERLING, CARD_EMBERLING, 12);
    clear_hand(&mut g, P0);
    let h = add_hand(&mut g, P0, SUM_LILLIE);
    g.step(Action::SelectHand(h)).unwrap();
    assert_eq!(g.players[P0 as usize].hand.len(), 8);

    // Professor Kukui: draw 2, and this turn's attacks do +20.
    let mut g = started(CARD_EMBERLING, SUM_TAUROS_GX, 13);
    add_energy(&mut g, P0, SlotRef::Active, CARD_FIRE_ENERGY);
    clear_hand(&mut g, P0);
    let h = add_hand(&mut g, P0, SUM_PROFESSOR_KUKUI);
    g.step(Action::SelectHand(h)).unwrap();
    assert_eq!(g.players[P0 as usize].hand.len(), 2);
    g.step(Action::Attack(0)).unwrap();
    assert_eq!(g.players[P1 as usize].active.damage, 50, "Ember Tap 30 + Kukui 20");

    // Team Skull Grunt: opponent reveals hand; discard 2 Energy from it.
    let mut g = started(CARD_EMBERLING, CARD_EMBERLING, 14);
    clear_hand(&mut g, P0);
    clear_hand(&mut g, P1);
    add_hand(&mut g, P1, CARD_FIRE_ENERGY);
    add_hand(&mut g, P1, CARD_FIRE_ENERGY);
    let h = add_hand(&mut g, P0, SUM_TEAM_SKULL_GRUNT);
    g.step(Action::SelectHand(h)).unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::ChooseOpponentHandCard { .. })
    ));
    while matches!(
        g.pending.top(),
        Some(PendingStep::ChooseOpponentHandCard { .. })
    ) {
        let mask = g.legal_mask();
        let idx = mask.iter().position(|&b| b).expect("no legal discard target");
        g.step_index(idx).unwrap();
    }
    assert!(g.players[P1 as usize].hand.is_empty());
    assert_eq!(
        energy_count(g.players[P1 as usize].discard.as_slice(), &g, CARD_FIRE_ENERGY),
        2
    );

    // Big Malasada: heal 20 and remove a Special Condition from Active.
    let mut g = started(CARD_EMBERLING, CARD_EMBERLING, 15);
    clear_hand(&mut g, P0);
    g.players[P0 as usize].active.damage = 50;
    g.players[P0 as usize].active.conditions.apply(SC::POISONED);
    let h = add_hand(&mut g, P0, SUM_BIG_MALASADA);
    g.step(Action::SelectHand(h)).unwrap();
    assert_eq!(g.players[P0 as usize].active.damage, 30);
    assert!(matches!(g.pending.top(), Some(PendingStep::ChooseOption { .. })));
    g.step(Action::SelectNumber(0)).unwrap();
    assert!(g.players[P0 as usize].active.conditions.is_empty());

    // Rotom Dex: keep the same number of face-down Prizes, total cards conserved.
    let mut g = started(CARD_EMBERLING, CARD_EMBERLING, 16);
    clear_hand(&mut g, P0);
    let h = add_hand(&mut g, P0, SUM_ROTOM_DEX);
    // add_hand popped the Dex card from the deck into hand; measure after that.
    let before = g.players[P0 as usize].deck.len() + g.players[P0 as usize].prizes_left();
    g.step(Action::SelectHand(h)).unwrap();
    let after = g.players[P0 as usize].deck.len() + g.players[P0 as usize].prizes_left();
    assert_eq!(before, after);
    assert_eq!(g.players[P0 as usize].prizes_left(), 6);
    for slot in &g.players[P0 as usize].prizes {
        assert!(!slot.face_up && slot.card.is_some());
    }
}

#[test]
fn sum_reactive_abilities_and_poison_barb() {
    init_standard();

    // Poison Barb: holder is Active and damaged by an attack -> attacker Poisoned.
    let mut g = started(CARD_EMBERLING, SUM_TAUROS_GX, 21);
    add_energy(&mut g, P0, SlotRef::Active, CARD_FIRE_ENERGY);
    add_tool(&mut g, P1, SlotRef::Active, SUM_POISON_BARB);
    g.step(Action::Attack(0)).unwrap();
    assert!(
        g.players[P0 as usize]
            .active
            .conditions
            .has(SC::POISONED)
    );

    // Pyukumuku Innards Out: KO by opponent attack places 6 damage counters on
    // the Attacking Pokémon (Emberling 70 HP survives 60).
    let mut g = started(CARD_EMBERLING, SUM_PYUKUMUKU, 22);
    add_bench(&mut g, P1, CARD_EMBERLING);
    add_energy(&mut g, P0, SlotRef::Active, CARD_FIRE_ENERGY);
    g.players[P1 as usize].active.damage = 50;
    g.step(Action::Attack(0)).unwrap();
    assert_eq!(g.players[P0 as usize].active.damage, 60);

    // Araquanid Water Bubble: prevent Fire attack damage.
    let mut g = started(CARD_EMBERLING, SUM_ARAQUANID, 23);
    add_energy(&mut g, P0, SlotRef::Active, CARD_FIRE_ENERGY);
    g.step(Action::Attack(0)).unwrap();
    assert_eq!(g.players[P1 as usize].active.damage, 0);

    // Palossand Wall of Sand: -20 attack damage.
    let mut g = started(CARD_EMBERLING, SUM_PALOSSAND, 24);
    add_energy(&mut g, P0, SlotRef::Active, CARD_FIRE_ENERGY);
    g.step(Action::Attack(0)).unwrap();
    assert_eq!(g.players[P1 as usize].active.damage, 10);
}

#[test]
fn sum_retreat_abilities_and_lunala_gx() {
    init_standard();

    // Toxapex Toxic Spikes: opponent's new Active is Poisoned after a retreat.
    let mut g = started(CARD_EMBERLING, SUM_TOXAPEX, 31);
    add_bench(&mut g, P0, CARD_EMBERLING);
    add_energy(&mut g, P0, SlotRef::Active, CARD_FIRE_ENERGY);
    g.step(Action::RetreatToBench(0)).unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::DiscardRetreatEnergy { .. })
    ));
    g.step(Action::SelectActiveEnergy(0)).unwrap();
    assert!(g.players[P0 as usize].active.conditions.has(SC::POISONED));

    // Alolan Dugtrio Tangling Hair: opponent's Active Retreat Cost is +1.
    let g = started(CARD_EMBERLING, SUM_ALOLAN_DUGTRIO, 32);
    assert_eq!(query_retreat_cost(&g, P0), 2);
    let g = started(CARD_EMBERLING, CARD_EMBERLING, 33);
    assert_eq!(query_retreat_cost(&g, P0), 1);

    // Lunala GX Moongeist Beam: the Defending Pokémon cannot be healed next turn.
    let mut g = started(SUM_LUNALA_GX, SUM_TAUROS_GX, 34);
    for _ in 0..4 {
        add_energy(&mut g, P0, SlotRef::Active, CARD_PSYCHIC_ENERGY);
    }
    g.step(Action::Attack(0)).unwrap();
    assert_eq!(g.players[P1 as usize].active.damage, 120);
    let healed = heal_slot(&mut g, P1, SlotRef::Active, 50);
    assert_eq!(healed, 0);
    assert_eq!(g.players[P1 as usize].active.damage, 120);

    // Lunar Fall GX: KO 1 opponent Basic non-GX; opponent's benched GX is not selectable.
    let mut g = started(SUM_LUNALA_GX, CARD_EMBERLING, 35);
    add_bench(&mut g, P1, SUM_TAUROS_GX);
    for _ in 0..3 {
        add_energy(&mut g, P0, SlotRef::Active, CARD_PSYCHIC_ENERGY);
    }
    g.step(Action::Attack(1)).unwrap();
    let mask = g.legal_mask();
    assert!(mask[Action::SelectSlot(0).encode()], "Basic non-GX Active must be targetable");
    assert!(
        !mask[Action::SelectSlot(1).encode()],
        "benched Pokémon-GX must not be targetable by Lunar Fall GX"
    );
    g.step(Action::SelectSlot(0)).unwrap();
    assert!(g.players[P1 as usize].active.is_empty() || g.players[P1 as usize].active.damage >= 60);
}

#[test]
fn sum_eevee_energy_evolution_and_other_attacks() {
    init_standard();

    // Eevee Energy Evolution: attach a Basic Fire Energy, search a Fire evolution
    // of Eevee (Flareon ex PRE 14) and put it onto Eevee.
    let mut g = started(SUM_EEVEE, CARD_EMBERLING, 41);
    clear_hand(&mut g, P0);
    let h = add_hand(&mut g, P0, CARD_FIRE_ENERGY);
    // Put Flareon ex (PRE 14, id 1722) into the deck after taking the Energy.
    let cid = g.players[P0 as usize].deck.pop().unwrap();
    g.cards[cid as usize].def_id = 1722;
    g.players[P0 as usize].deck.push(cid);
    g.step(Action::PlayHandOnSlot {
        hand_idx: h,
        slot_idx: 0,
    })
    .unwrap();
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::SearchDeck {
            filter: CardFilter::EvolvesFromOfType(_, EnergyType::Fire),
            ..
        })
    ));
    let mask = g.legal_mask();
    let idx = (0..mask.len())
        .find(|&i| mask[i] && matches!(Action::decode(i), Some(Action::SelectDeck(_))))
        .expect("expected a valid evolution search");
    g.step_index(idx).unwrap();
    assert_eq!(
        g.cards[g.players[P0 as usize].active.top_card().unwrap() as usize].def_id,
        1722
    );

    // Tauros GX Mad Bull GX scales by damage counters on itself (30 per counter).
    let mut g = started(SUM_TAUROS_GX, SUM_TAUROS_GX, 42);
    add_energy(&mut g, P0, SlotRef::Active, CARD_FIRE_ENERGY);
    add_energy(&mut g, P0, SlotRef::Active, CARD_FIRE_ENERGY);
    g.players[P0 as usize].active.damage = 20;
    g.step(Action::Attack(2)).unwrap();
    assert_eq!(g.players[P1 as usize].active.damage, 60);

    // Spinda Teeter Punch applies Confused; both-active Confusion Wave applies to both.
    let mut g = started(SUM_SPINDA, CARD_EMBERLING, 43);
    add_energy(&mut g, P0, SlotRef::Active, CARD_FIRE_ENERGY);
    g.step(Action::Attack(0)).unwrap();
    assert!(g.players[P1 as usize].active.conditions.has(SC::CONFUSED));

    // Cutiefly Fairy Wing: damage plus a coin-flip damage shield modifier.
    let mut g = started(SUM_CUTIEFLY, SUM_TAUROS_GX, 44);
    add_energy(&mut g, P0, SlotRef::Active, CARD_FAIRY_ENERGY);
    g.step(Action::Attack(0)).unwrap();
    assert_eq!(g.players[P1 as usize].active.damage, 10);
    assert!(get_slot(&g, P0, SlotRef::Active)
        .modifiers
        .as_slice()
        .iter()
        .any(|m| m.kind == ct_core::state::ModifierKind::CoinFlipPreventDamageNextTurn));
}

#[test]
fn sum_search_and_ability_smoke() {
    init_standard();

    // Shiinotic Illuminate searches a Grass Pokémon into hand.
    let mut g = started(SUM_SHIINOTIC, CARD_EMBERLING, 51);
    let cid = g.players[P0 as usize].deck.pop().unwrap();
    g.cards[cid as usize].def_id = CARD_GRASS_ENERGY;
    g.players[P0 as usize].deck.push(cid);
    let grass = g.players[P0 as usize].deck.pop().unwrap();
    g.cards[grass as usize].def_id = 3229; // Caterpie (Grass Basic)
    g.players[P0 as usize].deck.push(grass);
    assert!(g.legal_mask()[Action::UseAbility(0).encode()]);
    g.step(Action::UseAbility(0)).unwrap();
    assert!(matches!(g.pending.top(), Some(PendingStep::SearchDeck { .. })));
    let mask = g.legal_mask();
    let idx = (0..mask.len())
        .find(|&i| mask[i] && matches!(Action::decode(i), Some(Action::SelectDeck(_))))
        .expect("expected Grass search");
    g.step_index(idx).unwrap();
    assert!(g.players[P0 as usize]
        .hand
        .as_slice()
        .iter()
        .any(|&c| g.cards[c as usize].def_id == 3229));

    // Wishiwashi Cowardice: after turn > 2, returns itself to hand and discards attachments.
    let mut g = started(CARD_EMBERLING, CARD_EMBERLING, 52);
    // advance to P0's second turn (turn 4)
    g.step(Action::EndOrDone).unwrap();
    g.step(Action::EndOrDone).unwrap();
    assert!(g.turn > 2);
    set_active(&mut g, P0, SUM_WISHIWASHI);
    add_bench(&mut g, P0, CARD_EMBERLING);
    add_energy(&mut g, P0, SlotRef::Active, CARD_FIRE_ENERGY);
    assert!(g.legal_mask()[Action::UseAbility(0).encode()]);
    g.step(Action::UseAbility(0)).unwrap();
    assert!(g.players[P0 as usize]
        .hand
        .as_slice()
        .iter()
        .any(|&c| g.cards[c as usize].def_id == SUM_WISHIWASHI));
    assert_eq!(g.players[P0 as usize].active.energies.len(), 0);
}
