//! Interactive cost prompt: a filtered hand discard must let the player pick
//! the card, then continue with the ability's effect.

use ct_core::action::Action;
use ct_core::cards::{CARD_FIRE_ENERGY, CARD_GRASS_ENERGY};
use ct_core::invariants::check_invariants;
use ct_core::pending::{CardFilter, PendingStep};
use ct_core::state::GameState;
use ct_core::types::{CardDefId, EnergyType};
use ct_sets::generated_cards::{CARD_CHARMANDER_OBF, CARD_DREEPY_TWM, CARD_PIDGEY_OBF};
use ct_sets::init_standard;

const CARD_MEOWSCARADA_EX: CardDefId = 395; // Bouquet Magic

fn setup_turn2_p0_with_p1_bench() -> GameState {
    let mut d0 = [CARD_FIRE_ENERGY; 60];
    let mut d1 = [CARD_FIRE_ENERGY; 60];
    d0[0] = CARD_CHARMANDER_OBF;
    d1[0] = CARD_PIDGEY_OBF;
    d1[1] = CARD_DREEPY_TWM;

    let mut g = GameState::new_with_fixed_order(d0, d1, 1, 9001);
    g.step(Action::SelectHand(0)).unwrap(); // P0 active
    g.step(Action::SelectHand(0)).unwrap(); // P1 active
    if matches!(
        g.pending.top(),
        Some(PendingStep::SetupChooseBench { player: 0 })
    ) {
        g.step(Action::EndOrDone).unwrap();
    }
    g.step(Action::SelectHand(0)).unwrap(); // P1 benches Dreepy
    if matches!(
        g.pending.top(),
        Some(PendingStep::SetupChooseBench { player: 1 })
    ) {
        g.step(Action::EndOrDone).unwrap();
    }
    g.step(Action::EndOrDone).unwrap(); // P1 passes turn 1
    g
}

fn give(g: &mut GameState, player: u8, def: CardDefId) -> u8 {
    let cid = g.players[player as usize].deck.pop().unwrap();
    g.cards[cid as usize].def_id = def;
    g.players[player as usize].hand.push(cid);
    (g.players[player as usize].hand.len() - 1) as u8
}

#[test]
fn meowscarada_bouquet_magic_prompts_for_grass_energy_then_places_counters() {
    init_standard();
    let mut g = setup_turn2_p0_with_p1_bench();
    g.cards[g.players[0].active.top_card().unwrap() as usize].def_id = CARD_MEOWSCARADA_EX;
    let grass = give(&mut g, 0, CARD_GRASS_ENERGY);
    let fire = give(&mut g, 0, CARD_FIRE_ENERGY);
    let bench_card = g.players[1].bench[0].top_card().unwrap();
    let bench_before = g.players[1].bench[0].damage;

    let use_ability = Action::UseAbility(0);
    assert!(
        g.legal_mask()[use_ability.encode()],
        "Bouquet Magic should be legal with a Grass Energy in hand and an opponent Bench"
    );
    g.step(use_ability).unwrap();

    match g.pending.top() {
        Some(PendingStep::DiscardHandFiltered {
            player,
            filter,
            remaining,
            allow_done,
        }) => {
            assert_eq!(player, 0);
            assert_eq!(filter, CardFilter::BasicEnergyOfType(EnergyType::Grass));
            assert_eq!(remaining, 1);
            assert!(!allow_done);
        }
        other => panic!("expected filtered hand-discard prompt, got {other:?}"),
    }

    let legal = g.legal_mask();
    assert!(legal[Action::SelectHand(grass).encode()]);
    assert!(
        !legal[Action::SelectHand(fire).encode()],
        "only a Basic Grass Energy may be chosen"
    );
    assert!(
        !legal[Action::EndOrDone.encode()],
        "the cost is mandatory, so the prompt cannot be skipped"
    );

    g.step(Action::SelectHand(grass)).unwrap();
    assert_eq!(
        g.players[0].discard.as_slice().last().copied().map(|c| g.cards[c as usize].def_id),
        Some(CARD_GRASS_ENERGY),
        "the chosen card must be the one discarded"
    );
    assert!(
        g.players[0]
            .hand
            .as_slice()
            .iter()
            .any(|&c| g.cards[c as usize].def_id == CARD_FIRE_ENERGY),
        "the unselected Fire Energy stays in hand"
    );

    match g.pending.top() {
        Some(PendingStep::PlaceDamageCounters {
            chooser,
            target_player,
            remaining,
            bench_only,
        }) => {
            assert_eq!(chooser, 0);
            assert_eq!(target_player, 1);
            assert_eq!(remaining, 3);
            assert!(bench_only);
        }
        other => panic!("expected 3 damage counters on the opponent's Bench, got {other:?}"),
    }

    for _ in 0..3 {
        g.step(Action::SelectSlot(1)).unwrap();
    }
    assert_eq!(g.players[1].bench[0].damage, bench_before + 30);
    assert_eq!(
        g.players[1].bench[0].top_card(),
        Some(bench_card),
        "the counter prompt must not disturb the benched Pokémon"
    );
    check_invariants(&g).unwrap();
}
