# ct-ui/1 golden fixtures

These files are the cross-repository JSON contract for the engine-side UI
protocol. They are consumed by `ct-arena` CI and must be regenerated only when
an intentional `ct-ui/1` change lands.

| File | Contents |
| --- | --- |
| `action-index.json` | Pure `Action::decode` descriptor for every index in `0..N_ACTIONS` (currently 802 entries) |
| `golden-game.json` | Fixed seed/decks/action script plus three `UiSnapshot` values, including setup, main turn, pending and event-log state |

`golden-game.json` intentionally does **not** embed a rules hash. Session and
replay layers should record `ct_engine.rule_hash()` alongside a snapshot; the
fixture itself only locks JSON shape and deterministic engine behaviour.

## Regenerate

```bash
# One-time / after Rust changes: install the current extension into the venv.
UV_CACHE_DIR=$PWD/.cache/uv VIRTUAL_ENV=$PWD/.venv \
  .venv/bin/maturin develop --release -m py/Cargo.toml

make ui-fixture
```

`tools/contract/gen_ui_fixture.py` uses only the public Python API, so the files
exercise exactly what `ct-arena` will consume. The tag release workflow also
attaches `action-index.json`, `golden-game.json`, and this README to the GitHub
Release, so `ct-arena` CI can fetch them without checking out this repository.

## Verify

```bash
cargo test --release -p ct-core --test ui_contract
.venv/bin/python -m pytest -q py/tests/test_ui_contract.py
```

`ct-arena` CI can install the wheel and then:

1. compare `ct_engine.action_index_descriptors()` with `action-index.json`;
2. replay `golden-game.json` with `ct_engine.Game` and compare each
   `ui_snapshot(viewer)` object.

Do not hand-edit these JSON files. If a field changes intentionally, bump the
protocol version (`ct-ui/2`) and add a new directory; keep `ct-ui/1` frozen for
older consumers.
