# CT-Bench cases

每个 `*.json` 是一个 `ct-bench/1` 用例：

- `scenario.state`：完整的 `ct-scenario/1` 残局快照（含 RNG）；
- `objective`：`Win` / `PrizeDifferential` / `MaxDamage` / `Survive`；
- `max_steps`：动作预算；
- `reference_actions`：可选黄金动作线（动作索引）；
- `reference_score`：可选黄金分，CI 用它检测分数漂移。

用例由当前 LimitlessTCG 代表卡表生成：

```bash
cargo run --release --example ctbench -- gen-cases bench/cases
```

运行与校验：

```bash
cargo run --release --example ctbench -- run bench/cases
cargo run --release --example ctbench -- score bench/cases/dragapult-midgame.json
cargo run --release --example ctbench -- score bench/cases/dragapult-midgame.json 122,0,145
```

协议与评分定义见 [`../docs/CT_BENCH.md`](../docs/CT_BENCH.md)。
