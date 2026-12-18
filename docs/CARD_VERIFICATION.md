# 卡牌语义验证体系

`implemented == 100%` 只回答“这张卡有没有代码”，不回答“代码是否符合卡面”。本文件描述
引擎用来独立判定语义正确性的几层 oracle（判定器），以及把一次人工发现的 bug 变成
全池扫描规则的流程。

## 1. 为什么要语义门禁

现有门禁覆盖的是不同性质的问题：

| 门禁 | 能抓到 | 抓不到 |
| :--- | :--- | :--- |
| `fuzz_all_pool`（10 万局） | panic、死锁、合法动作不完整、120 张牌守恒、状态不变量 | 效果是否与卡面一致 |
| `ct-bench` 黄金局面 | 特定终局分数回归 | 绝大多数单卡/交互语义 |
| twinleaf 逐卡对拍 | 固定盘面下的单卡效果差异 | 多卡交互、边界盘面 |
| `meta_report` | 是否有脚本 | 脚本是否正确 |

因此“最基本的 bug”通常落在最后一行：语义没有被任何自动 oracle 断言。下面的层次就是
用来补这个空洞的。

## 2. 已落地的自动 oracle

### 2.1 文本契约审计（generated）

思路与 `sets/tests/prompt_contract.rs` 相同：从卡库文本推导出“这类卡必须表现成什么”，
自动跑全池，用显式债务表管理尚未修复的例外。新增卡进入名单、出现新的不一致或债务
过期都会让测试失败。

| 文件 | 名单来源 | 断言 | 当前规模 |
| :--- | :--- | :--- | :--- |
| `sets/tests/prompt_contract.rs` | `gen_prompt_contract.mjs` | 牌库检索/看顶必须产生玩家选择 | 既有 |
| `sets/tests/trainer_contract.rs` | `gen_trainer_contract.mjs` | 手牌弃牌子句必须让玩家选；固定抽牌数量必须一致 | 9 张弃牌 + 13 张抽牌 |
| `sets/tests/attack_contract.rs` | `gen_attack_contract.mjs` | 状态异常施加到正确一方；无伤害修正的招式伤害等于印刷值；封锁招式必须弹出选择 | 61 个状态招式 + 228 个固定伤害招式 + 5 个攻击封锁招式 |

生成器只读 `tools/gen_carddb/manifest.json`，输出确定性 Rust 模块：

```bash
make contracts          # 重新生成全部名单/报告
node tools/gen_carddb/gen_trainer_contract.mjs --check
node tools/gen_carddb/gen_attack_contract.mjs --check
node tools/gen_carddb/card_text_clusters.mjs --check
```

审计规则有意保守：文本条件无法无歧义断言时，宁可不收入名单；确实存在但暂时无法
修复的缺陷进入 `HAND_DISCARD_DEBT` / `BASE_DAMAGE_DEBT` 这类债务表，并写明原因。
修复后必须删除对应条目，否则测试会报“债务过期”。

### 2.2 场景矩阵与脚本激活覆盖

- `sets/tests/scenario_matrix.rs`：对全部 2,158 张脚本卡在多个边界盘面（目标为空/
  满后备区/牌库很短/主动区已受伤等）上尝试自然动作并解析提示，逐步检查状态不变量。
  当前：2,038 张动作卡、25,496 个场景/合法动作/不变量检查全部通过；其余 120 张为
  被动型脚本（Tool / 特殊能量 / 化石 / 被动竞技场），由显式台账列出并验证仍可上场。
- `sets/examples/card_activation.rs`：跑确定性全卡池随机对局并统计六个脚本入口
  （trainer / ability / stadium / evolve / bench / attack）的实际调用。当前 1,000 局
  覆盖 1,062 / 2,158 张（49.2%）；CI 以 45% 为下限防止回退。这个数字衡量的是随机
  对局能触达多少脚本，不是正确率。
- 计数器在 `coverage` Cargo feature 下启用，默认构建为零开销空操作。

```bash
make matrix
cargo run --release -p ct-sets --features coverage --example card_activation -- 1000
```

### 2.3 差分对拍

- 单卡：`tools/diff_twinleaf/card_oracle.ts --check`，对照活动基线 `baseline.json`，
  并单独报告 `reference_issues.json` 中已定性的参考引擎/参考数据问题。
