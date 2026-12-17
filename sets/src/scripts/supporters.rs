//! Standard Supporter card scripts shard (all Supporters from `tools/gen_carddb/shards/supporters.json`).
//!
//! Note: 6 Supporters are already scripted in `sets/src/standard.rs` and are intentionally
//! skipped here: Arven (350), Judge (360), Professor's Research (373), Boss's Orders (552),
//! Iono (565), Professor Sada's Vitality (940).

use ct_core::cards::{CardDef, card_def};
use ct_core::effect::{get_slot, get_slot_mut, matches_card_filter, matches_slot_filter};
use ct_core::pending::{CardFilter, DiscardDest, PendingStep, SearchDest, SlotFilter};
use ct_core::state::GameState;
use ct_core::types::{
    CardDefId, CardFlags, CardKind, EnergyType, MAX_SLOTS, PRIZE_COUNT, PlayerId, SlotRef,
    SpecialConditions, opponent,
};

use crate::generated_cards::NUM_STANDARD_CARDS;
use crate::primitives;

// CardDefId constants for Standard Supporters implemented in this shard.
const CARD_DAISYS_HELP: CardDefId = 176;
const CARD_KATY: CardDefId = 361;
const CARD_MIRIAM: CardDefId = 363;
const CARD_NEMONA: CardDefId = 364;
const CARD_YOUNGSTER: CardDefId = 380;
const CARD_CLAVELL: CardDefId = 557;
const CARD_FALKNER: CardDefId = 560;
const CARD_GIACOMO: CardDefId = 562;
const CARD_GRUSHA: CardDefId = 564;
const CARD_BRASSIUS: CardDefId = 761;
const CARD_RYME: CardDefId = 768;
const CARD_LARRY: CardDefId = 935;
const CARD_MELA: CardDefId = 937;
const CARD_NORMAN: CardDefId = 938;
const CARD_PARASOL_LADY: CardDefId = 939;
const CARD_ROARK: CardDefId = 943;
const CARD_SHAUNTAL: CardDefId = 944;
const CARD_ATTICUS: CardDefId = 991;
const CARD_CLIVE: CardDefId = 992;
const CARD_MORTYS_CONVICTION: CardDefId = 1149;
const CARD_CARETAKER: CardDefId = 1300;
const CARD_CARMINE: CardDefId = 1301;
const CARD_COMMUNITY_CENTER: CardDefId = 1302;
const CARD_COOK: CardDefId = 1303;
const CARD_LUCIAN: CardDefId = 1313;
const CARD_CASSIOPEIA: CardDefId = 1379;
const CARD_XEROSICS_MACHINATIONS: CardDefId = 1387;
const CARD_LACEY: CardDefId = 1522;
const CARD_CLEMONTS_QUICK_WIT: CardDefId = 1692;
const CARD_DRASNA: CardDefId = 1698;
const CARD_AMARYS: CardDefId = 1764;
const CARD_TYME: CardDefId = 1715;
const CARD_SURFER: CardDefId = 1712;
const CARD_FRIENDS_IN_PALDEA: CardDefId = 1766;
const CARD_LARRYS_SKILL: CardDefId = 1768;
const CARD_BILLY_AND_ONARE: CardDefId = 1913;
const CARD_IRISS_FIGHTING_SPIRIT: CardDefId = 1917;
const CARD_EMCEES_HYPE: CardDefId = 2088;
const CARD_TEAM_ROCKETS_ARIANA: CardDefId = 2095;
const CARD_FENNEL: CardDefId = 2187;
const CARD_CHEREN: CardDefId = 2270;
const CARD_HARLEQUIN: CardDefId = 2271;
const CARD_PICNICKER: CardDefId = 2318;
const CARD_CIPHERMANIACS_CODEBREAKING: CardDefId = 1140;

