# ct-engine Architecture & Invariant Contract (v0.3)

> **定位**：面向实卡 Pokémon TCG（60 张标准赛制）的高性能、确定性、无头（Headless）规则引擎与 AI 研究底座（纯引擎基础设施，不耦合任何模型或训练代码）。  
> 本文档是 `ct-engine` 的最高架构契约；任何功能新增与重构都必须遵守其中的内存布局、状态机约束、信息隔离契约、性能红线与合规底线。

---

## 1. 仓库目录结构

```text
ct-engine/
├── Cargo.toml                 # Cargo workspace root (members = ["core", "sets"], exclude = ["py"])
├── LICENSE                    # MIT
├── docs/
│   └── ARCHITECTURE.md        # 本文档（架构、不变量与信息隔离契约）
├── core/                      # [M1 + M3] crate `ct-core`：纯 Rust 核心规则状态机与 AI 能力层
│   ├── src/
│   │   ├── lib.rs             # 公共导出
│   │   ├── types.rs           # PlayerId, CardInstId(u8), CardDefId(u16), EnergyType, CardFlags, CardStack<N>
│   │   ├── rng.rs             # 内置确定性 xoshiro256** + SplitMix64（零第三方 RNG 漂移）
│   │   ├── cards.rs           # CardDef, ScriptHooks 静态函数表, all_card_defs(), 15 张内置探针卡
│   │   ├── state.rs           # GameState, PlayerState, PokemonSlot, TimedModifier, ModList<N>
│   │   ├── knowledge.rs       # [M3] PlayerKnowledge 合法记牌器/奖赏池追踪器 & EventLog 定长环缓冲
│   │   ├── obs.rs             # [M3] 双视角 ObserverView / OmniscientView、零拷贝张量编码、卡牌/技能元数据导出
│   │   ├── search.rs          # [M3] determinize() 合法隐藏信息重采样 & probe_actions() 批量单步前瞻
│   │   ├── effect.rs          # CheckEffect 问询管道、EventMask / ZoneMask、三层伤害拦截
│   │   ├── pending.rs         # PendingStep 纯数据待办指令栈（零闭包，100% Clone/Serialize）
│   │   ├── action.rs          # Action 枚举、平铺离散动作空间 (N_ACTIONS = 801) 与精确 legal_mask()
│   │   ├── engine.rs          # 主状态机：Setup、主阶段、三层伤害管道、CheckState、BetweenTurns
│   │   └── invariants.rs      # 120 张牌物理守恒、死锁/僵尸检测与 legal_mask 双向契约校验
│   ├── tests/
│   │   ├── rules.rs           # 基础规则边界测试 + 5 大机制探针卡测试
│   │   └── ai_capabilities.rs # [M3] 逐字节迷雾隔离测试、记牌器测试、determinize 守恒与 probe 测试
│   └── examples/
│       ├── fuzz.rs            # 随机合法动作模糊测试器（10 万局不变量校验）
│       ├── bench.rs           # 单核吞吐量与 clone() 性能门禁
│       └── cli_play.rs        # 终端交互式人机/双人试玩与种子复盘器
├── sets/                      # [M2] crate `ct-sets`：标准环境卡库、原语库与主流 Meta 卡组
│   ├── src/
│   │   ├── lib.rs             # init_standard(), all_meta_decks(), parse_ptcgl_decklist()
│   │   ├── generated_cards.rs # tcgdex 管线生成的标准环境静态卡牌定义表
│   │   ├── standard.rs        # 静态 ScriptHooks 路由注册
│   │   ├── primitives.rs      # 通用效果原语库
│   │   ├── decks.rs           # 主流 Meta 卡组与 PTCGL 卡表解析器
│   │   └── scripts/           # 分片单卡脚本实现
│   ├── examples/
│   │   └── diff_driver.rs     # 双引擎对拍驱动器（对接 Twinleaf）
│   └── tests/                 # 标准环境机制回归与语义覆盖测试
├── py/                        # [M3] crate `ct-py` -> Python 包 `ct_engine` (PyO3 + Maturin)
│   ├── Cargo.toml             # cdylib `_ct_engine` (pyo3 0.24, numpy 0.24, rayon)
│   ├── pyproject.toml         # Maturin PEP 517 打包配置
│   ├── src/lib.rs             # Game、无 GIL 多线程零拷贝 BatchEnv、all_card_data/all_attacks 等导出
│   ├── python/ct_engine/
│   │   ├── __init__.py        # 统一 Python API 导出
│   │   └── gym_env.py         # 标准 Gymnasium 封装 (PTCGEnv) 与零拷贝向量环境 (PTCGVectorEnv)
│   └── tests/
│       └── test_ct_engine.py  # Python 端到端功能测试与 BatchEnv(512, 16) 吞吐门禁测试
└── tools/                     # 差分测试与数据管线工具
```

