<p align="center">
  <img src="assets/banner.png" alt="ct-engine: a Pokémon TCG rules engine written in Rust" width="100%">
</p>

<p align="center">
  <a href="README.md">English</a> | <strong>简体中文</strong>
</p>

<p align="center">
  <a href="https://github.com/chenxiao-guan/ct-engine/actions/workflows/ci.yml"><img src="https://github.com/chenxiao-guan/ct-engine/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://pypi.org/project/ct-engine/"><img src="https://img.shields.io/pypi/v/ct-engine" alt="PyPI version"></a>
  <img src="https://img.shields.io/badge/python-3.10%2B-blue" alt="Python 3.10+">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/chenxiao-guan/ct-engine" alt="License: MIT"></a>
  <img src="https://img.shields.io/badge/status-pre--production-orange" alt="Status: pre-production">
</p>

# ct-engine

用 Rust 编写的高性能、确定性、无头 Pokémon Trading Card Game（PTCG，宝可梦集换式卡牌游戏）规则引擎与对局模拟器，主要用于助力 Pokémon TCG 相关的 AI 研究。项目提供 PyO3 绑定，可直接对接 Python 各类机器学习 / 强化学习上层框架，并提供可对接 Web 项目的 `ct-ui/1` 调试接口。

- **面向 AI 研究的 Python 接口** — PyO3 绑定、零拷贝 NumPy 观测、Gymnasium 环境与无 GIL 的 `BatchEnv`，支持强化学习、树搜索与不完全信息博弈研究。
- **Web 调试接口** — 只读的 `ct-ui/1` 协议提供合法视角快照、语义化动作描述与增量事件，可供 Web 项目接入；参考的后端 / 前端实现位于独立的 **ct-arena** 仓库。
- **确定性回放与评测** — `ct-replay/1`、`ct-scenario/1`、`ct-bench/1` 覆盖完整对局回放、残局快照与不依赖模型的评分。

引擎只负责规则，不打包任何卡图美术、客户端或游戏服务器自动化。

> **项目状态：研究预览，尚未生产就绪。**
> ct-engine 目前尚未投入生产环境，也还没有大规模使用经验。请预期存在 bug 与规则边界问题；遇到问题时，欢迎在 GitHub 提交可复现的 issue。

## 支持范围

| 方向 | 状态 |
| :--- | :--- |
| 规则引擎 | 完整的双人 Pokémon TCG Standard 规则：开局与调牌、回合流程、进化、能量、训练家、特性、伤害管道、特殊状态、奖赏、胜负判定、修饰器与轮替合法性。 |
| 卡池 | 当前 Standard 环境（G–J）的 **3,210** 张功能卡已全部实现；CI 以 `unimplemented == 0` 作为硬门禁。卡库另含 125 张 Sun & Moon（A 标）试点卡，共 **3,335 张功能卡**。 |
| 赛事覆盖 | LimitlessTCG 快照（7 场赛事 / 1,591 套卡表）：**1,200 / 1,200** 个卡位与 **701 / 701** 张唯一卡牌均已覆盖。 |
| 长期目标 | 支持 **Sun & Moon（A 标）以来的全部卡牌**，并持续跟进之后新出的卡牌。历史卡补充正在进行中。 |
| 接口 | Python（`Game`、`BatchEnv`、`PTCGEnv` / `PTCGVectorEnv`）、`ct-ui/1` Web 协议、确定性回放 / 残局 / 评测格式。 |

## 性能

以下为 AMD Ryzen 7 8745HS 上 release 构建的实测结果；除特别说明外均为单线程，实际数值取决于硬件与负载。

| 指标 | 结果 |
| :--- | :--- |
| 对局状态内存 | `sizeof(GameState) = 7,496 bytes`（约 7.3 KiB）；热路径无堆分配 |
| 状态拷贝 | `GameState::clone()` ≈ **0.14 µs** |
| 单核完整对局 | ~**10,400 局/秒**；平均 **~96 µs/局**；~210 万步/秒 |
| 最快完整对局 | 10,000 局随机对局中约 **4.2 µs** |
| Python `BatchEnv(n_games=512, threads=16)` | ~**290 万步/秒**（无 GIL、零拷贝 NumPy） |

可通过 `cargo run --release --example bench` 复现。Rust 基准的目标门槛为 `clone() < 1 µs` 与单核 ≥ 5,000 局/秒；Python 测试套件会校验 `BatchEnv` ≥ 50 万步/秒。

## 使用示例

### Rust

```bash
cargo test --release
cargo run --release --example bench
cargo run --release --example cli_play   # 交互式调试对局
cargo run --release --example meta_report
```

`cli_play` 会打印当前场面与合法动作，便于逐步调试一局游戏；`meta_report` 输出卡池覆盖率与尚未实现的卡牌。

### Python

```bash
pip install ct-engine
```

```python
import ct_engine

decks = ct_engine.builtin_decks()
g = ct_engine.Game(decks["Dragapult"], decks["N's Zoroark"], seed=42)

viewer = g.acting_player() or 0
view = g.observe_view(viewer=viewer)          # 严格迷雾的合法视角
ui = g.ui_snapshot(viewer=viewer)             # ct-ui/1 快照，供 Web 调试
actions = g.action_descriptors(viewer=viewer) # 语义化合法动作

g.step(actions[0]["index"])                   # 替换为你的策略
print(g.turn(), ct_engine.rule_hash())
```

高吞吐强化学习循环：

```python
import numpy as np
from ct_engine import PTCGVectorEnv

vec = PTCGVectorEnv(n_games=512, threads=16)
obs = vec.reset()
actions = np.empty((512,), dtype=np.int64)
vec.sample_legal_actions(seed=1, out=actions)
obs, rewards, dones, info = vec.step(actions)
```

包含快照与 `CT-Bench` 的完整示例见 [`py/examples/quickstart.py`](py/examples/quickstart.py)。

## 文档

- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)：状态模型、内存布局、迷雾隔离契约与不变量。
- [`docs/CARD_PIPELINE.md`](docs/CARD_PIPELINE.md)：卡库生成、轮替配置与赛事快照。
- [`docs/CT_BENCH.md`](docs/CT_BENCH.md)：回放、残局与评分协议。
- [`docs/UI_PROTOCOL.md`](docs/UI_PROTOCOL.md)：`ct-ui/1` 与 `ct-arena` 的任务边界。
- [`CONTRIBUTING.md`](CONTRIBUTING.md)：开发流程与贡献门禁。

## 致谢

- **[MCG-NJU/AutoTavern](https://github.com/MCG-NJU/AutoTavern)**（`TavernGym`）：启发了确定性对局引擎设计、零分配状态快照、合法动作掩码与不变量驱动的 Fuzz 测试。
- **[twinleafgg/twinleafgg](https://github.com/twinleafgg/twinleafgg)** 与 **[keeshii/ryuu-play](https://github.com/keeshii/ryuu-play)**：现代 Standard 机制的社区规则参考与差分测试 Oracle。

## 关键词

宝可梦 TCG（PTCG）、宝可梦集换式卡牌游戏、规则引擎、对局模拟、Rust、Python、PyO3、强化学习、Gymnasium、蒙特卡洛树搜索、自博弈、游戏 AI、确定性回放。

## 许可

MIT。独立研究项目，不包含任何受版权保护的卡图美术、官方客户端资源或游戏服务器自动化脚本。
