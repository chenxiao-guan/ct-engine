/**
 * tools/diff_twinleaf/card_oracle.ts
 *
 * Per-card semantic oracle diff comparing `ct-engine` (Rust) against
 * `twinleafgg/ptcg-server` (TypeScript) across all matched Scarlet & Violet
 * and Mega Evolution cards (Trainers & Pokémon Attacks).
 *
 * Usage:
 *   NODE_PATH=tools/diff_twinleaf/node_modules tools/diff_twinleaf/node_modules/.bin/tsx \
 *     tools/diff_twinleaf/card_oracle.ts [--limit=N] [--filter=trainers|attacks|all] [--verbose]
 */

import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import readline from 'node:readline';

import { Store } from '../../.cache/twinleafgg/ptcg-server/src/game/store/store';
import { State, GamePhase } from '../../.cache/twinleafgg/ptcg-server/src/game/store/state/state';
import { Player } from '../../.cache/twinleafgg/ptcg-server/src/game/store/state/player';
import { PokemonCardList } from '../../.cache/twinleafgg/ptcg-server/src/game/store/state/pokemon-card-list';
import { CardList } from '../../.cache/twinleafgg/ptcg-server/src/game/store/state/card-list';
import { StoreHandler } from '../../.cache/twinleafgg/ptcg-server/src/game/store/store-handler';
import { BotArbiter, BotFlipMode, BotShuffleMode } from '../../.cache/twinleafgg/ptcg-server/src/game/bots/bot-arbiter';
import { ResolvePromptAction } from '../../.cache/twinleafgg/ptcg-server/src/game/store/actions/resolve-prompt-action';
import { AttackAction } from '../../.cache/twinleafgg/ptcg-server/src/game/store/actions/game-actions';
import { PlayCardAction, PlayerType, SlotType } from '../../.cache/twinleafgg/ptcg-server/src/game/store/actions/play-card-action';
import { ChoosePrizePrompt } from '../../.cache/twinleafgg/ptcg-server/src/game/store/prompts/choose-prize-prompt';
import { ChoosePokemonPrompt } from '../../.cache/twinleafgg/ptcg-server/src/game/store/prompts/choose-pokemon-prompt';
import { ChooseCardsPrompt } from '../../.cache/twinleafgg/ptcg-server/src/game/store/prompts/choose-cards-prompt';
import { AttachEnergyPrompt } from '../../.cache/twinleafgg/ptcg-server/src/game/store/prompts/attach-energy-prompt';
import { ChooseEnergyPrompt } from '../../.cache/twinleafgg/ptcg-server/src/game/store/prompts/choose-energy-prompt';
import { SelectPrompt } from '../../.cache/twinleafgg/ptcg-server/src/game/store/prompts/select-prompt';
import { SelectOptionPrompt } from '../../.cache/twinleafgg/ptcg-server/src/game/store/prompts/select-option-prompt';
import { OrderCardsPrompt } from '../../.cache/twinleafgg/ptcg-server/src/game/store/prompts/order-cards-prompt';
import { PutDamagePrompt } from '../../.cache/twinleafgg/ptcg-server/src/game/store/prompts/put-damage-prompt';
import { DiscardEnergyPrompt } from '../../.cache/twinleafgg/ptcg-server/src/game/store/prompts/discard-energy-prompt';
import { AlertPrompt } from '../../.cache/twinleafgg/ptcg-server/src/game/store/prompts/alert-prompt';
import { ShowCardsPrompt } from '../../.cache/twinleafgg/ptcg-server/src/game/store/prompts/show-cards-prompt';
import { ConfirmPrompt } from '../../.cache/twinleafgg/ptcg-server/src/game/store/prompts/confirm-prompt';
import { ConfirmCardsPrompt } from '../../.cache/twinleafgg/ptcg-server/src/game/store/prompts/confirm-cards-prompt';
import { WaitPrompt } from '../../.cache/twinleafgg/ptcg-server/src/game/store/prompts/wait-prompt';
import { CoinFlipPrompt } from '../../.cache/twinleafgg/ptcg-server/src/game/store/prompts/coin-flip-prompt';
import { SuperType, TrainerType, CardType, SpecialCondition } from '../../.cache/twinleafgg/ptcg-server/src/game/store/card/card-types';
import { Card } from '../../.cache/twinleafgg/ptcg-server/src/game/store/card/card';
import { PokemonCard } from '../../.cache/twinleafgg/ptcg-server/src/game/store/card/pokemon-card';
import { TrainerCard } from '../../.cache/twinleafgg/ptcg-server/src/game/store/card/trainer-card';
import { CheckHpEffect } from '../../.cache/twinleafgg/ptcg-server/src/game/store/effects/check-effects';
import { CardManager } from '../../.cache/twinleafgg/ptcg-server/src/game/cards/card-manager';

interface CtPlayerSnap {
  active_card_id: number | null;
  active_damage: number;
  active_hp: number;
  active_conditions: number;
  active_energies: number;
  active_tools: number;
  bench_count: number;
  bench_damages: number[];
  hand_len: number;
  deck_len: number;
  discard_len: number;
  playing_trainer: boolean;
  prizes_left: number;
}

interface CtStateSnap {
  ok: boolean;
  err: string | null;
  finished: boolean;
  turn: number;
  active_player: number;
  winner: number | null;
  pending: string | null;
  stadium_id: number | null;
  drained_steps: number;
  p0: CtPlayerSnap;
  p1: CtPlayerSnap;
}