---

## 2. 五条不可妥协的工程与合规红线

1. **热路径零字符串比较（Zero String Lookup）**：运行期严禁使用卡名字符串匹配（如 `card.name == "..."`）。所有卡牌身份、属性、标签一律使用 `CardDefId(u16)` 与位掩码 `CardFlags(u64)`。
2. **热路径零堆内存分配（Zero Heap Alloc per Step）**：一整局 PTCG 永远固定 `60 + 60 = 120` 张实体牌（`CardInstId: u8 ∈ 0..120`）。所有牌堆、手牌、叠放栈、修饰器列表、待办指令栈、`PlayerKnowledge` 与 `EventLog` 全部使用定长内联数组。整个 `GameState` 为紧凑纯数据结构体（当前 `7,072 bytes`，常驻 CPU L1 缓存），`game.clone()` 本质是一次 `memcpy`（门禁 `< 1 µs`，实测 `~0.156 µs`）。
3. **只读合法性判定与可变执行物理隔离**：
   - `can_play(&GameState, ...) -> bool` 与 `legal_mask(&GameState)` 只接收**不可变引用 `&GameState`**，由 Rust 编译器强制禁止在检查合法性时修改任何状态。
   - 严禁在 `GameState` 中存放任何函数指针闭包或协程挂起栈；多步卡牌交互一律通过可克隆、可序列化的 `PendingStep` 纯数据栈驱动，单卡脚本通过全局只读 `ScriptHooks` 函数指针表分发。
4. **严格迷雾隔离（Zero Information Leakage）**：
   - `observe_view(viewer)`、`encode_obs(viewer)` 与 `encode_obs_ids(viewer)` 严禁读取对手手牌内容、对手暗置奖赏牌、对手牌库序以及己方未公开的牌库/奖赏序。
   - `EventLog` 中涉及私密索引/暗牌的事件强制标注 `EventVisibility::PlayerOnly(actor)`，在对手视角自动脱敏。
   - `determinize()` 与 `probe_actions()` 必须强制重设独立 RNG 种子，杜绝平行宇宙搜索泄露真实未来随机数序列。
5. **开源合规底线**：本仓库为纯无头规则与数学模拟研究框架，**绝不打包或分发官方卡图美术、音效、客户端拆包资源，也不包含连接官方客户端的自动化外挂脚本**。

---

## 3. 核心状态机设计

### 3.1 区域与实体模型
* **全局实体表**：`GameState.cards: [CardInst; 120]`，其中 `0..60` 归 Player 0，`60..120` 归 Player 1。每张实体牌在任意时刻必须恰好位于一个合法区域内。
* **玩家区域**：`deck`、`hand`、`discard`、`lost_zone`、`prizes: [PrizeSlot; 6]`（6 个独立单卡槽，支持翻开正面标记）、`active: PokemonSlot`、`bench: [PokemonSlot; 8]`（动态生效上限 `bench_limit`，默认 5，可经由 `CheckBenchLimit` 扩展至 8）、`playing_trainer: Option<CardInstId>`、`knowledge: PlayerKnowledge`。
* **宝可梦槽位（`PokemonSlot`）**：
  - `pokemon_stack: CardStack<8>`（底到顶：基础 → 1 阶 → 2 阶）；
  - `energies: CardStack<60>`、`tools: CardStack<4>`；
  - `damage: u16`（伤害数值，1 伤害指示物 = 10）；
  - `conditions: SpecialConditions(u8)`：`POISONED`、`BURNED` 可共存；`ASLEEP` / `PARALYZED` / `CONFUSED` 互斥覆盖；进入备战区或进化/退化时自动清零全部特殊状态与 `UntilLeaveActiveOrEvolve` 修饰器；
  - `modifiers: ModList<12>`：统一带过期标签（`EndOfTurn`、`WhileActive`、`UntilLeaveActiveOrEvolve`、`WhileInPlay`）的修饰器数组。

