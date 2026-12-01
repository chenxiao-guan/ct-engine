# ct-engine 架构与不变量契约

> **定位**：面向实卡 Pokémon TCG（60 张标准赛制）的高性能、确定性、无头（Headless）规则引擎与 AI 研究底座（纯引擎基础设施，不耦合任何模型或训练代码）。
> 本文档是 `ct-engine` 的最高架构契约；任何功能新增与重构都必须遵守其中的内存布局、状态机约束、信息隔离契约、性能红线与合规底线。
>
> 卡池、机制与 API 的支持范围见根目录 [`README.md`](../README.md) 的「当前支持范围」。

---

## 1. 仓库目录结构

```text
ct-engine/
├── Cargo.toml                 # Cargo workspace root (members = ["core", "sets"], exclude = ["py"])
├── VERSION                    # 唯一版本源（core/sets/py/pyproject 由脚本同步）
├── LICENSE                    # MIT
├── docs/
│   ├── ARCHITECTURE.md        # 本文档（架构、不变量与信息隔离契约）
│   ├── UI_PROTOCOL.md         # ct-ui/1 引擎侧 UI 协议与 ct-arena 交接
│   ├── CARD_PIPELINE.md       # 卡库生成、轮替与追新
│   ├── CT_BENCH.md            # 回放 / 残局 / 评分协议
│   └── RELEASE.md             # 构建、版本与 tag 发布流程
├── core/                      # crate `ct-core`：纯 Rust 核心规则状态机与 AI 能力层
│   ├── src/
│   │   ├── lib.rs             # 公共导出
│   │   ├── types.rs           # PlayerId, CardInstId(u8), CardDefId(u16), EnergyType, CardFlags, CardStack<N>
│   │   ├── rng.rs             # 内置确定性 xoshiro256** + SplitMix64（零第三方 RNG 漂移）
│   │   ├── cards.rs           # CardDef, ScriptHooks 静态函数表, all_card_defs(), 15 张内置探针/基础能量卡
│   │   ├── state.rs           # GameState, PlayerState, PokemonSlot, TimedModifier, ModList<N>
│   │   ├── knowledge.rs       # PlayerKnowledge 合法记牌器/奖赏池追踪器 & EventLog 定长环缓冲
│   │   ├── obs.rs             # 双视角 ObserverView / OmniscientView、零拷贝张量编码、卡牌/技能元数据导出
│   │   ├── search.rs          # determinize() 合法隐藏信息重采样 & probe_actions() 批量单步前瞻
│   │   ├── effect.rs          # CheckEffect 问询管道、EventMask / ZoneMask、三层伤害拦截
│   │   ├── pending.rs         # PendingStep 纯数据待办指令栈（零闭包，100% Clone/Serialize）
│   │   ├── action.rs          # Action 枚举、平铺离散动作空间与精确 legal_mask()
│   │   ├── rules.rs           # 规则集版本、卡库 FNV-1a rule_hash、回放/评测格式常量
│   │   ├── engine.rs          # 主状态机：Setup、主阶段、三层伤害管道、CheckState、BetweenTurns
│   │   ├── ui.rs              # ct-ui/1 只读动作描述、UiSnapshot、UiPending
│   │   └── invariants.rs      # 120 张牌物理守恒（含 in_flight / TopDeck 中转牌）、死锁/僵尸检测与 legal_mask 双向契约校验
│   ├── tests/
│   │   ├── rules.rs           # 基础规则边界测试 + 5 大机制探针卡测试
│   │   ├── ai_capabilities.rs # 逐字节迷雾隔离测试、记牌器测试、determinize 守恒与 probe 测试
│   │   └── ui_contract.rs     # ct-ui/1 golden fixture、动作一一对应、增量事件与迷雾测试
│   └── examples/
│       ├── fuzz.rs            # 随机合法动作模糊测试器（10 万局不变量校验）
│       ├── bench.rs           # 单核吞吐量与 clone() 性能门禁
│       └── cli_play.rs        # 终端交互式人机/双人试玩与种子复盘器
├── sets/                      # crate `ct-sets`：标准环境卡库、原语库与主流 Meta 卡组
│   ├── src/
│   │   ├── lib.rs             # init_standard(), all_meta_decks(), parse_ptcgl_decklist()
│   │   ├── generated_cards.rs # tcgdex 管线生成的标准环境静态卡牌定义表（含 NEEDS_SCRIPT / IS_ROTATED）
│   │   ├── meta_generated.rs  # LimitlessTCG 20 个代表流派卡表 + 赛事单卡使用量
│   │   ├── meta.rs            # 行为覆盖率、未实现高频队列、unimplemented == 0 门禁
│   │   ├── legality.rs        # 轮替/4 张/ACE SPEC 卡表合法性
│   │   ├── replay.rs          # ct-replay/1 回放、ct-scenario/1 残局快照
│   │   ├── bench.rs           # CT-Bench 评分器（规则校验 + 目标化评分）
│   │   ├── version.rs         # SCRIPT_REVISION + 对外 rule_hash
│   │   ├── standard.rs        # 静态 ScriptHooks 路由注册
│   │   ├── primitives.rs      # 通用效果原语库
│   │   ├── decks.rs           # 内置 Meta 卡组与 PTCGL 卡表解析器
│   │   └── scripts/           # 分片单卡脚本实现
│   ├── examples/
│   │   ├── meta_report.rs     # 覆盖率与未实现队列 CLI（支持 --json）
│   │   ├── fuzz_all_pool.rs   # 全卡池随机对局 Fuzz
│   │   ├── fuzz_meta.rs       # 代表卡组随机对局 Fuzz
│   │   ├── ctbench.rs         # CT-Bench run / score / verify CLI
│   │   ├── bench_meta.rs      # 残局用例生成辅助
│   │   └── diff_driver.rs     # 双引擎对拍驱动器（对接 Twinleaf）
│   └── tests/                 # 标准环境机制回归与语义覆盖测试
├── py/                        # crate `ct-py` -> Python 包 `ct_engine` (PyO3 + Maturin)
│   ├── Cargo.toml             # cdylib `_ct_engine` (pyo3 0.24, numpy 0.24, rayon)
│   ├── pyproject.toml         # Maturin PEP 517 打包配置
│   ├── src/lib.rs             # Game、无 GIL 多线程零拷贝 BatchEnv、all_card_data/all_attacks 等导出
│   ├── python/ct_engine/
│   │   ├── __init__.py        # 统一 Python API 导出
│   │   └── gym_env.py         # 标准 Gymnasium 封装 (PTCGEnv) 与零拷贝向量环境 (PTCGVectorEnv)
│   └── tests/
│       ├── test_ct_engine.py  # Python 端到端功能测试与 BatchEnv(512, 16) 吞吐门禁测试
│       └── test_ui_contract.py# ct-ui/1 Python 契约与 golden fixture 测试
├── contracts/ct-ui/1/         # 跨仓 golden JSON：action-index / golden-game
├── tools/                     # 差分测试、数据管线与发布工具
│   ├── gen_carddb/            # tcgdex 卡库生成、rotation profile、overlay、轮替演练
│   ├── meta/                  # LimitlessTCG 快照抓取与静态卡表编译
│   ├── diff_twinleaf/         # twinleafgg 差分对拍
│   ├── release/version.mjs    # VERSION -> Cargo/pyproject 同步与 --check
│   └── contract/gen_ui_fixture.py  # 由公开 Python API 生成 ct-ui/1 fixture
└── .github/workflows/
    ├── ci.yml                 # Rust / fuzz / card pipeline / Python wheel
    ├── pr-policy.yml          # 每个 PR 必须引用 issue
    └── release.yml            # tag -> linux x86_64 wheels -> GitHub Release
```

