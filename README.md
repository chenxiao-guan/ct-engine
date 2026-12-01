<p align="center">
  <img src="assets/banner.png" alt="CT-ENGINE: A PTCG Rules Engine written in Rust" width="100%">
</p>

<p align="center">
  <strong>English</strong> | <a href="README.zh-CN.md">简体中文</a>
</p>

# ct-engine

High-performance, deterministic, headless Pokémon TCG rules & AI research engine written in Rust, with zero-copy Python (`PyO3`) bindings for reinforcement learning, tree search, and game-theoretic research.

## Status & Performance

| Metric | Gate | Measured |
| :--- | :--- | :--- |
| `sizeof(GameState)` | L1-resident, zero heap alloc | **7,072 bytes** |
| Single-core `GameState::clone()` | `< 1.0 µs` | **0.156 µs** (`155.6 ns`) |
| Single-core full-game throughput | `>= 5,000 games/s` | **~10,900 games/s** (`~2.21M steps/s`) |
| Python `BatchEnv(n_games=512, threads=16)` | `>= 500,000 steps/s` | **~3,320,000 steps/s** (GIL-free, zero-copy NumPy) |

**Milestones:**
- **M1 (Done)**: Deterministic `ct-core` rules state machine, 3-layer damage pipeline, pending-step stack, invariant checker & fuzzer.
- **M2 (Done)**: `ct-sets` Standard card database (`tcgdex` pipeline), reusable effect primitives, mainstream Standard meta decks, and `twinleafgg` differential testing harness.
- **M3 (Done)**: AI & research capability layer — strict fog-of-war `observe_view` + oracle `omniscient_view`, built-in legal card-counter (`PlayerKnowledge` / Prize Tracker), visibility-filtered `EventLog`, `determinize` hidden-info resampling, `probe_actions` lookahead, `cabt`-aligned metadata/search APIs, and GIL-free PyO3 `BatchEnv` + Gymnasium wrappers.
- **M4 (Done, #5)**: Full Standard card pool coverage (96.75% of LimitlessTCG tournament card slots), ID-stable rotation/overlay pipeline, deterministic `ct-replay/1` + `ct-bench/1` protocol, and `pip install` wheel packaging.
- **M5 (Engine side done, #6)**: `ct-ui/1` read-only UI protocol — `UiSnapshot`, semantic `UiAction` descriptors, incremental `EventLog`, and `PendingStep` descriptions. The FastAPI/Socket.IO server, Twinleaf adapter, and Web UI live in the separate **ct-arena** repository.

**M4 highlights**

- **3,229 card IDs** (`3,210` functional Standard cards + 19 builtin/base-energy IDs) with explicit `NEEDS_SCRIPT` / `IS_ROTATED` flags. `3,044` of `3,210` functional cards are behaviourally implemented (scripts + pure-data attacks + hook-only reactive cards).
- **LimitlessTCG meta pipeline**: a reproducible snapshot of 7 recent Standard events / 1,591 decklists; 20 representative archetypes; **96.75%** of tournament card slots implemented; a ranked *unimplemented-card queue* is generated automatically.
- **ID-stable rotation + overlays**: `tools/gen_carddb/rotation.json` profiles (current `G+H+I+J`, `standard-2026` `H+I+J`) only flip flags; `tools/gen_carddb/rotation_drill.mjs` proves existing IDs never move and a new series appends cleanly.
- **`CT-Bench`**: rule-hash-locked `ct-scenario/1` endgame snapshots, `ct-replay/1` action replays with per-step state digests, and a model-independent scorer/CLI (Rust + Python).
- **Packaging**: Maturin wheel, GitHub Actions matrix (Rust, 100k full-pool fuzz, rotation drill, Python wheel), bilingual docs.

## Workspace Layout

- [`core/`](core/) (`ct-core`): Pure-Rust deterministic game state machine, effect bus, explicit pending-step stack, legal card-counter & event log (`knowledge.rs`), dual-perspective observations & metadata (`obs.rs`), `determinize` & `probe_actions` (`search.rs`), invariant checker, fuzzer, benchmark, and interactive CLI.
- [`sets/`](sets/) (`ct-sets`): Standard card database, static script hooks, reusable effect primitives, PTCGL decklist parser, mainstream meta decks (`Charizard/Pidgeot`, `Dragapult`, `Gardevoir`, `RagingBolt/Ogerpon`) plus 20 LimitlessTCG meta archetypes, rotation legality, deterministic replay, and `CT-Bench` scoring.
- [`py/`](py/) (`ct_engine`): PyO3 native extension, GIL-free multi-threaded zero-copy `BatchEnv`, single-game `Game` & `cabt`-aligned APIs (`all_card_data`, `all_attacks`, `search_begin`), and Gymnasium wrappers (`PTCGEnv`, `PTCGVectorEnv`).
- [`tools/`](tools/): `tcgdex` card database generator + rotation/overlay pipeline, LimitlessTCG snapshot builder, and the `twinleafgg` differential-testing harness.
- [`bench/`](bench/): Checked-in `CT-Bench` endgame cases with golden scores and verifiable replays.
- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md): Architecture, memory layout, fog-of-war contract, and milestone DoD.
- [`docs/UI_PROTOCOL.md`](docs/UI_PROTOCOL.md): `ct-ui/1` UI protocol, Python API, ownership boundary with `ct-arena`, and gap list.
- [`docs/CT_BENCH.md`](docs/CT_BENCH.md): Replay/scenario/scoring protocol and external-agent integration.
- [`docs/CARD_PIPELINE.md`](docs/CARD_PIPELINE.md): Rotation profiles, overlays, Limitless meta snapshots, and contribution gates.
- [`contracts/ct-ui/1/`](contracts/ct-ui/1/): Cross-repository golden JSON fixtures for `ct-arena` CI.

## Quick Verification

### Rust Core & Sets
```bash
cargo test --release
cargo run --release --example fuzz -- 100000
cargo run --release --example bench
cargo run --release --example cli_play
```

### M4 Gates
```bash
# Full-pool random fuzz (100k games) + legal_mask totality
cargo run --release --example fuzz_all_pool -- 100000

# LimitlessTCG behavioural coverage (>= 95% gate) + unimplemented queue
cargo run --release --example meta_report

# Deterministic rotation + append-only new-set drill
node tools/gen_carddb/rotation_drill.mjs

# CT-Bench golden endgame suite / replay verification
cargo run --release --example ctbench -- run bench/cases
cargo run --release --example ctbench -- score bench/cases/dragapult-midgame.json
```

### Python Bindings & `BatchEnv` (M3)
```bash
uv venv .venv && uv pip install --python .venv/bin/python maturin numpy gymnasium pytest
VIRTUAL_ENV=$PWD/.venv .venv/bin/maturin develop --release -m py/Cargo.toml
.venv/bin/pytest -s py/tests/test_ct_engine.py
```

### `CT-Bench` in Python
```python
import json
import ct_engine

# Rule-hash lock, deterministic replay and scenario snapshots.
print("rule_hash:", ct_engine.rule_hash())
game = ct_engine.Game(seed=42)
snap = game.to_snapshot_json("example", "midgame")
restored = ct_engine.Game.from_snapshot_json(snap)

# Score an external agent's action sequence against a checked-in case.
case = open("bench/cases/dragapult-midgame.json").read()
actions = json.loads(case)["reference_actions"]
print(ct_engine.bench_score(case, actions))
```

### Minimal Python Usage
```python
import numpy as np
import ct_engine
from ct_engine import Game, PTCGVectorEnv, builtin_decks

decks = builtin_decks()

# 1. Single-game interactive / tree-search / cabt-style API
g = Game(decks["Charizard/Pidgeot"], decks["Dragapult"], seed=42)
view = g.observe_view(viewer=0)          # strictly fog-of-war isolated + prize tracker
oracle = g.omniscient_view(perspective=0) # ground-truth oracle view for Asymmetric Critic
det = g.determinize(viewer=0, new_seed=999)  # legal hidden-info resampling (fresh RNG)
probes = g.probe_actions(probe_seed=123)     # fast single-step lookahead summaries
ui = g.ui_snapshot(viewer=0)                 # ct-ui/1 snapshot: view + actions + event cursor
acts = g.action_descriptors(0)               # semantic legal actions (no rules duplication)

# 2. High-throughput GIL-free vectorized RL environment (zero-copy NumPy buffers)
vec = PTCGVectorEnv(n_games=512, threads=16, include_oracle=True)
obs = vec.reset()
actions = np.empty((512,), dtype=np.int64)
vec.sample_legal_actions(seed=1, out=actions)
obs, rewards, dones, info = vec.step(actions)
```

## Acknowledgements

`ct-engine` draws architectural inspiration and rules reference from two outstanding open-source projects:

- **[MCG-NJU/AutoTavern](https://github.com/MCG-NJU/AutoTavern)** (`TavernGym`): inspired our deterministic Rust arena design, zero-allocation state snapshots, exact legal-action masking, and invariant-driven fuzzing gates.
- **[twinleafgg/twinleafgg](https://github.com/twinleafgg/twinleafgg)** (and the upstream **[keeshii/ryuu-play](https://github.com/keeshii/ryuu-play)** project): serves as our community rules-behavior reference and differential-testing oracle for modern Standard Pokémon TCG mechanics.

## Disclaimer

Independent, non-commercial research engine under the MIT License. Contains no copyrighted card artwork, client assets, or game-server automation.
