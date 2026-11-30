# ct-engine Architecture & Invariant Contract (v0.1)

> **定位**：面向实卡 Pokémon TCG（60 张标准赛制）的高性能、确定性、无头（Headless）规则引擎与 AI 研究底座。  
> 本文档是 `ct-engine/core` 的最高架构契约；任何功能新增与重构都必须遵守其中的内存布局、状态机约束、性能红线与合规底线。

---

## 1. 仓库目录规划

```text
ct-engine/
├── Cargo.toml                 # Cargo workspace root
├── LICENSE                    # MIT
├── docs/
│   └── ARCHITECTURE.md        # 本文档（架构与不变量契约）
├── core/                      # [M1] crate `ct-core`：纯 Rust 核心规则状态机（零外部重依赖）
│   ├── src/
│   │   ├── lib.rs             # 公共导出
│   │   ├── types.rs           # PlayerId, CardInstId(u8), CardDefId(u16), EnergyType, Bitflags
│   │   ├── rng.rs             # 内置确定性 xoshiro256** + SplitMix64（零第三方 RNG 漂移）
│   │   ├── cards.rs           # CardDef, CardDb, Script 钩子表, 15 张内置白板/探针测试卡
│   │   ├── state.rs           # GameState, PlayerState, PokemonSlot, CardStack<N>, TimedModifier
│   │   ├── effect.rs          # Effect 枚举、CheckEffect 问询管道、EventMask / ZoneMask
│   │   ├── pending.rs         # PendingStep 纯数据待办指令栈（零闭包，100% Clone/Serialize）
│   │   ├── action.rs          # Action 枚举、平铺离散动作空间与精确 legal_mask()
│   │   ├── engine.rs          # 主状态机：Setup、主阶段、三层伤害管道、CheckState、BetweenTurns
│   │   └── invariants.rs      # 物理守恒与状态机合法性自检器
│   ├── tests/
│   │   └── rules.rs           # 基础规则边界测试 + 5 大机制探针卡测试
│   └── examples/
│       ├── fuzz.rs            # 随机合法动作模糊测试器（10 万局不变量校验）
│       ├── bench.rs           # 单核吞吐量与 clone() 性能门禁
│       └── cli_play.rs        # 终端交互式人机/双人试玩与种子复盘器
├── sets/                      # [M2] 标准环境单卡脚本与 tcgdex 数据生成管线（暂未创建）
└── py/                        # [M3] PyO3 绑定与 BatchEnv 向量化采样环境（暂未创建）
```

---

## 2. 四条不可妥协的工程与合规红线

1. **热路径零字符串比较（Zero String Lookup）**：运行期严禁使用卡名字符串匹配（如 `card.name == "..."`）。所有卡牌身份、属性、标签一律使用 `CardDefId(u16)` 与位掩码 `CardFlags(u64)`。
2. **热路径零堆内存分配（Zero Heap Alloc per Step）**：一整局 PTCG 永远固定 `60 + 60 = 120` 张实体牌（`CardInstId: u8 ∈ 0..120`）。所有牌堆、手牌、叠放栈、修饰器列表和待办指令栈全部使用定长内联数组 `CardStack<N>` / `SmallStack<T, N>`。整个 `GameState` 为紧凑纯数据结构体（约 4–6 KB，常驻 CPU L1 缓存），`game.clone()` 本质上是一次 `memcpy`（目标 `< 1 µs`）。
3. **只读合法性判定与可变执行物理隔离**：
   - `can_play(&GameState, ...) -> bool` 与 `legal_mask(&GameState)` 只接收**不可变引用 `&GameState`**，由 Rust 编译器强制禁止在检查合法性时修改任何状态（彻底杜绝“试跑抓异常污染牌局”的隐患）。
   - 严禁在 `GameState` 中存放任何函数指针闭包或协程挂起栈；多步卡牌交互一律通过可克隆、可序列化的 `PendingStep` 纯数据栈驱动。
4. **开源合规底线**：本仓库为纯无头规则与数学模拟研究框架，**绝不打包或分发官方卡图美术、音效、客户端拆包资源，也不包含连接官方客户端的自动化外挂脚本**。

---

## 3. 核心状态机设计

