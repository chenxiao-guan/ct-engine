# Standard 100% 卡牌实现路线图

> 由 `tools/gen_carddb/twinleaf_map.mjs` 从 `docs/standard_100.json` 生成，请勿手改。
> 数据源：coverage_report (2026-12-01T03:28:07.909Z) + twinleafgg + tcgdex set metadata。

## 0. 结论

- 功能标准卡 **3210** 张，已实现 **3044** 张，未实现 **166** 张（宝可梦 127、训练家 39）。
- twinleaf 映射：**159 / 166**（set+number 114，名称回退 45）；twinleaf 也没有 **7** 张。
- 文本缺失 **11** 张（tcgdex 空白，twinleaf 有完整 `text`）。
- 可直接移植（现有原语即可表达）**15** 张；需要新核心原语 **133** 张，聚合为 **39** 组。
- 这 166 张里有 **57** 张在 LimitlessTCG 快照中真实出现（共 23 个系列）。**“没人用”不成立**；“未发售”只对快照日期之后的系列成立，见第 1 节。

## 1. 这些卡是没人用，还是还没发售？

LimitlessTCG 快照生成时间 **2026-12-01T03:28:07.909Z**。下表按系列汇总缺口卡：`在快照中出现` = 至少一张缺口卡被赛事卡表使用。

| 系列 | 名称 | 发售日 | 距快照 | 缺口卡 | 快照中出现 | 总使用量 |
| --- | --- | --- | ---: | ---: | ---: | ---: |
| ASC | Ascended Heroes | 2026-01-30 | 305 天 | 2 | 1 | 36 |
| BLK | Black Bolt | 2025-07-17 | 502 天 | 6 | 0 | 0 |
| CHR | Chaos Rising | 2026-05-22 | 193 天 | 1 | 1 | 12 |
| DLR | Delta Reign | 2026-11-06 | 25 天 | 11 | 10 | 953 |
| DRI | Destined Rivals | 2025-05-30 | 550 天 | 16 | 7 | 183 |
| JTG | Journey Together | 2025-03-28 | 613 天 | 11 | 3 | 20 |
| MEG | Mega Evolution | 2025-09-26 | 431 天 | 2 | 2 | 890 |
| MEW | 151 | 2023-09-22 | 1166 天 | 2 | 0 | 0 |
| OBF | Obsidian Flames | 2023-08-11 | 1208 天 | 2 | 0 | 0 |
| PAF | Paldean Fates | 2024-01-26 | 1040 天 | 6 | 0 | 0 |
| PAL | Paldea Evolved | 2023-06-09 | 1271 天 | 1 | 0 | 0 |
| PAR | Paradox Rift | 2023-11-03 | 1124 天 | 9 | 0 | 0 |
| PBL | Pitch Black | 2026-07-17 | 137 天 | 1 | 1 | 8 |
| PFL | Phantasmal Flames | 2025-11-14 | 382 天 | 2 | 1 | 466 |
| POR | Perfect Order | 2026-03-27 | 249 天 | 1 | 1 | 4 |
| PR-SV | SVP Black Star Promos | 2023-03-31 | 1341 天 | 7 | 0 | 0 |
| PRE | Prismatic Evolutions | 2025-01-17 | 683 天 | 8 | 4 | 78 |
| SCR | Stellar Crown | 2024-09-13 | 809 天 | 9 | 5 | 382 |
| SFA | Shrouded Fable | 2024-08-02 | 851 天 | 6 | 3 | 92 |
| SSP | Surging Sparks | 2024-11-08 | 753 天 | 21 | 5 | 32 |
| TEF | Temporal Forces | 2024-03-22 | 984 天 | 19 | 4 | 13 |
| TWM | Twilight Masquerade | 2024-05-24 | 921 天 | 16 | 8 | 482 |
| WHT | White Flare | 2025-07-17 | 502 天 | 7 | 1 | 1 |

结论：

1. **不是“没人用”**：缺口卡中有相当一部分出现在 1,591 套赛事卡表中；发布会/新系列卡也会先出现在少量卡组里。
2. **不是“未发售”**：所有能对上 `releaseDate` 的缺口系列都早于快照日期（最新 Delta Reign 也早 25 天）；PR-SV 是促销卡批次，没有单一发售日。也就是说它们都是已上市卡，只是新系列样本少。
3. 覆盖率门禁按“赛事卡位”加权会把新系列和冷门卡稀释掉，这正是用户否定 95% 门禁的原因；本路线图按**卡库全集**收敛到 0 缺口。

> 说明：分类是“文本规则 + 逐卡 overrides”的第一版，刻意偏保守（宁可标成需要原语，也不漏）。
> `docs/standard_100.json` 保留每张卡的 twinleaf 文件、原文、信号与分类，便于人工复核。

## 2. 按原语聚合的实施计划

每个原语 = 内核提供的一块可复用积木（`PendingStep` 纯数据步骤、只读 `&GameState` 查询 hook、或状态机分支），
而不是在脚本里为单张卡写死。下表按影响卡数排序；`core 落点` 是预计要改的文件。

