//! `ct-ui/1` contract tests: pure action decoding, legal-action parity,
//! incremental event cursors, fog-of-war, and the committed golden fixture.

use ct_core::cards::{
    CARD_PROBE_DISCARD_DRAW, CARD_PROBE_HP_STADIUM, sample_fire_deck, sample_water_grass_deck,
};
use ct_core::knowledge::{EVENT_LOG_CAP, EventKind, EventLog, EventVisibility, GameEvent};
use ct_core::pending::{CardFilter, PendingStep, SearchDest};
use ct_core::rng::Rng;
use ct_core::state::GamePhase;
use ct_core::ui;
use ct_core::{Action, GameState, N_ACTIONS, UiAction, UiSnapshot};

fn legal_indices(game: &GameState) -> Vec<usize> {
    game.legal_mask()
        .iter()
        .enumerate()
        .filter_map(|(i, &ok)| ok.then_some(i))
        .collect()
}

fn advance_to_player_turn(game: &mut GameState, seed: u64) {
    let mut rng = Rng::from_seed(seed);
    while !game.is_over()
        && (game.phase != GamePhase::PlayerTurn || !game.pending.is_empty())
    {
        let legal = legal_indices(game);
        assert!(!legal.is_empty(), "non-finished game must offer a legal action");
        let pick = legal[rng.gen_range(legal.len())];
        game.step_index(pick).unwrap();
    }
}

#[test]
fn action_index_decoding_is_total_and_roundtrips() {
    for idx in 0..N_ACTIONS {
        let action = Action::decode(idx).expect("every index in the action space decodes");
        assert_eq!(action.encode(), idx, "Action::encode/decode must roundtrip");

        let desc = ui::describe_action(idx).expect("every index has a descriptor");
        assert_eq!(desc.index as usize, idx);
        assert_eq!(desc.kind, ui::UiActionKind::from(action));
        assert!(!desc.label.is_empty());
    }
    assert!(ui::describe_action(N_ACTIONS).is_none());
    assert!(ui::describe_action(usize::MAX).is_none());
    assert_eq!(ui::action_index_descriptors().len(), N_ACTIONS);
}

#[test]
fn action_index_fixture_matches_pure_decoder() {
    let raw = include_str!("../../contracts/ct-ui/1/action-index.json");
    let fixture: Vec<UiAction> =
        serde_json::from_str(raw).expect("action-index.json must be valid ct-ui/1 JSON");
    assert_eq!(fixture, ui::action_index_descriptors());
}

#[test]
fn legal_actions_have_exactly_one_descriptor_and_opponent_sees_none() {
    let mut game = GameState::new(sample_fire_deck(), sample_water_grass_deck(), 20240601);
    advance_to_player_turn(&mut game, 7);

    let mut rng = Rng::from_seed(99);
    for _ in 0..80 {
        if game.is_over() {
            break;
        }
        let actor = game.acting_player().expect("ongoing game has an actor");
        let view = game.observe_view(actor);
        let descs = game.action_descriptors(actor);
        assert!(!descs.is_empty());
        assert_eq!(descs.len(), view.legal_actions.len());

        for (idx, desc) in view.legal_actions.iter().zip(descs.iter()) {
            assert_eq!(*idx as u16, desc.index);
            assert_eq!(
                desc.kind,
                ui::UiActionKind::from(Action::decode(*idx).unwrap())
            );
            assert_eq!(game.describe_action(actor, *idx).as_ref(), Some(desc));
        }

        let opponent = 1 - actor;
        assert!(game.action_descriptors(opponent).is_empty());
        assert!(game
            .describe_action(opponent, descs[0].index as usize)
            .is_none());

        let snapshot = game.ui_snapshot(actor);
        assert_eq!(snapshot.protocol, ui::UI_PROTOCOL);
        assert_eq!(snapshot.action_space, N_ACTIONS as u16);
        assert_eq!(snapshot.actions, descs);
        assert_eq!(snapshot.view.legal_actions, view.legal_actions);
        assert_eq!(snapshot.next_event_seq, game.event_log.total_events());
        assert_eq!(
            snapshot.oldest_event_seq,
            game.event_log.oldest_seq()
        );

        let pick = descs[rng.gen_range(descs.len())].index as usize;
        game.step_index(pick).unwrap();
        ct_core::check_invariants(&game).unwrap();
    }
}

#[test]
fn incremental_event_cursor_matches_full_visible_log() {
    let mut game = GameState::new(sample_fire_deck(), sample_water_grass_deck(), 20240602);
    advance_to_player_turn(&mut game, 11);
    let actor = game.acting_player().unwrap();
    let cursor = game.event_log.total_events();

    let mut rng = Rng::from_seed(123);
    for _ in 0..6 {
        if game.is_over() {
            break;
        }
        let legal = legal_indices(&game);
        game.step_index(legal[rng.gen_range(legal.len())]).unwrap();
    }

    let full = game.event_log.visible_events(actor);
    let expected: Vec<_> = full.iter().filter(|ev| ev.seq >= cursor).cloned().collect();
    assert_eq!(
        game.event_log.visible_events_from(actor, cursor),
        expected
    );
    // The public sequence is continuous: a cursor equal to next_seq yields nothing.
    assert!(game
        .event_log
        .visible_events_from(actor, game.event_log.total_events())
        .is_empty());
}

#[test]
fn event_ring_reports_oldest_seq_and_filters_after_wrap() {
    let mut log = EventLog::new();
    let total = EVENT_LOG_CAP as u32 + 10;
    for i in 0..total {
        let mut ev = GameEvent::default();
        ev.value = i as u16;
        ev.kind = EventKind::ActionTaken;
        ev.visibility = EventVisibility::Public;
        log.push(ev);
    }
    assert_eq!(log.total_events(), total);
    assert_eq!(log.oldest_seq(), Some(total - EVENT_LOG_CAP as u32));
    assert_eq!(log.events_from(total - 5).len(), 5);
    assert_eq!(log.events_from(total).len(), 0);
}