const SCRIPTED_SUPPORTERS: [CardDefId; 43] = [
    CARD_DAISYS_HELP,
    CARD_KATY,
    CARD_MIRIAM,
    CARD_NEMONA,
    CARD_YOUNGSTER,
    CARD_CLAVELL,
    CARD_FALKNER,
    CARD_GIACOMO,
    CARD_GRUSHA,
    CARD_BRASSIUS,
    CARD_RYME,
    CARD_LARRY,
    CARD_MELA,
    CARD_NORMAN,
    CARD_PARASOL_LADY,
    CARD_ROARK,
    CARD_SHAUNTAL,
    CARD_ATTICUS,
    CARD_CLIVE,
    CARD_MORTYS_CONVICTION,
    CARD_CARETAKER,
    CARD_CARMINE,
    CARD_COOK,
    CARD_LUCIAN,
    CARD_CASSIOPEIA,
    CARD_XEROSICS_MACHINATIONS,
    CARD_LACEY,
    CARD_CLEMONTS_QUICK_WIT,
    CARD_DRASNA,
    CARD_SURFER,
    CARD_FRIENDS_IN_PALDEA,
    CARD_LARRYS_SKILL,
    CARD_BILLY_AND_ONARE,
    CARD_IRISS_FIGHTING_SPIRIT,
    CARD_EMCEES_HYPE,
    CARD_TEAM_ROCKETS_ARIANA,
    CARD_FENNEL,
    CARD_CHEREN,
    CARD_HARLEQUIN,
    CARD_PICNICKER,
    CARD_CIPHERMANIACS_CODEBREAKING,
    CARD_AMARYS,
    CARD_TYME,
];

pub const fn patch(cards: &mut [CardDef; NUM_STANDARD_CARDS]) {
    let mut i = 0;
    while i < SCRIPTED_SUPPORTERS.len() {
        let id = SCRIPTED_SUPPORTERS[i];
        cards[id as usize].script = id;
        i += 1;
    }
}

#[inline]
fn player_has_discard_match(state: &GameState, player: PlayerId, filter: CardFilter) -> bool {
    state.players[player as usize]
        .discard
        .as_slice()
        .iter()
        .any(|&c| matches_card_filter(state.cards[c as usize].def_id, filter))
}

#[inline]
fn player_has_slot_match(state: &GameState, player: PlayerId, filter: SlotFilter) -> bool {
    (0..MAX_SLOTS).any(|s| {
        matches_slot_filter(state, player, SlotRef::from_index(s).unwrap(), filter)
    })
}

#[inline]
fn player_has_any_energy_in_play(state: &GameState, player: PlayerId) -> bool {
    (0..MAX_SLOTS).any(|s| {
        !get_slot(state, player, SlotRef::from_index(s).unwrap())
            .energies
            .is_empty()
    })
}

#[inline]
fn player_has_special_energy_in_play(state: &GameState, player: PlayerId) -> bool {
    (0..MAX_SLOTS).any(|s| {
        get_slot(state, player, SlotRef::from_index(s).unwrap())
            .energies
            .as_slice()
            .iter()
            .any(|&e| {
                !card_def(state.cards[e as usize].def_id)
                    .flags
                    .contains(CardFlags::IS_BASIC_ENERGY)
            })
    })
}

#[inline]
const fn is_team_rockets_pokemon(def_id: CardDefId) -> bool {
    matches!(
        def_id,
        1941 | 1945
            | 1946
            | 1956
            | 1962
            | 1963
            | 1976
            | 1995
            | 1997
            | 1998
            | 1999
            | 2004
            | 2005
            | 2006
            | 2007
            | 2010
            | 2012
            | 2013
            | 2014
            | 2019
            | 2020
            | 2021
            | 2037
            | 2038
            | 2039
            | 2040
            | 2041
            | 2042
            | 2043
            | 2044
            | 2045
            | 2046
            | 2047
            | 2048
            | 2049
            | 2050
            | 2051
            | 2052
            | 2053
            | 2072
            | 2073
            | 2074
            | 2075
            | 2078
            | 2079
            | 2080
    )
}

#[inline]
fn all_team_rockets_in_play(state: &GameState, player: PlayerId) -> bool {
    let mut has_any = false;
    for s in 0..MAX_SLOTS {
        let slot = get_slot(state, player, SlotRef::from_index(s).unwrap());
        if let Some(top) = slot.top_card() {
            has_any = true;
            if !is_team_rockets_pokemon(state.cards[top as usize].def_id) {
                return false;
            }
        }
    }
    has_any
}