interface CtCardInfo {
  id: number | null;
  name: string | null;
  kind: string | null;
  trainer_kind: string | null;
  stage: string | null;
  hp: number;
  script: number;
  has_active_ability: boolean;
  is_fossil: boolean;
  attacks: { name: string; damage: number; cost_len: number }[];
}

class CtDriver {
  private proc: ReturnType<typeof spawn>;
  private rl: readline.Interface;
  private queue: ((line: string) => void)[] = [];

  constructor(binPath: string) {
    this.proc = spawn(binPath, [], { stdio: ['pipe', 'pipe', 'inherit'] });
    this.rl = readline.createInterface({ input: this.proc.stdout! });
    this.rl.on('line', (line) => {
      const cb = this.queue.shift();
      if (cb) cb(line);
    });
  }

  send(obj: any): Promise<any> {
    return new Promise((resolve) => {
      this.queue.push((line) => resolve(JSON.parse(line)));
      this.proc.stdin!.write(JSON.stringify(obj) + '\n');
    });
  }

  close() {
    this.proc.stdin!.write('{"cmd":"quit"}\n');
    this.proc.stdin!.end();
  }
}

class OracleStoreHandler implements StoreHandler {
  private arbiter = new BotArbiter({
    flipMode: BotFlipMode.ALL_HEADS,
    shuffleMode: BotShuffleMode.NO_SHUFFLE,
  });
  private store!: Store;
  public sawCoinFlip = false;
  public sawInteractivePrompt = false;
  public promptDepth = 0;

  setStore(store: Store) {
    this.store = store;
  }

  onStateChange(state: State) {
    if (this.promptDepth > 24) return;
    const pending = state.prompts.filter((p) => p.result === undefined);
    for (const prompt of pending) {
      this.promptDepth++;
      if (prompt instanceof CoinFlipPrompt) {
        this.sawCoinFlip = true;
      }
      const arbiterRes = this.arbiter.resolvePrompt(state, prompt);
      if (arbiterRes) {
        this.store.dispatch(new ResolvePromptAction(prompt.id, arbiterRes.result, arbiterRes.log));
        continue;
      }
      if (
        prompt instanceof AlertPrompt ||
        prompt instanceof ShowCardsPrompt ||
        prompt instanceof ConfirmPrompt ||
        prompt instanceof ConfirmCardsPrompt ||
        prompt instanceof WaitPrompt
      ) {
        this.store.dispatch(new ResolvePromptAction(prompt.id, true));
      } else if (prompt instanceof ChoosePrizePrompt) {
        const count = prompt.options.count || 1;
        const picked = Array.from({ length: count }, (_, i) => i);
        this.store.dispatch(new ResolvePromptAction(prompt.id, prompt.decode(picked, state)));
      } else if (prompt instanceof ChoosePokemonPrompt) {
        this.sawInteractivePrompt = true;
        const player = state.players.find((p) => p.id === prompt.playerId)!;
        const opp = state.players.find((p) => p.id !== prompt.playerId)!;
        const targets: { player: PlayerType; slot: SlotType; index: number }[] = [];
        const addFrom = (tp: Player, pt: PlayerType) => {
          if (prompt.slots.includes(SlotType.ACTIVE) && tp.active.cards.length > 0) {
            targets.push({ player: pt, slot: SlotType.ACTIVE, index: 0 });
          }
          if (prompt.slots.includes(SlotType.BENCH)) {
            tp.bench.forEach((b, idx) => {
              if (b.cards.length > 0) targets.push({ player: pt, slot: SlotType.BENCH, index: idx });
            });
          }
        };
        if (prompt.playerType === PlayerType.BOTTOM_PLAYER || prompt.playerType === PlayerType.ANY) {
          addFrom(player, PlayerType.BOTTOM_PLAYER);
        }
        if (prompt.playerType === PlayerType.TOP_PLAYER || prompt.playerType === PlayerType.ANY) {
          addFrom(opp, PlayerType.TOP_PLAYER);
        }
        const need = Math.max(prompt.options.min ?? 1, 1);
        const picked = targets.slice(0, need);
        this.store.dispatch(new ResolvePromptAction(prompt.id, prompt.decode(picked, state)));
      } else if (prompt instanceof ChooseCardsPrompt) {
        this.sawInteractivePrompt = true;
        const blocked = new Set(prompt.options.blocked || []);
        const valid: number[] = [];
        prompt.cards.cards.forEach((c, idx) => {
          if (blocked.has(idx)) return;
          if (prompt.filter) {
            for (const [k, v] of Object.entries(prompt.filter)) {
              if (v !== undefined && (c as any)[k] !== v) return;
            }
          }
          valid.push(idx);
        });
        const max = prompt.options.max ?? prompt.options.min ?? 1;
        const picked = valid.slice(0, max);
        this.store.dispatch(new ResolvePromptAction(prompt.id, prompt.decode(picked, state)));
      } else if (prompt instanceof ChooseEnergyPrompt) {
        this.sawInteractivePrompt = true;
        this.store.dispatch(new ResolvePromptAction(prompt.id, prompt.energy.slice(0, prompt.cost.length)));
      } else if (prompt instanceof AttachEnergyPrompt) {
        this.sawInteractivePrompt = true;
        this.store.dispatch(new ResolvePromptAction(prompt.id, []));
      } else if (prompt instanceof DiscardEnergyPrompt) {
        this.sawInteractivePrompt = true;
        this.store.dispatch(new ResolvePromptAction(prompt.id, []));
      } else if (prompt instanceof PutDamagePrompt) {
        this.sawInteractivePrompt = true;
        this.store.dispatch(new ResolvePromptAction(prompt.id, []));
      } else if (prompt instanceof SelectPrompt || prompt instanceof SelectOptionPrompt) {
        this.sawInteractivePrompt = true;
        this.store.dispatch(new ResolvePromptAction(prompt.id, 0));
      } else if (prompt instanceof OrderCardsPrompt) {
        this.sawInteractivePrompt = true;
        const order = prompt.cards.cards.map((_, i) => i);
        this.store.dispatch(new ResolvePromptAction(prompt.id, order));
      } else {
        this.sawInteractivePrompt = true;
        this.store.dispatch(new ResolvePromptAction(prompt.id, null));
      }
    }
  }
}

