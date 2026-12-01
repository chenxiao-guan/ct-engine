# ct-ui/1：引擎侧 UI 协议与 ct-arena 交接

> 状态：`ct-ui/1` 是当前稳定版本，引擎侧实现位于 `ct-core` / `ct-py`。
> 产品层（FastAPI / Socket.IO server、Twinleaf Web UI 适配、房间/会话、AI 插件、
> 前端卡图映射）拆分到新仓库 **ct-arena**，不在本仓实现。

本文档回答三个问题：

1. `ct-arena` 能从 `ct-engine` wheel 拿到什么；
2. 哪些数据保证不泄露隐藏信息；
3. 本仓与 `ct-arena` 的任务边界。

---

## 1. 定位与分层

```text
ct-core / ct-py (本仓)                 ct-arena (新仓)
┌─────────────────────────┐            ┌──────────────────────────────┐
│ 规则状态机 / RNG / 回放  │  wheel     │ FastAPI + Socket.IO          │
│ ObserverView / EventLog │ ─────────▶ │ 房间/会话/席位编排           │
│ UiSnapshot / UiAction   │            │ Twinleaf 协议适配            │
│ Replay verify / scenario│            │ HistoryTree / Undo / 分叉    │
└─────────────────────────┘            │ Agent 插件 / Web UI          │
                                       └──────────────────────────────┘
```

**ct-engine 只提供确定性、可序列化、只读的引擎能力**；不引入 FastAPI、Socket.IO、
Node 运行时、Web 前端依赖，也不把 UI 状态写回 `GameState`。

当前引擎侧可提供给产品的数据：

- 合法视野局面：双方场面、己方手牌/弃牌/奖赏、已知牌库顶底；
- 当前待办步骤的稳定名称与剩余数量（`UiPending`）；
- 与 `legal_actions()` 严格一一对应的语义化动作描述；
- 带脱敏的增量事件流与游标；
- 固定 seed / 动作序列的确定性回放与残局快照。

---

## 2. 协议标识与版本

| 标识 | 值 | 说明 |
| --- | --- | --- |
| `ct_engine.UI_PROTOCOL` | `"ct-ui/1"` | 快照/动作描述协议 |
| `ct_engine.__version__` | 当前 wheel 版本 | 与 `VERSION`、Cargo 清单一致 |
| `ct_engine.rule_hash()` | 16 位 hex | 卡库 + 脚本 + 引擎版本摘要 |
| `ct_engine.N_ACTIONS` | `802` | 平铺离散动作空间大小 |

版本规则：

- **协议破坏性变更**（字段删除/改名/语义变化）必须升级 `ct-ui/N` 并同步本文件与
  `contracts/ct-ui/N/`；
- **规则/卡库变化**不改变 `ct-ui/1` 形状，但会改变 `rule_hash()`；对局/回放必须记录
  `rule_hash`；
- `ct-ui/1` 的 JSON 契约以 `contracts/ct-ui/1/` 的 golden fixture 为准。

---

## 3. Python 公共 API

```python
import ct_engine

ct_engine.UI_PROTOCOL             # "ct-ui/1"
ct_engine.__version__             # wheel 版本
ct_engine.describe_action(123)    # 纯解码，返回 dict | None
ct_engine.action_index_descriptors()  # 0..N_ACTIONS-1 的纯描述列表

game = ct_engine.Game(deck0, deck1, seed=42)
game.ui_snapshot(viewer)          # 完整 ct-ui/1 快照
game.action_descriptors(viewer)   # 当前合法动作描述列表
game.describe_action(viewer, idx) # 单个合法动作描述（非法/非行动方返回 None）
game.event_log_from(viewer, seq)  # 增量合法视野事件
```

### 3.1 `describe_action`（纯解码）

`ct_engine.describe_action(i)` 只依赖 `Action::decode(i)`，**不读取任何局面/隐藏信息**，
因此任何进程都可以安全调用。它适合：

- `ct-arena` 启动时生成/校验动作索引表；
- 日志、调试、回放 UI 的基础动作名；
- 与 `contracts/ct-ui/1/action-index.json` 做 golden 校验。

它给出的 `label` 是通用文案；面向玩家的文案请用 `Game.action_descriptors(viewer)`。

### 3.2 `Game.action_descriptors(viewer)`（带局面语义）