### 3.2 双阶段 Effect 总线与查询管道
所有规则事件与属性查询均通过静态 `ScriptHooks` 与 `Effect` 管道分发：
1. **广播拦截阶段**：仅扫描注册了对应 `EventMask` 与 `ZoneMask` 的在场/生效卡牌钩子；卡牌可修改事件数值或阻止默认行为。
2. **默认规则落地阶段**：若未被否决，执行核心规则结算。
3. **动态问询（Query Bus）**：`query_max_hp`、`query_bench_limit`、`query_retreat_cost`、`query_attack_cost_discount`、`query_provided_energy_ext`、`query_outgoing_damage_bonus`、`query_incoming_damage`、`query_ability_locked`、`query_ko_prize_delta`、`query_tm_attack_cost`，确保任何持续光环都能实时改写规则且离场即失效。

### 3.3 三层严格隔离的伤害管道
1. **`DealDamage`（战斗区常规招式伤害）**：攻方增减伤 → 弱点（×2）与抵抗（-30） → 自动转为 `PutDamage`（标记 `weakness_applied = true`）。
2. **`PutDamage`（弱点后伤害 / 狙击备战伤害）**：太晶备战免伤、守方护盾减伤、锁 10 血等均挂在此层拦截，最终累加 `target.damage`。
3. **`PutCounters`（放置伤害指示物）**：完全绕过弱点抵抗与备战伤害护盾，直接累加 `target.damage`。

### 3.4 状态自检循环（`check_state` / SBA）
每执行完一个主动作或待办栈清空后，自动循环执行直至棋盘稳定：
1. **昏厥判定（KO）**：对全场每只宝可梦调用 `query_max_hp`，凡 `damage >= max_hp` 触发 `on_before_ko` 后清场进弃牌堆，汇总双方应拿奖赏数（普通 1 奖，ex 2 奖，Mega ex 3 奖，叠加 `query_ko_prize_delta`）；
2. **备战缩容检查**：调用 `query_bench_limit`，若某方备战非空怪数 > 上限，立即压入 `PendingStep::DiscardBenchToLimit` 强制中断选择；
3. **拿奖赏卡**：若应拿奖赏 ≥ 剩余奖赏或对手场上已无宝可梦，直接判胜终局；否则压入 `PendingStep::ChoosePrizes`；
4. **推新战斗宝可梦**：若前排为空且备战有怪，按对手先、当前回合玩家后压入 `PendingStep::PromoteActive`；
5. **终局与同归于尽判定**：统计双方满足的获胜条件数（拿完 6 奖 / 对手无在场宝可梦），条件多者胜；打平标记平局/加赛需求。

### 3.5 回合间检查（`BetweenTurns` / Pokémon Checkup）
结束回合清当前方麻痹与暂存支援者 → 按顺序结算双方前排中毒、灼伤（先贴 20 再抛硬币判恢复）、睡眠抛硬币 → 递减并清理到期 `TimedModifier` → 跑 `check_state` → 切换回合玩家 → 回合初抽 1 张（先手 T1 跳过；牌库为空立即判负）。

---

## 4. AI 与博弈研究能力层（M3，严格超集对齐官方 `cabt`）

### 4.1 引擎内置合法记牌器与事件流（`knowledge.rs`）
* **`PlayerKnowledge`**：
  - 首次合法检视牌库（`SearchDeck`）时自动锁定剩余暗置奖赏池的**排序多重集** `known_prize_pool`（排序存储确保绝不泄露单张奖赏的具体槽位）；拿奖时自动扣除对应 `CardDefId`；
  - 自动跟踪 `known_deck_top`（最大 8 张）与 `known_deck_bottom`（最大 16 张），对 Iono 等“洗混手牌放牌库底”操作标记 `known_bottom_unordered = true` 并在导出时排序防泄露；任何洗牌操作自动清空牌库顶/底记忆。
* **`EventLog`**：64 条零堆分配定长环缓冲，按 `EventVisibility` 过滤输出，对齐 `cabt` 的 `logs` 并为 M5 UI 动画提供增量事件底座。

