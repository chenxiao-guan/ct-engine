<p align="center">
  <img src="assets/banner.png" alt="CT-ENGINE: A PTCG Rules Engine written in Rust" width="100%">
</p>

# ct-engine

High-performance, deterministic, headless Pokémon TCG rules & AI research engine written in Rust.

## Workspace Layout

- [`core/`](core/) (`ct-core`): Pure-Rust deterministic game state machine, effect bus, explicit pending-step stack, invariant checker, fuzzer, benchmark, and interactive CLI.
- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md): Architecture & invariant contract.

## Quick Verification (M1)

```bash
cargo test --release
cargo run --release --example fuzz -- 100000
cargo run --release --example bench
cargo run --release --example cli_play
```

## Acknowledgements

`ct-engine` draws architectural inspiration and rules reference from two outstanding open-source projects:

- **[MCG-NJU/AutoTavern](https://github.com/MCG-NJU/AutoTavern)** (`TavernGym`): inspired our deterministic Rust arena design, zero-allocation state snapshots, exact legal-action masking, and invariant-driven fuzzing gates.
- **[twinleafgg/twinleafgg](https://github.com/twinleafgg/twinleafgg)** (and the upstream **[keeshii/ryuu-play](https://github.com/keeshii/ryuu-play)** project): serves as our community rules-behavior reference and differential-testing oracle for modern Standard Pokémon TCG mechanics.

## Disclaimer

Independent, non-commercial research engine under the MIT License. Contains no copyrighted card artwork, client assets, or game-server automation.