| # | 原语 | 卡数 | core 落点 | 说明 |
| ---: | --- | ---: | --- | --- |
| 1 | `query-damage-prevention` Full damage + effect prevention query | 11 | core/src/effect.rs / core/src/engine.rs attack resolution | Prevent all damage and effects under a condition (Armor Tail, Safeguard, Storehouse Hideaway, Milotic ex). |
| 2 | `on-damaged-trigger` On-damaged reactive hook | 11 | core/src/cards.rs on_after_damage / on_before_ko + engine call sites | Needs bench defenders, "even if Knocked Out", attacker energy/type and opponent-attack source context. |
| 3 | `evolve-in-play` Evolve in play / same-turn evolution permission | 11 | core/src/engine.rs evolve action + query hook | Search-and-evolve (Eevee, Exeggcute, Vivillon, Pidove), Rainbow DNA, Forest of Vitality, Karrablast/Shelmet. |
| 4 | `query-attack-cost` Per-attack dynamic cost query | 10 | core/src/cards.rs ScriptHooks (replace query_attack_cost_discount) + core/src/engine.rs legal_mask | Cost +/- with conditions, ignore all Energy, alternate attack cost (Espathra, Incineroar, Bloodmoon, League HQ, Nighttime Mine, Counter Gain, Noivern, Azumarill). |
| 5 | `query-damage-reduction` Per-slot damage reduction query | 9 | core/src/effect.rs resolve_put_damage_hooks / core/src/cards.rs query_incoming_damage | The hook receives only attacker/target/damage; it needs tool, bench/active, energy-type and source-kind context. |
| 6 | `attack-copy` Attack copying | 9 | core/src/engine.rs execute_attack + new PendingStep | Use another Pokémon's attack (opponent Active, previous evolution, discard pile). TM Tools already have dedicated hooks. |
| 7 | `on-ko-trigger` On-KO reactive hook | 7 | core/src/cards.rs on_before_ko / query_ko_prize_delta + engine KO path | Triggers when a Pokémon is Knocked Out by attack damage (ally or opponent): discard, search, energy to hand, extra Prizes. |
| 8 | `damage-bonus-query` Per-attack damage bonus query | 7 | core/src/cards.rs query_outgoing_damage_bonus | The current hook is player-wide; "healed this turn", "used X last turn", "Hop's Pokémon" need attack/source context. |
| 9 | `end-of-turn-hook` End-of-turn / Checkup trigger | 6 | core/src/cards.rs ScriptHooks + core/src/engine.rs run_between_turns_and_advance | Scripts cannot observe "at the end of your turn" or Pokémon Checkup; only fixed poison/burn damage runs. |
| 10 | `opponent-hand-choice` Choose cards from the opponent's hand | 6 | core/src/pending.rs new PendingStep + legal-action/obs wiring | Reveal + choose / discard from the opponent hand (Thievul, Gourgeist, Lillie's Ribombee, Mandibuzz, Lickitung). |
| 11 | `prize-delta-context` Context-aware Prize delta | 6 | core/src/cards.rs query_ko_prize_delta | The hook lacks attacker/attack/source context; needed by Hydreigon, Togekiss, Ribombee, Munkidori, Briar, Anthea & Concordia. |
| 12 | `deck-order` Look at / reorder N cards of a deck | 6 | core/src/pending.rs new PendingStep | Dottler/Gothorita reorder the opponent's top 5, Dialga reorders own top 2, Inkay/Persian ex manipulate the opponent deck. |
| 13 | `delayed-next-turn-effect` Delayed end-of-opponent-turn effect | 5 | core/src/pending.rs new PendingStep + engine handler | Effects that resolve at the end of the opponent's next turn (delayed KO, delayed counters). |
| 14 | `move-energy` Move / attach Energy between slots | 5 | core/src/pending.rs new PendingStep + engine handler | Move any amount of Energy (Delcatty), move attacker Energy (Handheld Fan), attach from discard at end of turn (Powerglass). |
| 15 | `attack-restriction` Per-attack / conditional attack lock | 5 | core/src/state.rs ModifierKind + core/src/engine.rs legal_mask | CannotAttack exists, but not per-attack, per-energy-count or "their turn ends" (Electivire, Walrein, Slaking, Pangoro, Hypno). |
| 16 | `ability-suppression` Ability suppression / condition immunity | 4 | core/src/cards.rs query_ability_locked + engine | Gastrodon (benched Stage 2), Garganacl (Special Conditions), Hoothoot (Asleep). |
| 17 | `search-filter-extension` Richer search filters | 4 | core/src/pending.rs CardFilter | Eevee (Basic Energy of different types), Alcremie (same type as attached Energy), Aarune (Supporter or Stadium in one search). |
| 18 | `heal-target` Heal chosen target / all Pokémon | 4 | core/src/pending.rs new PendingStep + engine handler | Only script-local `heal_slot` helpers exist; heal needs a data step with per-card heal modifiers (Grisham, Tasty Rice Ball, Leftovers, Legendary Trench). |
| 19 | `energy-attach-trigger` Energy-attach trigger (any player, basic + special) | 4 | core/src/cards.rs ScriptHooks + core/src/engine.rs attach path | on_energy_attached only fires for the attacker's own Special Energy; cards need any-player and Basic Energy triggers (Calamitous Snowy Mountain, Magearna, Minun, Fezandipiti). |
| 20 | `query-weakness-type` Weakness / type-change query | 3 | core/src/effect.rs apply_weakness_resistance + new ScriptHooks query | No way to nullify Weakness (Protective Goggles) or change a Pokémon's type/Weakness (Scovillain, Oranguru). |
| 21 | `switch-trigger` Bench ↔ Active movement trigger | 3 | core/src/cards.rs ScriptHooks + core/src/engine.rs switch/retreat paths | Iron Valiant, Palafin, Magcargo and Hero's Spirit need "moved from Bench to Active / Active to Bench" events. |
| 22 | `survive-at-full-hp` KO replacement at full HP | 2 | core/src/engine.rs KO resolution | Pikachu ex / Crustle survive at 10 HP instead of being Knocked Out. |
| 23 | `extra-attack` Attack twice / attack again | 2 | core/src/engine.rs turn action loop | Festival Lead (Dipplin / Seaking) allows a second attack after a KO. |
| 24 | `bench-placement-trigger` Bench-placement event for any player | 2 | core/src/engine.rs place-on-bench + core/src/cards.rs on_bench | Risky Ruins / Drilbur need a global "a Basic Pokémon was placed on the Bench" event, not a self-ability hook. |
| 25 | `opponent-trigger` Opponent-action triggers | 2 | core/src/engine.rs + ScriptHooks | Minun (opponent attaches Energy), Team Rocket's Ampharos (opponent evolves), Huntail (ally KO), Togekiss (opponent Active KO). |
| 26 | `move-damage-counters` Move arbitrary damage counters | 1 | core/src/pending.rs MoveDamageTarget extension | Sableye moves any number of counters from the opponent's Bench to their Active. |
| 27 | `counter-placement-prevention` PutCounters interception | 1 | core/src/engine.rs PutCounters layer | Battle Cage prevents counters on benched Pokémon. |
| 28 | `coin-flip-control` Coin-flip result control | 1 | core/src/rng.rs + attack resolution | Backtrack Badge re-flips attack coins; Fezandipiti prevents damage on heads. Scripts need a coin-flip API. |
| 29 | `look-at-prizes` Look at face-down Prize cards | 1 | core/src/pending.rs new PendingStep + obs | Team Rocket's Blipbug. |
| 30 | `ace-spec-lock` ACE SPEC play lock | 1 | core/src/state.rs ModifierKind | Genesect locks ACE SPEC while a Tool is attached. |
| 31 | `deck-discard-prevention` Deck-discard / mill prevention | 1 | core/src/engine.rs discard-from-deck paths | Patrol Cap. |
| 32 | `attack-history` Per-attack usage history | 1 | core/src/state.rs (last attack per slot) + engine attack resolution | Miltank / Weezing check "if this Pokémon used X during your last turn". |
| 33 | `opponent-guess` Opponent guesses a card from hand | 1 | core/src/pending.rs new PendingStep + hidden-info policy | Tyme: name a Pokémon in hand, opponent guesses; needs a two-step hidden-information step. |
| 34 | `play-two-at-once` Play N copies at once | 1 | core/src/engine.rs play-from-hand action | Transformation Tome must be played as a pair. |
| 35 | `card-return-lock` Cards cannot be returned to hand | 1 | core/src/engine.rs return-to-hand paths | Milotic: opponent's Pokémon and attached cards cannot be put into hand. |
| 36 | `attack-damage-override` Next-turn attack base-damage override | 1 | core/src/state.rs ModifierKind / attack resolution | Watchog Focus Energy sets Hyper Fang's base damage to 240 next turn. |
| 37 | `search-deck-to-discard` Search deck into discard pile | 1 | core/src/pending.rs SearchDest | Drilbur searches Basic Fighting Energy and discards it. |
| 38 | `opponent-bench-bounce` Shuffle opponent's Benched Pokémon into deck | 1 | core/src/pending.rs new PendingStep | Illumise shuffles a Benched Pokémon and all attached cards into the opponent's deck. |
| 39 | `swap-card-in-play` Swap a card in play without evolving | 1 | core/src/pending.rs new PendingStep + engine | Palafin Zero to Hero puts Palafin ex onto the same slot keeping all attached state. |

### `query-damage-prevention` — Full damage + effect prevention query（11 张）

- **core**：core/src/effect.rs / core/src/engine.rs attack resolution
- **要解决的问题**：Prevent all damage and effects under a condition (Armor Tail, Safeguard, Storehouse Hideaway, Milotic ex).
- **影响卡**：Charmeleon (PAF 8)、Farigiraf ex (TEF 108)、Poltchageist (TWM 20)、Fezandipiti (TWM 96)、Milotic ex (SSP 42)、Miraidon (SSP 69)、Sylveon (PRE 40)、Metapod (JTG 2)、Misty's Magikarp (DRI 48)、Carracosta (BLK 23)、Roggenrola (WHT 46)

### `on-damaged-trigger` — On-damaged reactive hook（11 张）

- **core**：core/src/cards.rs on_after_damage / on_before_ko + engine call sites
- **要解决的问题**：Needs bench defenders, "even if Knocked Out", attacker energy/type and opponent-attack source context.
- **影响卡**：Maushold ex (PAR 155)、Roselia (TEF 8)、Roserade (TEF 9)、Iron Jugulis (TEF 139)、Fezandipiti (TWM 96)、Orthworm ex (SCR 110)、Deluxe Bomb (SCR 134)、Bruxish (SSP 49)、Maractus (JTG 8)、Team Rocket's Koffing (DRI 125)、Zamazenta (DRI 146)

