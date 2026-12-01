# CT-Bench：确定性回放与引擎级评测协议

`CT-Bench` 是 `ct-engine` 在 M4 引入的**无模型依赖**评测层。它解决三个问题：

1. **可复现**：任何残局/对局都能以纯 JSON 保存并在另一台机器、另一进程精确重放；
2. **可验证**：规则集版本、初始状态、每一步动作、状态摘要全部锁定，篡改会被拒绝；
3. **可比较**：外部 AI 只需输出动作索引，评分器负责合法性校验与目标化打分。

协议不包含任何训练代码，也不要求 Python / PyTorch。

---

## 1. 三种文档

| 格式 | 用途 | Rust 类型 |
| :--- | :--- | :--- |
| `ct-replay/1` | 完整对局动作回放 | `ct_sets::replay::Replay` |
| `ct-scenario/1` | 任意残局状态快照 | `ct_sets::replay::Scenario` |
| `ct-bench/1` | 评测用例 = 快照 + 目标 + 预算 + 黄金动作线 | `ct_sets::bench::BenchCase` |

三者都携带 `rule_hash`（`ct-replay/1` / `ct-scenario/1`）或内嵌带锁快照（`ct-bench/1`）。

### 1.1 `ct-replay/1`

```json
{
  "format": "ct-replay/1",
  "rule_hash": "2028fe36b4fd5b0e",
  "engine_version": "0.1.0",
  "seed": 42,
  "deck0": [1284, 1285, "..."],
  "deck1": [1868, 1869, "..."],
  "initial_state": { "cards": ["..."], "players": ["..."], "rng": ["..."] },
  "steps": [
    {
      "action": 122,
      "player": 0,
      "turn": 1,
      "state_digest": "a1b2c3d4e5f60718"
    }
  ],
  "result": { "winner": 0, "draw": false, "sudden_death": false, "turns": 12, "steps": 87 }
}
```

- `initial_state` 是完整 `GameState`，包含 RNG 内部状态、隐藏牌序、奖赏布局，因此不依赖任何外部随机源；
- `steps[i].action` 是 `Action::encode()` 的平铺索引（动作空间 `N_ACTIONS = 801`）；
- `state_digest` 是对执行该动作后的 `GameState` JSON 做 FNV-1a 的 16 位十六进制摘要；
- `result` 记录终局快照，验证时会与重放结果比对。

**验证语义**：`Replay::verify()` 从 `initial_state` 开始逐步执行：

1. 重放格式、`rule_hash` 与当前引擎一致；
2. 当前行动玩家、回合数与记录一致；
3. 动作索引可解码且 `legal_mask()` 为真；
4. `step()` 后 `check_invariants()` 通过；
5. 状态摘要逐字节一致。

任一步失败返回带步号的 `ReplayError`，不会静默跳过。

### 1.2 `ct-scenario/1`

```json
{
  "format": "ct-scenario/1",
  "rule_hash": "2028fe36b4fd5b0e",
  "name": "Dragapult vs N's Zoroark (midgame)",
  "description": "Turn-2+ decision point",
  "source": "ct-engine",
  "state": { "cards": ["..."], "players": ["..."] },
  "max_steps": 512
}
```

`Scenario::check_hash()` 会同时校验格式、`rule_hash` 与状态不变量。它适合作为：

- 树搜索 / MCTS 的根节点；
- 残局题（给定奖赏、手牌、场面，要求 AI 找到最优线）；
- 外部算法接入的稳定输入。

### 1.3 `ct-bench/1`

```json
{
  "format": "ct-bench/1",
  "id": "dragapult-midgame",
  "name": "Dragapult vs N's Zoroark (midgame)",
  "hero_seat": 0,
  "objective": "PrizeDifferential",
  "scenario": { "format": "ct-scenario/1", "state": { "...": "..." } },
  "max_steps": 96,
  "reference_actions": [122, 0, 145],
  "reference_score": 0
}
```

`objective`：

