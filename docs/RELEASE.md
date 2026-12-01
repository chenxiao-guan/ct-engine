# 构建与发布

## Rust 测试与门禁

```bash
cargo test --release
cargo run --release --example fuzz_all_pool -- 100000
cargo run --release --example ctbench -- run bench/cases
cargo run --release --example meta_report
node tools/gen_carddb/rotation_drill.mjs
```

## Python Wheel

```bash
python -m pip install maturin numpy gymnasium pytest
maturin build --release -m py/Cargo.toml --out dist
python -m pip install dist/ct_engine-*.whl
python -m pytest -q py/tests/test_ct_engine.py
python py/examples/quickstart.py
```

`pyproject.toml` 使用 Maturin PEP 517 后端，`module-name = ct_engine._ct_engine`。
Wheel 自带 Rust 扩展，安装后无需 Rust 工具链。

### 本地开发（editable）

```bash
uv venv .venv && uv pip install --python .venv/bin/python maturin numpy gymnasium pytest
UV_CACHE_DIR=$PWD/.cache/uv VIRTUAL_ENV=$PWD/.venv .venv/bin/maturin develop --release -m py/Cargo.toml
.venv/bin/pytest -s py/tests/test_ct_engine.py
```

## 发布检查清单

- [ ] `cargo test --release` 全绿
- [ ] 全卡池 10 万局 Fuzz 通过
- [ ] `ctbench run bench/cases` 黄金分一致
- [ ] `meta_report` 覆盖率 >= 95%
- [ ] `rotation_drill.mjs` 通过
- [ ] Wheel 在干净虚拟环境 `pip install` 成功
- [ ] 若脚本语义变化：`SCRIPT_REVISION` 已 bump
- [ ] 若核心规则变化：`RULESET_VERSION` 已 bump
- [ ] README / ARCHITECTURE / CT_BENCH / CARD_PIPELINE 已同步

## 版本约定

- `Cargo.toml` / `pyproject.toml` / `py/Cargo.toml` 版本保持一致；
- `rule_hash` 随卡库/规则/脚本版本变化，不随 Git commit 变化；
- 回放文件必须记录 `engine_version` 与 `rule_hash`，以便跨版本审计。
