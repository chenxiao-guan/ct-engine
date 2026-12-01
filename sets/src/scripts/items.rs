//! Standard Item card scripts shard (all Items from `tools/gen_carddb/shards/items.json`).

use ct_core::cards::{CardDef, card_def};
use ct_core::effect::{get_slot, get_slot_mut, matches_card_filter, matches_slot_filter};
use ct_core::pending::{CardFilter, PendingStep, SlotFilter};
use ct_core::state::GameState;
use ct_core::types::{
    CardDefId, CardFlags, CardStack, EnergyType, MAX_BENCH, MAX_SLOTS, PRIZE_COUNT, PlayerId,
    SlotRef, SpecialConditions, opponent,
};

use crate::generated_cards::NUM_STANDARD_CARDS;
use crate::primitives;

// CardDefIds from `tools/gen_carddb/shards/items.json` (excluding the 13 already scripted in `standard.rs`).
const CARD_ENERGY_STICKER: CardDefId = 177;
const CARD_ENERGY_SEARCH: CardDefId = 356;
const CARD_PAL_PAD: CardDefId = 366;
const CARD_PICNIC_BASKET: CardDefId = 368;
const CARD_POKE_BALL: CardDefId = 369;
const CARD_POKEMON_CATCHER: CardDefId = 371;
const CARD_DELIVERY_DRONE: CardDefId = 558;
const CARD_LETTER_OF_ENCOURAGEMENT: CardDefId = 763;
const CARD_AWAKENING_DRUM: CardDefId = 1136;
const CARD_BOXED_ORDER: CardDefId = 1138;
const CARD_HAND_TRIMMER: CardDefId = 1144;
const CARD_MASTER_BALL: CardDefId = 1147;
const CARD_DANGEROUS_LASER: CardDefId = 1381;
const CARD_CALL_BELL: CardDefId = 1690;
const CARD_DRAGON_ELIXIR: CardDefId = 1697;
const CARD_MEDDLING_MEMO: CardDefId = 1706;
const CARD_MEGATON_BLOWER: CardDefId = 1707;
const CARD_MIRACLE_HEADSET: CardDefId = 1708;
const CARD_PRECIOUS_TROLLEY: CardDefId = 1710;
const CARD_MAX_ROD: CardDefId = 1769;
const CARD_TREASURE_TRACKER: CardDefId = 1771;
const CARD_REDEEMABLE_TICKET: CardDefId = 1923;
const CARD_ENERGY_RECYCLER: CardDefId = 2089;
const CARD_SACRED_ASH: CardDefId = 2092;
const CARD_TEAM_ROCKETS_VENTURE_BOMB: CardDefId = 2103;
const CARD_ENERGY_COIN: CardDefId = 2186;
const CARD_OGRES_MASK: CardDefId = 1315;
const CARD_TRANSFORMATION_TOME: CardDefId = 2879;

const SCRIPTED_ITEMS: [CardDefId; 28] = [
    CARD_ENERGY_STICKER,
    CARD_ENERGY_SEARCH,
    CARD_PAL_PAD,
    CARD_PICNIC_BASKET,
    CARD_POKE_BALL,
    CARD_POKEMON_CATCHER,
    CARD_DELIVERY_DRONE,
    CARD_LETTER_OF_ENCOURAGEMENT,
    CARD_AWAKENING_DRUM,
    CARD_BOXED_ORDER,
    CARD_HAND_TRIMMER,
    CARD_MASTER_BALL,
    CARD_DANGEROUS_LASER,
    CARD_CALL_BELL,
    CARD_DRAGON_ELIXIR,
    CARD_MEDDLING_MEMO,
    CARD_MEGATON_BLOWER,
    CARD_MIRACLE_HEADSET,
    CARD_PRECIOUS_TROLLEY,
    CARD_MAX_ROD,
    CARD_TREASURE_TRACKER,
    CARD_REDEEMABLE_TICKET,
    CARD_ENERGY_RECYCLER,
    CARD_SACRED_ASH,
    CARD_TEAM_ROCKETS_VENTURE_BOMB,
    CARD_ENERGY_COIN,
    CARD_OGRES_MASK,
    CARD_TRANSFORMATION_TOME,
];