返回顺序与 `game.legal_actions()` **严格一一对应**（同一个 `index`、同一个顺序）。
只有当前应行动方（`viewer == game.acting_player()`）能拿到非空列表；对手视角恒为 `[]`。
标签会带卡名、目标槽位、进化/贴能/撤退等上下文。

### 3.3 `Game.ui_snapshot(viewer)`

```json
{
  "protocol": "ct-ui/1",
  "action_space": 802,
  "view": { "...": "ObserverView，严格合法视角" },
  "pending": {
    "kind": "search_deck",
    "player": 0,
    "automatic": false,
    "remaining": 2
  },
  "actions": [ { "index": 63, "kind": "select_hand", "label": "Play Ultra Ball", "...": "..." } ],
  "next_event_seq": 37,
  "oldest_event_seq": 0
}
```

- `view` 沿用引擎的合法视野层 `ObserverView`：双方场面、己方手牌、弃牌、奖赏、已知牌库顶底、
  合法动作索引、合法视野事件；对手手牌/暗置奖赏/牌库序永不出现。
- `pending` 是当前 `PendingStep` 的 UI 描述；`kind` 为稳定 snake_case 名称。
  自动步骤（抽牌/洗牌/结算）`automatic = true`，通常客户端无需渲染交互。
- `actions` 是 `view.legal_actions` 的逐项描述，二者长度/顺序/`index` 必须一致。
- `next_event_seq` 是“下一个事件序号”，作为增量事件游标。
- `oldest_event_seq` 是 64 条定长环缓冲中仍保留的最旧序号。若客户端游标小于它，
  说明中间事件已被覆盖，应重新拉取完整 `ui_snapshot`。

### 3.4 `Game.event_log_from(viewer, seq)`

返回 `seq >= from_seq` 的合法视野事件（含已脱敏的对手私密事件占位）。典型用法：

```python
snapshot = game.ui_snapshot(actor)
cursor = snapshot["next_event_seq"]
# ... 对手/服务端推进后 ...
events = game.event_log_from(actor, cursor)
cursor = max((ev["seq"] for ev in events), default=cursor) + 1
```

若 `cursor < snapshot["oldest_event_seq"]`，请重新发全量快照而不是增量补齐。

---

## 4. `UiAction` 字段

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `index` | int | 回传给 `Game.step()` 的离散动作索引 |
| `kind` | string | `end_or_done` / `attack` / `retreat_to_bench` / `select_bench` / `select_prize` / `select_active_energy` / `select_number` / `select_hand` / `play_hand_on_slot` / `use_ability` / `use_stadium` / `select_slot` / `select_deck` / `select_discard` |
| `label` | string | 面向玩家的简短文案（英文，含卡名/目标） |
| `hand_index` | int? | 手牌下标 |
| `slot_index` | int? | 场上槽位：`0` = 战斗区，`1..=8` = 备战区 0..7 |
| `bench_index` | int? | 备战区下标 `0..=7`（不含 Active 偏移） |
| `prize_index` | int? | 奖赏槽位 `0..=5` |
| `energy_index` | int? | 战斗区已贴能量下标 |
| `deck_index` | int? | 己方牌库下标 |
| `discard_index` | int? | 己方弃牌堆下标 |
| `attack_index` | int? | 招式下标 `0..=2`，`3` = TM 招式 |
| `number` | int? | `select_number` 的数值 |
| `card_def` | int? | 动作来源卡（己方手牌/牌库/弃牌/场上/竞技场） |
| `target_def` | int? | 公开目标卡（场上宝可梦） |
| `target_player` | int? | 目标槽位归属玩家 |

未适用字段在 JSON 中**省略**。`card_def` 只在合法视角可见时出现：
己方手牌/牌库/弃牌、己方或对手场上、竞技场；**暗置奖赏不会出现卡面**。

---

## 5. 确定性回放与 Undo

引擎侧已有：

- `ct_engine.Replay(deck0, deck1, seed)`：逐步 `step(action)`，`verify()` 重放并校验
  合法性、摘要、`rule_hash`；`to_json()/from_json()` 可持久化；
- `Game.to_snapshot_json()` / `Game.from_snapshot_json()`：`ct-scenario/1` 残局快照，
  加载时拒绝 `rule_hash` 不一致；
- `Game.clone()`（Rust 侧 `memcpy`，`< 1 µs`）；
- `state_digest()`。