- 整局：`tools/diff_twinleaf/diff_test.ts 500`，同一 seed/卡组/动作驱动两个引擎，
  每回合比对状态；任何分歧直接失败。该门禁已在 nightly `oracle` workflow 中运行。

单卡差异已逐条定性并分离：与卡牌文本 / TCGdex 数据及 twinleaf 源码核对后，
确认为 ct 侧缺陷的条目已经修复；剩余条目均为参考引擎实现、参考卡牌数据或
对拍夹具问题，记录在 `reference_issues.json`（含 category 与 reason），不再算作
活动基线。活动基线 `baseline.json` 当前已清零，新出现的未定性差异仍会直接失败。

两个数字的含义：

- **mismatch（活动基线 0 条；参考问题 25 条、去重后 23 个 id）**：在逐卡对拍的
  固定盘面上，两边都执行了这张卡，但可观察状态不同。这 25 条均已在
  `reference_issues.json` 中逐条定性为参考侧问题（如伤害/属性数据错误、攻击索引
  错位、错误伤害公式、对拍夹具未初始化字段等），并附有对应 reason。
- **interaction shape（活动基线 0 条；参考问题 7 条）**：两边对“这张卡是否要求
  玩家选择”的判断不同。剩余 7 条均位于 `reference_issues.json`，且已对照 twinleaf
  源码确认是参考实现错误（攻击索引错位、按原始伤害而非伤害指示物数计算加成等）。

`baseline.json` 现在只记录**活动基线**（ct 侧仍需修复的条目），当前为 0；nightly
对任何未在 `reference_issues.json` 中定性的新增差异都会失败。若某条参考问题在
之后不再复现，oracle 会提示从 `reference_issues.json` 清理；若确认为 ct 侧回归，
则不得加入参考清单，必须修复。

### 2.4 文本模板统计

`tools/gen_carddb/card_text_clusters.mjs` 把印刷文本归一化为模板，用于评估可声明式
化的比例，指导 DSL 优先级。当前 2,531 条非空文本落入 1,360 个模板；59.2% 的文本
属于出现 ≥2 次的模板，其中 40.1% 是真正的槽位参数化。完整报告见
[`CARD_TEXT_TEMPLATES.md`](CARD_TEXT_TEMPLATES.md)。

## 3. 把一次人工 bug 变成全池规则

1. 得到最小复现（seed/快照/动作序列或一个 `ct-scenario`）。
2. 判定它属于哪类错误模式：选牌被静默代选、过滤条件错、伤害/状态漏算、时序错、
   生命期错、提示缺失……
3. 在对应生成器里增加文本特征与名单；在契约测试里加入断言。如果这是新类别，就新增
   一个契约测试，而不是只给这一张卡补断言。
4. 修复脚本/核心规则，删除债务表条目，运行 `make contracts` 与全量门禁。
5. 如果同类文本无法被现有规则覆盖，把它加入已知债务并写清原因，防止遗忘。

本规则在仓库中的实际产出：

- 牌库交互静默代选：25 张债务清零。
- Canari：弃牌代价不再 `hand.pop()`，改为玩家选择后检索。
- Emolga “Sky Return”、Combee “Fade Out”：补上漏掉的 30 / 10 点伤害。
- Medicham / Oranguru / Team Rocket's Murkrow / Klefki：补上“选择对手 Active 的一个
  招式并封锁”的交互（原先只有 Pangoro 实现，且已为该文本新增 `ATTACK_LOCK_ATTACKS`
  契约）。
- 新增 `PendingStep::DiscardHandFiltered`：可按 `CardFilter` 让玩家选择要弃掉的手牌
  （支持必须弃和“至多”两种语义），并迁移了 Meowscarada ex、Tinkaton、Delphox、
  Mega Greninja ex、Lunatone 的弃牌代价。
- 新增 `PendingStep::MoveDamageAny`：可在对手场上任意搬运伤害计数器，Alakazam
  “Strange Hacking” 的可选计数器搬运已实现。
- 新增己方暗置奖赏查看状态与观测字段 `my_revealed_prizes`；Daisy's Help 现在会真正
  让使用者看到自己的暗置奖赏，且不会泄露给对手。
- 新增 `PendingStep::ChooseOpponentDiscardTarget` / `ChooseOpponentDiscardCard`：
  让玩家选择对手某只宝可梦上的 Tool / 基本或特殊能量，或选择弃掉 Stadium。
  Blowtorch、Crushing Hammer、Enhanced Hammer 已迁移；`HAND_DISCARD_DEBT` 已清零。