function cloneCard(proto: Card): Card {
  return Object.assign(Object.create(Object.getPrototypeOf(proto)), proto);
}

function tlConditionsBitmask(slot: PokemonCardList): number {
  let mask = 0;
  for (const c of slot.specialConditions) {
    if (c === SpecialCondition.POISONED) mask |= 1 << 0;
    else if (c === SpecialCondition.BURNED) mask |= 1 << 1;
    else if (c === SpecialCondition.ASLEEP) mask |= 1 << 2;
    else if (c === SpecialCondition.PARALYZED) mask |= 1 << 3;
    else if (c === SpecialCondition.CONFUSED) mask |= 1 << 4;
  }
  return mask;
}

function tlSnap(store: Store, state: State) {
  const snapP = (p: Player) => {
    let activeHp = 0;
    if (p.active.cards.length > 0) {
      const checkHp = new CheckHpEffect(p, p.active);
      store.reduceEffect(state, checkHp);
      activeHp = checkHp.hp;
    }
    const benchDamages: number[] = [];
    for (const b of p.bench) {
      if (b.cards.length > 0) benchDamages.push(b.damage);
    }
    const activeEnergies = p.active.cards.filter((c) => c.superType === SuperType.ENERGY).length;
    return {
      active_damage: p.active.damage,
      active_hp: activeHp,
      active_conditions: tlConditionsBitmask(p.active),
      active_energies: activeEnergies,
      active_tools: p.active.tools.length,
      bench_count: p.bench.filter((b) => b.cards.length > 0).length,
      bench_damages: benchDamages,
      hand_len: p.hand.cards.length,
      deck_len: p.deck.cards.length,
      discard_len: p.discard.cards.length,
      supporter_len: p.supporter.cards.length,
      prizes_left: p.prizes.filter((pr) => pr.cards.length > 0).length,
    };
  };
  return {
    p0: snapP(state.players[0]),
    p1: snapP(state.players[1]),
    has_stadium: state.players.some((p) => p.stadium.cards.length > 0),
  };
}

function loadStandardSets(): Card[] {
  const setsRoot = path.resolve(__dirname, '../../.cache/twinleafgg/ptcg-server/src/sets');
  const eras = ['10-scarlet-and-violet', '11-mega-evolution'];
  const allCards: Card[] = [];
  const cm = CardManager.getInstance();

  for (const era of eras) {
    const eraDir = path.join(setsRoot, era);
    if (!fs.existsSync(eraDir)) continue;
    for (const entry of fs.readdirSync(eraDir)) {
      const idxPath = path.join(eraDir, entry, 'index.ts');
      if (!fs.existsSync(idxPath)) continue;
      try {
        const mod = require(idxPath);
        for (const val of Object.values(mod)) {
          if (Array.isArray(val) && val.length > 0 && val[0] instanceof Card) {
            cm.defineSet(val as Card[]);
            allCards.push(...(val as Card[]));
          }
        }
      } catch {
        // ignore sets that fail to load
      }
    }
  }
  return allCards;
}

const ENERGY_MAP: Record<number, { tlName: string; set: string; num: string }> = {
  [CardType.GRASS]: { tlName: 'Grass Energy', set: 'SVE', num: '1' },
  [CardType.FIRE]: { tlName: 'Fire Energy', set: 'SVE', num: '2' },
  [CardType.WATER]: { tlName: 'Water Energy', set: 'SVE', num: '3' },
  [CardType.LIGHTNING]: { tlName: 'Lightning Energy', set: 'SVE', num: '4' },
  [CardType.PSYCHIC]: { tlName: 'Psychic Energy', set: 'SVE', num: '5' },
  [CardType.FIGHTING]: { tlName: 'Fighting Energy', set: 'SVE', num: '6' },
  [CardType.DARK]: { tlName: 'Darkness Energy', set: 'SVE', num: '7' },
  [CardType.METAL]: { tlName: 'Metal Energy', set: 'SVE', num: '8' },
  [CardType.COLORLESS]: { tlName: 'Fire Energy', set: 'SVE', num: '2' },
};