**Undo / HistoryTree / 从历史节点分叉属于 ct-arena**：服务端只需保存
`(deck0, deck1, seed, actions[])` 或历史 `GameState` 快照栈，即可用上述接口重建。
引擎不引入会话、房间、网络或前端状态。

---

## 6. 可见性/脱敏契约

1. `ui_snapshot(viewer)` 的 `view` 与 `actions` 都只包含合法视野；
2. 非行动方 `action_descriptors()` 必为空，避免通过描述泄露行动方手牌/牌库；
3. `SelectPrize` 的 `card_def` 仅在奖赏已翻开（`face_up`）时出现；
4. `event_log_from` 对 `PlayerOnly` 事件沿用合法视野规则：对手只看到序号/时间线占位，
   `card_def/value/slot` 被清空；
5. `determinize()` / `probe_actions()` 仍使用独立 RNG 种子，不受 UI 层影响。

---

## 7. `ct-ui/1` golden fixture

```text
contracts/ct-ui/1/
├── action-index.json   # 0..N_ACTIONS-1 的纯解码描述（802 条）
├── golden-game.json    # 固定 seed/卡组/动作脚本 + 3 个 UiSnapshot
└── README.md           # 消费与再生成说明
```

再生成：

```bash
UV_CACHE_DIR=$PWD/.cache/uv VIRTUAL_ENV=$PWD/.venv \
  .venv/bin/maturin develop --release -m py/Cargo.toml
make ui-fixture
cargo test --release -p ct-core --test ui_contract
.venv/bin/python -m pytest -q py/tests/test_ui_contract.py
```

Golden fixture 由公开 Python API 生成，`ct-arena` 的 CI 可以直接安装 wheel 后：

- 用 `action-index.json` 校验离散动作空间没有漂移；
- 用 `golden-game.json` 回放并逐字节比较 `ui_snapshot()`（JSON 对象级）；
- 任何字段/语义变化都必须显式升级协议版本并更新 fixture。

---

## 8. 协议覆盖范围与边界

### 8.1 当前已覆盖

| 能力 | 实现 |
| --- | --- |
| Python 侧动作语义 | `describe_action()` + `Game.action_descriptors()`，可表达“贴能到哪只 / 进化成什么 / 选哪张牌” |
| UI 快照 envelope | `Game.ui_snapshot()`（`ct-ui/1`），含协议版本、视角、动作描述与事件游标 |
| 增量事件推送 | `event_log_from()` + `next_event_seq` / `oldest_event_seq` |
| 待办步骤提示 | `UiPending`（`pending.kind`、`remaining`、`count`） |
| 跨仓契约校验 | `contracts/ct-ui/1/*.json` + Rust / Python 契约测试 |
| 版本来源 | `VERSION` + `tools/release/version.mjs` + CI 检查 |
| Tag 发布 | `.github/workflows/release.yml`（tag → linux x86_64 wheel → GitHub Release） |

### 8.2 继续由本仓维护

- `ct-ui/N` 协议版本、字段语义与 golden fixture；
- 回放格式、`rule_hash`、卡库覆盖与 CT-Bench；
- 若后续需要更细的提示层（例如 `SearchDeck` 的过滤器文案、卡图 URL 映射），在 `ct-ui/1` 之上新增**非破坏性**字段。

### 8.3 归属 ct-arena（不在本仓实现）

- FastAPI / Socket.IO server、房间/会话/席位编排；
- Twinleaf `ptcg-server` 协议适配（`StateSerializer`、`TablePromptLayer`、12 个动作、
  `stateChange`、`game:join`/`rejoin`）；
- `HistoryTree`、Undo/Replay 时间轴、任意节点分叉；
- Agent 插件（随机/启发式/PyTorch/ONNX）与模型加载；
- OpenAPI、最小演示页、前端开局配置、卡图映射（公开 CDN，不打包官方美术）；
- 浏览器端动效、AI 胜率/Top-K 侧栏。

### 8.4 已知限制（不阻塞）

- `pending.kind` 已稳定，但 `SearchDeck` 的 `CardFilter` 细节仍不在快照中；当前可
  依赖 `actions` 的 `card_def`/`select_deck` 描述驱动 UI。若 ct-arena 需要展示
  “只能选物品卡”等提示，建议在 ct-engine 追加 `UiPending.filter` 字段（非破坏性）。
- `ct-ui/1` 的 `label` 是英文；本地化由 ct-arena / 前端根据 `kind` + `card_def` 完成。
