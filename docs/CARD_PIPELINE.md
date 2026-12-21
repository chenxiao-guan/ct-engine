# 卡库生成、轮替与追新管线

卡库管线的目标：**新弹发售时低成本同步，退环境时只翻标志位、不破坏既有 ID**。

当前卡池状态：

| 分类 | 生成卡数量 | 已实现行为 |
| :--- | ---: | ---: |
| 宝可梦 | 2,969 | 2,969 |
| 物品 | 110 | 110 |
| 支援者 | 126 | 126 |
| 竞技场 | 44 | 44 |
| 宝可梦道具 | 61 | 61 |
| 特殊能量 | 24 | 24 |
| 基础能量（功能卡） | 1 | 1 |
| **功能卡合计** | **3,335** | **3,335（100%）** |

另有 19 个内置探针卡 / 基础能量 ID，共 `3,354` 个 `CardDefId`。全部 ID 中 2,262 张有手写脚本，490 张带特性，共 4,504 个招式定义。

```
tcgdex/cards-database (sparse checkout)
        │  node tools/gen_carddb/gen_carddb.mjs
        │  + tools/gen_carddb/rotation.json
        │  + tools/gen_carddb/overlays/*.json
        ▼
sets/src/generated_cards.rs  ──  CardFlags::NEEDS_SCRIPT / IS_ROTATED
        │
        ├── sets/src/scripts/*.rs（手写单卡行为，script = id）
        ├── sets/src/standard.rs（钩子路由）
        └── sets/src/legality.rs（FormatProfile::RotatedFiltered 拒绝轮替卡）
```

---

## 1. 生成卡库

```bash
# 首次会按 tools/gen_carddb/tcgdex.lock.json 固定 revision
# sparse clone Scarlet & Violet + Mega Evolution + Sun & Moon series 到 .cache/tcgdex
node tools/gen_carddb/gen_carddb.mjs

# 指定轮替 profile（只影响 IS_ROTATED 标志）
node tools/gen_carddb/gen_carddb.mjs --rotation standard-2026

# 指定输出/清单（CI/演练用）
node tools/gen_carddb/gen_carddb.mjs --out /tmp/cards.rs --manifest /tmp/manifest.json
```

产物：

- `sets/src/generated_cards.rs`：`NUM_STANDARD_CARDS`、全部 `CardDef`、`PRINT_INDEX`、关键卡常量、轮替元信息；
- `tools/gen_carddb/manifest.json`：所有仍需脚本的卡（含缺口文本），是“未实现队列”的底层来源。

### 1.1 ID 稳定性契约

`CardDefId` 由卡牌的功能签名（名称、阶段、HP、属性、弱点、抵抗、撤退、特性名、招式名/费用/伤害）按**固定顺序**分配：

- 已发布卡牌的签名与印刷顺序不变 → ID 不变；
- 新系列通过 Overlay 追加到 `rawPrints` 末尾 → 只追加新 ID；
- 轮替只改 `IS_ROTATED` → ID 完全不变；
- `tcgdex.lock.json` 固定上游 revision 与三个 series 目录，CI 新克隆必须逐字节复现
  `generated_cards.rs`；升级数据请用 `node tools/gen_carddb/sync.mjs --pull` 并 review diff。

`tools/gen_carddb/rotation_drill.mjs` 在 CI 中强制检查以上三条。

### 1.2 轮替配置

`tools/gen_carddb/rotation.json`：

```json
{
  "default_profile": "current",
  "profiles": {
    "current": ["G", "H", "I", "J"],
    "standard-2026": ["H", "I", "J"],
    "standard-2027": ["I", "J"]
  }
}
```

- 解析阶段仍读取 A 标与 G–J 全部印刷版本（保证 ID 稳定）；
- Sun & Moon series 目前只映射基础包 `Sun & Moon`（SUM，按旧 A 标解析）；其他 S&M 扩展刻意不进入生成结果；
- 某功能卡的所有印刷版本都不在当前 profile → `IS_ROTATED`；
- 卡表合法性使用 `FormatProfile::RotatedFiltered` 才会拒绝轮替卡；
- 回放/评测的 `rule_hash` 会随 `IS_ROTATED` 改变，因为它是卡库状态的一部分。

---

## 2. Overlay：新卡 / 勘误 / 缺失字段

在 `tools/gen_carddb/overlays/` 放 `*.json`（按文件名排序应用）：

```json
{
  "version": 1,
  "prints": [
    {
      "set": "SVI",
      "num": "196",
      "card": {
        "name": { "en": "Ultra Ball" },
        "category": "Trainer",
        "trainerType": "Item",
        "effect": { "en": "You may discard 2 cards ..." },
        "regulationMark": "G"
      }
    },
    {
      "set": "TST",
      "num": "001",
      "card": {
        "name": { "en": "New Set Card" },
        "category": "Pokemon",
        "stage": "Basic",
        "hp": 120,
        "types": ["Colorless"],
        "retreat": 1,
        "regulationMark": "J",
        "attacks": [
          { "cost": ["Colorless"], "name": { "en": "Tackle" }, "damage": "20", "effect": { "en": "" } }
        ]
      }
    }
  ]
}
```

规则：