---

## 2. 五条不可妥协的工程与合规红线

1. **热路径零字符串比较（Zero String Lookup）**：运行期严禁使用卡名字符串匹配（如 `card.name == "..."`）。所有卡牌身份、属性、标签一律使用 `CardDefId(u16)` 与位掩码 `CardFlags(u64)`。
2. **热路径零堆内存分配（Zero Heap Alloc per Step）**：一整局 PTCG 永远固定 `60 + 60 = 120` 张实体牌（`CardInstId: u8 ∈ 0..120`）。所有牌堆、手牌、叠放栈、修饰器列表、待办指令栈、`PlayerKnowledge` 与 `EventLog` 全部使用定长内联数组。整个 `GameState` 为紧凑纯数据结构体（当前 `7,408 bytes`，常驻 CPU L1 缓存），`game.clone()` 本质是一次 `memcpy`（门禁 `< 1 µs`，实测 `~0.166 µs`）。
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

- **全局实体表**：`GameState.cards: [CardInst; 120]`，其中 `0..60` 归 Player 0，`60..120` 归 Player 1。每张实体牌在任意时刻必须恰好位于一个合法区域内。
- **玩家区域**：`deck`、`hand`、`discard`、`lost_zone`、`prizes: [PrizeSlot; 6]`（6 个独立单卡槽，支持翻开正面标记）、`active: PokemonSlot`、`bench: [PokemonSlot; 8]`（动态生效上限 `bench_limit`，默认 5，可经由 `CheckBenchLimit` 扩展至 8）、`playing_trainer: Option<CardInstId>`、`knowledge: PlayerKnowledge`。
- **宝可梦槽位（`PokemonSlot`）**：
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

