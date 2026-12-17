.PHONY: test fuzz fuzz-100k bench drill meta wheel py-test fmt clean version version-check ui-fixture contracts matrix activation

test:
	cargo test --release

fuzz:
	cargo run --release --example fuzz_all_pool -- 10000

fuzz-100k:
	cargo run --release --example fuzz_all_pool -- 100000

contracts:
	node tools/gen_carddb/gen_prompt_contract.mjs
	node tools/gen_carddb/gen_trainer_contract.mjs
	node tools/gen_carddb/gen_attack_contract.mjs
	node tools/gen_carddb/card_text_clusters.mjs

matrix:
	cargo test --release -p ct-sets --features coverage --test scenario_matrix -- --nocapture

activation:
	cargo run --release -p ct-sets --features coverage --example card_activation -- 1000

bench:
	cargo run --release --example ctbench -- run bench/cases

drill:
	node tools/gen_carddb/rotation_drill.mjs

meta:
	node tools/meta/build_snapshot.mjs
	node tools/meta/gen_meta_decks.mjs
	cargo run --release --example meta_report

wheel:
	UV_CACHE_DIR=$(CURDIR)/.cache/uv maturin build --release -m py/Cargo.toml --out dist

py-test:
	UV_CACHE_DIR=$(CURDIR)/.cache/uv VIRTUAL_ENV=$(CURDIR)/.venv .venv/bin/maturin develop --release -m py/Cargo.toml
	.venv/bin/python -m pytest -q py/tests

version:
	node tools/release/version.mjs

version-check:
	node tools/release/version.mjs --check

ui-fixture:
	.venv/bin/python tools/contract/gen_ui_fixture.py

clean:
	cargo clean
	rm -rf dist