### `evolve-in-play` — Evolve in play / same-turn evolution permission（11 张）

- **core**：core/src/engine.rs evolve action + query hook
- **要解决的问题**：Search-and-evolve (Eevee, Exeggcute, Vivillon, Pidove), Rainbow DNA, Forest of Vitality, Karrablast/Shelmet.
- **影响卡**：Pidove (TEF 133)、Eevee (TWM 135)、Exeggcute (SSP 1)、Vivillon (SSP 7)、Eevee (SSP 143)、Eevee ex (PRE 75)、Karrablast (BLK 9)、Shelmet (WHT 8)、Eevee (PR-SV 173)、Eevee ex (PR-SV 174)、Forest of Vitality (MEG 117)

### `query-attack-cost` — Per-attack dynamic cost query（10 张）

- **core**：core/src/cards.rs ScriptHooks (replace query_attack_cost_discount) + core/src/engine.rs legal_mask
- **要解决的问题**：Cost +/- with conditions, ignore all Energy, alternate attack cost (Espathra, Incineroar, Bloodmoon, League HQ, Nighttime Mine, Counter Gain, Noivern, Azumarill).
- **影响卡**：Pokémon League Headquarters (OBF 192)、Espathra ex (PAF 6)、Incineroar ex (TEF 34)、Rillaboom (TWM 16)、Bloodmoon Ursaluna ex (TWM 141)、Azumarill (SSP 74)、Counter Gain (SSP 169)、Noivern (JTG 128)、Bloodmoon Ursaluna ex (PR-SV 177)、Nighttime Mine (ASC 197)

### `query-damage-reduction` — Per-slot damage reduction query（9 张）

- **core**：core/src/effect.rs resolve_put_damage_hooks / core/src/cards.rs query_incoming_damage
- **要解决的问题**：The hook receives only attacker/target/damage; it needs tool, bench/active, energy-type and source-kind context.
- **影响卡**：Turtwig (TEF 10)、Bouffalant (SCR 119)、Cetitan (SSP 54)、Bronzong (PRE 67)、Furfrou (PRE 88)、Steven's Carbink (DRI 86)、Mudsdale (DRI 108)、Klinklang (BLK 63)、Custom Vest (DLR 91)

### `attack-copy` — Attack copying（9 张）

- **core**：core/src/engine.rs execute_attack + new PendingStep
- **要解决的问题**：Use another Pokémon's attack (opponent Active, previous evolution, discard pile). TM Tools already have dedicated hooks.
- **影响卡**：Mime Jr. (PAF 31)、Mr. Mime (TEF 63)、Relicanth (TEF 84)、Clefable (TWM 79)、Slowking (SCR 58)、Team Rocket's Mimikyu (DRI 87)、Ethan's Sudowoodo (DRI 93)、Team Rocket's Persian ex (DRI 150)、Zoroark (WHT 62)

### `on-ko-trigger` — On-KO reactive hook（7 张）

- **core**：core/src/cards.rs on_before_ko / query_ko_prize_delta + engine KO path
- **要解决的问题**：Triggers when a Pokémon is Knocked Out by attack damage (ally or opponent): discard, search, energy to hand, extra Prizes.
- **影响卡**：Gourgeist (PAR 78)、Cursed Duster (PAR 161)、Munkidori ex (SFA 37)、Togekiss (SSP 72)、Maractus (JTG 8)、Huntail (DRI 55)、Hydreigon ex (WHT 67)

### `damage-bonus-query` — Per-attack damage bonus query（7 张）

- **core**：core/src/cards.rs query_outgoing_damage_bonus
- **要解决的问题**：The current hook is player-wide; "healed this turn", "used X last turn", "Hop's Pokémon" need attack/source context.
- **影响卡**：Miltank (PAR 147)、Feraligatr (TEF 41)、Weezing (JTG 92)、Hop's Snorlax (JTG 117)、Ethan's Typhlosion (DRI 34)、Maractus (BLK 8)、Hop's Snorlax (PR-SV 184)

### `end-of-turn-hook` — End-of-turn / Checkup trigger（6 张）

- **core**：core/src/cards.rs ScriptHooks + core/src/engine.rs run_between_turns_and_advance
- **要解决的问题**：Scripts cannot observe "at the end of your turn" or Pokémon Checkup; only fixed poison/burn damage runs.
- **影响卡**：Leftovers (MEW 163)、Perilous Jungle (TEF 156)、Froslass (TWM 53)、Powerglass (SFA 63)、Amarys (PRE 93)、Magmortar (JTG 21)

### `opponent-hand-choice` — Choose cards from the opponent's hand（6 张）