- 新增 `SlotPurpose::Heal`、`SlotFilter::BenchHasDamage` 与
  `SlotFilter::DamagedRemainingHpAtMost`：所有“从己方 1 只宝可梦回复伤害”的效果改为玩家
  选择目标。Potion、Poké Vital A、Bianca's Devotion、Fighting Au Lait 以及一批治疗
  招式/特性已迁移（原先自动选择受伤最重的宝可梦）。
- 新增 `SlotPurpose::ReturnToHand` 与 `SlotFilter::BasicPokemon`：Penny、
  Scoop Up Cyclone、Professor Turo's Scenario 改为玩家选择己方宝可梦，并按卡面处理
  附着卡（回手或弃掉）；同时接入“不能回到手牌”的规则钩子。
- 新增 `PendingStep::MoveEnergyChoice`：显式选择来源宝可梦、目标宝可梦以及具体附着
  能量，支持 Basic/Special 过滤、移动次数上限和提前结束。Energy Switch 与 Poppy
  已迁移。
- 新增 `SlotPurpose::SwitchSelfThenMoveEnergy`：Scramble Switch 与 Zinnia's Trust
  先选择要换上场的后备宝可梦，再选择从旧 Active 移动任意数量或恰好 1 张能量到新 Active。
- `ChooseOpponentDiscardCard` 泛化为 `ChooseAttachedCard`，支持 Discard / Hand /
  TopDeck 三种去向；新增 `SlotPurpose::HealThenDiscardEnergy`。Super Potion 与
  Team Star Grunt 已迁移。
- `ChooseAttachedCard` 支持按能量属性过滤；Marnie's Scraggy、Scream Tail ex、
  Duraludon、Shieldon 等“弃掉对手 Active 能量”的招式改为玩家选择具体能量。
- 新增 `search_deck_evolve`；Dwebble、Team Rocket's Pupitar、Misdreavus、Glimmet
  的进化检索改为交互式牌库搜索。牌库非空时即使没有可进化目标也保留搜索失败路径，
  与参考引擎/实际规则一致。
- `ChooseAttachedCard` 支持 `allow_done` 与“无可选卡也弹出尝试/失败提示”；Dipplin、
  Crocalor、Meowscarada、Eiscue ex、Reshiram ex、Raichu、Ducklett 的附着能量处理
  改为玩家选择。
- `MoveEnergyChoice` 支持按能量属性过滤；Yanmega ex、Volcanion ex、Togekiss、
  Tropius、Morpeko、Iron Thorns ex、Blissey、Frosmoth 的“Active 能量移到后备”
  改为玩家选择目标与具体能量。补上 Iron Thorns ex 先前缺失的招式实现。
- Pidgey、Lampent、Surskit 的进场检索改为 `SearchDeck`；Reuniclus、Tatsugiri ex
  的牌库顶放入后备改为 `SearchTopDeck` 玩家任意选择，不再自动放入所有符合条件的宝可梦。
- 新增 `SearchDest::AttachToSlot` 与 `search_deck_and_attach_slot`；Capsakid、
  Growlithe、Raikou ex、Darkrai 的牌库能量附着改为玩家选择具体能量。
- 新增 `SnipeChooseTarget::bench_only` 与 `snipe_bench_target`；Mew ex（复制对手
  Active 招式）、Fezandipiti ex、Froslass ex、Orthworm、Decidueye ex、Palafin、
  Farigiraf ex、Marnie's Grimmsnarl ex 的狙击/复制效果改为玩家选择目标。
- 纯数据 `AttackExtra::DiscardSelfEnergy` 改为经 `ChooseAttachedCard` 选择具体能量；
  `AttackExtra::SnipeBenchDamage` 改为交互式 `SnipeChooseTarget { bench_only: true }`。
  一次修复 30 条 interaction shape 与 1 条 mismatch（基线 121 → 88）。
- 新增 `DiscardHandForDamage`：从手牌选择最多 N 张符合过滤的卡弃掉，按弃置数量结算
  伤害（`base + per_count * discarded`）并可选抽牌（`draw_per * discarded`）。
  Blastoise ex、Garbodor、Gholdengo ex、Team Rocket's Honchkrow、Mega Clefable ex、
  Mawile、Skarmory、Slowpoke、Gwynn 已迁移。基线 88 → 79。
