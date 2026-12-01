import json
import time

import numpy as np
import pytest

import ct_engine
from ct_engine import (
    BatchEnv,
    Game,
    N_ACTIONS,
    OBS_DIM,
    OBS_IDS_DIM,
    OMNISCIENT_DIM,
    PTCGEnv,
    PTCGVectorEnv,
    all_attacks,
    all_card_data,
    builtin_decks,
)


def test_cabt_parity_metadata_and_decks():
    cards = all_card_data()
    attacks = all_attacks()
    decks = builtin_decks()

    assert len(cards) > 100  # Standard DB auto-initialized
    assert len(attacks) > 100
    assert "fire" in decks and len(decks["fire"]) == 60
    assert "Charizard/Pidgeot" in decks and len(decks["Charizard/Pidgeot"]) == 60
    assert "Dragapult" in decks and len(decks["Dragapult"]) == 60


def test_single_game_dual_view_search_and_probe():
    decks = builtin_decks()
    g = Game(decks["Charizard/Pidgeot"], decks["Dragapult"], seed=42)

    # Advance a few steps into PlayerTurn
    rng = np.random.default_rng(42)
    for _ in range(15):
        if g.is_over():
            break
        legal = g.legal_actions()
        assert len(legal) > 0
        g.step(int(rng.choice(legal)))

    g.check_invariants()

    # Dual views
    v0 = g.observe_view(0)
    o0 = g.omniscient_view(0)
    assert v0["viewer"] == 0
    assert "opp_hand" not in v0
    assert "opp_hand" in o0
    assert len(o0["opp_hand"]) == v0["opp_hand_count"]

    # Flat encodings
    obs, ids = g.encode_obs(0)
    oracle = g.encode_omniscient(0)
    assert obs.shape == (OBS_DIM,) and obs.dtype == np.float32
    assert ids.shape == (OBS_IDS_DIM,) and ids.dtype == np.int32
    assert oracle.shape == (OMNISCIENT_DIM,) and oracle.dtype == np.float32

    # Determinize / search_begin preserves viewer's legal observation & invariants
    det = g.search_begin(viewer=0, new_seed=9999)
    det.check_invariants()
    assert json.dumps(det.observe_view(0), sort_keys=True) == json.dumps(
        v0, sort_keys=True
    )

    # Probe actions
    probes = g.probe_actions(probe_seed=123)
    assert len(probes) == len(g.legal_actions())
    if probes:
        assert "damage_dealt_opp" in probes[0]
        assert "prizes_taken_self" in probes[0]

    # Event log
    ev_public = g.event_log(viewer=0)
    ev_all = g.event_log()
    assert len(ev_public) == len(ev_all)
    assert len(ev_all) > 0

    # JSON roundtrip
    g2 = Game.from_json(g.to_json())
    assert g2.observe_view(0) == v0


def test_gymnasium_env_self_play_and_vs_random():
    decks = builtin_decks()

    # 1. Self-play mode
    env = PTCGEnv(decks["fire"], decks["water_grass"], seed=7, include_oracle=True)
    obs, info = env.reset(seed=7)
    assert env.observation_space.contains(obs)
    for _ in range(40):
        legal = np.flatnonzero(obs["action_mask"])
        assert len(legal) > 0
        obs, reward, terminated, truncated, info = env.step(int(legal[0]))
        assert not truncated
        if terminated:
            assert reward in (-1.0, 0.0, 1.0)
            break

    # 2. Single-seat vs random opponent
    rng = np.random.default_rng(123)

    def random_opp(o):
        legal = np.flatnonzero(o["action_mask"])
        return int(rng.choice(legal))

    env2 = PTCGEnv(
        decks["fire"],
        decks["water_grass"],
        seed=99,
        hero_seat=0,
        opponent_policy=random_opp,
    )
    obs, info = env2.reset(seed=99)
    assert info["acting_player"] in (0, None)
    for _ in range(30):
        legal = np.flatnonzero(obs["action_mask"])
        if len(legal) == 0:
            break
        obs, reward, terminated, truncated, info = env2.step(int(legal[0]))
        if terminated:
            break