## 4. AI 与博弈研究能力层（严格超集对齐官方 `cabt`）

### 4.1 引擎内置合法记牌器与事件流（`knowledge.rs`）

- **`PlayerKnowledge`**：
  - 首次合法检视牌库（`SearchDeck`）时自动锁定剩余暗置奖赏池的**排序多重集** `known_prize_pool`（排序存储确保绝不泄露单张奖赏的具体槽位）；拿奖时自动扣除对应 `CardDefId`；
  - 自动跟踪 `known_deck_top`（最大 8 张）与 `known_deck_bottom`（最大 16 张），对 Iono 等“洗混手牌放牌库底”操作标记 `known_bottom_unordered = true` 并在导出时排序防泄露；任何洗牌操作自动清空牌库顶/底记忆。
- **`EventLog`**：64 条零堆分配定长环缓冲，按 `EventVisibility` 过滤输出，对齐 `cabt` 的 `logs`，并为 UI 动画提供增量事件底座。

### 4.2 双视角观测与静态元数据（`obs.rs`）

- **结构化双视角**：`observe_view(viewer)`（严格合法视角）与 `omniscient_view(perspective)`（上帝视角，供 Oracle Critic / 信念网络监督）。
- **零拷贝定长张量**：
  - `encode_obs(viewer, &mut [f32; 326])`：全局状态 + 双方标量 + 18 个场上槽位 × 16 维归一化特征；
  - `encode_obs_ids(viewer, &mut [i32; 107])`：场地、双方场上与道具、己方手牌、双方近期弃牌、己方已知奖赏池与牌库顶底的 `CardDefId` 索引（`-1` 填充），直接对接 `nn.Embedding`；
  - `encode_omniscient(perspective, &mut [f32; 390])`：在 `OBS_DIM` 基础上追加对手手牌、双方牌库与双方奖赏池的 64 维真值统计特征。
- **静态元数据导出**：`all_card_metadata()` / `all_attack_metadata()`（Python 侧 `all_card_data()` / `all_attacks()`），与 Kaggle 官方 `cabt` 引擎完全对齐。

### 4.3 隐藏信息重采样与前瞻探针（`search.rs`）

- **`determinize(viewer, opp_deck_prior, new_seed)`**：保留 `viewer` 全部合法已知事实（含已锁定的奖赏池与已知牌库顶底），重设独立 RNG 种子，对对手暗牌/牌库/暗置奖赏做合法重采样（支持外部传入对手构筑先验权重分布），100% 满足 120 张牌物理守恒与全部状态不变量。
- **`probe_actions(probe_seed)`**：基于亚微秒级 `clone()` 对全部合法动作执行批量单步试探，返回 `ActionProbe`（伤害、KO、奖赏、手牌、能量、备战区变化及回合/胜负状态）。

### 4.4 PyO3 绑定与千桌并发 `BatchEnv`（`py/`）

