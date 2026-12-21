<p align="center">
  <img src="assets/banner.png" alt="ct-engine: a Pokémon TCG rules engine written in Rust" width="100%">
</p>

<p align="center">
  <strong>English</strong> | <a href="README.zh-CN.md">简体中文</a>
</p>

<p align="center">
  <a href="https://github.com/chenxiao-guan/ct-engine/actions/workflows/ci.yml"><img src="https://github.com/chenxiao-guan/ct-engine/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://pypi.org/project/ct-engine/"><img src="https://img.shields.io/pypi/v/ct-engine" alt="PyPI version"></a>
  <img src="https://img.shields.io/badge/python-3.10%2B-blue" alt="Python 3.10+">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/chenxiao-guan/ct-engine" alt="License: MIT"></a>
  <img src="https://img.shields.io/badge/status-pre--production-orange" alt="Status: pre-production">
</p>

# ct-engine

A high-performance, deterministic, headless **Pokémon Trading Card Game (PTCG)** rules engine and simulator written in Rust, built to support AI research on Pokémon TCG. It exposes Python bindings (PyO3, NumPy, Gymnasium) that plug directly into ML / RL stacks and a `ct-ui/1` API for web-based debugging.

- **Python for AI research** — PyO3 bindings, zero-copy NumPy observations, Gymnasium environments and a GIL-free `BatchEnv` for reinforcement learning, tree search and imperfect-information research.
- **Web debugging API** — the read-only `ct-ui/1` protocol provides legal-view snapshots, semantic action descriptors and incremental events for web clients. The reference web backend/frontend lives in the separate **ct-arena** repository.
- **Deterministic replay and evaluation** — `ct-replay/1`, `ct-scenario/1` and `ct-bench/1` cover full-game replays, endgame snapshots and model-independent scoring.

The engine only owns the rules. It ships no card artwork, game client or game-server automation.

> **Project status: research preview, not production-ready.**
> ct-engine has not yet been used in production or at large scale. Expect bugs and rule edge cases, and please report reproducible issues on GitHub.

## Support scope

| Area | Status |
| :--- | :--- |
| Rules engine | Complete two-player Pokémon TCG Standard rules: setup and mulligans, turn flow, evolution, energy, Trainers, abilities, damage pipeline, special conditions, prizes, win conditions, modifiers and rotation legality. |
| Card pool | All **3,210** functional cards in the current Standard pool (G–J) are implemented; `unimplemented == 0` is enforced in CI. The database also includes the 125-card Sun & Moon (A mark) pilot, **3,335 functional cards** in total. |
| Tournament coverage | LimitlessTCG snapshot of 7 events / 1,591 decklists: **1,200 / 1,200** card slots and **701 / 701** unique cards covered. |
| Roadmap | Full support for **all cards since Sun & Moon (A mark)**, plus every new release going forward. Historical backfill is in progress. |
| Interfaces | Python (`Game`, `BatchEnv`, `PTCGEnv` / `PTCGVectorEnv`), `ct-ui/1` web protocol, deterministic replay / scenario / benchmark formats. |

## Performance

Measured from a release build on an AMD Ryzen 7 8745HS. Single-core unless noted; numbers depend on hardware and workload.

| Metric | Result |
| :--- | :--- |
| Game state memory | `sizeof(GameState) = 7,496 bytes` (~7.3 KiB); no heap allocation on the hot path |
| State copy | `GameState::clone()` ≈ **0.14 µs** |
| Full game, single core | ~**10,400 games/s**; average **~96 µs/game**; ~2.1M steps/s |
| Fastest full game | **~4.2 µs** over 10,000 random games |
| Python `BatchEnv(n_games=512, threads=16)` | ~**2.9M steps/s** (GIL-free, zero-copy NumPy) |

Reproduce with `cargo run --release --example bench`. Rust benchmark targets are `clone() < 1 µs` and at least 5,000 games/s single-core; the Python test suite enforces at least 500,000 steps/s for `BatchEnv`.

## Usage

### Rust

```bash
cargo test --release
cargo run --release --example bench
cargo run --release --example cli_play   # interactive debug game
cargo run --release --example meta_report
```

`cli_play` prints the board and legal actions so you can step through a game interactively. `meta_report` reports card-pool coverage and any unimplemented cards.

### Python

```bash
pip install ct-engine
```

```python
import ct_engine

decks = ct_engine.builtin_decks()
g = ct_engine.Game(decks["Dragapult"], decks["N's Zoroark"], seed=42)

viewer = g.acting_player() or 0
view = g.observe_view(viewer=viewer)          # legal fog-of-war view
ui = g.ui_snapshot(viewer=viewer)             # ct-ui/1 snapshot for web debugging
actions = g.action_descriptors(viewer=viewer) # semantic legal actions

g.step(actions[0]["index"])                   # replace with your policy
print(g.turn(), ct_engine.rule_hash())
```

High-throughput RL:

```python
import numpy as np
from ct_engine import PTCGVectorEnv

vec = PTCGVectorEnv(n_games=512, threads=16)
obs = vec.reset()
actions = np.empty((512,), dtype=np.int64)
vec.sample_legal_actions(seed=1, out=actions)
obs, rewards, dones, info = vec.step(actions)
```

See [`py/examples/quickstart.py`](py/examples/quickstart.py) for a complete example with snapshots and `CT-Bench`.

## Documentation

- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) — state model, memory layout, fog-of-war guarantees and invariants.
- [`docs/CARD_PIPELINE.md`](docs/CARD_PIPELINE.md) — card generation, rotation profiles and the tournament snapshot.
- [`docs/CT_BENCH.md`](docs/CT_BENCH.md) — replay, scenario and scoring protocols.
- [`docs/UI_PROTOCOL.md`](docs/UI_PROTOCOL.md) — `ct-ui/1` and the boundary with `ct-arena`.
- [`CONTRIBUTING.md`](CONTRIBUTING.md) — development workflow and contribution gates.

## Acknowledgements

- **[MCG-NJU/AutoTavern](https://github.com/MCG-NJU/AutoTavern)** (`TavernGym`) — inspired the deterministic arena design, allocation-free state snapshots, legal-action masking and invariant-driven fuzzing.
- **[twinleafgg/twinleafgg](https://github.com/twinleafgg/twinleafgg)** and **[keeshii/ryuu-play](https://github.com/keeshii/ryuu-play)** — community rules references and differential-testing oracles for modern Standard mechanics.

## Keywords

Pokémon TCG (PTCG), Pokémon Trading Card Game, trading card game rules engine, game simulation, Rust, Python, PyO3, reinforcement learning, Gymnasium, MCTS, self-play, game AI, deterministic replay.

## License

MIT. An independent research project; it contains no copyrighted card artwork, official client assets or game-server automation.