### 3.1 区域与实体模型
* **全局实体表**：`GameState.cards: [CardInst; 120]`，其中 `0..60` 归 Player 0，`60..120` 归 Player 1。每张实体牌在任意时刻必须恰好位于一个合法区域内。
* **玩家区域**：`deck`、`hand`、`discard`、`lost_zone`、`prizes: [PrizeSlot; 6]`（6 个独立单卡槽，支持翻开正面标记）、`active: PokemonSlot`、`bench: [PokemonSlot; 8]`（动态生效上限 `bench_limit`，默认 5，可经由 `CheckBenchLimit` 扩展至 8）、`playing_trainer: Option<CardInstId>`。
* **宝可梦槽位（`PokemonSlot`）**：
  - `pokemon_stack: CardStack<8>`（底到顶：基础 → 1 阶 → 2 阶）；
  - `energies: CardStack<20>`、`tools: CardStack<4>`；
  - `damage: u16`（伤害数值，1 伤害指示物 = 10）；
  - `conditions: SpecialConditions(u8)`：`POISONED`、`BURNED` 可共存；`ASLEEP` / `PARALYZED` / `CONFUSED` 互斥覆盖；进入备战区或进化/退化时自动清零全部特殊状态与 `UntilLeaveActiveOrEvolve` 修饰器；
  - `modifiers: TimedModList`：统一带过期标签（`EndOfTurn(PlayerId, u8)`、`WhileActive`、`UntilLeaveActiveOrEvolve`、`WhileInPlay`）的修饰器数组，替代散装布尔字段。

### 3.2 双阶段 Effect 总线与查询管道
所有规则事件与属性查询均通过 `Effect` 枚举分发：
1. **广播拦截阶段**：仅扫描注册了对应 `EventMask` 与 `ZoneMask` 的在场/生效卡牌的 `Script` 钩子；卡牌可修改事件数值或置 `prevent_default = true`。
2. **默认规则落地阶段**：若未被否决，执行核心规则结算。
3. **动态问询（Query Bus）**：`CheckHp`、`CheckBenchLimit`、`CheckRetreatCost`、`CheckAttackCost`、`CheckProvidedEnergy`、`CheckCanEvolve`、`CheckWeaknessResistance`，确保任何持续光环都能实时改写规则且离场即失效。

### 3.3 三层严格隔离的伤害管道
1. **`DealDamage`（战斗区常规招式伤害）**：攻方增减伤 → 弱点（×2）与抵抗（-30） → 自动转为 `PutDamage`（标记 `weakness_applied = true`）。
2. **`PutDamage`（弱点后伤害 / 狙击备战伤害）**：太晶备战免伤、守方护盾减伤、锁 10 血等均挂在此层拦截，最终累加 `target.damage`。
3. **`PutCounters`（放置伤害指示物）**：完全绕过弱点抵抗与备战伤害护盾，直接累加 `target.damage`。

### 3.4 状态自检循环（`check_state` / SBA）
每执行完一个主动作或待办栈清空后，自动循环执行直至棋盘稳定：
1. **昏厥判定（KO）**：对全场每只宝可梦调用 `CheckHp`，凡 `damage >= max_hp` 全部清场进弃牌堆，汇总双方应拿奖赏数（普通 1 奖，ex 2 奖，可扩展）；
2. **备战缩容检查**：调用 `CheckBenchLimit`，若某方备战非空怪数 > 上限，立即压入 `PendingStep::DiscardBenchToLimit` 强制中断选择；
3. **拿奖赏卡**：若应拿奖赏 ≥ 剩余奖赏或对手场上已无宝可梦，直接判胜终局；否则压入 `PendingStep::ChoosePrizes`；
4. **推新战斗宝可梦**：若前排为空且备战有怪，按对手先、当前回合玩家后压入 `PendingStep::PromoteActive`；
5. **终局与同归于尽判定**：统计双方满足的获胜条件数（拿完 6 奖 / 对手无在场宝可梦），条件多者胜；打平标记平局/加赛需求。

### 3.5 回合间检查（`BetweenTurns` / Pokémon Checkup）
结束回合清当前方麻痹与暂存支援者 → 按顺序结算双方前排中毒、灼伤（先贴 20 再抛硬币判恢复）、睡眠抛硬币 → 递减并清理到期 `TimedModifier` → 跑 `check_state` → 切换回合玩家 → 回合初抽 1 张（先手 T1 跳过；牌库为空立即判负）。

---

## 4. M1 阶段验收标准（Definition of Done）

1. **`cargo test --release`**：全部基础规则死角测试 + 5 张机制探针假卡测试 100% 通过。
2. **`cargo run --release --example fuzz -- 100000`**：10 万局随机合法互打，每步通过全部物理不变量与 `legal_mask` 双向契约校验，0 Panic、0 死锁。
3. **`cargo run --release --example bench`**：单核白板对局吞吐 `>= 5,000 games/sec`，单次 `clone() < 1 µs`。
4. **`cargo run --release --example cli_play`**：终端可完整手动试玩并复盘任意种子对局。
