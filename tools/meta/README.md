# LimitlessTCG meta snapshot

`limitless_snapshot.json` 是从 [LimitlessTCG 公共 API](https://play.limitlesstcg.com/api)
抓取的紧凑赛事快照，`sets/src/meta_generated.rs` 由它生成。

```bash
# 抓取最近标准赛事（>=100 人、含卡表）到 .cache/limitless
node tools/meta/build_snapshot.mjs --refresh

# 编译为静态 Rust 卡表 + 赛事单卡使用量
node tools/meta/gen_meta_decks.mjs

# 覆盖率门禁与未实现队列
cargo run --release --example meta_report -- --json
```

快照只保留聚合数据与 20 个代表流派的最优名次 60 张卡表，不保存全部卡表原文。

`SET_ALIASES` 处理 Limitless 与 tcgdex 的 set code 差异：

| Limitless | ct-engine / tcgdex |
| :--- | :--- |
| `CRI` | `CHR` |
| `30C` | `30TH` |
| `SVP` | `PR-SV` |

新增别名时同时修改 `build_snapshot.mjs` 与 `gen_meta_decks.mjs`。