pub const fn patch(cards: &mut [CardDef; NUM_STANDARD_CARDS]) {
    let mut i = 0;
    while i < SCRIPTED_ITEMS.len() {
        let id = SCRIPTED_ITEMS[i];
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
fn count_slots_matching(state: &GameState, player: PlayerId, filter: SlotFilter) -> u8 {
    let mut count = 0u8;
    for s in 0..MAX_SLOTS {
        if let Some(sref) = SlotRef::from_index(s) {
            if matches_slot_filter(state, player, sref, filter) {
                count = count.saturating_add(1);
            }
        }
    }
    count
}

#[inline]
fn any_pokemon_has_damage(state: &GameState) -> bool {
    for p in 0..2u8 {
        for s in 0..MAX_SLOTS {
            if let Some(sref) = SlotRef::from_index(s) {
                let slot = get_slot(state, p, sref);
                if !slot.is_empty() && slot.damage > 0 {
                    return true;
                }
            }
        }
    }
    false
}

#[inline]
fn opp_has_tool_or_special_energy(state: &GameState, opp: PlayerId) -> bool {
    for s in 0..MAX_SLOTS {
        if let Some(sref) = SlotRef::from_index(s) {
            let slot = get_slot(state, opp, sref);
            if slot.is_empty() {
                continue;
            }
            if !slot.tools.is_empty() {
                return true;
            }
            if slot.energies.as_slice().iter().any(|&e| {
                !card_def(state.cards[e as usize].def_id)
                    .flags
                    .contains(CardFlags::IS_BASIC_ENERGY)
            }) {
                return true;
            }
        }
    }
    false
}

pub fn can_play(state: &GameState, player: PlayerId, def_id: CardDefId) -> Option<bool> {
    let pl = &state.players[player as usize];
    let opp_id = opponent(player);
    let opp = &state.players[opp_id as usize];

    match def_id {
        CARD_ENERGY_STICKER => Some(
            pl.bench_count() > 0 && player_has_discard_match(state, player, CardFilter::BasicEnergy),
        ),
        CARD_ENERGY_SEARCH
        | CARD_POKE_BALL
        | CARD_DELIVERY_DRONE
        | CARD_BOXED_ORDER
        | CARD_MASTER_BALL
        | CARD_TREASURE_TRACKER
        | CARD_ENERGY_COIN => Some(!pl.deck.is_empty()),
        CARD_PAL_PAD | CARD_MIRACLE_HEADSET => {
            Some(player_has_discard_match(state, player, CardFilter::Supporter))
        }
        CARD_PICNIC_BASKET => Some(any_pokemon_has_damage(state)),
        CARD_POKEMON_CATCHER => Some(opp.bench_count() > 0),
        CARD_LETTER_OF_ENCOURAGEMENT => {
            Some(pl.last_ko_turn > 0 && pl.last_ko_turn + 1 == state.turn && !pl.deck.is_empty())
        }
        CARD_AWAKENING_DRUM => Some(
            !pl.deck.is_empty()
                && count_slots_matching(state, player, SlotFilter::HasFlag(CardFlags::IS_ANCIENT))
                    > 0,
        ),
        // Note: `pl.hand` still contains Hand Trimmer itself during `can_play`.
        CARD_HAND_TRIMMER => Some(opp.hand.len() > 5 || pl.hand.len() > 6),
        CARD_DANGEROUS_LASER => Some(!opp.active.is_empty()),
        CARD_CALL_BELL => {
            Some(state.turn == 2 && player != state.first_player && !pl.deck.is_empty())
        }
        CARD_DRAGON_ELIXIR => {
            let can = if let Some(top_id) = pl.active.top_card() {
                card_def(state.cards[top_id as usize].def_id).energy_type == EnergyType::Dragon
                    && pl.active.damage > 0
            } else {
                false
            };
            Some(can)
        }
        CARD_MEDDLING_MEMO => Some(!opp.hand.is_empty()),
        CARD_MEGATON_BLOWER => {
            Some(state.stadium.is_some() || opp_has_tool_or_special_energy(state, opp_id))
        }
        CARD_PRECIOUS_TROLLEY => Some(pl.first_empty_bench().is_some() && !pl.deck.is_empty()),
        CARD_MAX_ROD => Some(player_has_discard_match(
            state,
            player,
            CardFilter::PokemonOrBasicEnergy,
        )),
        CARD_REDEEMABLE_TICKET => Some(pl.prizes_left() > 0),
        CARD_ENERGY_RECYCLER => {
            Some(player_has_discard_match(state, player, CardFilter::BasicEnergy))
        }
        CARD_SACRED_ASH => Some(player_has_discard_match(
            state,
            player,
            CardFilter::AnyPokemon,
        )),
        CARD_TEAM_ROCKETS_VENTURE_BOMB => Some(true),
        _ => None,
    }
}

pub fn play(state: &mut GameState, player: PlayerId, def_id: CardDefId) -> bool {
    match def_id {
        CARD_ENERGY_STICKER => {
            if state.rng.flip_coin() {
                primitives::accelerate_energy_from_discard(
                    state,
                    player,
                    CardFilter::BasicEnergy,
                    SlotFilter::BenchOnly,
                    1,
                    0,
                    0,
                    false,
                );
            }
            true
        }
        CARD_ENERGY_SEARCH => {
            primitives::search_deck_to_hand(state, player, CardFilter::BasicEnergy, 1, true);
            true
        }
        CARD_PAL_PAD => {
            primitives::shuffle_from_discard_to_deck(state, player, CardFilter::Supporter, 2);
            true
        }
        CARD_PICNIC_BASKET => {
            for p in 0..2u8 {
                let pl = &mut state.players[p as usize];
                if !pl.active.is_empty() {
                    pl.active.damage = pl.active.damage.saturating_sub(30);
                }
                for b in 0..MAX_BENCH {
                    if !pl.bench[b].is_empty() {
                        pl.bench[b].damage = pl.bench[b].damage.saturating_sub(30);
                    }
                }
            }
            true
        }
        CARD_POKE_BALL => {
            if state.rng.flip_coin() {
                primitives::search_deck_to_hand(state, player, CardFilter::AnyPokemon, 1, true);
            }
            true
        }
        CARD_POKEMON_CATCHER => {
            if state.rng.flip_coin() {
                primitives::gust_switch_opponent(state, player);
            }
            true
        }
        CARD_DELIVERY_DRONE => {
            if state.rng.flip_coin() && state.rng.flip_coin() {
                primitives::search_deck_to_hand(state, player, CardFilter::Any, 1, true);
            }
            true
        }
        CARD_LETTER_OF_ENCOURAGEMENT => {
            primitives::search_deck_to_hand(state, player, CardFilter::BasicEnergy, 3, true);
            true
        }
        CARD_AWAKENING_DRUM => {
            let count = count_slots_matching(state, player, SlotFilter::HasFlag(CardFlags::IS_ANCIENT));
            if count > 0 {
                primitives::draw_cards(state, player, count);
            }
            true
        }
        CARD_BOXED_ORDER => {
            // LIFO: FinishEndTurn runs AFTER SearchDeck completes.
            state.pending.push(PendingStep::FinishEndTurn);
            primitives::search_deck_to_hand(state, player, CardFilter::Item, 2, true);
            true
        }
        CARD_HAND_TRIMMER => {
            // LIFO: opponent discards first, then player discards.
            let self_excess = state.players[player as usize].hand.len().saturating_sub(5);
            if self_excess > 0 {
                state.pending.push(PendingStep::DiscardHand {
                    player,
                    remaining: self_excess as u8,
                });
            }
            let opp = opponent(player);
            let opp_excess = state.players[opp as usize].hand.len().saturating_sub(5);
            if opp_excess > 0 {
                state.pending.push(PendingStep::DiscardHand {
                    player: opp,
                    remaining: opp_excess as u8,
                });
            }
            true
        }
        CARD_MASTER_BALL => {
            primitives::search_deck_to_hand(state, player, CardFilter::AnyPokemon, 1, true);
            true
        }
        CARD_DANGEROUS_LASER => {
            let opp = opponent(player);
            let cond = &mut state.players[opp as usize].active.conditions;
            cond.apply(SpecialConditions::BURNED);
            cond.apply(SpecialConditions::CONFUSED);
            true
        }
        CARD_CALL_BELL => {
            primitives::search_deck_to_hand(state, player, CardFilter::Supporter, 1, true);
            true
        }
        CARD_DRAGON_ELIXIR => {
            state.players[player as usize].active.damage =
                state.players[player as usize].active.damage.saturating_sub(60);
            true
        }
        CARD_MEDDLING_MEMO => {
            let opp = opponent(player);
            let count = state.players[opp as usize].hand.len() as u8;
            if count > 0 {
                state
                    .pending
                    .push(PendingStep::BottomHandAndDraw { player: opp, count });
            }
            true
        }
        CARD_MEGATON_BLOWER => {
            let opp = opponent(player);
            for s in 0..MAX_SLOTS {
                let slot = match SlotRef::from_index(s) {
                    Some(SlotRef::Active) => &mut state.players[opp as usize].active,
                    Some(SlotRef::Bench(b)) => &mut state.players[opp as usize].bench[b as usize],
                    None => continue,
                };
                if slot.is_empty() {
                    continue;
                }
                while let Some(t) = slot.tools.pop() {
                    state.players[opp as usize].discard.push(t);
                }
                let mut kept = CardStack::<60>::new();
                for &e in slot.energies.as_slice() {
                    if card_def(state.cards[e as usize].def_id)
                        .flags
                        .contains(CardFlags::IS_BASIC_ENERGY)
                    {
                        kept.push(e);
                    } else {
                        state.players[opp as usize].discard.push(e);
                    }
                }
                slot.energies = kept;
            }
            if let Some((stad_owner, stad_card)) = state.stadium.take() {
                state.players[stad_owner as usize].discard.push(stad_card);
                state.pending.push(PendingStep::RunCheckState);
            }
            true
        }
        CARD_MIRACLE_HEADSET => {
            primitives::recover_from_discard_to_hand(state, player, CardFilter::Supporter, 2, true);
            true
        }
        CARD_PRECIOUS_TROLLEY => {
            primitives::search_deck_to_bench(
                state,
                player,
                CardFilter::BasicPokemon,
                MAX_BENCH as u8,
                true,
            );
            true
        }
        CARD_MAX_ROD => {
            primitives::recover_from_discard_to_hand(
                state,
                player,
                CardFilter::PokemonOrBasicEnergy,
                5,
                true,
            );
            true
        }
        CARD_TREASURE_TRACKER => {
            primitives::search_deck_to_hand(state, player, CardFilter::Tool, 5, true);
            true
        }
        CARD_REDEEMABLE_TICKET => {
            let mut buf = [0u8; PRIZE_COUNT];
            let mut n = 0usize;
            for p_slot in &mut state.players[player as usize].prizes {
                if let Some(c) = p_slot.card.take() {
                    p_slot.face_up = false;
                    buf[n] = c;
                    n += 1;
                }
            }
            if n > 0 {
                state.rng.shuffle(&mut buf[..n]);
                state.push_to_deck_bottom(player, &buf[..n]);
                for i in 0..n {
                    if let Some(c) = state.players[player as usize].deck.pop() {
                        state.players[player as usize].prizes[i].card = Some(c);
                        state.players[player as usize].prizes[i].face_up = false;
                    }
                }
            }
            true
        }
        CARD_ENERGY_RECYCLER => {
            primitives::shuffle_from_discard_to_deck(state, player, CardFilter::BasicEnergy, 5);
            true
        }
        CARD_SACRED_ASH => {
            primitives::shuffle_from_discard_to_deck(state, player, CardFilter::AnyPokemon, 5);
            true
        }
        CARD_TEAM_ROCKETS_VENTURE_BOMB => {
            if state.rng.flip_coin() {
                primitives::place_damage_counters(state, player, opponent(player), 2, false);
            } else {
                let active = &mut state.players[player as usize].active;
                active.damage = active.damage.saturating_add(20);
                state.pending.push(PendingStep::RunCheckState);
            }
            true
        }
        CARD_OGRES_MASK => {
            // Swap a discarded Ogerpon ex with one in play, keeping attachments.
            let play_slot = (0..MAX_SLOTS).find(|&i| {
                let sref = SlotRef::from_index(i).unwrap();
                get_slot(state, player, sref)
                    .top_card()
                    .map(|c| {
                        let d = card_def(state.cards[c as usize].def_id);
                        d.name.contains("Ogerpon") && d.flags.contains(CardFlags::IS_RULE_BOX)
                    })
                    .unwrap_or(false)
            });
            let disc_pos = state.players[player as usize]
                .discard
                .as_slice()
                .iter()
                .position(|&c| {
                    let d = card_def(state.cards[c as usize].def_id);
                    d.name.contains("Ogerpon") && d.flags.contains(CardFlags::IS_RULE_BOX)
                });
            if let (Some(i), Some(p)) = (play_slot, disc_pos) {
                let sref = SlotRef::from_index(i).unwrap();
                let new_card = state.players[player as usize].discard.remove_at(p).unwrap();
                let old = get_slot_mut(state, player, sref).pokemon_stack.pop();
                get_slot_mut(state, player, sref).pokemon_stack.push(new_card);
                if let Some(old) = old {
                    state.players[player as usize].discard.push(old);
                }
            }
            true
        }
        CARD_TRANSFORMATION_TOME => {
            // Play both copies: discard the second one, then swap a Basic in the
            // discard pile with one in play, keeping attachments.
            if let Some(h) = state.players[player as usize]
                .hand
                .as_slice()
                .iter()
                .position(|&c| state.cards[c as usize].def_id == CARD_TRANSFORMATION_TOME)
            {
                let second = state.players[player as usize].hand.remove_at(h).unwrap();
                state.players[player as usize].discard.push(second);
            }
            let play_slot = (0..MAX_SLOTS).find(|&i| {
                let sref = SlotRef::from_index(i).unwrap();
                get_slot(state, player, sref)
                    .top_card()
                    .map(|c| {
                        let d = card_def(state.cards[c as usize].def_id);
                        d.kind == ct_core::types::CardKind::Pokemon && d.stage == ct_core::types::Stage::Basic
                    })
                    .unwrap_or(false)
            });
            let disc_pos = state.players[player as usize]
                .discard
                .as_slice()
                .iter()
                .position(|&c| {
                    let d = card_def(state.cards[c as usize].def_id);
                    d.kind == ct_core::types::CardKind::Pokemon
                        && d.stage == ct_core::types::Stage::Basic
                        && d.id != CARD_TRANSFORMATION_TOME
                });
            if let (Some(i), Some(p)) = (play_slot, disc_pos) {
                let sref = SlotRef::from_index(i).unwrap();
                let new_card = state.players[player as usize].discard.remove_at(p).unwrap();
                let old = get_slot_mut(state, player, sref).pokemon_stack.pop();
                get_slot_mut(state, player, sref).pokemon_stack.push(new_card);
                if let Some(old) = old {
                    state.players[player as usize].discard.push(old);
                }
            }
            true
        }
        CARD_ENERGY_COIN => {
            if state.rng.flip_coin() && state.rng.flip_coin() {
                primitives::search_deck_and_attach(
                    state,
                    player,
                    CardFilter::BasicEnergy,
                    SlotFilter::Any,
                    1,
                    true,
                );
            }
            true
        }
        _ => false,
    }
}

// TODO(engine): Unimplemented Standard Items requiring additional engine primitives/flags (45 cards):
//
// 1. Fossils & Dolls (need item-to-bench placement, voluntary discard-from-play action, & ability/prize hooks):
//    - 170  Antique Dome Fossil (MEW 152)
//    - 171  Antique Helix Fossil (MEW 153)
//    - 172  Antique Old Amber (MEW 154)
//    - 945  Snorlax Doll (PAR 175)
//    - 1512 Antique Cover Fossil (SCR 129)
//    - 1513 Antique Root Fossil (SCR 130)
//    - 2268 Antique Plume Fossil (WHT 79)
//
// 2. Deck/Discard Searches needing new CardFilter/SearchDest variants or archetype/name-tag flags:
//    - 950  Techno Radar (PAR 180)       — needs CardFilter::FuturePokemon / IS_FUTURE flags
//    - 994  Nemona's Backpack (PAF 83)   — needs CardFilter for "Nemona" name match
//    - 1308 Hyper Aroma (TWM 152)        — needs CardFilter::Stage1Pokemon
//    - 1312 Love Ball (TWM 156)          — needs dynamic name_id match against opponent's in-play Pokémon
//    - 1315 Ogre's Mask (TWM 159)        — needs Ogerpon ex swap between discard and play
//    - 1689 Brilliant Blender (SSP 164)  — needs SearchDest::Discard
//    - 1701 Energy Search Pro (SSP 176)  — needs distinct-type Basic Energy search constraint
//    - 1714 Tera Orb (SSP 189)           — needs CardFilter::TeraPokemon
//    - 1915 Hop's Bag (JTG 147)          — needs CardFilter for Basic Hop's Pokémon
//    - 1921 N's PP Up (JTG 153)          — needs SlotFilter for Benched N's Pokémon
//    - 2099 Team Rocket's Great Ball (DRI 175) — needs Evolution/Basic Team Rocket's Pokémon CardFilter
//    - 2102 Team Rocket's Transceiver (DRI 178) — needs Team Rocket Supporter CardFilter
//    - 2105 TM Machine (DRI 181)         — needs Technical Machine Tool CardFilter
//
// 3. Top/Bottom-N Deck Inspection (need LookTopDeck/LookBottomDeck with CardFilter, multi-pick, & shuffle-rest):
//    - 354  Electric Generator (SVI 170)
//    - 370  Pokégear 3.0 (SVI 186)
//    - 563  Great Ball (PAL 183)
//    - 1298 Accompanying Flute (TWM 142)
//    - 1299 Bug Catching Set (TWM 143)
//    - 1696 Deduction Kit (SSP 171)
//    - 1700 Dusk Ball (SSP 175)
//    - 1770 Roto-Stick (PRE 127)
//
// 4. Healing / Slot-targeted / Energy-move / Opponent-board-or-hand-targeted Items:
//    - 180  Grabber (MEW 162)            — needs SelectOpponentHand -> deck bottom
//    - 352  Crushing Hammer (SVI 168)    — needs opponent slot + attached Energy discard step
//    - 357  Energy Switch (SVI 173)      — needs 2-slot Basic Energy move step
//    - 372  Potion (SVI 188)             — needs SlotPurpose::Heal(u16)
//    - 561  Fighting Au Lait (PAL 181)   — needs SlotPurpose::Heal(u16)
//    - 569  Superior Energy Retrieval (PAL 189) — needs SearchDiscard exclusion of newly discarded cards
//    - 1152 Reboot Pod (TEF 158)         — needs IS_FUTURE flags + 1-per-Future-Pokémon attachment loop
//    - 1304 Enhanced Hammer (TWM 148)    — needs opponent slot + Special Energy discard step
//    - 1318 Scoop Up Cyclone (TWM 162)   — needs SlotPurpose::ScoopUpToHand
//    - 1385 Poké Vital A (SFA 62)        — needs SlotPurpose::Heal(u16) + unrecoverable-from-discard flag
//    - 1518 Glass Trumpet (SCR 135)      — needs SlotFilter::BenchOfType(Colorless) + 1-per-slot loop
//    - 1691 Chill Teaser Toy (SSP 166)   — needs opponent slot + attached Energy to hand step
//    - 1711 Scramble Switch (SSP 186)    — needs post-switch multi-Energy move step
//    - 1925 Super Potion (JTG 158)       — needs SlotPurpose::Heal(u16) + conditional Energy discard
//    - 2086 Arven's Sandwich (DRI 161)   — needs Arven's Pokémon tag/flag
//    - 2096 Team Rocket's Bother-Bot (DRI 172) — needs opponent Prize reveal & Prize-for-hand swap
//    - 2273 Tool Scrapper (WHT 85)       — needs interactive Tool selection across both players' boards
