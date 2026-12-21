<p align="center">
  <img src="assets/banner.png" alt="CT-ENGINE: A PTCG Rules Engine written in Rust" width="100%">
</p>

<p align="center">
  <a href="README.md">English</a> | <strong>简体中文</strong>
</p>

# ct-engine

基于 Rust 编写的确定性、无头（Headless）Pokémon TCG **标准赛制**规则引擎，提供零拷贝 Python（`PyO3`）绑定，面向强化学习、树搜索与不完全信息博弈研究。

引擎只负责规则本身，不打包卡图美术、前端客户端，也不包含任何游戏服务器自动化脚本。

---

## 当前支持范围

### 卡池

| 分类 | 生成卡数量 | 已实现行为 |
| :--- | ---: | ---: |
| 宝可梦（基础 / 1 阶 / 2 阶） | 2,969 | 2,969 |
| 训练家 — 物品 | 110 | 110 |
| 训练家 — 支援者 | 126 | 126 |
| 训练家 — 竞技场 | 44 | 44 |
| 训练家 — 宝可梦道具 | 61 | 61 |
| 特殊能量 | 24 | 24 |
| 基础能量（功能卡） | 1 | 1 |
| **功能卡合计** | **3,335** | **3,335（100%）** |

卡库共 3,354 个 `CardDefId`：3,335 张功能卡，外加 19 个内置探针卡 / 基础能量 ID。

