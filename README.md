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
- **M4 (Planned, #5)**: Full Standard card pool coverage, rotation update pipeline, and engine-level benchmark protocol.
- **M5 (Planned, #6)**: UI-friendly JSON protocol & HTTP/WebSocket server (`FastAPI` + `ct_engine`) for interactive human-vs-AI browser matches and replay analysis.

## Workspace Layout

- [`core/`](core/) (`ct-core`): Pure-Rust deterministic game state machine, effect bus, explicit pending-step stack, legal card-counter & event log (`knowledge.rs`), dual-perspective observations & metadata (`obs.rs`), `determinize` & `probe_actions` (`search.rs`), invariant checker, fuzzer, benchmark, and interactive CLI.
- [`sets/`](sets/) (`ct-sets`): Standard card database, static script hooks, reusable effect primitives, PTCGL decklist parser, and mainstream meta decks (`Charizard/Pidgeot`, `Dragapult`, `Gardevoir`, `RagingBolt/Ogerpon`).
- [`py/`](py/) (`ct_engine`): PyO3 native extension, GIL-free multi-threaded zero-copy `BatchEnv`, single-game `Game` & `cabt`-aligned APIs (`all_card_data`, `all_attacks`, `search_begin`), and Gymnasium wrappers (`PTCGEnv`, `PTCGVectorEnv`).
- [`tools/`](tools/): Differential-testing & data generation utilities.
- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md): Architecture, memory layout, fog-of-war contract, and milestone DoD.

## Quick Verification

### Rust Core & Sets
```bash
cargo test --release
cargo run --release --example fuzz -- 100000
cargo run --release --example bench
cargo run --release --example cli_play
```

### Python Bindings & `BatchEnv` (M3)
```bash
uv venv .venv && uv pip install --python .venv/bin/python maturin numpy gymnasium pytest
VIRTUAL_ENV=$PWD/.venv .venv/bin/maturin develop --release -m py/Cargo.toml
.venv/bin/pytest -s py/tests/test_ct_engine.py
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