pub fn can_play(state: &GameState, player: PlayerId, def_id: CardDefId) -> Option<bool> {
    let pl = &state.players[player as usize];
    let opp = &state.players[opponent(player) as usize];

    match def_id {
        CARD_CIPHERMANIACS_CODEBREAKING => Some(!pl.deck.is_empty()),

        CARD_DAISYS_HELP
        | CARD_NEMONA
        | CARD_FRIENDS_IN_PALDEA
        | CARD_CHEREN
        | CARD_PICNICKER
        | CARD_FALKNER
        | CARD_NORMAN
        | CARD_EMCEES_HYPE
        | CARD_BILLY_AND_ONARE
        | CARD_CARETAKER
        | CARD_CLAVELL
        | CARD_LARRY
        | CARD_LARRYS_SKILL => Some(!pl.deck.is_empty()),

        CARD_CLIVE => Some(!pl.deck.is_empty() && !opp.hand.is_empty()),

        CARD_KATY
        | CARD_YOUNGSTER
        | CARD_BRASSIUS
        | CARD_PARASOL_LADY
        | CARD_LACEY
        | CARD_DRASNA => Some(pl.hand.len() > 1 || !pl.deck.is_empty()),

        CARD_CARMINE => Some(!pl.deck.is_empty() || pl.hand.len() > 1),

        CARD_HARLEQUIN => {
            Some(!pl.hand.is_empty() || !pl.deck.is_empty() || !opp.hand.is_empty() || !opp.deck.is_empty())
        }

        CARD_LUCIAN => Some(pl.hand.len() > 1 || !opp.hand.is_empty()),

        CARD_ATTICUS => Some(
            opp.active.conditions.has(SpecialConditions::POISONED)
                && (pl.hand.len() > 1 || !pl.deck.is_empty()),
        ),

        CARD_GRUSHA => {
            let target = if player_has_any_energy_in_play(state, player) {
                5
            } else {
                7
            };
            Some(pl.hand.len().saturating_sub(1) < target && !pl.deck.is_empty())
        }

        CARD_TEAM_ROCKETS_ARIANA => {
            let target = if all_team_rockets_in_play(state, player) {
                8
            } else {
                5
            };
            Some(pl.hand.len().saturating_sub(1) < target && !pl.deck.is_empty())
        }

        CARD_MORTYS_CONVICTION => {
            Some(pl.hand.len() >= 2 && opp.bench_count() > 0 && !pl.deck.is_empty())
        }

        CARD_IRISS_FIGHTING_SPIRIT => {
            Some(pl.hand.len() >= 2 && pl.hand.len() - 2 < 6 && !pl.deck.is_empty())
        }

        CARD_MIRIAM => Some(player_has_discard_match(state, player, CardFilter::AnyPokemon)),

        CARD_ROARK => {
            Some(!pl.deck.is_empty() || player_has_discard_match(state, player, CardFilter::BasicEnergy))
        }

        CARD_MELA => Some(
            pl.last_ko_turn > 0
                && pl.last_ko_turn + 1 == state.turn
                && pl.has_any_pokemon_in_play()
                && player_has_discard_match(
                    state,
                    player,
                    CardFilter::BasicEnergyOfType(EnergyType::Fire),
                ),
        ),

        CARD_GIACOMO => Some(player_has_special_energy_in_play(state, opponent(player))),

        CARD_RYME => Some(!pl.deck.is_empty() || opp.bench_count() > 0),

        CARD_SHAUNTAL => Some(opp.bench_count() > 0 || pl.bench_count() > 0),

        CARD_SURFER => Some(pl.bench_count() > 0),

        CARD_COOK => Some(pl.active.damage > 0),

        CARD_FENNEL => Some(player_has_slot_match(state, player, SlotFilter::HasDamage)),

        CARD_CLEMONTS_QUICK_WIT => Some((0..MAX_SLOTS).any(|s| {
            let sref = SlotRef::from_index(s).unwrap();
            matches_slot_filter(state, player, sref, SlotFilter::IsType(EnergyType::Lightning))
                && get_slot(state, player, sref).damage > 0
        })),

        CARD_CASSIOPEIA => Some(pl.hand.len() == 1 && !pl.deck.is_empty()),

        CARD_XEROSICS_MACHINATIONS => Some(opp.hand.len() > 3),

        CARD_TYME => Some(pl.hand.as_slice().iter().any(|&c| {
            card_def(state.cards[c as usize].def_id).kind == CardKind::Pokemon
        })),
        _ => None,
    }
}