def test_batch_env_hot_inject_and_oracle():
    decks = builtin_decks()
    vec = PTCGVectorEnv(
        n_games=32,
        threads=4,
        deck0=decks["fire"],
        deck1=decks["water_grass"],
        seed=1,
        include_oracle=True,
    )
    vec.set_decks(0, decks["Charizard/Pidgeot"], decks["Dragapult"])
    init = vec.reset()
    assert init["obs"].shape == (32, OBS_DIM)
    assert init["action_mask"].shape == (32, N_ACTIONS)

    actions = np.empty((32,), dtype=np.int64)
    for step_i in range(20):
        vec.sample_legal_actions(seed=100 + step_i, out=actions)
        obs_dict, rewards, dones, info = vec.step(actions)
        assert obs_dict["oracle"].shape == (32, OMNISCIENT_DIM)
        assert rewards.shape == (32,)
        assert dones.shape == (32,)


def test_batch_env_512_16_throughput_dod():
    """DoD #3: BatchEnv(n_games=512, threads=16) >= 500,000 steps/s from Python."""
    n_games = 512
    threads = 16
    vec = PTCGVectorEnv(n_games=n_games, threads=threads, seed=42, include_oracle=False)
    vec.reset()

    actions = np.empty((n_games,), dtype=np.int64)
    # Warmup
    for i in range(50):
        vec.sample_legal_actions(seed=i, out=actions)
        vec.step(actions)

    n_iters = 2000  # 1,024,000 steps
    t0 = time.perf_counter()
    for i in range(n_iters):
        vec.sample_legal_actions(seed=10_000 + i, out=actions)
        vec.step(actions)
    elapsed = time.perf_counter() - t0
    sps = (n_iters * n_games) / elapsed
    print(f"\nBatchEnv(n_games={n_games}, threads={threads}): {sps:,.0f} steps/s ({elapsed:.3f}s)")
    assert sps >= 500_000, f"Throughput {sps:,.0f} steps/s < 500,000 steps/s DoD gate"


def test_m4_rule_hash_replay_and_scenario():
    decks = builtin_decks()
    assert len(ct_engine.rule_hash()) == 16
    report = json.loads(ct_engine.meta_report())
    assert report["coverage"] >= 0.95
    assert len(report["archetypes"]) >= 20

    g = Game(decks["Dragapult"], decks["N's Zoroark"], seed=11)
    replay = ct_engine.Replay(decks["Dragapult"], decks["N's Zoroark"], seed=11)
    rng = np.random.default_rng(11)
    for _ in range(20):
        if g.is_over():
            break
        a = int(rng.choice(g.legal_actions()))
        g.step(a)
        replay.step(a)
    result = json.loads(replay.verify())
    assert result["steps"] == replay.steps()
    restored = ct_engine.Replay.from_json(replay.to_json())
    assert restored.steps() == replay.steps()

    snap = g.to_snapshot_json("py-snapshot", "roundtrip")
    g2 = Game.from_snapshot_json(snap)
    assert g2.state_digest() == g.state_digest()
    # Rule hash lock rejects tampered snapshots.
    doc = json.loads(snap)
    doc["rule_hash"] = "0" * 16
    try:
        Game.from_snapshot_json(json.dumps(doc))
        assert False, "tampered snapshot must be rejected"
    except ValueError:
        pass


def test_m4_ctbench_python_scoring():
    cases = json.loads(ct_engine.bench_cases("bench/cases"))
    assert len(cases) >= 3
    case = next(c for c in cases if c["objective"] == "PrizeDifferential")
    text = json.dumps(case)
    # Reuse the case's own reference actions by loading the full case JSON.
    case_path = f"bench/cases/{case['id']}.json"
    full = open(case_path).read()
    score = json.loads(ct_engine.bench_score(full, case["reference_actions"]))
    assert score["valid"] is True
    replay = json.loads(ct_engine.bench_replay(full, case["reference_actions"]))
    assert replay["format"] == "ct-replay/1"
    assert len(replay["steps"]) == len(case["reference_actions"])
    # Illegal actions must fail closed.
    try:
        ct_engine.bench_score(full, [9999])
        assert False, "illegal action must be rejected"
    except ValueError:
        pass