- 同 `(set, num)` → 替换该印刷版本（勘误、tcgdex 缺字段），因此 overlay 必须给出**完整**
  `card` 对象，不能只写 `effect`；
- tcgdex 文本为空的卡（例：`DLR` 的 11 张训练家）先用 twinleaf `text` 补全
  `tools/gen_carddb/overlays/delta-reign-missing-text.json`，再谈行为实现；
  `rotation_drill.mjs` 会强制检查“需要脚本的训练家都有文本”；
- 新 `(set, num)` → 追加；若功能签名全新则追加 `CardDefId`；
- **生产 Overlay 禁止修改既有卡的签名**（会重排 ID）；
- 新系列演练使用 `tools/gen_carddb/fixtures/overlays/drill_new_series.json`。

---

## 3. LimitlessTCG 赛事快照与覆盖率

```bash
# 抓取最近 50 场标准赛事（>=100 人、含卡表），缓存到 .cache/limitless
node tools/meta/build_snapshot.mjs --refresh

# 从快照生成 sets/src/meta_generated.rs
node tools/meta/gen_meta_decks.mjs

# 覆盖率 + 未实现高频队列
cargo run --release --example meta_report
cargo run --release --example meta_report -- --json
```

快照只保存：

- 赛事元信息（id/date/players）；
- 每张卡的总使用量（`card_usage`）；
- 20 个代表流派的最优名次 60 张卡表（`archetypes[].sample_deck`）。

**覆盖率定义**：代表卡表的所有卡位中，`card_is_implemented(id)` 为真的比例：

```
script != 0  ||  !CardFlags::NEEDS_SCRIPT
```

即：有手写脚本，或所有文本都已降为纯数据招式且无特性。钩子型反应卡（Rocky Helmet、Misty Energy、Lillie's Pearl 等）在 `special_mechanics` 中标记为脚本。

当前门禁：`unimplemented == 0`（全量 3,335 张功能卡，无容忍度）。最新赛事快照为 7 场 / 1,591 套卡表 / 20 流派。

赛事快照仍按使用量降序生成未实现队列；当前全量实现，队列为空。

---

## 4. 新卡实现标准流程

1. **生成/定位**：`node tools/gen_carddb/gen_carddb.mjs`，在 `manifest.json` 找到目标 `id` 与缺口文本；
2. **实现**：在 `sets/src/scripts/` 对应分片添加 `id` 与钩子逻辑，`patch()` 中设置 `cards[id].script = id`；
3. **注册**：如为持续效果，在 `standard.rs` / `scripts/mod.rs` 的查询总线接入；
4. **边界单测**：`sets/tests/` 增加至少一个机制边界测试；
   同时检查卡面文本是否命中已有文本契约类别（牌库检索、手牌弃牌、固定抽牌、
   状态异常、固定伤害、攻击封锁……）。命中时由生成器自动收进名单；当前无法自动断言的语义
   登记到对应债务表。验证体系总览见 [`CARD_VERIFICATION.md`](CARD_VERIFICATION.md)；
5. **交互契约**：如果卡面文本要求玩家从牌库选牌（"search your deck" / "look at the top N"），
   `sets/tests/prompt_contract.rs` 会自动审计它（名单由
   `node tools/gen_carddb/gen_prompt_contract.mjs` 从卡库生成，CI 校验是否同步）。
   还没有做成交互的卡必须登记进 `KNOWN_AUTO` 债务表，改一张删一条；
6. **场景矩阵与激活覆盖**：`cargo test --release -p ct-sets --features coverage --test scenario_matrix`
   会在边界盘面上尝试每张脚本卡并检查不变量；改动脚本后确认对应卡被真正激活。
7. **差分对拍**：`tools/diff_twinleaf`（需要本地 twinleafgg checkout）。
   `npx tsx card_oracle.ts --check` 会与活动基线 `baseline.json` 比较：新增 mismatch、
   或新增「一边弹提示一边静默」的交互形状差异都会失败；已定性为 twinleaf 参考侧
   问题的条目记录在 `reference_issues.json`，不计入活动基线。确认是修好之后用
   `--update-baseline` 收缩基线。整局差分 `npx tsx diff_test.ts 500` 由 nightly
   `oracle` workflow 运行；
8. **Fuzz**：`cargo run --release --example fuzz_all_pool -- 10000`；
9. **覆盖率**：`cargo run --release --example meta_report`（必须 `unimplemented == 0`）；
10. **卡库一致性**：`node tools/gen_carddb/rotation_drill.mjs`；
11. **提交**：`cargo test --release` 全绿后提交 PR。

CI 会跑：Rust 全量测试 + 文本契约/场景矩阵/激活覆盖 + CT-Bench 黄金用例 +
10 万局全卡池 Fuzz + 生成文件漂移检查 + 轮替演练 + Python Wheel；
nightly `oracle` workflow 另外跑 twinleaf 逐卡对拍（带 baseline 阈值）与整局差分。

---

## 5. Twinleaf 差分对拍

```bash
cd tools/diff_twinleaf
npm install
npx tsx diff_test.ts          # 单卡/机制对拍
node run_parallel.mjs         # 并行批量
```

对拍结果只作为行为参考；`ct-engine` 以自身规则不变量与 120 张牌守恒为最终门禁。