pub fn play(state: &mut GameState, player: PlayerId, def_id: CardDefId) -> bool {
    let opp = opponent(player);
    match def_id {
        CARD_DAISYS_HELP => {
            primitives::draw_cards(state, player, 2);
            for i in 0..PRIZE_COUNT {
                let Some(cid) = state.players[player as usize].prizes[i].card else {
                    continue;
                };
                let def_id = state.cards[cid as usize].def_id;
                state.players[player as usize].own_prizes_seen[i] = Some(def_id);
            }
            true
        }
        CARD_TYME => {
            let pos = state.players[player as usize]
                .hand
                .as_slice()
                .iter()
                .position(|&c| {
                    card_def(state.cards[c as usize].def_id).kind == CardKind::Pokemon
                });
            if let Some(p) = pos {
                let c = state.players[player as usize].hand.get(p).unwrap();
                let hp = card_def(state.cards[c as usize].def_id).hp;
                let guess = state.rng.gen_range(351) as u16;
                if guess == hp {
                    primitives::draw_cards(state, opponent(player), 4);
                } else {
                    primitives::draw_cards(state, player, 4);
                }
            }
            true
        }
        CARD_AMARYS => {
            // Draw 4; the end-of-turn hand discard is handled by `on_end_turn`.
            primitives::draw_cards(state, player, 4);
            true
        }
        CARD_NEMONA | CARD_FRIENDS_IN_PALDEA | CARD_CHEREN => {
            primitives::draw_cards(state, player, 3);
            true
        }
        CARD_PICNICKER => {
            let count = if state.rng.flip_coin() { 4 } else { 2 };
            primitives::draw_cards(state, player, count);
            true
        }
        CARD_CIPHERMANIACS_CODEBREAKING => {
            state.pending.push(PendingStep::SearchDeck {
                player,
                filter: CardFilter::Any,
                remaining: 2,
                dest: SearchDest::TopDeck,
                allow_fail_to_find: true,
                shuffle_after: true,
            });
            true
        }
        CARD_FALKNER => {
            let count = if matches!(state.stadium, Some((owner, _)) if owner == player) {
                4
            } else {
                2
            };
            primitives::draw_cards(state, player, count);
            true
        }
        CARD_NORMAN => {
            let opp_is_ex = state.players[opp as usize]
                .active
                .top_card()
                .is_some_and(|id| {
                    card_def(state.cards[id as usize].def_id)
                        .flags
                        .contains(CardFlags::IS_EX)
                });
            primitives::draw_cards(state, player, if opp_is_ex { 4 } else { 2 });
            true
        }
        CARD_EMCEES_HYPE | CARD_LACEY => {
            let opp_low_prizes = state.players[opp as usize].prizes_left() <= 3;
            if def_id == CARD_EMCEES_HYPE {
                primitives::draw_cards(state, player, if opp_low_prizes { 4 } else { 2 });
            } else {
                primitives::shuffle_hand_and_draw(state, player, if opp_low_prizes { 8 } else { 4 });
            }
            true
        }
        CARD_BILLY_AND_ONARE => {
            for _ in 0..2 {
                if let Some(c) = state.players[player as usize].deck.pop() {
                    state.players[player as usize].hand.push(c);
                }
            }
            if state.players[player as usize].hand.len() >= 10 {
                primitives::draw_cards(state, player, 2);
            }
            true
        }
        CARD_CARETAKER => {
            let mut drew_any = false;
            for _ in 0..2 {
                if let Some(c) = state.players[player as usize].deck.pop() {
                    state.players[player as usize].hand.push(c);
                    drew_any = true;
                }
            }
            let community_center = matches!(
                state.stadium,
                Some((_, stad_inst)) if state.cards[stad_inst as usize].def_id == CARD_COMMUNITY_CENTER
            );
            if drew_any && community_center {
                if let Some(c) = state.players[player as usize].playing_trainer.take() {
                    state.players[player as usize].deck.push(c);
                    state
                        .rng
                        .shuffle(state.players[player as usize].deck.as_mut_slice());
                }
            }
            true
        }
        CARD_CLIVE => {
            let sup_count = state.players[opp as usize]
                .hand
                .as_slice()
                .iter()
                .filter(|&&c| matches_card_filter(state.cards[c as usize].def_id, CardFilter::Supporter))
                .count();
            let draw_n = sup_count.saturating_mul(2).min(60) as u8;
            if draw_n > 0 {
                primitives::draw_cards(state, player, draw_n);
            }
            true
        }
        CARD_KATY => {
            state.pending.push(PendingStep::FinishEndTurn);
            primitives::shuffle_hand_and_draw(state, player, 8);
            true
        }
        CARD_YOUNGSTER => {
            primitives::shuffle_hand_and_draw(state, player, 5);
            true
        }
        CARD_BRASSIUS => {
            let count = (state.players[player as usize].hand.len() as u8).saturating_add(1);
            primitives::shuffle_hand_and_draw(state, player, count);
            true
        }
        CARD_PARASOL_LADY => {
            let count = if state.turn == 2 && player != state.first_player {
                8
            } else {
                4
            };
            primitives::shuffle_hand_and_draw(state, player, count);
            true
        }
        CARD_ATTICUS => {
            primitives::shuffle_hand_and_draw(state, player, 7);
            true
        }
        CARD_DRASNA => {
            let count = if state.rng.flip_coin() { 8 } else { 3 };
            primitives::shuffle_hand_and_draw(state, player, count);
            true
        }
        CARD_HARLEQUIN => {
            let (my_draw, opp_draw) = if state.rng.flip_coin() { (5, 3) } else { (3, 5) };
            primitives::shuffle_hand_and_draw(state, opp, opp_draw);
            primitives::shuffle_hand_and_draw(state, player, my_draw);
            true
        }
        CARD_LUCIAN => {
            let my_draw = if state.rng.flip_coin() { 6 } else { 3 };
            let opp_draw = if state.rng.flip_coin() { 6 } else { 3 };
            state.pending.push(PendingStep::BottomHandAndDraw {
                player: opp,
                count: opp_draw,
            });
            state.pending.push(PendingStep::BottomHandAndDraw {
                player,
                count: my_draw,
            });
            true
        }
        CARD_CARMINE => {
            // Note: T1 going-first bypass is gated by `core/src/effect.rs` can_play_trainer.
            primitives::discard_hand_and_draw(state, player, 5);
            true
        }
        CARD_GRUSHA => {
            let target = if player_has_any_energy_in_play(state, player) {
                5
            } else {
                7
            };
            primitives::draw_up_to(state, player, target);
            true
        }
        CARD_TEAM_ROCKETS_ARIANA => {
            let target = if all_team_rockets_in_play(state, player) {
                8
            } else {
                5
            };
            primitives::draw_up_to(state, player, target);
            true
        }
        CARD_MORTYS_CONVICTION => {
            let draw_n = state.players[opp as usize].bench_count() as u8;
            primitives::draw_cards(state, player, draw_n);
            state.pending.push(PendingStep::DiscardHand {
                player,
                remaining: 1,
            });
            true
        }
        CARD_IRISS_FIGHTING_SPIRIT => {
            state.pending.push(PendingStep::DrawUpTo {
                player,
                target_hand_size: 6,
            });
            state.pending.push(PendingStep::DiscardHand {
                player,
                remaining: 1,
            });
            true
        }
        CARD_CLAVELL => {
            primitives::search_deck_to_hand(
                state,
                player,
                CardFilter::BasicPokemonMaxHp(120),
                3,
                true,
            );
            true
        }
        CARD_LARRY => {
            if state.rng.flip_coin() {
                primitives::search_deck_to_hand(state, player, CardFilter::AnyPokemon, 2, true);
            } else {
                primitives::search_deck_to_hand(state, player, CardFilter::BasicPokemon, 1, true);
            }
            true
        }
        CARD_CASSIOPEIA => {
            primitives::search_deck_to_hand(state, player, CardFilter::Any, 2, true);
            true
        }
        CARD_LARRYS_SKILL => {
            primitives::search_deck_to_hand(state, player, CardFilter::BasicEnergy, 1, true);
            primitives::search_deck_to_hand(state, player, CardFilter::Supporter, 1, true);
            primitives::search_deck_to_hand(state, player, CardFilter::AnyPokemon, 1, true);
            primitives::discard_hand_and_draw(state, player, 0);
            true
        }
        CARD_MIRIAM => {
            primitives::draw_cards(state, player, 3);
            state.pending.push(PendingStep::SearchDiscard {
                player,
                filter: CardFilter::AnyPokemon,
                remaining: 4,
                dest: DiscardDest::ShuffleIntoDeck,
                allow_done: true,
                shuffle_after: true,
            });
            state.pending.push(PendingStep::SearchDiscard {
                player,
                filter: CardFilter::AnyPokemon,
                remaining: 1,
                dest: DiscardDest::ShuffleIntoDeck,
                allow_done: false,
                shuffle_after: false,
            });
            true
        }
        CARD_ROARK => {
            if player_has_discard_match(state, player, CardFilter::BasicEnergy) {
                primitives::recover_from_discard_to_hand(
                    state,
                    player,
                    CardFilter::BasicEnergy,
                    1,
                    false,
                );
            }
            primitives::draw_cards(state, player, 2);
            true
        }
        CARD_MELA => {
            state.pending.push(PendingStep::DrawUpTo {
                player,
                target_hand_size: 6,
            });
            state.pending.push(PendingStep::SearchDiscard {
                player,
                filter: CardFilter::BasicEnergyOfType(EnergyType::Fire),
                remaining: 1,
                dest: DiscardDest::AttachToOwnPokemon {
                    slot_filter: SlotFilter::Any,
                    damage_counters_after: 0,
                },
                allow_done: false,
                shuffle_after: false,
            });
            true
        }
        CARD_GIACOMO => {
            for s in 0..MAX_SLOTS {
                let sref = SlotRef::from_index(s).unwrap();
                let slot = get_slot(state, opp, sref);
                let mut spec_idx = None;
                for (i, &e) in slot.energies.as_slice().iter().enumerate() {
                    if !card_def(state.cards[e as usize].def_id)
                        .flags
                        .contains(CardFlags::IS_BASIC_ENERGY)
                    {
                        spec_idx = Some(i);
                        break;
                    }
                }
                if let Some(idx) = spec_idx {
                    let card = get_slot_mut(state, opp, sref).energies.remove_at(idx).unwrap();
                    state.players[opp as usize].discard.push(card);
                }
            }
            true
        }
        CARD_RYME => {
            if state.players[opp as usize].bench_count() > 0 {
                state.pending.push(PendingStep::GustSwitch {
                    chooser: opp,
                    target_player: opp,
                });
            }
            primitives::draw_cards(state, player, 3);
            true
        }
        CARD_SHAUNTAL => {
            if state.rng.flip_coin() {
                if state.players[opp as usize].bench_count() > 0 {
                    primitives::gust_switch_opponent(state, player);
                }
            } else if state.players[player as usize].bench_count() > 0 {
                primitives::switch_self(state, player);
            }
            true
        }
        CARD_SURFER => {
            state.pending.push(PendingStep::DrawUpTo {
                player,
                target_hand_size: 5,
            });
            primitives::switch_self(state, player);
            true
        }
        CARD_COOK => {
            let active = &mut state.players[player as usize].active;
            active.damage = active.damage.saturating_sub(70);
            true
        }
        CARD_FENNEL => {
            for s in 0..MAX_SLOTS {
                let slot = get_slot_mut(state, player, SlotRef::from_index(s).unwrap());
                if !slot.is_empty() {
                    slot.damage = slot.damage.saturating_sub(40);
                }
            }
            true
        }
        CARD_CLEMONTS_QUICK_WIT => {
            for s in 0..MAX_SLOTS {
                let sref = SlotRef::from_index(s).unwrap();
                if matches_slot_filter(state, player, sref, SlotFilter::IsType(EnergyType::Lightning))
                {
                    let slot = get_slot_mut(state, player, sref);
                    slot.damage = slot.damage.saturating_sub(60);
                }
            }
            true
        }
        CARD_XEROSICS_MACHINATIONS => {
            let to_discard = state.players[opp as usize].hand.len().saturating_sub(3) as u8;
            if to_discard > 0 {
                state.pending.push(PendingStep::DiscardHand {
                    player: opp,
                    remaining: to_discard,
                });
            }
            true
        }
        _ => false,
    }
}

