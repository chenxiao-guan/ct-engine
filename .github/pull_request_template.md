## Issue

<!-- Required by the "PR policy (issue linked)" check. Example: Closes #123 -->
Closes #

## Summary

<!-- What changed and why? -->

## Verification

- [ ] `cargo test --release`
- [ ] `cargo run --release --example fuzz_all_pool -- 10000` (or 100000 for card/engine changes)
- [ ] `cargo run --release --example ctbench -- run bench/cases`
- [ ] `cargo run --release --example meta_report` (card pool changes)
- [ ] `node tools/gen_carddb/rotation_drill.mjs` (card data / pipeline changes)
- [ ] Python wheel / `pytest` (Python binding changes)

## Notes for reviewers

<!-- Risks, rule-hash/SCRIPT_REVISION changes, deck/card legality impacts, etc. -->
