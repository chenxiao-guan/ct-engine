# 构建与发布

## 1. Rust 测试与门禁

```bash
cargo test --release
cargo run --release --example fuzz_all_pool -- 100000
cargo run --release --example ctbench -- run bench/cases
cargo run --release --example meta_report
node tools/gen_carddb/rotation_drill.mjs
node tools/release/version.mjs --check
```

## 2. Python Wheel（本地）

```bash
python -m pip install maturin numpy gymnasium pytest
maturin build --release -m py/Cargo.toml --out dist
python -m pip install dist/ct_engine-*.whl
python -m pytest -q py/tests/test_ct_engine.py py/tests/test_ui_contract.py
python py/examples/quickstart.py
```

`pyproject.toml` 使用 Maturin PEP 517 后端，`module-name = ct_engine._ct_engine`。
Wheel 自带 Rust 扩展，安装后无需 Rust 工具链。

### 本地开发（editable）

```bash
uv venv .venv && uv pip install --python .venv/bin/python maturin numpy gymnasium pytest
UV_CACHE_DIR=$PWD/.cache/uv VIRTUAL_ENV=$PWD/.venv .venv/bin/maturin develop --release -m py/Cargo.toml
.venv/bin/pytest -s py/tests/test_ct_engine.py py/tests/test_ui_contract.py
```

## 3. 版本唯一来源

仓库根目录的 `VERSION` 是**唯一版本源**。以下位置由脚本同步：

- `core/Cargo.toml` `[package].version`
- `sets/Cargo.toml` `[package].version`
- `py/Cargo.toml` `[package].version`（决定 wheel 版本）
- `py/pyproject.toml` `[project].version`

```bash
# 修改 VERSION 后同步所有清单
node tools/release/version.mjs

# CI 只读校验；不一致直接失败
node tools/release/version.mjs --check
```

`ct_engine.__version__` 来自 `py/Cargo.toml`，`rule_hash()` 混入
`ct-sets::ENGINE_VERSION`，因此版本变化会改变 `rule_hash`。

> 版本 bump 后必须重新生成 CT-Bench 黄金用例，否则内嵌的 `rule_hash` 会拒绝加载：
>
> ```bash
> cargo run --release --example ctbench -- gen-cases bench/cases
> ```

## 4. `ct-ui/1` 契约 fixture

`contracts/ct-ui/1/` 是 `ct-arena` CI 消费的 golden JSON：

```bash
make ui-fixture     # 需要先 maturin develop / 安装当前 wheel
cargo test --release -p ct-core --test ui_contract
.venv/bin/python -m pytest -q py/tests/test_ui_contract.py
```

仅在**有意**修改 `ct-ui/1` 时重新生成；破坏性变更请新增 `contracts/ct-ui/2/`
并升级 `UI_PROTOCOL`。

## 5. Tag 发布流程

发布 workflow：`.github/workflows/release.yml`。

1. 确认 `main` 全绿，且 `VERSION` 与三个 Cargo 清单 + `pyproject.toml` 一致；
2. 更新 `VERSION`，运行 `node tools/release/version.mjs`；
3. 若版本变化：重新生成 `bench/cases/*.json` 并跑 `cargo test --release`；
4. 走 PR 合并（`main` 受保护，禁止直接 push）；
5. 打 tag 并推送：

   ```bash
   git checkout main && git pull
   git tag -a v0.1.0 -m "ct-engine v0.1.0"
   git push origin v0.1.0
   ```

6. `release` workflow 会：
   - 校验 `VERSION` 与 tag 完全一致（`vX.Y.Z`）；
   - 为 CPython **3.10 / 3.11 / 3.12 / 3.13** 构建 **linux x86_64 manylinux**
     wheel（`PyO3/maturin-action`，`--compatibility pypi`）；
   - 汇总 wheel，生成 `SHA256SUMS`；
   - 将 `contracts/ct-ui/1/` 的 golden JSON（`action-index.json`、`golden-game.json`）
     一并作为 Release asset 上传；
   - 上传到对应 tag 的 **GitHub Release**（自动 release notes）。

### 可选：TestPyPI

在 Actions 页面手动运行 `release`，勾选 `publish_testpypi`：

- job 使用 `environment: testpypi` + OIDC trusted publishing；
- 需要先在 TestPyPI 配置该仓库的 trusted publisher；
- 不配置也不影响正常 tag 发布（TestPyPI job 只在手动勾选时运行）。

当前**未发布到 PyPI**；在 ct-arena 开始消费之前，先通过 GitHub Release 的 wheel
或 TestPyPI 验证安装。等 API 稳定后再决定正式 PyPI 项目名与发布策略。

## 6. 发布检查清单

- [ ] `cargo test --release` 全绿（含 `core/tests/ui_contract.rs`）
- [ ] 全卡池 10 万局 Fuzz 通过
- [ ] `ctbench run bench/cases` 黄金分一致；版本变化时已重新生成 cases
- [ ] `meta_report` 覆盖率 `unimplemented == 0`
- [ ] `rotation_drill.mjs` 通过
- [ ] `node tools/release/version.mjs --check` 通过
- [ ] Wheel 在干净虚拟环境 `pip install` 成功
- [ ] `pytest py/tests/test_ct_engine.py py/tests/test_ui_contract.py` 全绿
- [ ] `contracts/ct-ui/1/` 与 `ui_snapshot()` 输出一致
- [ ] 若脚本语义变化：`SCRIPT_REVISION` 已 bump
- [ ] 若核心规则变化：`RULESET_VERSION` 已 bump
- [ ] README / ARCHITECTURE / UI_PROTOCOL / CT_BENCH / CARD_PIPELINE 已同步

## 7. 版本约定

- `VERSION` 权威；`core` / `sets` / `py` Cargo 清单与 `pyproject.toml` 必须一致；
- `rule_hash` 随卡库/规则/脚本/引擎版本变化，不随 Git commit 变化；
- 回放文件必须记录 `engine_version` 与 `rule_hash`，以便跨版本审计；
- `ct-ui/1` 是协议版本，与引擎 `VERSION` 解耦：引擎可以升级而 `ct-ui/1` 不变。