- **`BatchEnv`**：在 Rust 侧维护 `N` 桌 `GameState` 与独立 Rayon 线程池；`reset_into` / `step_into` / `step_with_oracle_into` 释放 Python GIL，并行推进并将观测、Card IDs、可选 Oracle 特征、合法动作掩码、奖励与终局标志零拷贝写入预分配的 C-contiguous NumPy Buffer，支持任意卡表热注入（`set_decks` / `set_all_decks`）。
- **Gymnasium 兼容层**：`PTCGEnv`（支持自博弈与单席位人机/策略回调）与 `PTCGVectorEnv`（预分配 Buffer 封装）。

---

## 5. 卡池覆盖、轮替管线与 CT-Bench

### 5.1 卡库标志位与轮替契约

`tools/gen_carddb` 在解析期为每张功能卡写入两个正交标志：

- `CardFlags::NEEDS_SCRIPT`：文本中存在无法降为纯数据 `AttackExtra` 的招式/特性/训练家效果；
- `CardFlags::IS_ROTATED`：该卡所有印刷版本的 regulation mark 均不在当前 `rotation.json` profile 中。

轮替**只翻转标志位，绝不重新分配 `CardDefId`**：因此历史回放、外部模型 embedding 与卡表索引在轮替后保持稳定。`FormatProfile::RotatedFiltered` 才在卡表合法性检查中拒绝 `IS_ROTATED` 卡。

### 5.2 增量追新与 Overlay

- `tools/gen_carddb/overlays/*.json` 支持按 `(set, num)` 替换/追加印刷版本；新功能签名只追加到 `CardDefId` 尾部。
- `tools/gen_carddb/rotation_drill.mjs` 在 CI 中验证：基线可复现、轮替后所有 ID/名称不变、`standard-2026` 产生非空轮替集、新系列 Overlay 只追加。
- `tools/meta/build_snapshot.mjs` 从 LimitlessTCG 公共 API 抓取近期标准赛事，生成紧凑快照；`gen_meta_decks.mjs` 编译为静态 Rust 卡表。

### 5.3 确定性回放与 CT-Bench

- `ct-replay/1`：初始 `GameState`（含 RNG、隐藏牌序、奖赏布局）+ 每步 `Action` 编码 + 玩家/回合 + 状态摘要；`Replay::verify()` 重放并逐步校验合法性、不变量与摘要。
- `ct-scenario/1`：任意残局 `GameState` 快照 + `rule_hash` 锁；加载时拒绝规则集不一致。
- `ct-bench/1`：`Scenario` + 目标（Win / PrizeDifferential / MaxDamage / Survive）+ 动作预算 + 可选黄金动作线/分数；`BenchCase::evaluate()` 不依赖任何模型，逐步校验 `legal_mask` 与 120 张牌守恒后给出透明分数。
- `rule_hash` = core 卡库/规则集 FNV-1a 摘要 + `ct-sets::SCRIPT_REVISION` + 引擎版本；脚本语义变更必须 bump `SCRIPT_REVISION`。

### 5.4 当前覆盖实测

- 标准卡定义 `3,229`（`3,210` 张功能卡 + 19 个内置探针/基础能量 ID），功能卡行为实现 `3,210 / 3,210`（100%），`unimplemented == 0`；
- LimitlessTCG 7 场赛事 / 1,591 套卡表 / 20 个代表流派，赛事卡位覆盖率 `100%`（`1,200 / 1,200`），赛事不同卡牌覆盖 `701 / 701`；
- 全卡池 10 万局 Fuzz 门禁：0 Panic、0 死锁、0 守恒破坏；
- `cargo test --release`、CT-Bench 黄金用例、`pip install` Wheel 与 Python 示例由 CI 逐项校验。

---

## 6. `ct-ui/1` 引擎侧 UI 协议

> 产品层（FastAPI/Socket.IO server、Twinleaf Web UI、房间/会话、AI 插件）拆分到
> 新仓库 **ct-arena**；本仓只保留确定性、无网络依赖的引擎协议。

- **`core/src/ui.rs`（只读，零规则改动）**
  - `describe_action(idx)`：纯 `Action::decode` 描述，不读取局面，供任意客户端生成/校验离散动作索引表；
  - `GameState::action_descriptors(viewer)`：与 `legal_actions()` 严格一一对应，且只在 `viewer == acting_player()` 时非空，防止对手通过描述窥探行动方手牌/牌库；
  - `GameState::ui_snapshot(viewer)`：`ct-ui/1` envelope + 现有 `ObserverView` + 动作描述 + `UiPending` + 事件游标；
  - `UiPending`：稳定的 `PendingStep` 名称与 `remaining`/`count`，供前端渲染提示层。
