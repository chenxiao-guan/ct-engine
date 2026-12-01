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

**里程碑进度：**
- **M1（已完成）**：确定性 `ct-core` 核心规则状态机、三层伤害管道、纯数据待办指令栈（`PendingStep`）、不变量自检器与 10 万局随机模糊测试。
- **M2（已完成）**：`ct-sets` 标准环境卡库（`tcgdex` 数据管线）、可复用效果原语库、主流标准 Meta 卡组以及 `twinleafgg` 双引擎差分对拍。
- **M3（已完成）**：面向 AI 与研究的引擎能力层——严格迷雾隔离视角 `observe_view` 与上帝视角 `omniscient_view`、内置合法记牌器（`PlayerKnowledge` / Prize Tracker）、分权限事件流 `EventLog`、合法隐藏信息重采样 `determinize`、极速动作前瞻 `probe_actions`、对齐官方 `cabt` 的元数据与搜索接口，以及无 GIL PyO3 `BatchEnv` 与 Gymnasium 封装。
- **M4（规划中，#5）**：完整标准环境卡池覆盖、追新轮替管线与引擎级评测协议。
- **M5（规划中，#6）**：面向 UI 与人机对战的 JSON 协议层及 HTTP/WebSocket Server（`FastAPI` + `ct_engine`），支持浏览器直接与已训练模型实时对打与复盘。

## 仓库目录结构

- [`core/`](core/)（`ct-core`）：纯 Rust 确定性规则状态机、Effect 总线、待办指令栈、合法记牌器与事件流（`knowledge.rs`）、双视角观测与静态元数据（`obs.rs`）、`determinize` 与 `probe_actions`（`search.rs`）、不变量自检器、Fuzzer、基准测试与终端试玩 CLI。
- [`sets/`](sets/)（`ct-sets`）：标准环境卡牌数据库、静态脚本钩子、效果原语库、PTCGL 卡表解析器与主流 Meta 卡组（`Charizard/Pidgeot`、`Dragapult`、`Gardevoir`、`RagingBolt/Ogerpon`）。
- [`py/`](py/)（`ct_engine`）：PyO3 原生扩展、无 GIL 多线程零拷贝 `BatchEnv`、单局 `Game` 与对齐 `cabt` 的接口（`all_card_data`、`all_attacks`、`search_begin`），以及 Gymnasium 封装（`PTCGEnv`、`PTCGVectorEnv`）。
- [`tools/`](tools/)：双引擎差分对拍与数据生成工具。
- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)：架构设计、内存布局、迷雾隔离契约与各阶段验收标准。

## 快速验证

### Rust 核心与卡组测试
```bash
cargo test --release
cargo run --release --example fuzz -- 100000
cargo run --release --example bench
cargo run --release --example cli_play
```

### Python 绑定与 `BatchEnv` 吞吐测试（M3）
```bash
uv venv .venv && uv pip install --python .venv/bin/python maturin numpy gymnasium pytest
VIRTUAL_ENV=$PWD/.venv .venv/bin/maturin develop --release -m py/Cargo.toml
.venv/bin/pytest -s py/tests/test_ct_engine.py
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