// TODO(engine): Remaining 46 Standard Supporters requiring additional core/PendingStep/CardFilter primitives:
// - 174 Bill's Transfer: multi-pick Pokemon from top 8 + shuffle rest into deck
// - 178 Erika's Invitation: reveal opponent hand, put Basic onto opponent bench, gust it
// - 179 Giovanni's Charisma: bounce Energy from opponent Active to hand + attach Energy from hand
// - 359 Jacq: CardFilter::EvolutionPokemon (Stage 1 or Stage 2)
// - 367 Penny: SlotPurpose::BounceToHandWithAttachments + PromoteActive if Active
// - 377 Team Star Grunt: put Energy on opponent Active on top of opponent deck
// - 559 Dendra: PendingStep::PutHandToBottom (interactive 1 card from hand to bottom)
// - 567 Saguaro: SlotPurpose::HealSlot (choose up to 2 own Pokemon to heal 50)
// - 762 Geeta: attach up to 2 Basic Energy to a single Pokemon + player-wide CannotAttack
// - 764 Ortega: reveal opponent hand, put 1 card on bottom of opponent deck, opp may draw 1
// - 767 Poppy: PendingStep::MoveEnergy (up to 2 Energy from 1 Pokemon to another)
// - 941 Professor Turo's Scenario: SlotPurpose::BounceToHandDiscardAttachments
// - 942 Rika: look at top 4, pick 2 to hand, shuffle rest to bottom
// - 951 Tulip: CardFilter for Psychic Pokemon + Basic Psychic Energy
// - 995 Paldean Student: CardFilter::NonRuleBoxPokemon (any stage) + discard count scaling
// - 1137 Bianca's Devotion: SlotPurpose::HealSlot + SlotFilter::RemainingHpMax(30)
// - 1140 Ciphermaniac's Codebreaking: SearchDest::TopOfDeck (2 cards in any order)
// - 1141 Eri: reveal opponent hand, discard up to 2 Item cards
// - 1142 Explorer's Guidance: look at top 6, pick 2 to hand, discard rest
// - 1154 Salvatore: search deck for no-Ability evolution matching own Pokemon (bypass summoning sickness)
// - 1307 Hassel: look at top 8, pick up to 3 to hand, shuffle rest
// - 1310 Kieran: modal choice (switch OR +30 dmg vs ex/V)
// - 1311 Lana's Aid: CardFilter for NonRuleBoxPokemon + Basic Energy
// - 1316 Perrin: reveal up to 2 Pokemon in hand, shuffle into deck, search up to that many
// - 1317 Raifort: look at top 5, discard any number, reorder rest on top
// - 1380 Colress's Tenacity: CardFilter::AnyEnergy (Basic or Special)
// - 1382 Janine's Secret Art: choose up to 2 {D} Pokemon, attach Basic {D} Energy from deck, Poison Active if chosen
// - 1515 Briar: ModifierKind::ExtraPrizeOnTeraKO
// - 1516 Crispin: search 2 Basic Energy of different types (1 to hand, 1 attach)
// - 1521 Kofu: PendingStep::PutHandToBottom (2 cards from hand to bottom)
// - 1695 Cyrano: CardFilter::PokemonEx
// - 1699 Drayton: look at top 7, pick 1 Pokemon + 1 Trainer, shuffle rest
// - 1703 Jasmine's Gaze: player-wide DamageReductionNextTurn(30) (including newly played Pokemon)
// - 1704 Lisia's Appeal: GustSwitch filtered to Basic Pokemon + apply Confused
// - 1715 Tyme: opponent guesses HP of Pokemon in hand
// - 1764 Amarys: end-of-turn conditional discard hand if >= 5 cards
// - 1765 Black Belt's Training: +40 dmg vs opponent Active ex (supporter outgoing dmg hook)
// - 1914 Brock's Scouting: modal search (up to 2 Basic Pokemon OR 1 Evolution Pokemon)
// - 1924 Ruffian: choose opponent Pokemon, discard Tool + Special Energy
// - 2090 Ethan's Adventure: CardFilter for Ethan's Pokemon + Basic Fire Energy
// - 2094 Team Rocket's Archer: track whether KO'd Pokemon was specifically Team Rocket's
// - 2098 Team Rocket's Giovanni: switch own Team Rocket's Active with Team Rocket's Bench, then gust
// - 2100 Team Rocket's Petrel: CardFilter::Trainer (Item/Tool/Supporter/Stadium)
// - 2101 Team Rocket's Proton: CardFilter::BasicTeamRocketsPokemon (+ T1 first-player bypass)
// - 2188 N's Plan: PendingStep::MoveEnergy (up to 2 from Bench to Active)
// - 2272 Hilda: CardFilter::EvolutionPokemon + CardFilter::AnyEnergy