- `ChooseOpponentHandCard` 新增 `BottomDeck` 去向，并修正 UI 对对手手牌的所有者解析；
  Luxray ex、Mega Absol ex、N's Purrloin、Energy Swatter 改为先展示再选择对手手牌，
  按卡面弃置或放到牌库底。基线 79 → 75。
- 新增 `CardFilter::NonRuleBoxPokemonOrBasicEnergy`；Lana's Aid 改为交互式弃牌堆选取。
  Naveen 现在可先选择任意张手牌弃置，再抽到 5 张。基线 75 → 73。
- 新增 `PendingStep::MoveOpponentEnergyChoice` 与 `move_opponent_energy_choice`；
  Elgyem、Team Rocket's Zapdos、Toedscruel、Gengar ex 的对手能量移动改为由攻击方
  依次选择来源宝可梦、目标宝可梦与具体能量。基线 73 → 69。
- 新增 `PendingStep::AttachHandEnergy` 与 `attach_hand_energy`；Chansey、
  Alolan Exeggutor ex、Pikachu ex 改为先选手牌中的基本能量，再选目标宝可梦，
  并可连续附着或提前结束。基线 69 → 66。
- Garchomp ex 与 Mewtwo ex 的弃牌堆附能改为交互式 `SearchDiscard` 选取能量与
  目标宝可梦（不再自动附到第一只后备）。基线 66 → 64。
- 新增 `SlotPurpose::DamageOwnBench`；Pupitar、Girafarig、Zarude 的“对己方后备
  宝可梦造成伤害”改为玩家选择目标。Cranidos、Growlithe 的对手主动换位改为由对手
  选择新 Active；Druddigon 的 Drag Off 改为先选换上来的宝可梦再造成 40 伤害。
  基线 64 → 58。
- 新增 `PendingStep::DiscardEnergyForDamage` 与 `discard_energy_for_damage`；
  Chien-Pao ex、Sinistcha、Mega Charizard X ex、Ethan's Magcargo 改为由玩家选择
  要弃置的附着能量（可选来源宝可梦），按弃置数量结算伤害。基线 58 → 54。
- `SnipeChooseTarget` 支持按目标已有伤害计数器缩放；Team Rocket's Sneasel、
  Wo-Chien ex、Kilowattrel 改为玩家选择后备宝可梦，且即使当前伤害为 0 也保留
  与参考引擎一致的提示流程。基线 54 → 51。
- 新增 `PendingStep::HandToBottom`（Kofu：选择 2 张手牌置底后抽 4）与
  `PendingStep::OpponentTopToBench`（Sableye、Accompanying Flute：展示对手牌库顶
  5 张并选择基础宝可梦放到对手后备）；`EvolveFromDeckChoose` 支持包含 Active，
  用于 Duosion；Dedenne 的弃牌堆训练家回收改为 `SearchDiscard`。基线 51 → 46。
- `DiscardEnergyForDamage` 支持弃置后附加“麻痹对手 Active”（Bellibolt ex、
  Mega Eelektross ex、Regice ex）与“狙击对手后备 50 伤害”（Larry's Staraptor）；
  Decidueye 的 Power Shot 改为交互式选择弃置手牌基本草能量。基线 46 → 41。
- Crobat 的 Item/Supporter 封锁改为 `ChooseOption` 二选一；Banette 改为由对手
  选择 3 张手牌洗回牌库（新增 `ShuffleHandToDeck`）；Dedenne ex 的 Tail Swap
  改为玩家选择己方后备宝可梦并移动全部伤害指示物；Gothitelle、Tyranitar ex
  的随机弃手牌改为 `ChooseOpponentHandCard` 让攻击方选择；Zeraora 的 Thunder
  Blitz 支持按 ex 过滤器选择对手后备宝可梦。基线 41 → 35。
- Absol ex 改为选择任一玩家牌库顶并重排（`ChooseOption` + `ReorderTopDeck`）；
  Walking Wake 改为选择 0–9 个自身伤害指示物；Togepi 的随机洗回手牌改为
  `ChooseOpponentHandCard`；Maushold 支持 `CardFilter::NameIdPair` 选择
  Maushold / Maushold ex；Kecleon 改为选择展示手牌宝可梦并按不同属性结算；
  新增 `PutCountersUntilRemainingHp`（Tsareena ex）与 `KnockOutExactCounters`
  （Glaceon ex）。基线 35 → 28。