卡牌数据由 [`tcgdex/cards-database`](https://github.com/tcgdex/cards-database) 生成，并用 `NEEDS_SCRIPT` / `IS_ROTATED` 标记缺口与轮替状态。全部 ID 中：

- **2,262 张有手写脚本**，其余为纯数据招式与可完全降级的普通宝可梦；
- **490 张带特性**，共注册 **4,504 个招式定义**；
- 覆盖 336 张 `ex`、45 张三奖 Mega ex、11 张 GX（两奖赏规则框）、5 张太晶、29 张 ACE SPEC、8 张 TM 道具、11 张化石、22 张古代、24 张未来、2 张特性封锁卡；
- Sun & Moon 基础包（SUM，旧 A 标）作为已轮替的历史卡试点接入：新增 125 张功能卡，包含妖精属性与 4 张妖精属性宝可梦。

### 赛事覆盖

生成的完整卡池已全部实现：**3,335 / 3,335 张功能卡**，`coverage_report` / `meta_report` 以 `unimplemented == 0` 作为硬门禁。

仓库同时保留可复现的 LimitlessTCG 快照（7 场近期标准赛事、1,591 套卡表、20 个代表流派）作为回归基线：

- 赛事卡位覆盖率 **100%**，即 **1,200 / 1,200** 个卡位具备完整行为；
- 赛事中出现的 **701 / 701** 张不同卡牌已实现；
- 未实现队列为空；后续出现缺口会直接反映在 `cargo run --release --example meta_report`。

内置可直接使用的卡组包括 `Charizard/Pidgeot`、`Dragapult`、`Gardevoir`、`Raging Bolt/Ogerpon`，以及 20 个 LimitlessTCG 代表流派（Dragapult、N's Zoroark、Mega Rayquaza、Basic Box、Slowking、Mega Excadrill、Mega Lucario、Greninja 等）。任意 60 张卡组均可通过 PTCGL 卡表文本导入。

### 规则与机制

| 维度 | 已支持内容 |
| :--- | :--- |
| 赛制 | 双人标准赛制、60 张卡组、6 张奖赏卡 |
| 开局 | 掷硬币、调牌（Mulligan）与补抽、放置战斗/备战宝可梦、布置奖赏卡 |
| 回合流程 | 抽牌 → 主阶段 → 攻击 → 结束；先手第一回合不抽牌；牌库抽空判负；回合间 Pokémon Checkup |
| 卡牌类型 | 基础 / 1 阶 / 2 阶宝可梦，`ex` / Mega ex / GX（Sun & Moon）/ 太晶 / 古代 / 未来 / 化石，物品、支援者、竞技场、宝可梦道具（含 ACE SPEC、TM），基础能量与特殊能量（含妖精） |
| 主阶段动作 | 放基础宝可梦到备战区、进化（含神奇糖果）、贴基础能量、贴道具、使用物品 / 支援者 / 竞技场、发动特性、支付撤退代价换人、攻击、每回合一次竞技场效果 |
| 伤害管道 | 三层严格隔离：招式伤害 → 弱点后 / 狙击备战伤害 → 伤害指示物；弱点 ×2、抵抗 −30；太晶备战免伤；入场减伤与完全防伤；反伤 |
| 特殊状态 | 中毒、灼伤、睡眠、麻痹、混乱，含回合间结算顺序与撤退 / 进化时自动清除 |
| 奖赏与胜负 | `ex` / GX 2 奖、Mega ex 3 奖、每名玩家每局一次 GX 招式、奖赏数量修正、突然死亡、对手无场上宝可梦与牌库抽空判胜 |
| 效果原语 | 牌库 / 弃牌堆检索、看顶 N 张、磨牌、洗回并抽牌、拉人 / 换人、能量加速、放置与移动伤害指示物、弃牌回收、神奇糖果、物品锁、特性锁、备战区上限变化、TM 招式 |
| 修饰器 | 明确的过期标签：`EndOfTurn`、`WhileActive`、`UntilLeaveActiveOrEvolve`、`WhileInPlay` |
| 轮替 | `current` = G+H+I+J、`standard-2026` = H+I+J、`standard-2027` = I+J；轮替只翻转标志位，卡牌 ID 永不移动 |
| 卡组合法性 | 60 张总数、同名 4 张上限、ACE SPEC 每副 1 张、轮替卡拒绝、PTCGL 卡表解析 |

### AI 与研究接口

- **双视角观测**：`observe_view` 严格迷雾隔离；`omniscient_view` 提供上帝视角，供非对称 Critic / 信念网络使用。
- **定长张量**：`encode_obs`（326 个 `f32`）、`encode_obs_ids`（107 个 `i32`，可直接接 `nn.Embedding`）、`encode_omniscient`（390 个 `f32`）。
- **内置合法记牌器**：`PlayerKnowledge` 跟踪已知奖赏池与已知牌库顶 / 底，不泄露具体槽位；任何洗牌都会清空记忆。
- **分权限事件流**：64 条定长环缓冲，按视角脱敏。
- **隐藏信息重采样**：`determinize(viewer, prior, seed)` 仅依据观察者已知事实重建合法世界。
- **快速前瞻**：`probe_actions` 借助亚微秒级状态克隆批量试探全部合法动作。
- **无 GIL 向量化训练**：`BatchEnv(n_games=512, threads=16)` 通过 Rayon 并行推进，观测、掩码、奖励与终局标志直接写入预分配的 NumPy Buffer。
- **Gymnasium 封装**：`PTCGEnv`（单席位 / 自博弈 / 策略回调）与 `PTCGVectorEnv`。
- **对齐 `cabt` 的元数据**：`all_card_data()`、`all_attacks()`、`search_begin()`。

### 确定性回放与评测

- `ct-replay/1` — 完整对局回放，逐步状态摘要、RNG 与隐藏牌序全部锁定并可逐步验证。
- `ct-scenario/1` — 任意残局快照，加载时校验 `rule_hash`。
- `ct-bench/1` — 残局快照 + 目标（`Win` / `PrizeDifferential` / `MaxDamage` / `Survive`）+ 动作预算 + 可选黄金动作线；评分器不依赖任何模型。
- `ct-ui/1` — 只读 UI 协议：`UiSnapshot`、语义化 `UiAction` 描述、增量事件游标、`PendingStep` 描述。FastAPI/Socket.IO server 与 Web UI 位于独立仓库 **ct-arena**。

### 性能门禁

| 指标 | 门禁要求 | 实测结果 |
| :--- | :--- | :--- |
| `sizeof(GameState)` | 常驻 L1 缓存、热路径零堆分配 | **7,408 bytes** |
| 单核 `GameState::clone()` 延迟 | `< 1.0 µs` | **0.166 µs**（`166.2 ns`） |
| 单核完整对局吞吐 | `>= 5,000 games/s` | **~12,700 games/s**（`~2.57M steps/s`） |
| Python `BatchEnv(n_games=512, threads=16)` | `>= 500,000 steps/s` | **~2,930,000 steps/s**（无 GIL、零拷贝 NumPy） |

---

## 仓库目录结构

- [`core/`](core/)（`ct-core`）：纯 Rust 确定性状态机——Effect 总线、待办指令栈、合法记牌器与事件流（`knowledge.rs`）、双视角观测与元数据（`obs.rs`）、`determinize` / `probe_actions`（`search.rs`）、不变量自检、Fuzzer、基准测试、终端试玩 CLI，以及 `ct-ui/1` 编码器（`ui.rs`）。
- [`sets/`](sets/)（`ct-sets`）：标准环境卡牌数据库、静态脚本钩子、效果原语库、PTCGL 卡表解析器、内置 Meta 卡组、轮替合法性、确定性回放与 CT-Bench 评分器。
- [`py/`](py/)（`ct_engine`）：PyO3 原生扩展、无 GIL `BatchEnv`、单局 `Game` 与对齐 `cabt` 的接口，以及 Gymnasium 封装。
- [`tools/`](tools/)：`tcgdex` 卡库生成器 + 轮替 / Overlay 管线、LimitlessTCG 快照构建器、`twinleafgg` 双引擎差分对拍，以及发布工具。
- [`bench/`](bench/)：随仓库托管的 CT-Bench 残局用例、黄金分数与可验证回放。
- [`contracts/ct-ui/1/`](contracts/ct-ui/1/)：供 `ct-arena` CI 消费的跨仓 golden JSON。

文档：

- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)：状态模型、内存布局、迷雾隔离契约、不变量规则与验收标准。
- [`docs/UI_PROTOCOL.md`](docs/UI_PROTOCOL.md)：`ct-ui/1` 协议、Python API 与 `ct-arena` 的任务边界。
- [`docs/CT_BENCH.md`](docs/CT_BENCH.md)：回放 / 快照 / 评分协议与外部 AI 接入方式。
- [`docs/CARD_PIPELINE.md`](docs/CARD_PIPELINE.md)：卡库生成、轮替配置、Overlay、赛事快照与贡献门禁。
- [`docs/CARD_VERIFICATION.md`](docs/CARD_VERIFICATION.md)：语义契约审计、激活覆盖、场景矩阵与差分对拍。
- [`docs/RELEASE.md`](docs/RELEASE.md)：构建、版本来源、契约 fixture 与 tag 发布流程。

