<p align="center">
  <img src="assets/banner.png" alt="CT-ENGINE: A PTCG Rules Engine written in Rust" width="100%">
</p>

<p align="center">
  <a href="README.md">English</a> | <strong>简体中文</strong>
</p>

# ct-engine

基于 Rust 编写的高性能、确定性、无头（Headless）Pokémon TCG 规则与 AI 研究引擎，提供零拷贝 Python（`PyO3`）绑定，面向强化学习、树搜索与不完全信息博弈研究。

## 当前状态与性能实测

| 指标 | 门禁要求 | 实测结果 |
| :--- | :--- | :--- |
| `sizeof(GameState)` | 常驻 L1 缓存、热路径零堆分配 | **7,072 bytes** |
| 单核 `GameState::clone()` 延迟 | `< 1.0 µs` | **0.156 µs** (`155.6 ns`) |
| 单核完整对局吞吐 | `>= 5,000 games/s` | **~10,900 games/s**（`~2.21M steps/s`） |
| Python `BatchEnv(n_games=512, threads=16)` | `>= 500,000 steps/s` | **~3,320,000 steps/s**（无 GIL、零拷贝 NumPy） |

**M4 核心交付：**

- **3,229 个卡牌 ID**（3,210 张功能卡 + 19 个内置/基础能量 ID），显式标记 `NEEDS_SCRIPT` 与 `IS_ROTATED`；**3,044 / 3,210** 张具备完整行为（脚本 + 纯数据招式 + 钩子型反应卡）。
- **LimitlessTCG 赛事管线**：可复现抓取 7 场近期标准赛事 / 1,591 套卡表，沉淀 20 个代表流派；赛事卡位覆盖率 **96.75%**，并自动生成“未实现高频单卡队列”。
- **ID 稳定的轮替 + Overlay**：`tools/gen_carddb/rotation.json` 提供 current（G+H+I+J）与 standard-2026（H+I+J）配置，切换只改变标志位；`rotation_drill.mjs` 证明旧卡 ID 永不漂移、新系列只追加。
- **`CT-Bench`**：`ct-scenario/1` 残局快照、`ct-replay/1` 动作回放（逐步状态摘要）、无模型依赖的评分器与 CLI（Rust + Python）。
- **工程化**：Maturin Wheel、GitHub Actions（Rust 测试、10 万局全卡池 Fuzz、轮替演练、Python Wheel）、中英文档。

**里程碑进度：**
- **M1（已完成）**：确定性 `ct-core` 核心规则状态机、三层伤害管道、纯数据待办指令栈（`PendingStep`）、不变量自检器与 10 万局随机模糊测试。
- **M2（已完成）**：`ct-sets` 标准环境卡库（`tcgdex` 数据管线）、可复用效果原语库、主流标准 Meta 卡组以及 `twinleafgg` 双引擎差分对拍。
- **M3（已完成）**：面向 AI 与研究的引擎能力层——严格迷雾隔离视角 `observe_view` 与上帝视角 `omniscient_view`、内置合法记牌器（`PlayerKnowledge` / Prize Tracker）、分权限事件流 `EventLog`、合法隐藏信息重采样 `determinize`、极速动作前瞻 `probe_actions`、对齐官方 `cabt` 的元数据与搜索接口，以及无 GIL PyO3 `BatchEnv` 与 Gymnasium 封装。
- **M4（已完成，#5）**：完整标准环境卡池覆盖（LimitlessTCG 赛事卡位覆盖率 **96.75%**）、ID 稳定的轮替/Overlay 管线、确定性 `ct-replay/1` + `ct-bench/1` 评测协议与 `pip install` Wheel 打包。
- **M5（引擎侧已完成，#6）**：`ct-ui/1` 只读 UI 协议——`UiSnapshot`、语义化 `UiAction` 描述、增量 `EventLog` 与 `PendingStep` 提示描述。FastAPI/Socket.IO server、Twinleaf 适配与 Web UI 拆分到独立仓库 **ct-arena**。

## 仓库目录结构

