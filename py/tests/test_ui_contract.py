"""ct-ui/1 Python contract tests and committed golden fixtures."""

import json
from pathlib import Path

import ct_engine
from ct_engine import Game, N_ACTIONS, UI_PROTOCOL

ROOT = Path(__file__).resolve().parents[2]
FIXTURES = ROOT / "contracts" / "ct-ui" / "1"


def load_fixture(name: str):
    with (FIXTURES / name).open(encoding="utf-8") as fh:
        return json.load(fh)


def test_protocol_and_version_are_exposed():
    assert UI_PROTOCOL == "ct-ui/1"
    assert ct_engine.__version__
    assert N_ACTIONS == ct_engine.N_ACTIONS > 0


def test_action_index_fixture_matches_public_api():
    assert ct_engine.action_index_descriptors() == load_fixture("action-index.json")


def test_describe_action_is_total_over_the_action_space():
    descriptors = ct_engine.action_index_descriptors()
    assert len(descriptors) == N_ACTIONS
    for idx in range(N_ACTIONS):
        desc = ct_engine.describe_action(idx)
        assert desc == descriptors[idx]
        assert desc["index"] == idx
        assert desc["kind"]
        assert desc["label"]
    assert ct_engine.describe_action(N_ACTIONS) is None


def test_golden_game_replays_exactly():
    fixture = load_fixture("golden-game.json")
    decks = ct_engine.builtin_decks()
    assert fixture["protocol"] == UI_PROTOCOL
    assert fixture["action_space"] == N_ACTIONS
    assert fixture["deck0"] == decks["fire"]
    assert fixture["deck1"] == decks["water_grass"]

    game = Game(fixture["deck0"], fixture["deck1"], seed=fixture["seed"])
    applied = 0
    for node in fixture["snapshots"]:
        while applied < node["after_actions"]:
            game.step(fixture["script"][applied])
            applied += 1
        viewer = node["snapshot"]["view"]["viewer"]
        assert game.ui_snapshot(viewer) == node["snapshot"]

    # Tail actions remain legal and replayable.
    while applied < len(fixture["script"]) and not game.is_over():
        game.step(fixture["script"][applied])
        applied += 1
    assert applied == len(fixture["script"])


def test_legal_actions_and_descriptors_are_one_to_one():
    decks = ct_engine.builtin_decks()
    game = Game(decks["fire"], decks["water_grass"], seed=20240601)

    for _ in range(40):
        if game.is_over():
            break
        actor = game.acting_player()
        assert actor is not None
        legal = game.legal_actions()
        descriptors = game.action_descriptors(actor)
        assert [d["index"] for d in descriptors] == legal
        assert all(d["label"] for d in descriptors)

        opponent = 1 - actor
        assert game.action_descriptors(opponent) == []
        assert game.describe_action(opponent, legal[0]) is None

        snapshot = game.ui_snapshot(actor)
        assert snapshot["protocol"] == UI_PROTOCOL
        assert snapshot["action_space"] == N_ACTIONS
        assert snapshot["actions"] == descriptors
        assert snapshot["view"]["legal_actions"] == legal
        assert snapshot["next_event_seq"] == (
            snapshot.get("oldest_event_seq", 0) + len(game.event_log())
        )

        game.step(legal[0])


def test_incremental_event_cursor_matches_visible_log():
    decks = ct_engine.builtin_decks()
    game = Game(decks["fire"], decks["water_grass"], seed=20240602)
    actor = game.acting_player()
    assert actor is not None

    cursor = game.ui_snapshot(actor)["next_event_seq"]
    for _ in range(8):
        legal = game.legal_actions()
        if not legal:
            break
        game.step(legal[0])

    incremental = game.event_log_from(actor, cursor)
    full = game.event_log(actor)
    assert incremental == [ev for ev in full if ev["seq"] >= cursor]
    # A cursor at next_event_seq returns nothing.
    assert game.event_log_from(actor, game.ui_snapshot(actor)["next_event_seq"]) == []


def test_pending_step_is_described_for_the_setup_prompt():
    decks = ct_engine.builtin_decks()
    game = Game(decks["fire"], decks["water_grass"], seed=20240601)
    snapshot = game.ui_snapshot(game.acting_player())
    assert snapshot["pending"]["kind"] == "setup_choose_active"
    assert snapshot["pending"]["player"] == snapshot["view"]["viewer"]
    assert snapshot["pending"]["automatic"] is False