| 目标 | 评分 |
| :--- | :--- |
| `Win` | 胜 `+10000`，负 `-10000`，未终局 `0`；胜负再叠加 `±500` |
| `PrizeDifferential` | `(己方已拿奖赏 - 对方已拿奖赏) * 1000`，胜负叠加 `±500` |
| `MaxDamage` | 对对手场面造成的净伤害（10 点伤害 = 1） |
| `Survive` | `回合数 * 100 + 己方场面剩余 HP` |

另外 `sudden_death` 给 `+10`。所有分数均可由 `BenchScore` 字段复算，不包含隐藏权重。

`reference_actions` / `reference_score` 是可选的黄金线，CI 用它们做回归；开放题可以留空。

---

## 2. CLI

```bash
cargo run --release --example ctbench -- run bench/cases
cargo run --release --example ctbench -- score bench/cases/dragapult-midgame.json
cargo run --release --example ctbench -- score bench/cases/dragapult-midgame.json 122,0,145
cargo run --release --example ctbench -- verify /tmp/my-replay.json
cargo run --release --example ctbench -- meta --json
cargo run --release --example ctbench -- gen-cases bench/cases
```

- `run`：加载目录内全部 `*.json`，重放黄金线并比对分数；
- `score`：对给定动作序列评分（缺省使用黄金线）；
- `verify`：校验任意回放；
- `meta`：输出 LimitlessTCG 覆盖率与未实现队列 JSON；
- `gen-cases`：从当前 meta 卡表重新生成示例残局（会改写 `bench/cases/*.json`）。

---

## 3. Python 接入

```python
import json
import ct_engine

print(ct_engine.rule_hash())

# 1. 残局快照
game = ct_engine.Game(seed=42)
snap = game.to_snapshot_json("my-case", "turn 4")
restored = ct_engine.Game.from_snapshot_json(snap)

# 2. 外部 agent 输出动作索引，评分器校验
case = open("bench/cases/dragapult-midgame.json").read()
actions = json.loads(case)["reference_actions"]
score = json.loads(ct_engine.bench_score(case, actions))
assert score["valid"]

# 3. 生成可验证回放
replay_json = ct_engine.bench_replay(case, actions)

# 4. 记录一整局
r = ct_engine.Replay(decks["Dragapult"], decks["N's Zoroark"], seed=42)
g = ct_engine.Game(decks["Dragapult"], decks["N's Zoroark"], seed=42)
while not g.is_over():
    a = pick_action(g)          # 你的策略
    g.step(a)
    r.step(a)
print(r.verify())
```

外部 AI 只需要实现一个函数：

```python
def pick_action(game: ct_engine.Game) -> int:
    legal = game.legal_actions()
    ...
    return chosen_index
```

评分器不信任该函数：每个动作都会重新检查 `legal_mask`，并在每步后跑 120 张牌守恒与状态不变量。

---

## 4. `rule_hash` 与版本锁定

`rule_hash` = `ct-core` 对已注册卡库（卡名、HP、属性、招式、标志位、脚本 ID）+ `RULESET_VERSION` 的 FNV-1a 摘要，再混入 `ct-sets::SCRIPT_REVISION` 与引擎版本。

- 修改卡数据 / 招式 / 标志位 → 自动变；
- 只修改脚本函数体 → 必须手动 bump `sets/src/version.rs::SCRIPT_REVISION`；
- 修改核心规则语义 → 必须 bump `ct-core/src/rules.rs::RULESET_VERSION`。

回放/快照加载时哈希不一致会直接失败，避免“同一条动作线在不同规则版本上跑出不同结果”。

---

## 5. 已托管用例

`bench/cases/` 当前包含 3 个由 LimitlessTCG 当前 meta 卡表生成的用例：

| 用例 | 对局 | 目标 | 步数 |
| :--- | :--- | :--- | :--- |
| `dragapult-midgame` | Dragapult vs N's Zoroark | PrizeDifferential | 32 |
| `dragapult-lethal-line` | Dragapult vs Basic Box | MaxDamage | 32 |
| `basicbox-wincheck` | Basic Box vs Dragapult | Win | 32 |

每个用例的 `reference_score` 已在生成时写入；CI 同时验证黄金分、回放摘要与非法动作拒绝。
