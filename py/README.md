# ct_engine (Python)

Deterministic Pokémon TCG Standard engine for Python: all 3,210 functional
Standard cards implemented, fog-of-war observations, zero-copy NumPy buffers,
deterministic replay, and `CT-Bench` scoring. The wheel bundles the Rust
extension (`ct_engine._ct_engine`), so no Rust toolchain is required at install
time.

```bash
pip install ct-engine
```

```python
import json
import numpy as np
import ct_engine

decks = ct_engine.builtin_decks()
g = ct_engine.Game(decks["Dragapult"], decks["N's Zoroark"], seed=42)
print(g.turn(), ct_engine.rule_hash(), len(ct_engine.all_card_data()))

# ct-ui/1: legal-perspective snapshot + semantic action descriptors
ui = g.ui_snapshot(viewer=0)
acts = g.action_descriptors(viewer=0)

# Single-seat Gymnasium environment / vectorised BatchEnv are also exported:
# from ct_engine import PTCGEnv, PTCGVectorEnv

case = open("bench/cases/dragapult-midgame.json").read()
actions = json.loads(case)["reference_actions"]
print(json.loads(ct_engine.bench_score(case, actions))["score"])
```

## What you can do from Python

| Area | API |
| :--- | :--- |
| Play a game | `Game(deck0, deck1, seed)`, `legal_actions()`, `legal_mask()`, `step(idx)`, `acting_player()`, `turn()`, `winner()` |
| Card data | `builtin_decks()`, `parse_ptcgl_decklist()`, `all_card_data()`, `all_attacks()`, `rule_hash()`, `meta_report()` |
| Legal view | `observe_view(viewer)`, `encode_obs()`, `encode_obs_ids()`, `event_log()`, `event_log_from()` |
| Oracle / research | `omniscient_view()`, `encode_omniscient()`, `determinize()`, `probe_actions()`, `search_begin()` |
| UI protocol | `ui_snapshot()`, `action_descriptors()`, `describe_action()` |
| Replay / bench | `Replay`, `to_snapshot_json()`, `from_snapshot_json()`, `state_digest()`, `bench_score()`, `bench_replay()`, `bench_cases()` |
| Training | `BatchEnv` (GIL-free, zero-copy NumPy), `PTCGEnv`, `PTCGVectorEnv` |

Built-in decks include `Charizard/Pidgeot`, `Dragapult`, `Gardevoir`,
`Raging Bolt/Ogerpon`, plus the 20 LimitlessTCG archetypes captured in the
tournament snapshot.

See the repository root README for the full support matrix,
[`docs/UI_PROTOCOL.md`](../docs/UI_PROTOCOL.md) for `ct-ui/1`, and
[`docs/CT_BENCH.md`](../docs/CT_BENCH.md) for the replay/benchmark protocol.
