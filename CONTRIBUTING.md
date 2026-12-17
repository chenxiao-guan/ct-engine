# Contributing to ct-engine

Thanks for helping build a deterministic, headless Pokémon TCG research engine.
This guide is the short version; the full card-pipeline details live in
[`docs/CARD_PIPELINE.md`](docs/CARD_PIPELINE.md), and the verification layers
that check card semantics live in
[`docs/CARD_VERIFICATION.md`](docs/CARD_VERIFICATION.md).

The current support matrix — card categories, mechanics, card-pool coverage,
Python APIs, replay and UI protocol — is maintained in
[`README.md`](README.md#what-it-supports-today). Check it before opening a
card-implementation or feature issue so the scope is clear.

## Every change goes through an issue + PR

`main` is protected. Direct pushes are disabled; every change needs:

1. an issue describing the work,
2. a pull request whose description references it (`Closes #123`, `Refs #123`, ...),
3. a passing required CI matrix (Rust tests + CT-Bench, 100k fuzz, card DB drill, Python wheel, and the issue-link policy check),
4. at least one approving review and resolved review conversations.

The repository has a PR template; keep the `Closes #` line or the
`PR policy (issue linked)` check will fail. Emergency admin bypass should be
treated as an incident, not a normal workflow.

## Non-negotiable contracts

1. **No string lookups on the hot path.** Use `CardDefId` + `CardFlags`.
2. **No heap allocation per step.** `GameState` is a fixed-size, `Copy`-cloneable
   value; new state belongs in inline arrays, not `Vec`.
3. **Read-only legality.** `legal_mask` / `can_play` take `&GameState`.
4. **Fog of war.** Never read opponent hand / facedown prizes / deck order from a
   viewer-perspective API; `EventLog` private events must be redacted.
5. **ID stability.** Never change an existing print's functional signature. Add
   new cards through `tools/gen_carddb/overlays/` or the tcgdex data; existing
   `CardDefId`s must not move.

## Before you start

```bash
cargo test --release
node tools/gen_carddb/rotation_drill.mjs
cargo run --release --example meta_report
```

All three must be green. The repo targets stable Rust and Node 20+.

## Implementing a card

1. Regenerate/locate the card:
   ```bash
   node tools/gen_carddb/gen_carddb.mjs
   # find the id + missing text in tools/gen_carddb/manifest.json
   ```
2. Add the script in the matching `sets/src/scripts/*.rs` shard and register
   `cards[id].script = id`.
3. If it is a continuous effect, wire the query hook in `standard.rs` or
   `sets/src/scripts/mod.rs`.
4. Add a rules-boundary test (not just "it runs"):
   - required energy / damage numbers;
   - KO / prize interaction;
   - an edge case (empty deck, full bench, ability lock, ...).
   Also check whether the printed text hits an existing text-derived contract
   (trainer hand-discard / fixed draw, attack status / fixed damage, deck
   search). Update the generated lists with `make contracts`; if a contract
   exposes a defect you cannot fix in the same change, add an explicit debt
   entry with a reason instead of silently skipping it.
5. Run the gates:
   ```bash
   cargo test --release
   cargo test --release -p ct-sets --features coverage --test scenario_matrix
   cargo run --release --example fuzz_all_pool -- 10000
   cargo run --release --example meta_report
   make contracts
   ```
   CI additionally runs the 45% script-activation floor, checks that generated
   contract modules are in sync with the card DB, and (nightly) runs the
   twinleaf full-game differential.
6. Differential check (needs a local twinleafgg checkout): `cd tools/diff_twinleaf && npx tsx card_oracle.ts --check`.
   The nightly `oracle` workflow runs the same check against the committed
   `tools/diff_twinleaf/baseline.json`; a new mismatch id or a new
   "engines disagree about whether the card asks" id fails it, and
   `npx tsx diff_test.ts 500` additionally compares full seeded games turn by
   turn.

If the card text has been lowered fully into pure-data `AttackExtra`, you may not
need a script at all — only add one when behaviour cannot be expressed by the
existing variant set.

## Changing card data / rotation

- **Rotation**: edit `tools/gen_carddb/rotation.json`, regenerate, and run
  `rotation_drill.mjs`. Do **not** delete rotated cards.
- **Errata / missing field**: add a `prints` entry in
  `tools/gen_carddb/overlays/`.
- **New set**: add its tcgdex folder code in `gen_carddb.mjs` (series maps), or
  ship an overlay while upstream data catches up.
- Regenerate `sets/src/meta_generated.rs` only via
  `node tools/meta/gen_meta_decks.mjs`.

## Replay / benchmark changes

- Bump `RULESET_VERSION` (`core/src/rules.rs`) for core rules changes.
- Bump `SCRIPT_REVISION` (`sets/src/version.rs`) for script semantics changes.
- Regenerate golden cases if (and only if) the behaviour change is intended:
  ```bash
  cargo run --release --example ctbench -- gen-cases bench/cases
  cargo test --release
  ```

## Style

- `cargo fmt` is encouraged for touched files; the repository is not yet
  fully rustfmt-clean, so keep diffs focused.
- Prefer explicit constants and `const fn` where the existing code does.
- No new runtime dependencies without a clear reason; the core has no
  third-party RNG and must stay deterministic.

## Licensing

By contributing you agree that your code is released under the MIT License.
Do not add copyrighted card artwork, client assets, or automation that violates
Pokémon TCG Live / PTCG terms.