- [`core/`](core/)（`ct-core`）：纯 Rust 确定性规则状态机、Effect 总线、待办指令栈、合法记牌器与事件流（`knowledge.rs`）、双视角观测与静态元数据（`obs.rs`）、`determinize` 与 `probe_actions`（`search.rs`）、不变量自检器、Fuzzer、基准测试与终端试玩 CLI。
- [`sets/`](sets/)（`ct-sets`）：标准环境卡牌数据库、静态脚本钩子、效果原语库、PTCGL 卡表解析器、主流 Meta 卡组（`Charizard/Pidgeot`、`Dragapult`、`Gardevoir`、`RagingBolt/Ogerpon`）以及 20 个 LimitlessTCG 代表流派、轮替合法性、确定性回放与 `CT-Bench` 评分器。
- [`py/`](py/)（`ct_engine`）：PyO3 原生扩展、无 GIL 多线程零拷贝 `BatchEnv`、单局 `Game` 与对齐 `cabt` 的接口（`all_card_data`、`all_attacks`、`search_begin`），以及 Gymnasium 封装（`PTCGEnv`、`PTCGVectorEnv`）。
- [`tools/`](tools/)：`tcgdex` 卡库生成器 + 轮替/Overlay 管线、LimitlessTCG 快照构建器，以及 `twinleafgg` 双引擎差分对拍。
- [`bench/`](bench/)：随仓库托管的 `CT-Bench` 残局用例、黄金分数与可验证回放。
- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)：架构设计、内存布局、迷雾隔离契约与各阶段验收标准。
- [`docs/UI_PROTOCOL.md`](docs/UI_PROTOCOL.md)：`ct-ui/1` UI 协议、Python API、与 `ct-arena` 的任务边界及 gap 清单。
- [`docs/CT_BENCH.md`](docs/CT_BENCH.md)：回放/快照/评分协议与外部 AI 接入方式。
- [`docs/CARD_PIPELINE.md`](docs/CARD_PIPELINE.md)：轮替配置、Overlay、Limitless 快照与贡献门禁。
- [`contracts/ct-ui/1/`](contracts/ct-ui/1/)：供 `ct-arena` CI 消费的跨仓 golden JSON。

## 快速验证

### Rust 核心与卡组测试
```bash
cargo test --release
cargo run --release --example fuzz -- 100000
cargo run --release --example bench
cargo run --release --example cli_play
```

### M4 门禁
```bash
# 全卡池 10 万局随机 Fuzz + legal_mask 双向契约
cargo run --release --example fuzz_all_pool -- 100000

# Standard 覆盖率（unimplemented == 0）与未实现队列
cargo run --release --example meta_report

# 确定性轮替 + 新系列追加演练
node tools/gen_carddb/rotation_drill.mjs

# CT-Bench 黄金残局 / 回放验证
cargo run --release --example ctbench -- run bench/cases
cargo run --release --example ctbench -- score bench/cases/dragapult-midgame.json
```

### Python 绑定与 `BatchEnv` 吞吐测试（M3）
```bash
uv venv .venv && uv pip install --python .venv/bin/python maturin numpy gymnasium pytest
VIRTUAL_ENV=$PWD/.venv .venv/bin/maturin develop --release -m py/Cargo.toml
.venv/bin/pytest -s py/tests/test_ct_engine.py
```

### Python 端 `CT-Bench`
```python
import json
import ct_engine

print("rule_hash:", ct_engine.rule_hash())
g = ct_engine.Game(seed=42)
snap = g.to_snapshot_json("example", "midgame")
restored = ct_engine.Game.from_snapshot_json(snap)

case = open("bench/cases/dragapult-midgame.json").read()
actions = json.loads(case)["reference_actions"]
print(ct_engine.bench_score(case, actions))
```

### Python 最小使用示例
```python
import numpy as np
import ct_engine
from ct_engine import Game, PTCGVectorEnv, builtin_decks

decks = builtin_decks()

# 1. 单局交互 / 树搜索 / 对齐 cabt 风格接口
g = Game(decks["Charizard/Pidgeot"], decks["Dragapult"], seed=42)
view = g.observe_view(viewer=0)              # 严格迷雾隔离视角 + 内置合法记牌器
oracle = g.omniscient_view(perspective=0)    # 上帝视角（供非对称 Critic / 信念网络监督）
det = g.determinize(viewer=0, new_seed=999)  # 合法隐藏信息重采样（独立 RNG 种子）
probes = g.probe_actions(probe_seed=123)     # 批量单步动作前瞻摘要
ui = g.ui_snapshot(viewer=0)                 # ct-ui/1: 视角 + 动作描述 + 事件游标
acts = g.action_descriptors(0)               # 语义化合法动作（无需在 Python 重写规则）

# 2. 高并发无 GIL 向量化强化学习环境（零拷贝 NumPy Buffer）
vec = PTCGVectorEnv(n_games=512, threads=16, include_oracle=True)
obs = vec.reset()
actions = np.empty((512,), dtype=np.int64)
vec.sample_legal_actions(seed=1, out=actions)
obs, rewards, dones, info = vec.step(actions)
```

## 致谢

`ct-engine` 在架构设计与规则校验上参考了以下优秀开源项目：

- **[MCG-NJU/AutoTavern](https://github.com/MCG-NJU/AutoTavern)**（`TavernGym`）：启发了我们的确定性 Rust 内存布局、零分配状态快照、精确合法动作掩码与不变量驱动的 Fuzz 门禁。
- **[twinleafgg/twinleafgg](https://github.com/twinleafgg/twinleafgg)**（及上游 **[keeshii/ryuu-play](https://github.com/keeshii/ryuu-play)**）：作为现代标准赛制宝可梦 TCG 规则行为参考与双引擎差分测试 Oracle。

## 免责声明

本项目为遵循 MIT 协议的独立、非商业研究引擎，不包含任何受版权保护的卡图美术、官方客户端资产或游戏服务器自动化外挂脚本。