---

## 快速验证

### Rust 核心与卡组测试

```bash
cargo test --release
cargo run --release --example fuzz -- 100000
cargo run --release --example bench
cargo run --release --example cli_play
```

### 全卡池门禁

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

# 文本推导的语义契约（训练家抽牌/弃牌、招式状态/伤害/封锁）
make contracts
cargo test --release --test prompt_contract --test trainer_contract --test attack_contract

# 每卡边界盘面矩阵 + 脚本激活覆盖
cargo test --release -p ct-sets --features coverage --test scenario_matrix -- --nocapture
cargo run --release -p ct-sets --features coverage --example card_activation -- 1000
```

### Python 绑定与 `BatchEnv` 吞吐测试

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

---

## 致谢

`ct-engine` 在架构设计与规则校验上参考了以下优秀开源项目：

- **[MCG-NJU/AutoTavern](https://github.com/MCG-NJU/AutoTavern)**（`TavernGym`）：启发了我们的确定性 Rust 内存布局、零分配状态快照、精确合法动作掩码与不变量驱动的 Fuzz 门禁。
- **[twinleafgg/twinleafgg](https://github.com/twinleafgg/twinleafgg)**（及上游 **[keeshii/ryuu-play](https://github.com/keeshii/ryuu-play)**）：作为现代标准赛制宝可梦 TCG 规则行为参考与双引擎差分测试 Oracle。

## 免责声明

本项目为遵循 MIT 协议的独立、非商业研究引擎，不包含任何受版权保护的卡图美术、官方客户端资产或游戏服务器自动化外挂脚本。
