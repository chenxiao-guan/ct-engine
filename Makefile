.PHONY: test fuzz fuzz-100k bench drill meta wheel py-test fmt clean

test:
	cargo test --release

fuzz:
	cargo run --release --example fuzz_all_pool -- 10000

fuzz-100k:
	cargo run --release --example fuzz_all_pool -- 100000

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
	.venv/bin/python -m pytest -q py/tests/test_ct_engine.py

clean:
	cargo clean
	rm -rf dist
