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
   - 上传到对应 tag 的 **GitHub Release**（自动 release notes）；
   - **自动上传 wheel 到 PyPI**（`publish_pypi` job）。

### PyPI / TestPyPI 凭据

| 索引 | 方式 | 配置 |
| --- | --- | --- |
| 正式 PyPI | API token | GitHub secret `PYPI_API_TOKEN`（已配置） |
| TestPyPI | OIDC trusted publishing（可选） | TestPyPI pending publisher + `testpypi` environment |

正式 PyPI 使用 `pypi` environment + `PYPI_API_TOKEN`。首次发布新项目时 token 需要
是 **Entire account** 范围（项目还不存在，无法使用 project-scoped token）；首次上传
成功后建议改成只允许 `ct-engine` 项目的 token。

```bash
# 重新设置/轮换 token（从标准输入读取，不进入 shell history）
gh secret set PYPI_API_TOKEN --repo chenxiao-guan/ct-engine < /path/to/pypi-token
```

TestPyPI 是可选通道，使用 **OIDC trusted publishing**。首次使用前在
https://test.pypi.org/manage/account/publishing/ 添加 pending publisher：

| 字段 | 值 |
| --- | --- |
| PyPI Project Name | `ct-engine` |
| Owner | `chenxiao-guan` |
| Repository name | `ct-engine` |
| Workflow name | `release.yml` |
| Environment name | `testpypi` |

### 可选：TestPyPI 手动发布

在 Actions 页面手动运行 `release`，勾选 `publish_testpypi`：

- 只上传 TestPyPI，不创建 GitHub Release（`github-release` 仅 tag push 触发）；
- 若同时勾选 `publish_pypi`，会按顺序/并行分别发布到两个索引；
- 同一个版本不能重复上传；需要重发时先 bump `VERSION`。

手动发布到 PyPI（不创建新 tag，用于补发当前版本）：

```bash
gh workflow run release.yml --repo chenxiao-guan/ct-engine --ref main \
  -f publish_pypi=true
```

> PyPI/TestPyPI 对已存在版本会拒绝上传；补发前确认版本号尚未被占用。

## 6. 发布检查清单

- [ ] `cargo test --release` 全绿（含 `core/tests/ui_contract.rs`）
- [ ] 全卡池 10 万局 Fuzz 通过
- [ ] `ctbench run bench/cases` 黄金分一致；版本变化时已重新生成 cases
- [ ] `meta_report` 覆盖率 `unimplemented == 0`
- [ ] `rotation_drill.mjs` 通过
- [ ] `node tools/release/version.mjs --check` 通过
- [ ] Wheel 在干净虚拟环境 `pip install` 成功
- [ ] `pytest py/tests` 全绿
- [ ] `contracts/ct-ui/1/` 与 `ui_snapshot()` 输出一致
- [ ] `PYPI_API_TOKEN` 已配置且对当前版本有效
- [ ] 若使用 TestPyPI：pending publisher 已配置
- [ ] PyPI / TestPyPI 发布后 `pip install ct-engine==<version>` 可安装（首次发布后）
- [ ] 若脚本语义变化：`SCRIPT_REVISION` 已 bump
- [ ] 若核心规则变化：`RULESET_VERSION` 已 bump
- [ ] README / README.zh-CN / ARCHITECTURE / UI_PROTOCOL / CT_BENCH / CARD_PIPELINE 已同步

## 7. 版本约定

- `VERSION` 权威；`core` / `sets` / `py` Cargo 清单与 `pyproject.toml` 必须一致；
- `rule_hash` 随卡库/规则/脚本/引擎版本变化，不随 Git commit 变化；
- 回放文件必须记录 `engine_version` 与 `rule_hash`，以便跨版本审计；
- `ct-ui/1` 是协议版本，与引擎 `VERSION` 解耦：引擎可以升级而 `ct-ui/1` 不变。