- 新增 `ShuffleBenchToDeck`（Illumise、Sylveon ex 选择对手后备宝可梦并洗回牌库）
  与 `MultiTargetDamage`（Iron Crown ex、Iron Jugulis 选择多个对手目标并结算
  伤害）。基线 28 → 24。
- Reuniclus、Team Rocket's Nidorina 改用交互式 `EvolveFromDeckChoose`；
  Gorebyss 改为先选择手中基本水能量附着到 Active 再按水能量数量结算伤害；
  Giovanni's Charisma 改为选择对手 Active 能量并交互式附着己方手牌能量；
  Okidogi ex 新增 `SearchDest::AttachToSlotPoisonSelf` 支持从牌库附着并自身中毒。
  基线 24 → 18。
- Deoxys 使用 `MoveEnergyAny` 的固定来源模式（`fixed_source`）逐张分配能量；
  Lisia's Appeal 新增 `GustSwitchFiltered`（仅限无规则框基础后备）并附带混乱；
  Finizen 新增 `SlotPurpose::SwitchSelfThenEvolve`；Squawkabilly ex 新增
  `DiscardDest::AttachToFixedSlot` 与 `SlotPurpose::AttachDiscardEnergyToSlot`。
  基线 18 → 14。
- 新增 `ChooseAttachedEnergyToHand`（Unfezant）；Chi-Yu ex、Mega Gardevoir ex、
  Lapras ex 改用交互式 `SearchDeck` / `SearchTopDeck` 从牌库选择并附着能量。
  基线 14 → 10。
- Iron Thorns `Destructo-Press` 补齐“展示牌库顶 5 张、按 Future 宝可梦数量结算
  伤害、弃置 Future 宝可梦并洗回其余牌”的脚本；mismatch 27 → 26。
- Kieran 新增 `OptionPurpose::Kieran`、`SlotPurpose::SwitchSelf` 与
  `ModifierKind::AttackDamageBonusVsEx`；Tyme 新增 `TymeChoosePokemon` 及两段式
  HP 猜测 `TymeGuessGroup` / `TymeGuess`；Mr. Mime 新增
  `OpponentHandDest::UseSupporterEffect` 从对手手牌选择并发动支援者效果。
  基线 10 → 7。
- 新增 `PokemonSlot::moved_to_active_turn` 并在切换/撤退/后备补位路径记录；
  Palafin `Justice Kick` 仅在当回合从后备移动到 Active 时结算伤害，mismatch 26 → 25。
- 逐条对照卡牌文本、TCGdex 数据与 twinleaf 源码，完成剩余 25 条 mismatch 与
  7 条 interaction shape 的定性，并新增 `reference_issues.json` 记录 category 与
  reason；`card_oracle.ts` 将参考侧差异与活动基线分离。活动基线已清零
  （`mismatchIds=[]`、`interactionIds=[]`），参考问题 25 条 / 7 条单独报告。

当前全局债务状态：活动基线为 0。twinleaf 逐卡对拍的剩余差异已全部进入
`reference_issues.json`：25 条 mismatch（23 个 id，参考数据/实现/夹具问题）与
7 条 interaction shape（601 Charmander、394 Floragato、112 Gengar、216 Arcanine ex、
213 Scovillain、1188 Monferno、2545 Paldean Tauros）。这些条目保留可审计的
category 与 reason，并在每次 oracle 运行时单独汇总；若之后确认某项其实是 ct 侧
问题，应将其从参考清单移除并修复，而不是留在允许清单中。

## 4. 门禁清单

PR CI 当前会运行：

```bash
cargo test --release
cargo test --release -p ct-sets --features coverage --test scenario_matrix -- --nocapture
cargo run --release --example fuzz_all_pool -- 100000
cargo run --release -p ct-sets --features coverage --example card_activation -- 1000 --threshold 45
cargo run --release --example meta_report
node tools/gen_carddb/gen_prompt_contract.mjs          # git diff 检查
node tools/gen_carddb/gen_trainer_contract.mjs --check
node tools/gen_carddb/gen_attack_contract.mjs --check
node tools/gen_carddb/card_text_clusters.mjs --check
```

nightly `oracle` 另外运行逐卡对拍与整局差分。全部验证命令也可以从 `Makefile`
（`contracts` / `matrix` / `activation`）调用。
