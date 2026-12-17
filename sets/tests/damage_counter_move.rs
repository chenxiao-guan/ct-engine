//! Alakazam's optional "move any number of damage counters" effect needs a real
//! two-step source/destination choice on the opponent's side.

use ct_core::action::Action;
use ct_core::cards::CARD_PSYCHIC_ENERGY;
use ct_core::invariants::check_invariants;
use ct_core::pending::PendingStep;
use ct_core::state::GameState;
use ct_core::types::{CardDefId, SlotRef};
use ct_sets::generated_cards::{CARD_CHARMANDER_OBF, CARD_DREEPY_TWM, CARD_PIDGEY_OBF};
use ct_sets::init_standard;

const CARD_ALAKAZAM: CardDefId = 1238;
const CARD_KANGASKHAN_EX: CardDefId = 133;

fn setup_turn2_p0_with_p1_bench() -> GameState {
    let mut d0 = [CARD_PSYCHIC_ENERGY; 60];
    let mut d1 = [CARD_PSYCHIC_ENERGY; 60];
    d0[0] = CARD_CHARMANDER_OBF;
    d1[0] = CARD_PIDGEY_OBF;
    d1[1] = CARD_DREEPY_TWM;

    let mut g = GameState::new_with_fixed_order(d0, d1, 1, 9001);
    g.step(Action::SelectHand(0)).unwrap();
    g.step(Action::SelectHand(0)).unwrap();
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
    g.step(Action::EndOrDone).unwrap();
    g
}

#[test]
fn alakazam_moves_any_number_of_damage_counters_between_opponent_pokemon() {
    init_standard();
    let mut g = setup_turn2_p0_with_p1_bench();
    let p0_active = g.players[0].active.top_card().unwrap();
    g.cards[p0_active as usize].def_id = CARD_ALAKAZAM;
    let p1_active = g.players[1].active.top_card().unwrap();
    g.cards[p1_active as usize].def_id = CARD_KANGASKHAN_EX;

    // Pay the {P} attack cost.
    let energy = g.players[0].deck.pop().unwrap();
    g.cards[energy as usize].def_id = CARD_PSYCHIC_ENERGY;
    g.players[0].active.energies.push(energy);

    g.players[1].active.damage = 30;
    g.players[1].bench[0].damage = 10;

    let attack = Action::Attack(0);
    assert!(g.legal_mask()[attack.encode()], "Strange Hacking must be legal");
    g.step(attack).unwrap();

    match g.pending.top() {
        Some(PendingStep::MoveDamageAny {
            player,
            target_player,
            source,
        }) => {
            assert_eq!(player, 0);
            assert_eq!(target_player, 1);
            assert_eq!(source, None);
        }
        other => panic!("expected MoveDamageAny after Strange Hacking, got {other:?}"),
    }

    // Both damaged opponent slots are legal source choices.
    let legal = g.legal_mask();
    assert!(legal[Action::SelectSlot(0).encode()]);
    assert!(legal[Action::SelectSlot(1).encode()]);
    assert!(legal[Action::EndOrDone.encode()], "the move is optional");

    g.step(Action::SelectSlot(0)).unwrap(); // source = opponent Active
    assert!(matches!(
        g.pending.top(),
        Some(PendingStep::MoveDamageAny {
            source: Some(SlotRef::Active),
            ..
        })
    ));
    // The source itself cannot also be the destination.
    assert!(!g.legal_mask()[Action::SelectSlot(0).encode()]);
    assert!(g.legal_mask()[Action::SelectSlot(1).encode()]);

    for _ in 0..3 {
        g.step(Action::SelectSlot(1)).unwrap();
    }
    assert_eq!(g.players[1].active.damage, 0);
    assert_eq!(g.players[1].bench[0].damage, 40);
    assert!(
        matches!(
            g.pending.top(),
            Some(PendingStep::MoveDamageAny { source: None, .. })
        ),
        "exhausted source must fall back to source selection"
    );

    g.step(Action::EndOrDone).unwrap();
    assert!(
        !matches!(
            g.pending.top(),
            Some(PendingStep::MoveDamageAny { .. })
        ),
        "EndOrDone must finish the optional move"
    );
    check_invariants(&g).unwrap();
}