#[test]
fn search_deck_descriptors_never_leak_to_opponent() {
    let mut game = GameState::new(sample_fire_deck(), sample_water_grass_deck(), 20240603);
    advance_to_player_turn(&mut game, 13);
    let actor = game.acting_player().unwrap();

    game.pending.clear();
    game.pending.push(PendingStep::SearchDeck {
        player: actor,
        filter: CardFilter::Any,
        remaining: 1,
        dest: SearchDest::Hand,
        allow_fail_to_find: false,
        shuffle_after: true,
    });

    assert_eq!(game.acting_player(), Some(actor));
    let own = game.action_descriptors(actor);
    assert!(!own.is_empty());
    assert!(own
        .iter()
        .all(|d| d.kind == ui::UiActionKind::SelectDeck && d.card_def.is_some()));
    assert!(game.action_descriptors(1 - actor).is_empty());
}

#[test]
fn facedown_prizes_are_not_exposed_by_descriptors() {
    let mut game = GameState::new(sample_fire_deck(), sample_water_grass_deck(), 20240604);
    advance_to_player_turn(&mut game, 17);
    let actor = game.acting_player().unwrap();

    for slot in &mut game.players[actor as usize].prizes {
        slot.face_up = false;
    }
    game.pending.clear();
    game.pending.push(PendingStep::ChoosePrizes {
        player: actor,
        remaining: 1,
    });

    let descs = game.action_descriptors(actor);
    assert!(!descs.is_empty());
    assert!(descs.iter().all(|d| d.kind == ui::UiActionKind::SelectPrize));
    assert!(
        descs.iter().all(|d| d.card_def.is_none()),
        "face-down prize identities must never appear in UI descriptors"
    );

    let first = descs[0].prize_index.unwrap() as usize;
    game.players[actor as usize].prizes[first].face_up = true;
    let descs = game.action_descriptors(actor);
    let face_up = descs
        .iter()
        .find(|d| d.prize_index == Some(first as u8))
        .unwrap();
    assert!(face_up.card_def.is_some());
}

#[test]
fn pending_descriptor_names_and_counts() {
    let mut game = GameState::new(sample_fire_deck(), sample_water_grass_deck(), 20240605);
    advance_to_player_turn(&mut game, 19);
    let actor = game.acting_player().unwrap();

    game.pending.clear();
    game.pending.push(PendingStep::SearchDeck {
        player: actor,
        filter: CardFilter::Item,
        remaining: 2,
        dest: SearchDest::Hand,
        allow_fail_to_find: true,
        shuffle_after: true,
    });
    let pending = ui::pending_descriptor(&game).expect("pending descriptor");
    assert_eq!(pending.kind, "search_deck");
    assert_eq!(pending.player, Some(actor));
    assert_eq!(pending.remaining, Some(2));
    assert!(!pending.automatic);
}

#[derive(serde::Deserialize)]
struct GoldenGame {
    protocol: String,
    action_space: u16,
    seed: u64,
    deck0: Vec<u16>,
    deck1: Vec<u16>,
    script: Vec<u16>,
    snapshots: Vec<GoldenSnapshot>,
}

#[derive(serde::Deserialize)]
struct GoldenSnapshot {
    after_actions: usize,
    snapshot: UiSnapshot,
}

fn deck_array(v: &[u16]) -> [u16; 60] {
    v.try_into().expect("golden fixture deck must have 60 cards")
}

#[test]
fn golden_game_fixture_replays_exactly() {
    let raw = include_str!("../../contracts/ct-ui/1/golden-game.json");
    let fixture: GoldenGame = serde_json::from_str(raw).expect("golden-game.json must parse");
    assert_eq!(fixture.protocol, ui::UI_PROTOCOL);
    assert_eq!(fixture.action_space, N_ACTIONS as u16);
    assert_eq!(fixture.deck0.len(), 60);
    assert_eq!(fixture.deck1.len(), 60);
    assert!(!fixture.snapshots.is_empty());

    let mut game = GameState::new(deck_array(&fixture.deck0), deck_array(&fixture.deck1), fixture.seed);
    let mut applied = 0usize;
    for node in &fixture.snapshots {
        while applied < node.after_actions {
            let idx = *fixture.script.get(applied).expect("script covers snapshots") as usize;
            game.step_index(idx).unwrap();
            applied += 1;
        }
        let viewer = node.snapshot.view.viewer;
        assert_eq!(
            game.ui_snapshot(viewer),
            node.snapshot,
            "golden snapshot diverged after {applied} actions"
        );
    }

    // Every scripted action must also have had a matching descriptor at the time
    // it was applied; replaying the tail from the last snapshot verifies this.
    while applied < fixture.script.len() && !game.is_over() {
        let idx = fixture.script[applied] as usize;
        let actor = game.acting_player().unwrap();
        assert!(game.describe_action(actor, idx).is_some());
        game.step_index(idx).unwrap();
        applied += 1;
    }
    assert_eq!(applied, fixture.script.len());
}

#[test]
fn builtin_probe_cards_are_still_reachable() {
    // Keep the fixture's card names from silently drifting to a different deck.
    assert_eq!(sample_fire_deck().iter().filter(|&&c| c == CARD_PROBE_DISCARD_DRAW).count(), 4);
    assert_eq!(sample_fire_deck().iter().filter(|&&c| c == CARD_PROBE_HP_STADIUM).count(), 4);
}
