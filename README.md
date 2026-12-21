<p align="center">
  <img src="assets/banner.png" alt="CT-ENGINE: A PTCG Rules Engine written in Rust" width="100%">
</p>

<p align="center">
  <strong>English</strong> | <a href="README.zh-CN.md">简体中文</a>
</p>

# ct-engine

A deterministic, headless Pokémon TCG **Standard** rules engine written in Rust, with zero-copy Python (`PyO3`) bindings for reinforcement learning, tree search, and imperfect-information research.

The engine owns the rules; it does not ship card artwork, a client, or any game-server automation.

---

## What it supports today

### Card pool

| Category | Generated cards | Behaviour implemented |
| :--- | ---: | ---: |
| Pokémon (Basic / Stage 1 / Stage 2) | 2,969 | 2,969 |
| Trainer — Item | 110 | 110 |
| Trainer — Supporter | 126 | 126 |
| Trainer — Stadium | 44 | 44 |
| Trainer — Tool | 61 | 61 |
| Special Energy | 24 | 24 |
| Basic Energy (functional) | 1 | 1 |
| **Total functional cards** | **3,335** | **3,335 (100%)** |

3,354 `CardDefId`s in total: 3,335 functional cards plus 19 built-in probe / basic-energy IDs.

Card data is generated from [`tcgdex/cards-database`](https://github.com/tcgdex/cards-database) and flagged with `NEEDS_SCRIPT` / `IS_ROTATED`. Across the full ID set:

- **2,262 cards have hand-written scripts**; the rest are pure-data attacks and vanilla Pokémon lowered into `AttackExtra` variants.
- **490 cards have abilities**, **4,504 attacks** are registered.
- Notable card classes present: 336 `ex`, 45 three-prize Mega ex, 11 GX (2-prize Rule Box), 5 Tera, 29 ACE SPEC, 8 TM Tools, 11 Fossil cards, 22 Ancient, 24 Future, 2 ability lockers.
- The Sun & Moon base set (SUM, legacy A mark) is included as a rotated historical pilot: 125 new functional cards, including the Fairy type and four Fairy-type Pokémon.

### Tournament coverage

The full generated card pool is implemented: **3,335 / 3,335 functional cards**, with `coverage_report` / `meta_report` enforcing `unimplemented == 0`.

A reproducible LimitlessTCG snapshot (7 recent Standard events, 1,591 decklists, 20 representative archetypes) is kept as a regression baseline:

- **100%** of tournament card slots resolve to implemented behaviour — **1,200 / 1,200**.
- **701 / 701** unique cards seen in those events are implemented.
- The unimplemented-card queue is empty; any new gap shows up in `cargo run --release --example meta_report`.

Built-in playable decks include `Charizard/Pidgeot`, `Dragapult`, `Gardevoir`, `Raging Bolt/Ogerpon`, plus the 20 LimitlessTCG archetypes (Dragapult, N's Zoroark, Mega Rayquaza, Basic Box, Slowking, Mega Excadrill, Mega Lucario, Greninja, and more). Arbitrary 60-card decks can be imported from PTCGL decklist text.

### Rules and mechanics

| Area | Supported |
| :--- | :--- |
| Format | Two-player Standard, 60-card decks, 6 prizes |
| Setup | Coin flip, mulligans + bonus draws, active/bench placement, prize layout |
| Turn flow | Draw → main → attack → end; no draw on turn 1; deck-out loss; Pokémon Checkup |
| Card types | Basic / Stage 1 / Stage 2 Pokémon, `ex` / Mega ex / GX (Sun & Moon) / Tera / Ancient / Future / Fossil, Item, Supporter, Stadium, Tool (incl. ACE SPEC, TM), Basic and Special Energy (incl. Fairy) |
| Main-phase actions | Bench Basics, evolve (incl. Rare Candy), attach Basic Energy, attach Tools, play Items / Supporters / Stadiums, use abilities, retreat with energy discard, attack, use Stadium once per turn |
| Damage pipeline | Three isolated layers: attack damage → post-weakness / bench snipe damage → damage counters; weakness ×2, resistance −30; Tera bench shield; incoming damage shields and prevention; recoil |
| Special conditions | Poison, burn, sleep, paralysis, confusion, with checkup order and automatic clearing on retreat / evolve |
| Prizes and win | ex / GX 2 prizes, Mega ex 3 prizes, one GX attack per player per game, prize-count modifiers, sudden death, no-Pokémon and deck-out wins |
| Effect toolkit | Deck / discard search, top-N look, mill, shuffle-and-draw, gust / switch, energy acceleration, damage-counter placement and movement, discard recovery, Rare Candy, item lock, ability lock, bench-limit changes, TM attacks |
| Modifiers | Explicit lifetime tags: `EndOfTurn`, `WhileActive`, `UntilLeaveActiveOrEvolve`, `WhileInPlay` |
| Rotation | Profiles `current` = G+H+I+J, `standard-2026` = H+I+J, `standard-2027` = I+J; rotation only flips flags, IDs never move |
| Legality | 60-card count, 4-copy rule, ACE SPEC one-per-deck, rotated-card rejection, PTCGL decklist parsing |

### AI and research interfaces

- **Dual-perspective observation** — `observe_view` is strictly fog-of-war; `omniscient_view` is a ground-truth oracle for critics and belief models.
- **Fixed-shape tensors** — `encode_obs` (326 `f32`), `encode_obs_ids` (107 `i32`, ready for `nn.Embedding`), `encode_omniscient` (390 `f32`).
- **Built-in card counter** — `PlayerKnowledge` tracks the known prize pool and known deck top / bottom without leaking slot order; any shuffle clears it.
- **Visibility-filtered event log** — 64-event fixed ring buffer with per-viewer redaction.
- **Hidden-information resampling** — `determinize(viewer, prior, seed)` rebuilds a legal world from what the viewer knows.
- **Fast lookahead** — `probe_actions` clones sub-microsecond states and summarises every legal action.
- **GIL-free vectorised training** — `BatchEnv(n_games=512, threads=16)` writes observations, masks, rewards and done flags straight into pre-allocated NumPy buffers via Rayon.
- **Gymnasium wrappers** — `PTCGEnv` (single seat / self-play / callback policies) and `PTCGVectorEnv`.
- **`cabt`-aligned metadata** — `all_card_data()`, `all_attacks()`, `search_begin()`.

### Deterministic replay and evaluation

- `ct-replay/1` — full game replay with per-step state digests, RNG and hidden ordering, verified step by step.
- `ct-scenario/1` — arbitrary endgame snapshot locked to a `rule_hash`.
- `ct-bench/1` — snapshot + objective (`Win`, `PrizeDifferential`, `MaxDamage`, `Survive`) + action budget + optional golden line; scorer is model-independent.
- `ct-ui/1` — read-only UI protocol: `UiSnapshot`, semantic `UiAction` descriptors, incremental event cursor, `PendingStep` descriptions. The FastAPI/Socket.IO server and Web UI live in the separate **ct-arena** repository.

### Performance gates

| Metric | Gate | Measured |
| :--- | :--- | :--- |
| `sizeof(GameState)` | L1-resident, zero heap allocation | **7,408 bytes** |
| Single-core `GameState::clone()` | `< 1.0 µs` | **0.166 µs** (`166.2 ns`) |
| Single-core full-game throughput | `>= 5,000 games/s` | **~12,700 games/s** (`~2.57M steps/s`) |
| Python `BatchEnv(n_games=512, threads=16)` | `>= 500,000 steps/s` | **~2,930,000 steps/s** (GIL-free, zero-copy NumPy) |

---

## Workspace layout

- [`core/`](core/) (`ct-core`) — pure-Rust deterministic state machine: effect bus, pending-step stack, card counter and event log (`knowledge.rs`), dual-perspective observations and metadata (`obs.rs`), `determinize` / `probe_actions` (`search.rs`), invariants, fuzzer, benchmark, interactive CLI, and the `ct-ui/1` encoder (`ui.rs`).
- [`sets/`](sets/) (`ct-sets`) — Standard card database, static script hooks, reusable effect primitives, PTCGL parser, built-in meta decks, rotation legality, deterministic replay, and CT-Bench scoring.
- [`py/`](py/) (`ct_engine`) — PyO3 extension, GIL-free `BatchEnv`, single-game `Game` and `cabt`-aligned APIs, Gymnasium wrappers.
- [`tools/`](tools/) — `tcgdex` card generator with rotation / overlay pipeline, LimitlessTCG snapshot builder, `twinleafgg` differential harness, and release tooling.
- [`bench/`](bench/) — checked-in CT-Bench endgame cases with golden scores and verifiable replays.
- [`contracts/ct-ui/1/`](contracts/ct-ui/1/) — cross-repository golden JSON fixtures for `ct-arena` CI.

Documentation:

- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) — state model, memory layout, fog-of-war contract, invariant rules, and acceptance criteria.
- [`docs/UI_PROTOCOL.md`](docs/UI_PROTOCOL.md) — `ct-ui/1` protocol, Python API, and the ownership boundary with `ct-arena`.
- [`docs/CT_BENCH.md`](docs/CT_BENCH.md) — replay / scenario / scoring protocol and external-agent integration.
- [`docs/CARD_PIPELINE.md`](docs/CARD_PIPELINE.md) — card generation, rotation profiles, overlays, tournament snapshots, and contribution gates.
- [`docs/CARD_VERIFICATION.md`](docs/CARD_VERIFICATION.md) — semantic contract audits, activation coverage, scenario matrix, and differential testing.
- [`docs/RELEASE.md`](docs/RELEASE.md) — build, version source, fixtures, and tag release flow.

---

## Quick verification

### Rust core and sets

```bash
cargo test --release
cargo run --release --example fuzz -- 100000
cargo run --release --example bench
cargo run --release --example cli_play
```

### Pool-wide gates

```bash
# Full-pool random fuzz (100k games) + legal_mask totality
cargo run --release --example fuzz_all_pool -- 100000

# Standard coverage (unimplemented == 0 gate) + unimplemented queue
cargo run --release --example meta_report

# Deterministic rotation + append-only new-set drill
node tools/gen_carddb/rotation_drill.mjs

# CT-Bench golden endgame suite / replay verification
cargo run --release --example ctbench -- run bench/cases
cargo run --release --example ctbench -- score bench/cases/dragapult-midgame.json

# Text-derived semantic contracts (trainer draw/discard, attack status/damage/lock)
make contracts
cargo test --release --test prompt_contract --test trainer_contract --test attack_contract

# Per-card edge-board matrix + script-activation coverage
cargo test --release -p ct-sets --features coverage --test scenario_matrix -- --nocapture
cargo run --release -p ct-sets --features coverage --example card_activation -- 1000
```

### Python bindings and `BatchEnv`

```bash
uv venv .venv && uv pip install --python .venv/bin/python maturin numpy gymnasium pytest
VIRTUAL_ENV=$PWD/.venv .venv/bin/maturin develop --release -m py/Cargo.toml
.venv/bin/pytest -s py/tests/test_ct_engine.py
```

### CT-Bench from Python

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

### Minimal Python usage

```python
import numpy as np
import ct_engine
from ct_engine import Game, PTCGVectorEnv, builtin_decks

decks = builtin_decks()

# 1. Single-game interactive / tree-search / cabt-style API
g = Game(decks["Charizard/Pidgeot"], decks["Dragapult"], seed=42)
view = g.observe_view(viewer=0)              # strictly fog-of-war + prize tracker
oracle = g.omniscient_view(perspective=0)    # ground-truth oracle view for an asymmetric critic
det = g.determinize(viewer=0, new_seed=999)  # legal hidden-information resampling (fresh RNG)
probes = g.probe_actions(probe_seed=123)     # fast single-step lookahead summaries
ui = g.ui_snapshot(viewer=0)                 # ct-ui/1 snapshot: view + actions + event cursor
acts = g.action_descriptors(0)               # semantic legal actions (no rules duplication)

# 2. High-throughput GIL-free vectorised RL environment (zero-copy NumPy buffers)
vec = PTCGVectorEnv(n_games=512, threads=16, include_oracle=True)
obs = vec.reset()
actions = np.empty((512,), dtype=np.int64)
vec.sample_legal_actions(seed=1, out=actions)
obs, rewards, dones, info = vec.step(actions)
```

---

## Acknowledgements

`ct-engine` draws architectural inspiration and rules reference from two outstanding open-source projects:

- **[MCG-NJU/AutoTavern](https://github.com/MCG-NJU/AutoTavern)** (`TavernGym`) — inspired our deterministic Rust arena design, zero-allocation state snapshots, exact legal-action masking, and invariant-driven fuzzing gates.
- **[twinleafgg/twinleafgg](https://github.com/twinleafgg/twinleafgg)** (and the upstream **[keeshii/ryuu-play](https://github.com/keeshii/ryuu-play)** project) — serves as our community rules-behaviour reference and differential-testing oracle for modern Standard Pokémon TCG mechanics.

## Disclaimer

Independent, non-commercial research engine under the MIT License. Contains no copyrighted card artwork, client assets, or game-server automation.