- **core**：core/src/pending.rs new PendingStep + legal-action/obs wiring
- **要解决的问题**：Reveal + choose / discard from the opponent hand (Thievul, Gourgeist, Lillie's Ribombee, Mandibuzz, Lickitung).
- **影响卡**：Gourgeist (PAR 78)、Thievul (PAR 120)、Lickitung (TEF 124)、Lillie's Ribombee (JTG 67)、Mandibuzz (WHT 64)、Lillie's Ribombee (PR-SV 183)

### `prize-delta-context` — Context-aware Prize delta（6 张）

- **core**：core/src/cards.rs query_ko_prize_delta
- **要解决的问题**：The hook lacks attacker/attack/source context; needed by Hydreigon, Togekiss, Ribombee, Munkidori, Briar, Anthea & Concordia.
- **影响卡**：Ribombee (TEF 76)、Munkidori ex (SFA 37)、Briar (SCR 132)、Togekiss (SSP 72)、Hydreigon ex (WHT 67)、Anthea & Concordia (ASC 182)

### `deck-order` — Look at / reorder N cards of a deck（6 张）

- **core**：core/src/pending.rs new PendingStep
- **要解决的问题**：Dottler/Gothorita reorder the opponent's top 5, Dialga reorders own top 2, Inkay/Persian ex manipulate the opponent deck.
- **影响卡**：Chinchou (PAF 20)、Inkay (SFA 33)、Dialga (SSP 135)、Team Rocket's Dottler (DRI 88)、Team Rocket's Persian ex (DRI 150)、Gothorita (WHT 42)

### `delayed-next-turn-effect` — Delayed end-of-opponent-turn effect（5 张）

- **core**：core/src/pending.rs new PendingStep + engine handler
- **要解决的问题**：Effects that resolve at the end of the opponent's next turn (delayed KO, delayed counters).
- **影响卡**：Grapploct (PAF 52)、Pinsir (TWM 3)、Glaceon (TWM 54)、Team Rocket's Grimer (DRI 123)、Glaceon (PR-SV 171)

### `move-energy` — Move / attach Energy between slots（5 张）

- **core**：core/src/pending.rs new PendingStep + engine handler
- **要解决的问题**：Move any amount of Energy (Delcatty), move attacker Energy (Handheld Fan), attach from discard at end of turn (Powerglass).
- **影响卡**：Delcatty (TEF 131)、Handheld Fan (TWM 150)、Powerglass (SFA 63)、Huntail (DRI 55)、Zinnia's Trust (DLR 103)

### `attack-restriction` — Per-attack / conditional attack lock（5 张）

- **core**：core/src/state.rs ModifierKind + core/src/engine.rs legal_mask
- **要解决的问题**：CannotAttack exists, but not per-attack, per-energy-count or "their turn ends" (Electivire, Walrein, Slaking, Pangoro, Hypno).
- **影响卡**：Hypno (SFA 17)、Electivire (SCR 47)、Walrein (SSP 45)、Slaking ex (SSP 147)、Pangoro (JTG 99)

### `ability-suppression` — Ability suppression / condition immunity（4 张）

- **core**：core/src/cards.rs query_ability_locked + engine
- **要解决的问题**：Gastrodon (benched Stage 2), Garganacl (Special Conditions), Hoothoot (Asleep).
- **影响卡**：Garganacl ex (SCR 89)、Gastrodon (SSP 107)、Hoothoot (PRE 77)、Legendary Pyroduct (DLR 94)

### `search-filter-extension` — Richer search filters（4 张）

- **core**：core/src/pending.rs CardFilter
- **要解决的问题**：Eevee (Basic Energy of different types), Alcremie (same type as attached Energy), Aarune (Supporter or Stadium in one search).
- **影响卡**：Eevee (SFA 50)、Alcremie (SCR 65)、Aarune (DLR 89)、Adventure Lantern (DLR 90)

### `heal-target` — Heal chosen target / all Pokémon（4 张）

- **core**：core/src/pending.rs new PendingStep + engine handler
- **要解决的问题**：Only script-local `heal_slot` helpers exist; heal needs a data step with per-card heal modifiers (Grisham, Tasty Rice Ball, Leftovers, Legendary Trench).
- **影响卡**：Whimsicott (TEF 15)、Grisham (DLR 93)、Legendary Trench (DLR 98)、Tasty Rice Ball (DLR 101)

### `energy-attach-trigger` — Energy-attach trigger (any player, basic + special)（4 张）

- **core**：core/src/cards.rs ScriptHooks + core/src/engine.rs attach path
- **要解决的问题**：on_energy_attached only fires for the attacker's own Special Energy; cards need any-player and Basic Energy triggers (Calamitous Snowy Mountain, Magearna, Minun, Fezandipiti).
- **影响卡**：Calamitous Snowy Mountain (PAL 174)、Minun (PAR 61)、Fezandipiti (TWM 96)、Magearna (JTG 107)

### `query-weakness-type` — Weakness / type-change query（3 张）

- **core**：core/src/effect.rs apply_weakness_resistance + new ScriptHooks query
- **要解决的问题**：No way to nullify Weakness (Protective Goggles) or change a Pokémon's type/Weakness (Scovillain, Oranguru).
- **影响卡**：Protective Goggles (MEW 164)、Scovillain ex (SSP 37)、Oranguru (SSP 156)

### `switch-trigger` — Bench ↔ Active movement trigger（3 张）

- **core**：core/src/cards.rs ScriptHooks + core/src/engine.rs switch/retreat paths
- **要解决的问题**：Iron Valiant, Palafin, Magcargo and Hero's Spirit need "moved from Bench to Active / Active to Bench" events.
- **影响卡**：Iron Valiant ex (PAR 89)、Magcargo (TEF 29)、Palafin (TWM 60)

### `survive-at-full-hp` — KO replacement at full HP（2 张）

- **core**：core/src/engine.rs KO resolution
- **要解决的问题**：Pikachu ex / Crustle survive at 10 HP instead of being Knocked Out.
- **影响卡**：Pikachu ex (SSP 57)、Crustle (BLK 52)

### `extra-attack` — Attack twice / attack again（2 张）

- **core**：core/src/engine.rs turn action loop
- **要解决的问题**：Festival Lead (Dipplin / Seaking) allows a second attack after a KO.
- **影响卡**：Dipplin (TWM 18)、Seaking (PRE 21)

### `bench-placement-trigger` — Bench-placement event for any player（2 张）

- **core**：core/src/engine.rs place-on-bench + core/src/cards.rs on_bench
- **要解决的问题**：Risky Ruins / Drilbur need a global "a Basic Pokémon was placed on the Bench" event, not a self-ability hook.
- **影响卡**：Drilbur (TEF 85)、Risky Ruins (MEG 127)

### `opponent-trigger` — Opponent-action triggers（2 张）

- **core**：core/src/engine.rs + ScriptHooks
- **要解决的问题**：Minun (opponent attaches Energy), Team Rocket's Ampharos (opponent evolves), Huntail (ally KO), Togekiss (opponent Active KO).
- **影响卡**：Minun (PAR 61)、Team Rocket's Ampharos (DRI 74)

### `move-damage-counters` — Move arbitrary damage counters（1 张）

- **core**：core/src/pending.rs MoveDamageTarget extension
- **要解决的问题**：Sableye moves any number of counters from the opponent's Bench to their Active.
- **影响卡**：Sableye (TEF 107)

### `counter-placement-prevention` — PutCounters interception（1 张）

- **core**：core/src/engine.rs PutCounters layer
- **要解决的问题**：Battle Cage prevents counters on benched Pokémon.
- **影响卡**：Battle Cage (PFL 85)

### `coin-flip-control` — Coin-flip result control（1 张）

- **core**：core/src/rng.rs + attack resolution
- **要解决的问题**：Backtrack Badge re-flips attack coins; Fezandipiti prevents damage on heads. Scripts need a coin-flip API.
- **影响卡**：Backtrack Badge (PBL 74)

### `look-at-prizes` — Look at face-down Prize cards（1 张）

- **core**：core/src/pending.rs new PendingStep + obs
- **要解决的问题**：Team Rocket's Blipbug.
- **影响卡**：Team Rocket's Blipbug (DRI 15)

### `ace-spec-lock` — ACE SPEC play lock（1 张）

- **core**：core/src/state.rs ModifierKind
- **要解决的问题**：Genesect locks ACE SPEC while a Tool is attached.
- **影响卡**：Genesect (SFA 40)

### `deck-discard-prevention` — Deck-discard / mill prevention（1 张）

- **core**：core/src/engine.rs discard-from-deck paths
- **要解决的问题**：Patrol Cap.
- **影响卡**：Patrol Cap (OBF 191)

### `attack-history` — Per-attack usage history（1 张）

- **core**：core/src/state.rs (last attack per slot) + engine attack resolution
- **要解决的问题**：Miltank / Weezing check "if this Pokémon used X during your last turn".
- **影响卡**：Miltank (PRE 81)

### `opponent-guess` — Opponent guesses a card from hand（1 张）

- **core**：core/src/pending.rs new PendingStep + hidden-info policy
- **要解决的问题**：Tyme: name a Pokémon in hand, opponent guesses; needs a two-step hidden-information step.
- **影响卡**：Tyme (SSP 190)

### `play-two-at-once` — Play N copies at once（1 张）

- **core**：core/src/engine.rs play-from-hand action
- **要解决的问题**：Transformation Tome must be played as a pair.
- **影响卡**：Transformation Tome (CHR 83)

### `card-return-lock` — Cards cannot be returned to hand（1 张）

- **core**：core/src/engine.rs return-to-hand paths
- **要解决的问题**：Milotic: opponent's Pokémon and attached cards cannot be put into hand.
- **影响卡**：Milotic (TWM 50)

### `attack-damage-override` — Next-turn attack base-damage override（1 张）

- **core**：core/src/state.rs ModifierKind / attack resolution
- **要解决的问题**：Watchog Focus Energy sets Hyper Fang's base damage to 240 next turn.
- **影响卡**：Watchog (WHT 73)

### `search-deck-to-discard` — Search deck into discard pile（1 张）

- **core**：core/src/pending.rs SearchDest
- **要解决的问题**：Drilbur searches Basic Fighting Energy and discards it.
- **影响卡**：Drilbur (TEF 85)

### `opponent-bench-bounce` — Shuffle opponent's Benched Pokémon into deck（1 张）

- **core**：core/src/pending.rs new PendingStep
- **要解决的问题**：Illumise shuffles a Benched Pokémon and all attached cards into the opponent's deck.
- **影响卡**：Illumise (TWM 10)

### `swap-card-in-play` — Swap a card in play without evolving（1 张）

- **core**：core/src/pending.rs new PendingStep + engine
- **要解决的问题**：Palafin Zero to Hero puts Palafin ex onto the same slot keeping all attached state.
- **影响卡**：Palafin (TWM 60)

## 3. 批次计划

| 批次 | 内容 | 验收 |
| --- | --- | --- |
| B1 | 文本缺失 11 张：用 overlay 写入 twinleaf `text`，重生成卡库 | 11 张文本非空；`coverage_report` 不变差 |
| B2 | 可直接移植 15 张（无新原语）：按系列/分片拆 PR，每张边界单测 | 每张有 script + 单测 |
| B3.. | 每个原语 1 个 PR（先小后大），先补 `core` + 单测，再改卡脚本 | 原语单测 + 至少 1 张卡集成测试 |
| B9 | 删除 95% 门禁：`META_COVERAGE_GATE` 改为 `unimplemented == 0` 硬约束 | CI 无容忍度；100k Fuzz + twinleaf 对拍 |

> 说明：B2 的 15 张并非全部“简单”，但都能用现有 `PendingStep`/hook 表达；每张仍需单测。B3 的 133 张按上面的原语组推进。

## 4. 文本缺失的卡（第一批）

tcgdex 文本为空，twinleaf 有完整 `text`，应通过 `tools/gen_carddb/overlays/` 补全，而不是跳过。

| id | 卡 | twinleaf 文件 | twinleaf text |
| ---: | --- | --- | --- |
| 3055 | Aarune (DLR 89) | .cache/twinleafgg/ptcg-server/src/sets/11-mega-evolution/set-delta-reign/aarune.ts | Search your deck for up to 3 in any combination of Supporter and Stadium cards, reveal them, and put them into your hand. Then, shuffle your deck. |
| 3056 | Adventure Lantern (DLR 90) | .cache/twinleafgg/ptcg-server/src/sets/11-mega-evolution/set-delta-reign/adventuring-lantern.ts | Search your deck for a Basic [R] Energy card and a Basic [L] Energy card, reveal them, and put them into your hand. Then, shuffle your deck. |
| 3057 | Custom Vest (DLR 91) | .cache/twinleafgg/ptcg-server/src/sets/11-mega-evolution/set-delta-reign/custom-vest.ts | If the Pokémon this card is attached to isn't a Mega Evolution Pokémon ex, it takes 60 less damage from attacks from your opponent's Mega Evolution Pokémon ex (after applying Weakness and Resistance). |
| 3058 | Grisham (DLR 93) | .cache/twinleafgg/ptcg-server/src/sets/11-mega-evolution/set-mega-evolution-promos/grisham.ts | Heal 50 damage from all Pokémon in play (both yours and your opponent's). |
| 3059 | Legendary Pyroduct (DLR 94) | .cache/twinleafgg/ptcg-server/src/sets/11-mega-evolution/set-delta-reign/legendary-lava-lake-left.ts | Evolution Pokémon in play (both yours and your opponent's) have no Abilities. |
| 3060 | Legendary Summit (DLR 96) | .cache/twinleafgg/ptcg-server/src/sets/11-mega-evolution/set-delta-reign/legendary-summit-left.ts | Whenever a [C] Pokémon (yours or your opponent's) is Knocked Out by damage from an attack from the opponent's Pokémon, that player takes 1 fewer Prize card. |
| 3061 | Legendary Trench (DLR 98) | .cache/twinleafgg/ptcg-server/src/sets/11-mega-evolution/set-delta-reign/legendary-ocean-trench-left.ts | Whenever a Pokémon (yours or your opponent's) is healed, double the amount of damage healed. |
| 3062 | Mega Rayquaza Cap (DLR 100) | .cache/twinleafgg/ptcg-server/src/sets/11-mega-evolution/set-delta-reign/mega-rayquaza-cap.ts | The Pokémon this card is attached to can use the attack on this card. (You still need the necessary Energy to use this attack.) |
| 3063 | Tasty Rice Ball (DLR 101) | .cache/twinleafgg/ptcg-server/src/sets/11-mega-evolution/set-delta-reign/tasty-rice-ball.ts | Heal 30 damage from your Active Pokémon. For each Tasty Rice Ball card (not including this card) in your discard pile, heal 30 more damage. |
| 3064 | Tate & Liza's Training (DLR 102) | .cache/twinleafgg/ptcg-server/src/sets/11-mega-evolution/set-delta-reign/tate-and-lizas-training.ts | Draw 2 cards. If you drew any cards in this way, and if a Stadium that has "Legendary" in its name is in play, put this Tate & Liza's Training into your hand instead of the discard pile. |
| 3065 | Zinnia's Trust (DLR 103) | .cache/twinleafgg/ptcg-server/src/sets/11-mega-evolution/set-delta-reign/zinnias-trust.ts | Switch your Active Pokémon with 1 of your Benched Pokémon. If you do, move an Energy from the Pokémon you moved to your Bench to the new Active Pokémon. |

## 5. twinleaf 也没有的卡

这些卡只能按官方文本/tcgdex 现有文本实现；实现前先补文本，再做行为。

| id | 卡 | 现有文本 |
| ---: | --- | --- |
| 931 | Cursed Duster (PAR 161) | If the Pokémon this card is attached to is Knocked Out by damage from an attack from your opponent's Pokémon, discard a random card from your opponent's hand. |
| 1315 | Ogre's Mask (TWM 159) | Choose a Pokémon ex in your discard pile that has "Ogerpon" in its name, and switch it with 1 of your Pokémon ex in play that has "Ogerpon" in its name. Any attached cards, damage counters, Special Conditions, turns in play, and any other effects remain on the new Pokémon. |
| 1713 | Technical Machine: Fluorite (SSP 188) | The Pokémon this card is attached to can use the attack on this card. (You still need the necessary Energy to use this attack.) If this card is attached to 1 of your Pokémon, discard it at the end of your turn. Discard all Energy from this Pokémon, and heal all damage from each of your Tera Pokémon. |
| 1941 | Team Rocket's Blipbug (DRI 15) | Look at 1 of your opponent's face-down Prize cards. |
| 2013 | Team Rocket's Dottler (DRI 88) | Look at the top 5 cards of your opponent's deck and put them back in any order. |
| 2048 | Team Rocket's Grimer (DRI 123) | At the end of your opponent's next turn, discard the Defending Pokémon and all attached cards. |
| 2585 | Dizzying Valley (PFL 88) | Confused Pokémon (both yours and your opponent's) don't recover from that Special Condition when they evolve or devolve. |

## 6. 166 张逐卡映射

| id | 卡 | 类别 | 系列 | 标记 | Limitless | twinleaf | 分类 | 原语 |
| ---: | --- | --- | --- | --- | ---: | --- | --- | --- |
| 181 | Leftovers | Trainer | MEW 163 | G |  | leftovers.ts | needs_core_primitive | `end-of-turn-hook` |
| 182 | Protective Goggles | Trainer | MEW 164 | G |  | protective-goggles.ts | needs_core_primitive | `query-weakness-type` |
| 554 | Calamitous Snowy Mountain | Trainer | PAL 174 | G |  | calamitous-snowy-mountain.ts | needs_core_primitive | `energy-attach-trigger` |
| 765 | Patrol Cap | Trainer | OBF 191 | G |  | patrol-cap.ts | needs_core_primitive | `deck-discard-prevention` |
| 766 | Pokémon League Headquarters | Trainer | OBF 192 | G |  | pokemon-league-headquarters.ts | needs_core_primitive | `query-attack-cost` |
| 831 | Minun | Pokemon | PAR 61 | G |  | minun.ts | needs_core_primitive | `opponent-trigger`, `energy-attach-trigger` |
| 848 | Gourgeist | Pokemon | PAR 78 | G |  | gourgeist.ts | needs_core_primitive | `on-ko-trigger`, `opponent-hand-choice` |
| 859 | Iron Valiant ex | Pokemon | PAR 89 | G |  | iron-valiant-ex.ts | needs_core_primitive | `switch-trigger` |
| 890 | Thievul | Pokemon | PAR 120 | G |  | thievul.ts | needs_core_primitive | `opponent-hand-choice` |
| 917 | Miltank | Pokemon | PAR 147 | G |  | miltank.ts | needs_core_primitive | `damage-bonus-query` |
| 925 | Maushold ex | Pokemon | PAR 155 | G |  | maushold-ex.ts | needs_core_primitive | `on-damaged-trigger` |
| 931 | Cursed Duster | Trainer | PAR 161 | G |  | **无** | twinleaf_missing | `on-ko-trigger` |
| 936 | Luxurious Cape | Trainer | PAR 166 | G |  | luxurious-cape.ts | portable | — |
| 948 | Technical Machine: Evolution | Trainer | PAR 178 | G |  | technical-machine-evolution.ts | portable | — |
| 954 | Espathra ex | Pokemon | PAF 6 | G |  | espathra-ex.ts | needs_core_primitive | `query-attack-cost` |
| 955 | Charmeleon | Pokemon | PAF 8 | G |  | charmeleon.ts | needs_core_primitive | `query-damage-prevention` |
| 963 | Chinchou | Pokemon | PAF 20 | G |  | chinchou.ts | needs_core_primitive | `deck-order` |
| 969 | Mime Jr. | Pokemon | PAF 31 | G |  | mime-jr.ts | needs_core_primitive | `attack-copy` |
| 980 | Grapploct | Pokemon | PAF 52 | G |  | grapploct.ts | needs_core_primitive | `delayed-next-turn-effect` |
| 984 | Gengar | Pokemon | PAF 57 | G |  | gengar.ts | portable | — |
| 1004 | Roselia | Pokemon | TEF 8 | H |  | roselia.ts | needs_core_primitive | `on-damaged-trigger` |
| 1005 | Roserade | Pokemon | TEF 9 | H |  | roserade.ts | needs_core_primitive | `on-damaged-trigger` |
| 1006 | Turtwig | Pokemon | TEF 10 | H |  | turtwig.ts | needs_core_primitive | `query-damage-reduction` |
| 1011 | Whimsicott | Pokemon | TEF 15 | H |  | whimsicott.ts | needs_core_primitive | `heal-target` |
| 1013 | Sawsbuck | Pokemon | TEF 17 | H | 1 | sawsbuck.ts | portable | — |
| 1025 | Magcargo | Pokemon | TEF 29 | H |  | magcargo.ts | needs_core_primitive | `switch-trigger` |
| 1030 | Incineroar ex | Pokemon | TEF 34 | H |  | incineroar-ex.ts | needs_core_primitive | `query-attack-cost` |
| 1037 | Feraligatr | Pokemon | TEF 41 | H |  | feraligatr.ts | needs_core_primitive | `damage-bonus-query` |
| 1059 | Mr. Mime | Pokemon | TEF 63 | H |  | mr-mime.ts | needs_core_primitive | `attack-copy` |
| 1072 | Ribombee | Pokemon | TEF 76 | H |  | ribombee.ts | needs_core_primitive | `prize-delta-context` |
| 1080 | Relicanth | Pokemon | TEF 84 | H | 3 | relicanth.ts | needs_core_primitive | `attack-copy` |
| 1081 | Drilbur | Pokemon | TEF 85 | H | 5 | drilbur.ts | needs_core_primitive | `bench-placement-trigger`, `search-deck-to-discard` |
| 1103 | Sableye | Pokemon | TEF 107 | H |  | sableye.ts | needs_core_primitive | `move-damage-counters` |
| 1104 | Farigiraf ex | Pokemon | TEF 108 | H |  | farigiraf-ex.ts | needs_core_primitive | `query-damage-prevention` |
| 1120 | Lickitung | Pokemon | TEF 124 | H |  | lickitung.ts | needs_core_primitive | `opponent-hand-choice` |
| 1127 | Delcatty | Pokemon | TEF 131 | H |  | delcatty.ts | needs_core_primitive | `move-energy` |
| 1129 | Pidove | Pokemon | TEF 133 | H |  | pidove.ts | needs_core_primitive | `evolve-in-play` |
| 1135 | Iron Jugulis | Pokemon | TEF 139 | H |  | iron-jugulis.ts | needs_core_primitive | `on-damaged-trigger` |
| 1150 | Perilous Jungle | Trainer | TEF 156 | H | 4 | perilous-jungle.ts | needs_core_primitive | `end-of-turn-hook` |
| 1159 | Pinsir | Pokemon | TWM 3 | H |  | pinsir.ts | needs_core_primitive | `delayed-next-turn-effect` |
| 1166 | Illumise | Pokemon | TWM 10 | H |  | illumise.ts | needs_core_primitive | `opponent-bench-bounce` |
| 1172 | Rillaboom | Pokemon | TWM 16 | H | 1 | rillaboom.ts | needs_core_primitive | `query-attack-cost` |
| 1174 | Dipplin | Pokemon | TWM 18 | H | 242 | dipplin.ts | needs_core_primitive | `extra-attack` |
| 1176 | Poltchageist | Pokemon | TWM 20 | H |  | poltchageist.ts | needs_core_primitive | `query-damage-prevention` |
| 1206 | Milotic | Pokemon | TWM 50 | H |  | milotic.ts | needs_core_primitive | `card-return-lock` |
| 1209 | Froslass | Pokemon | TWM 53 | H | 46 | froslass.ts | needs_core_primitive | `end-of-turn-hook` |
| 1210 | Glaceon | Pokemon | TWM 54 | H |  | glaceon.ts | needs_core_primitive | `delayed-next-turn-effect` |
| 1216 | Palafin | Pokemon | TWM 60 | H | 3 | palafin.ts | needs_core_primitive | `switch-trigger`, `swap-card-in-play` |
| 1217 | Palafin ex | Pokemon | TWM 61 | H | 3 | palafin-ex.ts | portable | — |
| 1235 | Clefable | Pokemon | TWM 79 | H | 2 | clefable.ts | needs_core_primitive | `attack-copy` |
| 1252 | Fezandipiti | Pokemon | TWM 96 | H |  | fezandipiti.ts | needs_core_primitive | `query-damage-prevention`, `on-damaged-trigger`, `energy-attach-trigger` |
| 1291 | Eevee | Pokemon | TWM 135 | H |  | eevee-2.ts | needs_core_primitive | `evolve-in-play` |
| 1297 | Bloodmoon Ursaluna ex | Pokemon | TWM 141 | H | 144 | bloodmoon-ursaluna-ex.ts | needs_core_primitive | `query-attack-cost` |
| 1306 | Handheld Fan | Trainer | TWM 150 | H | 41 | handy-fan.ts | needs_core_primitive | `move-energy` |
| 1315 | Ogre's Mask | Trainer | TWM 159 | H |  | **无** | twinleaf_missing | — |
| 1340 | Hypno | Pokemon | SFA 17 | H |  | hypno.ts | needs_core_primitive | `attack-restriction` |
| 1356 | Inkay | Pokemon | SFA 33 | H |  | inkay.ts | needs_core_primitive | `deck-order` |
| 1360 | Munkidori ex | Pokemon | SFA 37 | H |  | munkidori-ex.ts | needs_core_primitive | `on-ko-trigger`, `prize-delta-context` |
| 1363 | Genesect | Pokemon | SFA 40 | H | 66 | genesect.ts | needs_core_primitive | `ace-spec-lock` |
| 1373 | Eevee | Pokemon | SFA 50 | H | 1 | eevee.ts | needs_core_primitive | `search-filter-extension` |
| 1386 | Powerglass | Trainer | SFA 63 | H | 25 | power-hourglass.ts | needs_core_primitive | `end-of-turn-hook`, `move-energy` |
| 1431 | Electivire | Pokemon | SCR 47 | H |  | electivire.ts | needs_core_primitive | `attack-restriction` |
| 1442 | Slowking | Pokemon | SCR 58 | H | 246 | slowking.ts | needs_core_primitive | `attack-copy` |
| 1448 | Alcremie | Pokemon | SCR 65 | H |  | alcremie.ts | needs_core_primitive | `search-filter-extension` |
| 1472 | Garganacl ex | Pokemon | SCR 89 | G |  | garganacl-ex.ts | needs_core_primitive | `ability-suppression` |
| 1493 | Orthworm ex | Pokemon | SCR 110 | H |  | orthworm-ex.ts | needs_core_primitive | `on-damaged-trigger` |
| 1498 | Noctowl | Pokemon | SCR 115 | H | 28 | noctowl.ts | portable | — |
| 1502 | Bouffalant | Pokemon | SCR 119 | H | 29 | bouffalant.ts | needs_core_primitive | `query-damage-reduction` |
| 1515 | Briar | Trainer | SCR 132 | H | 74 | briar.ts | needs_core_primitive | `prize-delta-context` |
| 1517 | Deluxe Bomb | Trainer | SCR 134 | H | 5 | deluxe-bomb.ts | needs_core_primitive | `on-damaged-trigger` |
| 1526 | Exeggcute | Pokemon | SSP 1 | H |  | exeggcute.ts | needs_core_primitive | `evolve-in-play` |
| 1532 | Vivillon | Pokemon | SSP 7 | H |  | vivillion.ts | needs_core_primitive | `evolve-in-play` |
| 1562 | Scovillain ex | Pokemon | SSP 37 | H |  | scovillain-ex.ts | needs_core_primitive | `query-weakness-type` |
| 1567 | Milotic ex | Pokemon | SSP 42 | H | 2 | milotic-ex.ts | needs_core_primitive | `query-damage-prevention` |
| 1570 | Walrein | Pokemon | SSP 45 | H |  | walrein.ts | needs_core_primitive | `attack-restriction` |
| 1574 | Bruxish | Pokemon | SSP 49 | H |  | bruxish.ts | needs_core_primitive | `on-damaged-trigger` |
| 1579 | Cetitan | Pokemon | SSP 54 | H |  | cetitan.ts | needs_core_primitive | `query-damage-reduction` |
| 1582 | Pikachu ex | Pokemon | SSP 57 | H | 11 | pikachu-ex.ts | needs_core_primitive | `survive-at-full-hp` |
| 1594 | Miraidon | Pokemon | SSP 69 | H |  | miraidon.ts | needs_core_primitive | `query-damage-prevention` |
| 1597 | Togekiss | Pokemon | SSP 72 | H | 5 | togekiss.ts | needs_core_primitive | `on-ko-trigger`, `prize-delta-context` |
| 1599 | Azumarill | Pokemon | SSP 74 | H |  | azulmarill.ts | needs_core_primitive | `query-attack-cost` |
| 1609 | Espurr | Pokemon | SSP 84 | H |  | espurr.ts | portable | — |
| 1632 | Gastrodon | Pokemon | SSP 107 | H |  | gastrodon.ts | needs_core_primitive | `ability-suppression` |
| 1660 | Dialga | Pokemon | SSP 135 | H |  | dialga.ts | needs_core_primitive | `deck-order` |
| 1668 | Eevee | Pokemon | SSP 143 | H | 8 | eevee.ts | needs_core_primitive | `evolve-in-play` |
| 1672 | Slaking ex | Pokemon | SSP 147 | H |  | slaking-ex.ts | needs_core_primitive | `attack-restriction` |
| 1681 | Oranguru | Pokemon | SSP 156 | H |  | oranguru.ts | needs_core_primitive | `query-weakness-type` |
| 1687 | Amulet of Hope | Trainer | SSP 162 | H |  | amulet-of-hope.ts | portable | — |
| 1694 | Counter Gain | Trainer | SSP 169 | H | 6 | counter-gain.ts | needs_core_primitive | `query-attack-cost` |
| 1713 | Technical Machine: Fluorite | Trainer | SSP 188 | H |  | **无** | twinleaf_missing | — |
| 1715 | Tyme | Trainer | SSP 190 | H |  | tyme.ts | needs_core_primitive | `opponent-guess` |
| 1727 | Seaking | Pokemon | PRE 21 | H | 65 | seaking.ts | needs_core_primitive | `extra-attack` |
| 1736 | Sylveon | Pokemon | PRE 40 | H | 1 | sylveon.ts | needs_core_primitive | `query-damage-prevention` |
| 1749 | Bronzong | Pokemon | PRE 67 | H |  | bronzong.ts | needs_core_primitive | `query-damage-reduction` |
| 1751 | Eevee ex | Pokemon | PRE 75 | H | 11 | eevee-ex.ts | needs_core_primitive | `evolve-in-play` |
| 1753 | Hoothoot | Pokemon | PRE 77 | H | 1 | hoothoot.ts | needs_core_primitive | `ability-suppression` |
| 1754 | Miltank | Pokemon | PRE 81 | H |  | miltank.ts | needs_core_primitive | `attack-history` |
| 1760 | Furfrou | Pokemon | PRE 88 | H |  | furfrou.ts | needs_core_primitive | `query-damage-reduction` |
| 1764 | Amarys | Trainer | PRE 93 | H |  | amarys.ts | needs_core_primitive | `end-of-turn-hook` |
| 1773 | Metapod | Pokemon | JTG 2 | I |  | metapod.ts | needs_core_primitive | `query-damage-prevention` |
| 1779 | Maractus | Pokemon | JTG 8 | I | 8 | maractus.ts | needs_core_primitive | `on-damaged-trigger`, `on-ko-trigger` |
| 1792 | Magmortar | Pokemon | JTG 21 | I |  | magmortar.ts | needs_core_primitive | `end-of-turn-hook` |
| 1838 | Lillie's Ribombee | Pokemon | JTG 67 | I |  | lillies-ribombee.ts | needs_core_primitive | `opponent-hand-choice` |
| 1856 | Lycanroc | Pokemon | JTG 85 | I |  | lycanroc.ts | portable | — |
| 1863 | Weezing | Pokemon | JTG 92 | I |  | weezing.ts | needs_core_primitive | `damage-bonus-query` |
| 1866 | Tyranitar | Pokemon | JTG 95 | I |  | tyranitar.ts | portable | — |
| 1870 | Pangoro | Pokemon | JTG 99 | I |  | pangoro.ts | needs_core_primitive | `attack-restriction` |
| 1878 | Magearna | Pokemon | JTG 107 | I | 1 | magearna.ts | needs_core_primitive | `energy-attach-trigger` |
| 1888 | Hop's Snorlax | Pokemon | JTG 117 | I | 11 | hops-snorlax.ts | needs_core_primitive | `damage-bonus-query` |
| 1899 | Noivern | Pokemon | JTG 128 | I |  | noivern.ts | needs_core_primitive | `query-attack-cost` |
| 1941 | Team Rocket's Blipbug | Pokemon | DRI 15 | I | 2 | **无** | twinleaf_missing | `look-at-prizes` |
| 1958 | Ethan's Quilava | Pokemon | DRI 33 | I | 76 | ethans-quilava.ts | portable | — |
| 1959 | Ethan's Typhlosion | Pokemon | DRI 34 | I | 59 | ethans-typhlosion.ts | needs_core_primitive | `damage-bonus-query` |
| 1973 | Misty's Magikarp | Pokemon | DRI 48 | I | 8 | mistys-magikarp.ts | needs_core_primitive | `query-damage-prevention` |
| 1980 | Huntail | Pokemon | DRI 55 | I |  | huntail.ts | needs_core_primitive | `on-ko-trigger`, `move-energy` |
| 1999 | Team Rocket's Ampharos | Pokemon | DRI 74 | I |  | team-rockets-ampharos.ts | needs_core_primitive | `opponent-trigger` |
| 2011 | Steven's Carbink | Pokemon | DRI 86 | I |  | stevens-carbink.ts | needs_core_primitive | `query-damage-reduction` |
| 2012 | Team Rocket's Mimikyu | Pokemon | DRI 87 | I | 33 | team-rockets-mimikyu.ts | needs_core_primitive | `attack-copy` |
| 2013 | Team Rocket's Dottler | Pokemon | DRI 88 | I | 2 | **无** | twinleaf_missing | `deck-order` |
| 2018 | Ethan's Sudowoodo | Pokemon | DRI 93 | I | 3 | ethans-sudowoodo.ts | needs_core_primitive | `attack-copy` |
| 2033 | Mudsdale | Pokemon | DRI 108 | I |  | mudsdale.ts | needs_core_primitive | `query-damage-reduction` |
| 2048 | Team Rocket's Grimer | Pokemon | DRI 123 | I |  | **无** | twinleaf_missing | `delayed-next-turn-effect` |
| 2050 | Team Rocket's Koffing | Pokemon | DRI 125 | I |  | team-rockets-koffing.ts | needs_core_primitive | `on-damaged-trigger` |
| 2071 | Zamazenta | Pokemon | DRI 146 | I |  | zamazenta.ts | needs_core_primitive | `on-damaged-trigger` |
| 2075 | Team Rocket's Persian ex | Pokemon | DRI 150 | I |  | team-rockets-persian-ex.ts | needs_core_primitive | `attack-copy`, `deck-order` |
| 2084 | Arven's Greedent | Pokemon | DRI 159 | I |  | arvens-greedent.ts | portable | — |
| 2114 | Maractus | Pokemon | BLK 8 | I |  | maractus.ts | needs_core_primitive | `damage-bonus-query` |
| 2115 | Karrablast | Pokemon | BLK 9 | I |  | karrablast.ts | needs_core_primitive | `evolve-in-play` |
| 2129 | Carracosta | Pokemon | BLK 23 | I |  | carracosta.ts | needs_core_primitive | `query-damage-prevention` |
| 2158 | Crustle | Pokemon | BLK 52 | I |  | crustle.ts | needs_core_primitive | `survive-at-full-hp` |
| 2169 | Klinklang | Pokemon | BLK 63 | I |  | klinklang.ts | needs_core_primitive | `query-damage-reduction` |
| 2177 | Pidove | Pokemon | BLK 71 | I |  | pidove.ts | portable | — |
| 2197 | Shelmet | Pokemon | WHT 8 | I |  | shelmet.ts | needs_core_primitive | `evolve-in-play` |
| 2231 | Gothorita | Pokemon | WHT 42 | I |  | gothorita.ts | needs_core_primitive | `deck-order` |
| 2235 | Roggenrola | Pokemon | WHT 46 | I |  | roggenrola.ts | needs_core_primitive | `query-damage-prevention` |
| 2251 | Zoroark | Pokemon | WHT 62 | I | 1 | zoroark.ts | needs_core_primitive | `attack-copy` |
| 2253 | Mandibuzz | Pokemon | WHT 64 | I |  | mandibuzz.ts | needs_core_primitive | `opponent-hand-choice` |
| 2256 | Hydreigon ex | Pokemon | WHT 67 | I |  | hydreigon-ex.ts | needs_core_primitive | `on-ko-trigger`, `prize-delta-context` |
| 2262 | Watchog | Pokemon | WHT 73 | I |  | watchog.ts | needs_core_primitive | `attack-damage-override` |
| 2335 | Glaceon | Pokemon | PR-SV 171 | H |  | glaceon.ts | needs_core_primitive | `delayed-next-turn-effect` |
| 2337 | Eevee | Pokemon | PR-SV 173 | H |  | eevee-2.ts | needs_core_primitive | `evolve-in-play` |
| 2338 | Eevee ex | Pokemon | PR-SV 174 | H |  | eevee-ex.ts | needs_core_primitive | `evolve-in-play` |
| 2339 | Bloodmoon Ursaluna ex | Pokemon | PR-SV 177 | H |  | bloodmoon-ursaluna-ex.ts | needs_core_primitive | `query-attack-cost` |
| 2345 | Lillie's Ribombee | Pokemon | PR-SV 183 | I |  | lillies-ribombee.ts | needs_core_primitive | `opponent-hand-choice` |
| 2346 | Hop's Snorlax | Pokemon | PR-SV 184 | I |  | hops-snorlax.ts | needs_core_primitive | `damage-bonus-query` |
| 2347 | Yanma | Pokemon | PR-SV 185 | H |  | yanma.ts | portable | — |
| 2485 | Forest of Vitality | Trainer | MEG 117 | I | 471 | forest-of-vitality.ts | needs_core_primitive | `evolve-in-play` |
| 2494 | Risky Ruins | Trainer | MEG 127 | I | 419 | risky-ruins.ts | needs_core_primitive | `bench-placement-trigger` |
| 2582 | Battle Cage | Trainer | PFL 85 | I | 466 | battle-colosseum.ts | needs_core_primitive | `counter-placement-prevention` |
| 2585 | Dizzying Valley | Trainer | PFL 88 | I |  | **无** | twinleaf_missing | — |
| 2707 | Anthea & Concordia | Trainer | ASC 182 | I |  | anthea-and-concordia.ts | needs_core_primitive | `prize-delta-context` |
| 2710 | Nighttime Mine | Trainer | ASC 197 | I | 36 | night-mine.ts | needs_core_primitive | `query-attack-cost` |
| 2785 | Core Memory | Trainer | POR 70 | J | 4 | core-memory.ts | portable | — |
| 2879 | Transformation Tome | Trainer | CHR 83 | J | 12 | transformation-tome.ts | needs_core_primitive | `play-two-at-once` |
| 2956 | Backtrack Badge | Trainer | PBL 74 | J | 8 | backtrack-badge.ts | needs_core_primitive | `coin-flip-control` |
| 3055 | Aarune | Trainer | DLR 89 | J | 86 | aarune.ts | text_missing | `search-filter-extension` |
| 3056 | Adventure Lantern | Trainer | DLR 90 | J | 113 | adventuring-lantern.ts | text_missing | `search-filter-extension` |
| 3057 | Custom Vest | Trainer | DLR 91 | J | 7 | custom-vest.ts | text_missing | `query-damage-reduction` |
| 3058 | Grisham | Trainer | DLR 93 | J | 6 | grisham.ts | text_missing | `heal-target` |
| 3059 | Legendary Pyroduct | Trainer | DLR 94 | J | 456 | legendary-lava-lake-left.ts | text_missing | `ability-suppression` |
| 3060 | Legendary Summit | Trainer | DLR 96 | J | 30 | legendary-summit-left.ts | text_missing | — |
| 3061 | Legendary Trench | Trainer | DLR 98 | J | 48 | legendary-ocean-trench-left.ts | text_missing | `heal-target` |
| 3062 | Mega Rayquaza Cap | Trainer | DLR 100 | J | 1 | mega-rayquaza-cap.ts | text_missing | — |
| 3063 | Tasty Rice Ball | Trainer | DLR 101 | J | 176 | tasty-rice-ball.ts | text_missing | `heal-target` |
| 3064 | Tate & Liza's Training | Trainer | DLR 102 | J |  | tate-and-lizas-training.ts | text_missing | `trainer-return-to-hand` |
| 3065 | Zinnia's Trust | Trainer | DLR 103 | J | 30 | zinnias-trust.ts | text_missing | `move-energy` |