async function main() {
  const args = process.argv.slice(2);
  let limit = Infinity;
  let filter: 'all' | 'trainers' | 'attacks' = 'all';
  let verbose = false;
  let checkMode = false;
  let updateBaseline = false;
  for (const a of args) {
    if (a.startsWith('--limit=')) limit = parseInt(a.slice(8), 10);
    else if (a.startsWith('--filter=')) filter = a.slice(9) as any;
    else if (a === '--verbose') verbose = true;
    else if (a === '--check') checkMode = true;
    else if (a === '--update-baseline') updateBaseline = true;
  }
  const engineVersion = fs.readFileSync(path.resolve(__dirname, '../../VERSION'), 'utf8').trim();

  // Deterministic Math.random: a few twinleaf card implementations call it
  // directly instead of going through the arbiter, which made the baseline
  // flap run to run. Seeding it keeps `--check` reproducible.
  let lcg = 0x9e3779b9;
  Math.random = () => {
    lcg = (Math.imul(lcg, 1664525) + 1013904223) >>> 0;
    return lcg / 0x100000000;
  };

  const binPath = path.resolve(__dirname, '../../target/release/examples/diff_driver');
  const ct = new CtDriver(binPath);

  const tlCards = loadStandardSets();
  console.log(`Loaded ${tlCards.length} twinleafgg SV + Mega Evolution cards.`);

  // Find helper cards in twinleafgg & ct-engine
  const findTl = (set: string, num: string) =>
    tlCards.find((c) => c.set === set && (c.setNumber === num || c.setNumber.replace(/^0+/, '') === num.replace(/^0+/, '')));

  const tlEnergies: Record<number, { card: Card; ctId: number }> = {};
  for (const [k, spec] of Object.entries(ENERGY_MAP)) {
    const card = findTl(spec.set, spec.num);
    const res = await ct.send({ cmd: 'lookup', set: spec.set, num: spec.num });
    if (card && res.id != null) {
      tlEnergies[Number(k)] = { card, ctId: res.id };
    }
  }
  const fireE = tlEnergies[CardType.FIRE];
  const waterE = tlEnergies[CardType.WATER];
  const grassE = tlEnergies[CardType.GRASS];
  const psychicE = tlEnergies[CardType.PSYCHIC];

  // Standardized neutral filler Pokémon
  const charmanderTl = findTl('OBF', '26')!;
  const charmanderCt = (await ct.send({ cmd: 'lookup', set: 'OBF', num: '26' })).id;
  const pidgeyTl = findTl('OBF', '162')!;
  const pidgeyCt = (await ct.send({ cmd: 'lookup', set: 'OBF', num: '162' })).id;
  const dreepyTl = findTl('TWM', '128')!;
  const dreepyCt = (await ct.send({ cmd: 'lookup', set: 'TWM', num: '128' })).id;
  // High-HP neutral defender: Snorlax MEW 143 (150 HP Colorless) or Kangaskhan ex MEW 115 (230 HP Colorless)
  const defenderTl = findTl('MEW', '115') || findTl('MEW', '143') || dreepyTl;
  const defenderCt = (await ct.send({ cmd: 'lookup', set: defenderTl.set, num: defenderTl.setNumber })).id;
  const switchTl = findTl('SVI', '194')!;
  const switchCt = (await ct.send({ cmd: 'lookup', set: 'SVI', num: '194' })).id;

  // Extra board targets so deck searches have a Stage 1 / Stage 2 / ex / Tool /
  // Special Energy to look for (Cyrano & friends were invisible without them).
  const extraTargets: { tl: Card; ctId: number }[] = [];
  for (const [set, num] of [
    ['PAF', '8'], // Charmeleon (Stage 1)
    ['OBF', '125'], // Charizard ex (Stage 2 ex)
    ['OBF', '164'], // Pidgeot ex (Stage 2 ex)
    ['SVI', '169'], // Defiance Band (Tool)
    ['PAL', '190'], // Jet Energy (Special Energy)
  ] as [string, string][]) {
    const tl = findTl(set, num);
    const res = tl ? await ct.send({ cmd: 'lookup', set, num }) : { id: null };
    if (tl && res.id != null) extraTargets.push({ tl, ctId: res.id });
  }

  console.log(
    `Defender dummy: ${defenderTl.name} (${defenderTl.set} ${defenderTl.setNumber}, ctId=${defenderCt})`
  );

  // Deduplicate by ct-engine CardDefId
  const seenCtIds = new Set<number>();
  const matched: { tl: Card; info: CtCardInfo }[] = [];
  for (const c of tlCards) {
    let info: CtCardInfo = await ct.send({ cmd: 'card_info', set: c.set, num: c.setNumber });
    if (info.id == null) {
      const stripped = c.setNumber.replace(/^0+/, '');
      if (stripped !== c.setNumber) {
        info = await ct.send({ cmd: 'card_info', set: c.set, num: stripped });
      }
    }
    if (info.id == null) {
      const padded = c.setNumber.padStart(3, '0');
      if (padded !== c.setNumber) {
        info = await ct.send({ cmd: 'card_info', set: c.set, num: padded });
      }
    }
    if (info.id != null && !seenCtIds.has(info.id)) {
      seenCtIds.add(info.id);
      matched.push({ tl: c, info });
    }
  }
  console.log(`Matched ${matched.length} unique functional Standard cards between twinleafgg and ct-engine.`);

  interface DiffRecord {
    category: 'trainer' | 'attack';
    ctId: number;
    card: string;
    set: string;
    num: string;
    detail: string;
    diffs: string[];
  }

  let tested = 0;
  let passed = 0;
  let skippedCoin = 0;
  let skippedInteractive = 0;
  let skippedUnplayable = 0;
  const mismatches: DiffRecord[] = [];
  // "ct-engine resolved what twinleaf asked about" — invisible to state comparison.
  let interactionShape = 0;
  const interactionCases: {
    ctId: number;
    card: string;
    set: string;
    num: string;
    detail: string;
    direction: string;
  }[] = [];

  const buildTlBoard = (opts: {
    p0Active: Card;
    p0ActiveEnergies: Card[];
    p0ActiveDamage: number;
    p0Bench: Card[];
    p0Hand: Card[];
    p0Discard: Card[];
    p0Deck: Card[];
    p1Active: Card;
    p1ActiveEnergies: Card[];
    p1ActiveDamage: number;
    p1Bench: Card[];
  }) => {
    const handler = new OracleStoreHandler();
    const store = new Store(handler);
    handler.setStore(store);

    const state = new State();
    state.phase = GamePhase.PLAYER_TURN;
    state.turn = 2;
    state.activePlayer = 0;

    const mkSlot = (card: Card, energies: Card[], damage: number) => {
      const sl = new PokemonCardList();
      sl.cards = [cloneCard(card), ...energies.map(cloneCard)];
      sl.damage = damage;
      sl.pokemonPlayedTurn = 0;
      return sl;
    };

    const p0 = new Player();
    p0.id = 0;
    p0.name = 'P0';
    p0.active = mkSlot(opts.p0Active, opts.p0ActiveEnergies, opts.p0ActiveDamage);
    p0.bench = Array.from({ length: 5 }, (_, i) =>
      i < opts.p0Bench.length ? mkSlot(opts.p0Bench[i], [], 10) : new PokemonCardList()
    );
    p0.hand.cards = opts.p0Hand.map(cloneCard);
    p0.discard.cards = opts.p0Discard.map(cloneCard);
    p0.prizes = Array.from({ length: 6 }, () => {
      const cl = new CardList();
      cl.isSecret = true;
      cl.cards = [cloneCard(fireE.card)];
      return cl;
    });
    const p0DeckFull = [...opts.p0Deck];
    while (p0DeckFull.length < 30) p0DeckFull.push(fireE.card);
    p0.deck.cards = p0DeckFull.map(cloneCard);

    const p1 = new Player();
    p1.id = 1;
    p1.name = 'P1';
    p1.active = mkSlot(opts.p1Active, opts.p1ActiveEnergies, opts.p1ActiveDamage);
    p1.bench = Array.from({ length: 5 }, (_, i) =>
      i < opts.p1Bench.length ? mkSlot(opts.p1Bench[i], [], 10) : new PokemonCardList()
    );
    p1.hand.cards = [cloneCard(fireE.card), cloneCard(waterE.card), cloneCard(grassE.card)];
    p1.prizes = Array.from({ length: 6 }, () => {
      const cl = new CardList();
      cl.isSecret = true;
      cl.cards = [cloneCard(fireE.card)];
      return cl;
    });
    p1.deck.cards = Array.from({ length: 30 }, () => cloneCard(fireE.card));

    state.players = [p0, p1];
    store.state = state;
    return { store, state, handler };
  };

  for (const { tl, info } of matched) {
    if (tested >= limit) break;

    // ── 1. TRAINERS ──────────────────────────────────────────────────────────
    if (
      (filter === 'all' || filter === 'trainers') &&
      tl instanceof TrainerCard &&
      info.kind === 'Trainer' &&
      !info.is_fossil &&
      info.script !== 0
    ) {
      tested++;
      const p0HandTl = [tl, fireE.card, waterE.card, charmanderTl, switchTl];
      const p0HandCt = [info.id!, fireE.ctId, waterE.ctId, charmanderCt, switchCt];
      const p0DiscardTl = [fireE.card, charmanderTl];
      const p0DiscardCt = [fireE.ctId, charmanderCt];
      const p0DeckTl = [
        charmanderTl,
        fireE.card,
        waterE.card,
        psychicE.card,
        grassE.card,
        switchTl,
        fireE.card,
        fireE.card,
        ...extraTargets.map((t) => t.tl),
      ];
      const p0DeckCt = [
        charmanderCt,
        fireE.ctId,
        waterE.ctId,
        psychicE.ctId,
        grassE.ctId,
        switchCt,
        fireE.ctId,
        fireE.ctId,
        ...extraTargets.map((t) => t.ctId),
      ];

      const { store, state, handler } = buildTlBoard({
        p0Active: charmanderTl,
        p0ActiveEnergies: [fireE.card],
        p0ActiveDamage: 30,
        p0Bench: [pidgeyTl],
        p0Hand: p0HandTl,
        p0Discard: p0DiscardTl,
        p0Deck: p0DeckTl,
        p1Active: defenderTl,
        p1ActiveEnergies: [psychicE.card],
        p1ActiveDamage: 20,
        p1Bench: [dreepyTl],
      });

      const isTool = tl.trainerType === TrainerType.TOOL;
      const target = isTool
        ? { player: PlayerType.BOTTOM_PLAYER, slot: SlotType.ACTIVE, index: 0 }
        : { player: PlayerType.BOTTOM_PLAYER, slot: SlotType.BOARD, index: 0 };

      let tlErr: string | null = null;
      try {
        store.dispatch(new PlayCardAction(0, 0, target));
      } catch (e: any) {
        tlErr = String(e?.message || e);
      }

      const ctSetup: CtStateSnap = await ct.send({
        cmd: 'setup_board',
        turn: 2,
        active_player: 0,
        p0: {
          active: { card: charmanderCt, energies: [fireE.ctId], damage: 30 },
          bench: [{ card: pidgeyCt, damage: 10 }],
          hand: p0HandCt,
          discard: p0DiscardCt,
          deck: p0DeckCt,
        },
        p1: {
          active: { card: defenderCt, energies: [psychicE.ctId], damage: 20 },
          bench: [{ card: dreepyCt, damage: 10 }],
          hand: [fireE.ctId, waterE.ctId, grassE.ctId],
          deck: [fireE.ctId, fireE.ctId, fireE.ctId],
        },
      });

      const ctAction = isTool ? { PlayHandOnSlot: { hand_idx: 0, slot_idx: 0 } } : { SelectHand: 0 };
      const ctAfter: CtStateSnap = await ct.send({ cmd: 'step_and_drain', action: ctAction });

      if (handler.sawCoinFlip || /flips? .*coin/i.test(tl.text || '')) {
        skippedCoin++;
        continue;
      }
      if (tlErr && !ctAfter.ok) {
        // Both rejected as unplayable in this board state -> consistent!
        passed++;
        continue;
      }
      if (tlErr || !ctAfter.ok) {
        skippedUnplayable++;
        continue;
      }
      // Twinleaf asked and ct-engine resolved silently (or the reverse) is a rules
      // divergence: a state comparison cannot see a prompt that never happened.
      if (handler.sawInteractivePrompt !== (ctAfter.pending !== null) && ctAfter.drained_steps === 0) {
        interactionShape++;
        interactionCases.push({
          ctId: info.id!,
          card: tl.name,
          set: tl.set,
          num: tl.setNumber,
          detail: 'trainer',
          direction: handler.sawInteractivePrompt
            ? 'twinleaf-prompted/ct-silent'
            : 'ct-prompted/twinleaf-silent',
        });
        continue;
      }
      if (handler.sawInteractivePrompt || ctAfter.pending !== null || ctAfter.drained_steps > 0) {
        // Both engines prompt: the picked indices may differ, so the post-state is
        // not directly comparable here.
        skippedInteractive++;
        continue;
      }

      const tlAfter = tlSnap(store, state);
      const diffs: string[] = [];
      const cmp = (label: string, a: any, b: any) => {
        if (JSON.stringify(a) !== JSON.stringify(b)) diffs.push(`${label}: ct=${JSON.stringify(a)} tl=${JSON.stringify(b)}`);
      };
      cmp('p0.active_damage', ctAfter.p0.active_damage, tlAfter.p0.active_damage);
      cmp('p0.active_hp', ctAfter.p0.active_hp, tlAfter.p0.active_hp);
      cmp('p0.active_tools', ctAfter.p0.active_tools, tlAfter.p0.active_tools);
      cmp('p0.hand_len', ctAfter.p0.hand_len, tlAfter.p0.hand_len);
      cmp(
        'p0.discard_plus_supporter',
        ctAfter.p0.discard_len + (ctAfter.p0.playing_trainer ? 1 : 0),
        tlAfter.p0.discard_len + tlAfter.p0.supporter_len
      );
      cmp('p1.active_damage', ctAfter.p1.active_damage, tlAfter.p1.active_damage);
      cmp('p1.hand_len', ctAfter.p1.hand_len, tlAfter.p1.hand_len);
      cmp('p1.discard_len', ctAfter.p1.discard_len, tlAfter.p1.discard_len);

      if (diffs.length === 0) {
        passed++;
      } else {
        mismatches.push({
          category: 'trainer',
          ctId: info.id!,
          card: tl.name,
          set: tl.set,
          num: tl.setNumber,
          detail: info.trainer_kind || 'Trainer',
          diffs,
        });
      }
    }

    // ── 2. POKÉMON ATTACKS ───────────────────────────────────────────────────
    if (
      (filter === 'all' || filter === 'attacks') &&
      tl instanceof PokemonCard &&
      info.kind === 'Pokemon'
    ) {
      for (let atkIdx = 0; atkIdx < Math.min(tl.attacks.length, info.attacks.length); atkIdx++) {
        if (tested >= limit) break;
        const tlAtk = tl.attacks[atkIdx];
        tested++;

        const energiesTl: Card[] = [];
        const energiesCt: number[] = [];
        for (const costType of tlAtk.cost) {
          const e = tlEnergies[costType] || fireE;
          energiesTl.push(e.card);
          energiesCt.push(e.ctId);
        }

        const { store, state, handler } = buildTlBoard({
          p0Active: tl,
          p0ActiveEnergies: energiesTl,
          p0ActiveDamage: 30,
          p0Bench: [pidgeyTl],
          p0Hand: [fireE.card, waterE.card, charmanderTl],
          p0Discard: [fireE.card, charmanderTl],
          p0Deck: [charmanderTl, fireE.card, waterE.card, psychicE.card],
          p1Active: defenderTl,
          p1ActiveEnergies: [psychicE.card],
          p1ActiveDamage: 0,
          p1Bench: [dreepyTl],
        });

        let tlErr: string | null = null;
        try {
          store.dispatch(new AttackAction(0, tlAtk.name));
        } catch (e: any) {
          tlErr = String(e?.message || e);
        }

        await ct.send({
          cmd: 'setup_board',
          turn: 2,
          active_player: 0,
          p0: {
            active: { card: info.id!, energies: energiesCt, damage: 30 },
            bench: [{ card: pidgeyCt, damage: 10 }],
            hand: [fireE.ctId, waterE.ctId, charmanderCt],
            discard: [fireE.ctId, charmanderCt],
            deck: [charmanderCt, fireE.ctId, waterE.ctId, psychicE.ctId],
          },
          p1: {
            active: { card: defenderCt, energies: [psychicE.ctId], damage: 0 },
            bench: [{ card: dreepyCt, damage: 10 }],
            hand: [fireE.ctId, waterE.ctId, grassE.ctId],
            deck: [fireE.ctId, fireE.ctId, fireE.ctId],
          },
        });

        const ctAfter: CtStateSnap = await ct.send({
          cmd: 'step_and_drain',
          action: { Attack: atkIdx },
        });

        if (handler.sawCoinFlip || /flips? .*coin/i.test(tlAtk.text || '')) {
          skippedCoin++;
          continue;
        }
        if (tlErr || !ctAfter.ok) {
          skippedUnplayable++;
          continue;
        }
        if (handler.sawInteractivePrompt !== (ctAfter.pending !== null) && ctAfter.drained_steps === 0) {
          interactionShape++;
          interactionCases.push({
            ctId: info.id!,
            card: tl.name,
            set: tl.set,
            num: tl.setNumber,
            detail: `atk[${atkIdx}]`,
            direction: handler.sawInteractivePrompt
              ? 'twinleaf-prompted/ct-silent'
              : 'ct-prompted/twinleaf-silent',
          });
          continue;
        }
        if (handler.sawInteractivePrompt || ctAfter.pending !== null || ctAfter.drained_steps > 0) {
          skippedInteractive++;
          continue;
        }

        const tlAfter = tlSnap(store, state);
        const diffs: string[] = [];
        const cmp = (label: string, a: any, b: any) => {
          if (JSON.stringify(a) !== JSON.stringify(b)) diffs.push(`${label}: ct=${JSON.stringify(a)} tl=${JSON.stringify(b)}`);
        };
        // Ignore between-turns Burned (bit 1) / Asleep (bit 2) coin-flip checkup cure variance
        const condMask = ~( (1 << 1) | (1 << 2) );
        const isBurnAtk = /\bburned\b/i.test(tlAtk.text || '');
        if (!isBurnAtk || Math.abs(ctAfter.p1.active_damage - tlAfter.p1.active_damage) !== 20) {
          cmp('p1.active_damage', ctAfter.p1.active_damage, tlAfter.p1.active_damage);
        }
        cmp('p1.active_conditions', ctAfter.p1.active_conditions & condMask, tlAfter.p1.active_conditions & condMask);
        cmp('p1.bench_damages', ctAfter.p1.bench_damages, tlAfter.p1.bench_damages);
        cmp('p0.active_damage', ctAfter.p0.active_damage, tlAfter.p0.active_damage);
        cmp('p0.active_energies', ctAfter.p0.active_energies, tlAfter.p0.active_energies);
        cmp('p0.hand_len', ctAfter.p0.hand_len, tlAfter.p0.hand_len);
        cmp('p0.prizes_left', ctAfter.p0.prizes_left, tlAfter.p0.prizes_left);
        cmp('p1.prizes_left', ctAfter.p1.prizes_left, tlAfter.p1.prizes_left);

        if (diffs.length === 0) {
          passed++;
        } else {
          mismatches.push({
            category: 'attack',
            ctId: info.id!,
            card: tl.name,
            set: tl.set,
            num: tl.setNumber,
            detail: `atk[${atkIdx}] ${tlAtk.name} (base=${tlAtk.damage})`,
            diffs,
          });
        }
      }
    }
  }

  ct.close();

  // Known reference-engine / reference-data issues are tracked separately so
  // the active baseline can stay at zero without hiding triaged history.
  const referencePath = path.resolve(__dirname, 'reference_issues.json');
  const reference = fs.existsSync(referencePath)
    ? JSON.parse(fs.readFileSync(referencePath, 'utf8'))
    : { mismatches: {}, interactions: {} };
  const referenceMismatchIds = new Set(Object.keys(reference.mismatches || {}));
  const referenceInteractionIds = new Set(Object.keys(reference.interactions || {}));
  const idOf = (r: { category: string; ctId: number }) => `${r.category}:${r.ctId}`;
  const interactionIdOf = (c: { detail: string; ctId: number }) => {
    const m = /^atk\[/.test(c.detail) ? 'attack' : 'trainer';
    return `${m}:${c.ctId}`;
  };
  const activeMismatchRecords = mismatches.filter((m) => !referenceMismatchIds.has(idOf(m)));
  const referenceMismatchRecords = mismatches.filter((m) => referenceMismatchIds.has(idOf(m)));
  const activeInteractionCases = interactionCases.filter(
    (c) => !referenceInteractionIds.has(interactionIdOf(c))
  );
  const referenceInteractionCases = interactionCases.filter((c) =>
    referenceInteractionIds.has(interactionIdOf(c))
  );
  const activeMismatchIds = [...new Set(activeMismatchRecords.map(idOf))].sort();
  const activeInteractionIds = [...new Set(activeInteractionCases.map(interactionIdOf))].sort();
  const rawMismatchIds = [...new Set(mismatches.map(idOf))].sort();
  const rawInteractionIds = [...new Set(interactionCases.map(interactionIdOf))].sort();

  const comparable = passed + mismatches.length;
  const pct = comparable > 0 ? ((passed / comparable) * 100).toFixed(1) : '0.0';
  console.log('\n=== PER-CARD TWINLEAFGG ORACLE DIFF SUMMARY ===');
  console.log(`Total cases probed : ${tested}`);
  console.log(
    `Comparable (determ): ${comparable}  (PASS=${passed} [${pct}%], MISMATCH=${mismatches.length} raw / ${activeMismatchRecords.length} active)`
  );
  console.log(`Skipped            : coin_flip=${skippedCoin}, interactive=${skippedInteractive}, unplayable=${skippedUnplayable}`);
  console.log(
    `Interaction shape  : ${interactionShape} raw / ${activeInteractionCases.length} active (engines disagree on whether the card asks)`
  );
  console.log(
    `Known reference    : ${referenceMismatchRecords.length} mismatches, ${referenceInteractionCases.length} interactions (see reference_issues.json)`
  );

  const reportPath = path.resolve(__dirname, 'oracle_report.json');
  fs.writeFileSync(
    reportPath,
    JSON.stringify(
      {
        tested,
        comparable,
        passed,
        mismatchCount: mismatches.length,
        activeMismatchCount: activeMismatchRecords.length,
        referenceMismatchCount: referenceMismatchRecords.length,
        skippedCoin,
        skippedInteractive,
        skippedUnplayable,
        interactionShape,
        activeInteractionShape: activeInteractionCases.length,
        referenceInteractionShape: referenceInteractionCases.length,
        interactionCases,
        mismatches,
      },
      null,
      2
    )
  );
  console.log(`Full report written to ${reportPath}`);

  // ── Baseline gate ────────────────────────────────────────────────────────
  // The oracle needs a twinleafgg checkout, so it runs nightly in CI (see
  // .github/workflows/oracle.yml). Regressions are detected against a committed
  // baseline: a new mismatch id or a new interaction-shape id fails the run.
  // Entries in reference_issues.json are triaged twinleaf reference bugs/data
  // errors and are reported separately, not treated as active regressions.
  const baselinePath = path.resolve(__dirname, 'baseline.json');
  const current = {
    engine: engineVersion,
    tested,
    mismatchCount: activeMismatchRecords.length,
    interactionShape: activeInteractionCases.length,
    mismatchIds: activeMismatchIds,
    interactionIds: activeInteractionIds,
    rawMismatchCount: mismatches.length,
    rawInteractionShape: interactionShape,
    referenceMismatchCount: referenceMismatchRecords.length,
    referenceInteractionShape: referenceInteractionCases.length,
  };

  if (updateBaseline) {
    fs.writeFileSync(baselinePath, JSON.stringify(current, null, 2) + '\n');
    console.log(
      `Baseline written to ${baselinePath} (active mismatches=${activeMismatchRecords.length}, interactions=${activeInteractionCases.length}; known-reference mismatches=${referenceMismatchRecords.length}, interactions=${referenceInteractionCases.length})`
    );
  } else if (checkMode) {
    if (!fs.existsSync(baselinePath)) {
      console.error(`No baseline at ${baselinePath}; run with --update-baseline once.`);
      process.exit(1);
    }
    const baseline = JSON.parse(fs.readFileSync(baselinePath, 'utf8'));
    const known = new Set([...(baseline.mismatchIds || []), ...(baseline.interactionIds || [])]);
    const now = [...activeMismatchIds, ...activeInteractionIds];
    const added = now.filter((id) => !known.has(id));
    if (added.length > 0) {
      console.error(
        `Oracle regressions (+${added.length} vs baseline ${baseline.engine}): ${added.join(', ')}`
      );
      process.exit(1);
    }
    const fixed = [...known].filter((id) => !now.includes(id));
    if (fixed.length > 0) {
      console.log(
        `Note: ${fixed.length} baseline entries no longer reproduce (${fixed.join(', ')}); run --update-baseline to shrink it.`
      );
    }
    const staleReference = [...referenceMismatchIds, ...referenceInteractionIds].filter(
      (id) => !rawMismatchIds.includes(id) && !rawInteractionIds.includes(id)
    );
    if (staleReference.length > 0) {
      console.log(
        `Note: ${staleReference.length} reference-issue entries no longer reproduce (${staleReference.join(', ')}); consider pruning reference_issues.json.`
      );
    }
    console.log(
      `Oracle check OK: active mismatches=${activeMismatchRecords.length}/${baseline.mismatchCount}, active interaction-shape=${activeInteractionCases.length}/${baseline.interactionShape}; known-reference mismatches=${referenceMismatchRecords.length} (${new Set(referenceMismatchRecords.map(idOf)).size} ids), interactions=${referenceInteractionCases.length}`
    );
  }

  const show = verbose ? mismatches : mismatches.slice(0, 30);
  if (show.length > 0) {
    console.log(`\nTop ${show.length} mismatches:`);
    for (const m of show) {
      console.log(`  [${m.category}] id=${m.ctId} ${m.card} (${m.set} ${m.num}) — ${m.detail}`);
      console.log(`     ${m.diffs.join(' | ')}`);
    }
  }
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