- **增量 EventLog**：`EventLog::events_from` / `visible_events_from` / `oldest_seq`，Python 侧 `Game.event_log_from(viewer, seq)`；64 条定长环缓冲不变。
- **回放/Undo**：继续使用 `ct-replay/1`、`ct-scenario/1`、`Game.clone()` 与 `state_digest()`；HistoryTree/Undo/分叉属于 ct-arena 产品层，不进入 `ct-core`。
- **跨仓契约**：`contracts/ct-ui/1/`（`action-index.json`、`golden-game.json`）由公开 Python API 生成；`core/tests/ui_contract.rs` 与 `py/tests/test_ui_contract.py` 双向校验。
- **发布前置**：`VERSION` 单一版本源、`tools/release/version.mjs` 校验、`.github/workflows/release.yml` 在 tag 上构建 CPython 3.10–3.13 linux x86_64 manylinux wheel，上传 GitHub Release 并发布 PyPI（TestPyPI 可选手动）。

---

## 7. 当前验收标准（Definition of Done）

任何改动都必须同时满足对应维度的门禁。

### 7.1 规则核心

1. `cargo test --release`：全部基础规则死角测试 + 机制探针卡测试 100% 通过。
2. `cargo run --release --example fuzz -- 100000`：10 万局随机合法互打，每步通过物理不变量与 `legal_mask` 双向契约校验，0 Panic、0 死锁。
3. `cargo run --release --example bench`：单核吞吐 `>= 5,000 games/s`，单次 `clone() < 1 µs`。
4. `cargo run --release --example cli_play`：终端可完整手动试玩并复盘任意种子对局。

### 7.2 卡池、轮替与覆盖率

1. Standard 卡库 `unimplemented == 0`（全量 3,210 张功能卡）；20 个代表流派卡表全部通过 60 张、4 张上限与 ACE SPEC 合法性检查。
2. `rotation_drill.mjs` 完成一次“新系列 Overlay 追加 + standard-2026 轮替”演练，所有既有 `CardDefId` 保持不变。
3. 全卡池 10 万局 Fuzz 通过；`ct-replay/1` 可逐步验证并拒绝摘要/规则哈希/非法动作篡改；`ct-bench/1` 黄金用例可复现。
4. `maturin build` + `pip install` 通过，10 行 Python 示例可驱动标准 60 张对局、残局快照与 CT-Bench 评分。

### 7.3 信息隔离与研究接口

1. **严格信息泄露单测**：修改对手暗牌或未公开牌库序时，`observe_view(0)`、`encode_obs(0)` 与 `encode_obs_ids(0)` 逐字节完全不变。
2. **`determinize` 守恒与不变量**：无先验与带先验重采样 100% 通过 120 张牌守恒与 `check_invariants`，且不改变 `viewer` 的合法观测。
3. **高并发与低延迟门禁**：Python 侧 `BatchEnv(n_games=512, threads=16)` 吞吐 `>= 500,000 steps/s`（实测 `~2.93M steps/s`），单核 `clone()` 维持 `< 1 µs`（实测 `0.166 µs`）。

### 7.4 UI 协议与发布

1. `ct-ui/1` golden fixture 与 `ui_snapshot()` 输出一致；动作描述与 `legal_actions()` 严格一一对应。
2. 非行动方拿不到任何动作描述；暗置奖赏不出现在描述中；增量事件游标与完整事件流一致。
3. `node tools/release/version.mjs --check` 通过；tag 构建的 wheel 在干净环境可安装。

---

## 8. 后续演进

- **本仓（引擎）**：继续维护规则语义、卡池覆盖、轮替管线、回放/评测协议与 `ct-ui/N` 契约；任何字段扩展必须保持向后兼容，破坏性变更升级协议版本。
- **`ct-arena`（产品层）**：FastAPI + Socket.IO server、Twinleaf `ptcg-server` 协议适配、房间/会话、HistoryTree/Undo/分叉、Agent 插件与 Web UI。本仓继续遵守“纯无头引擎”定位，不引入 Web/Node 运行时依赖。