### 4.2 双视角观测与静态元数据（`obs.rs`）
* **结构化双视角**：`observe_view(viewer)`（严格合法视角）与 `omniscient_view(perspective)`（上帝视角，供 Oracle Critic / 信念网络监督）。
* **零拷贝定长张量**：
  - `encode_obs(viewer, &mut [f32; 326])`：全局状态 + 双方标量 + 18 个场上槽位 × 16 维归一化特征；
  - `encode_obs_ids(viewer, &mut [i32; 107])`：场地、双方场上与道具、己方手牌、双方近期弃牌、己方已知奖赏池与牌库顶底的 `CardDefId` 索引（`-1` 填充），直接对接 `nn.Embedding`；
  - `encode_omniscient(perspective, &mut [f32; 390])`：在 `OBS_DIM` 基础上追加对手手牌、双方牌库与双方奖赏池的 64 维真值统计特征。
* **静态元数据导出**：`all_card_metadata()` / `all_attack_metadata()`（Python 侧 `all_card_data()` / `all_attacks()`），与 Kaggle 官方 `cabt` 引擎完全对齐。

### 4.3 隐藏信息重采样与前瞻探针（`search.rs`）
* **`determinize(viewer, opp_deck_prior, new_seed)`**：保留 `viewer` 全部合法已知事实（含已锁定的奖赏池与已知牌库顶底），重设独立 RNG 种子，对对手暗牌/牌库/暗置奖赏做合法重采样（支持外部传入对手构筑先验权重分布），100% 满足 120 张牌物理守恒与全部状态不变量。
* **`probe_actions(probe_seed)`**：基于亚微秒级 `clone()` 对全部合法动作执行批量单步试探，返回 `ActionProbe`（伤害、KO、奖赏、手牌、能量、备战区变化及回合/胜负状态）。

### 4.4 PyO3 绑定与千桌并发 `BatchEnv`（`py/`）
* **`BatchEnv`**：在 Rust 侧维护 `N` 桌 `GameState` 与独立 Rayon 线程池；`reset_into` / `step_into` / `step_with_oracle_into` 释放 Python GIL，并行推进并将观测、Card IDs、可选 Oracle 特征、合法动作掩码、奖励与终局标志零拷贝写入预分配的 C-contiguous NumPy Buffer，支持任意卡表热注入（`set_decks` / `set_all_decks`）。
* **Gymnasium 兼容层**：`PTCGEnv`（支持自博弈与单席位人机/策略回调）与 `PTCGVectorEnv`（预分配 Buffer 封装）。

---

## 5. 各阶段验收标准（Definition of Done）

### M1（已完成）
1. `cargo test --release`：全部基础规则死角测试 + 5 张机制探针假卡测试 100% 通过。
2. `cargo run --release --example fuzz -- 100000`：10 万局随机合法互打，每步通过物理不变量与 `legal_mask` 双向契约校验，0 Panic、0 死锁。
3. `cargo run --release --example bench`：单核吞吐 `>= 5,000 games/s`，单次 `clone() < 1 µs`。
4. `cargo run --release --example cli_play`：终端可完整手动试玩并复盘任意种子对局。

### M2（已完成，#1）
1. 接入 `tcgdex` 数据管线与通用效果原语库，移植首批主流标准 Meta 卡组（`Charizard/Pidgeot`、`Dragapult`、`Gardevoir`、`RagingBolt/Ogerpon`）并支持 PTCGL 卡表解析。
2. 对接 `twinleafgg` 完成双引擎差分对拍与机制回归验证。

### M3（已完成，#4）
1. **严格信息泄露单测**：修改对手暗牌或未公开牌库序时，`observe_view(0)`、`encode_obs(0)` 与 `encode_obs_ids(0)` 逐字节完全不变。
2. **`determinize` 守恒与不变量**：无先验与带先验重采样 100% 通过 120 张牌守恒与 `check_invariants`，且不改变 `viewer` 的合法观测。
3. **高并发与低延迟门禁**：Python 侧 `BatchEnv(n_games=512, threads=16)` 吞吐 `>= 500,000 steps/s`（实测 `~3.32M steps/s`），单核 `clone()` 维持 `< 1 µs`（实测 `0.156 µs`）。

### 后续演进规划
* **M4 (#5)**：全标准环境卡池覆盖、追新轮替管线与引擎级评测协议。
* **M5 (#6)**：面向 UI 与人机对战的 JSON 协议层与 HTTP/WebSocket Server（支持浏览器直接与已训练模型实时对打与复盘）。
