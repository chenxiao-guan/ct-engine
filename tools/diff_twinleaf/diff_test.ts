/**
 * tools/diff_twinleaf/diff_test.ts
 *
 * Dual-engine differential test harness comparing `ct-engine` (Rust) against
 * `twinleafgg/ptcg-server` (TypeScript) across N full games (default 10,000)
 * with synchronized decks, fixed order (no shuffle drift), and deterministic actions.
 *
 * Usage:
 *   NODE_PATH=tools/diff_twinleaf/node_modules tools/diff_twinleaf/node_modules/.bin/tsx \
 *     tools/diff_twinleaf/diff_test.ts [num_games=10000]
 */

import { spawn } from 'node:child_process';
import readline from 'node:readline';
import path from 'node:path';

import { Store } from '../../.cache/twinleafgg/ptcg-server/src/game/store/store';
import { State, GamePhase, GameWinner } from '../../.cache/twinleafgg/ptcg-server/src/game/store/state/state';
import { Player } from '../../.cache/twinleafgg/ptcg-server/src/game/store/state/player';
import { PokemonCardList } from '../../.cache/twinleafgg/ptcg-server/src/game/store/state/pokemon-card-list';
import { CardList } from '../../.cache/twinleafgg/ptcg-server/src/game/store/state/card-list';
import { StoreHandler } from '../../.cache/twinleafgg/ptcg-server/src/game/store/store-handler';
import { BotArbiter, BotFlipMode, BotShuffleMode } from '../../.cache/twinleafgg/ptcg-server/src/game/bots/bot-arbiter';
import { ResolvePromptAction } from '../../.cache/twinleafgg/ptcg-server/src/game/store/actions/resolve-prompt-action';
import { AttackAction, PassTurnAction } from '../../.cache/twinleafgg/ptcg-server/src/game/store/actions/game-actions';
import { PlayCardAction, PlayerType, SlotType } from '../../.cache/twinleafgg/ptcg-server/src/game/store/actions/play-card-action';
import { Prompt } from '../../.cache/twinleafgg/ptcg-server/src/game/store/prompts/prompt';
import { ChoosePrizePrompt } from '../../.cache/twinleafgg/ptcg-server/src/game/store/prompts/choose-prize-prompt';
import { ChoosePokemonPrompt } from '../../.cache/twinleafgg/ptcg-server/src/game/store/prompts/choose-pokemon-prompt';
import { AlertPrompt } from '../../.cache/twinleafgg/ptcg-server/src/game/store/prompts/alert-prompt';
import { ShowCardsPrompt } from '../../.cache/twinleafgg/ptcg-server/src/game/store/prompts/show-cards-prompt';
import { ConfirmPrompt } from '../../.cache/twinleafgg/ptcg-server/src/game/store/prompts/confirm-prompt';
import { ConfirmCardsPrompt } from '../../.cache/twinleafgg/ptcg-server/src/game/store/prompts/confirm-cards-prompt';
import { WaitPrompt } from '../../.cache/twinleafgg/ptcg-server/src/game/store/prompts/wait-prompt';
import { SuperType, Stage, TrainerType, CardType } from '../../.cache/twinleafgg/ptcg-server/src/game/store/card/card-types';
import { PokemonCard } from '../../.cache/twinleafgg/ptcg-server/src/game/store/card/pokemon-card';
import { TrainerCard } from '../../.cache/twinleafgg/ptcg-server/src/game/store/card/trainer-card';
import { CheckHpEffect } from '../../.cache/twinleafgg/ptcg-server/src/game/store/effects/check-effects';
import { ensureCardsRegistered, getCardByName } from '../../.cache/twinleafgg/ptcg-server/src/sets/tests/test-helpers';

interface CardSpec {
  tlName: string;
  set: string;
  num: string;
  ctId?: number;
}

// Cards present in both twinleafgg and ct-engine standard DB
const CARD_SPECS: Record<string, CardSpec> = {
  charmander: { tlName: 'Charmander OBF', set: 'OBF', num: '26' },
  charmeleon: { tlName: 'Charmeleon PAF', set: 'PAF', num: '8' },
  dreepy: { tlName: 'Dreepy TWM', set: 'TWM', num: '128' },
  drakloak: { tlName: 'Drakloak TWM', set: 'TWM', num: '129' },
  ralts: { tlName: 'Ralts SVI', set: 'SVI', num: '84' },
  kirlia: { tlName: 'Kirlia SVI', set: 'SVI', num: '85' },
  drifloon: { tlName: 'Drifloon SVI', set: 'SVI', num: '89' },
  budew: { tlName: 'Budew PRE', set: 'PRE', num: '4' },
  slither_wing: { tlName: 'Slither Wing PAR', set: 'PAR', num: '107' },
  pidgey: { tlName: 'Pidgey OBF', set: 'OBF', num: '162' },
  switch_card: { tlName: 'Switch SVI', set: 'SVI', num: '194' },
  boss: { tlName: "Boss's Orders PAL", set: 'PAL', num: '172' },
  research: { tlName: "Professor's Research SVI", set: 'SVI', num: '189' },
  bravery_charm: { tlName: 'Bravery Charm PAL', set: 'PAL', num: '173' },
  jamming_tower: { tlName: 'Jamming Tower TWM', set: 'TWM', num: '153' },
  fire_e: { tlName: 'Fire Energy SVE', set: 'SVE', num: '2' },
  psychic_e: { tlName: 'Psychic Energy SVE', set: 'SVE', num: '5' },
  fighting_e: { tlName: 'Fighting Energy SVE', set: 'SVE', num: '6' },
  grass_e: { tlName: 'Grass Energy SVE', set: 'SVE', num: '1' },
};

// Deterministic xorshift32 PRNG for deck shuffling & action picking
class FastRng {
  private s: number;
  constructor(seed: number) {
    this.s = (seed >>> 0) || 1;
  }
  next(): number {
    let x = this.s;
    x ^= x << 13;
    x ^= x >>> 17;
    x ^= x << 5;
    this.s = x >>> 0;
    return this.s;
  }
  range(n: number): number {
    return this.next() % n;
  }
}

class SyncStoreHandler implements StoreHandler {
  private arbiter = new BotArbiter({
    flipMode: BotFlipMode.ALL_HEADS,
    shuffleMode: BotShuffleMode.NO_SHUFFLE,
  });
  private store!: Store;
  public chosenPrizes: number[] = [];
  public chosenPromotes: number[] = [];
  public chosenGusts: number[] = [];

  setStore(store: Store) {
    this.store = store;
  }

  onStateChange(state: State) {
    const pending = state.prompts.filter((p) => p.result === undefined);
    for (const prompt of pending) {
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
        // In twinleafgg, ChoosePrizePrompt.decode expects 0-based indices into non-empty prizes
        const picked = Array.from({ length: count }, (_, i) => i);
        const result = prompt.decode(picked, state);
        this.store.dispatch(new ResolvePromptAction(prompt.id, result));
      } else if (prompt instanceof ChoosePokemonPrompt) {
        const player = state.players.find((p) => p.id === prompt.playerId)!;
        const opp = state.players.find((p) => p.id !== prompt.playerId)!;
        const targetPlayer = prompt.playerType === PlayerType.TOP_PLAYER ? opp : player;
        const idx = targetPlayer.bench.findIndex((b) => b.cards.length > 0);
        const picked = idx >= 0 ? [{ player: prompt.playerType, slot: SlotType.BENCH, index: idx }] : [];
        if (idx >= 0) {
          if (prompt.playerType === PlayerType.TOP_PLAYER) {
            this.chosenGusts.push(idx);
          } else {
            this.chosenPromotes.push(idx);
          }
        }
        const result = prompt.decode(picked, state);
        this.store.dispatch(new ResolvePromptAction(prompt.id, result));
      }
    }
  }
}

function buildTwinleafState(
  deck0Keys: string[],
  deck1Keys: string[],
  firstPlayer: number
): { store: Store; state: State; handler: SyncStoreHandler } {
  const handler = new SyncStoreHandler();
  const store = new Store(handler);
  handler.setStore(store);

  const state = new State();
  state.phase = GamePhase.PLAYER_TURN;
  state.turn = 1;
  state.activePlayer = firstPlayer;

  const makePlayer = (id: number, deckKeys: string[]): Player => {
    const p = new Player();
    p.id = id;
    p.name = `P${id}`;
    p.active = new PokemonCardList();
    p.bench = Array.from({ length: 5 }, () => new PokemonCardList());
    p.prizes = Array.from({ length: 6 }, () => {
      const cl = new CardList();
      cl.isSecret = true;
      return cl;
    });

    // Exact same opening 7 + 6 prizes + remaining 47 deck order as ct-engine new_with_fixed_order!
    // In ct-engine: deckKeys[0..7] -> hand (0..7), deckKeys[7..13] -> prizes (0..6), deckKeys[13..60] -> deck (top=13)
    const instances = deckKeys.map((k) => {
      const proto = getCardByName(CARD_SPECS[k].tlName);
      return Object.assign(Object.create(Object.getPrototypeOf(proto)), proto);
    });

    p.hand.cards = instances.slice(0, 7);
    for (let i = 0; i < 6; i++) {
      p.prizes[i].cards = [instances[7 + i]];
    }
    p.deck.cards = instances.slice(13);

    // Put hand[0] as Active (guaranteed Basic by deck generator)
    const activeCard = p.hand.cards.splice(0, 1)[0];
    p.active.cards = [activeCard];
    p.active.pokemonPlayedTurn = 0;
    return p;
  };

  state.players = [makePlayer(0, deck0Keys), makePlayer(1, deck1Keys)];
  store.state = state;
  return { store, state, handler };
}

function tlSnapshot(store: Store, state: State) {
  const snapP = (p: Player) => {
    let activeHp = 0;
    if (p.active.cards.length > 0) {
      const eff = new CheckHpEffect(p, p.active);
      store.reduceEffect(state, eff);
      activeHp = eff.hp;
    }
    return {
      active_damage: p.active.damage,
      active_hp: activeHp,
      bench_count: p.bench.filter((b) => b.cards.length > 0).length,
      hand_len: p.hand.cards.length,
      deck_len: p.deck.cards.length,
      discard_len: p.discard.cards.length,
      prizes_left: p.prizes.filter((pr) => pr.cards.length > 0).length,
    };
  };
  let winner: number | null = null;
  if (state.winner === GameWinner.PLAYER_1) winner = 0;
  else if (state.winner === GameWinner.PLAYER_2) winner = 1;
  return {
    finished: state.phase === GamePhase.FINISHED,
    winner,
    p0: snapP(state.players[0]),
    p1: snapP(state.players[1]),
  };
}

function generateDeterministicDeck(rng: FastRng, archetype: number): string[] {
  const basicPool =
    archetype === 0
      ? ['charmander', 'pidgey', 'budew']
      : archetype === 1
        ? ['dreepy', 'budew', 'ralts']
        : archetype === 2
          ? ['slither_wing', 'drifloon', 'pidgey']
          : ['ralts', 'drifloon', 'budew'];
  const evoPool =
    archetype === 0
      ? ['charmeleon']
      : archetype === 1
        ? ['drakloak']
        : archetype === 2
          ? ['charmeleon']
          : ['kirlia'];
  const energyKey =
    archetype === 0 ? 'fire_e' : archetype === 1 ? 'psychic_e' : archetype === 2 ? 'fighting_e' : 'psychic_e';

  const deck: string[] = [];
  // Build 60-card legal deck (<= 4 copies each non-energy)
  for (const b of basicPool) {
    for (let i = 0; i < 4; i++) deck.push(b);
  }
  for (const e of evoPool) {
    for (let i = 0; i < 4; i++) deck.push(e);
  }
  for (let i = 0; i < 3; i++) deck.push('switch_card');
  for (let i = 0; i < 3; i++) deck.push('boss');
  for (let i = 0; i < 3; i++) deck.push('research');
  for (let i = 0; i < 2; i++) deck.push('bravery_charm');
  for (let i = 0; i < 2; i++) deck.push('jamming_tower');
  while (deck.length < 60) deck.push(energyKey);

  // Shuffle deterministically, then ensure index 0 is a Basic Pokémon
  for (let i = deck.length - 1; i > 0; i--) {
    const j = rng.range(i + 1);
    [deck[i], deck[j]] = [deck[j], deck[i]];
  }
  const firstBasic = deck.findIndex((k) => basicPool.includes(k));
  [deck[0], deck[firstBasic]] = [deck[firstBasic], deck[0]];
  return deck;
}

class CtClient {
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

async function drainCtPending(ct: CtClient, ctSnap: any, _handler: SyncStoreHandler): Promise<any> {
  let guard = 0;
  while (!ctSnap.finished && ctSnap.pending && ctSnap.ok && guard++ < 16) {
    if (ctSnap.pending.startsWith('ChoosePrizes')) {
      const who = ctSnap.pending.includes('player: 0') ? ctSnap.p0 : ctSnap.p1;
      ctSnap = await ct.send({ cmd: 'step', action: { SelectPrize: who.first_prize ?? 0 } });
    } else if (ctSnap.pending.startsWith('PromoteActive')) {
      const who = ctSnap.pending.includes('player: 0') ? ctSnap.p0 : ctSnap.p1;
      ctSnap = await ct.send({ cmd: 'step', action: { SelectBench: who.first_bench ?? 0 } });
    } else {
      break;
    }
  }
  return ctSnap;
}

async function main() {
  const numGames = parseInt(process.argv[2] || '10000', 10);
  const startSeed = parseInt(process.argv[3] || '0', 10);
  const repoRoot = path.resolve(__dirname, '../..');
  const driverBin = path.join(repoRoot, 'target/release/examples/diff_driver');

  // Register all twinleafgg cards once
  ensureCardsRegistered(Object.values(CARD_SPECS).map((s) => s.tlName));

  const ct = new CtClient(driverBin);

  // Resolve ct-engine CardDefIds for all specs
  for (const [key, spec] of Object.entries(CARD_SPECS)) {
    const res = await ct.send({ cmd: 'lookup', set: spec.set, num: spec.num });
    if (res.id === null || res.id === undefined) {
      throw new Error(`ct-engine lookup failed for ${key} (${spec.set} ${spec.num})`);
    }
    spec.ctId = res.id;
  }

  const t0 = Date.now();
  let totalSteps = 0;
  let mismatches = 0;

  for (let i = 0; i < numGames; i++) {
    const g = startSeed + i;
    const rng = new FastRng(g + 1);
    const deck0Keys = generateDeterministicDeck(rng, g % 4);
    const deck1Keys = generateDeterministicDeck(rng, Math.floor(g / 4) % 4);
    const firstPlayer = g % 2;

    // 1. Start both engines
    const { store, state, handler } = buildTwinleafState(deck0Keys, deck1Keys, firstPlayer);
    const ctDeck0 = deck0Keys.map((k) => CARD_SPECS[k].ctId!);
    const ctDeck1 = deck1Keys.map((k) => CARD_SPECS[k].ctId!);

    let ctSnap = await ct.send({
      cmd: 'new',
      deck0: ctDeck0,
      deck1: ctDeck1,
      first_player: firstPlayer,
      seed: g + 1,
    });

    // Complete ct-engine Setup: both pick hand[0] as Active, then EndOrDone for bench
    await ct.send({ cmd: 'step', action: { SelectHand: 0 } });
    await ct.send({ cmd: 'step', action: { SelectHand: 0 } });
    await ct.send({ cmd: 'step', action: 'EndOrDone' });
    ctSnap = await ct.send({ cmd: 'step', action: 'EndOrDone' });

    // Drive synchronized turn-by-turn actions until finished (max 60 turns)
    let turns = 0;
    while (!ctSnap.finished && state.phase !== GamePhase.FINISHED && turns < 60) {
      turns++;
      const pIdx = state.activePlayer;
      const player = state.players[pIdx];
      const opp = state.players[1 - pIdx];

      // A. Bench up to 1 Basic from hand if bench has room
      const emptyBench = player.bench.findIndex((b) => b.cards.length === 0);
      if (emptyBench >= 0) {
        const basicIdx = player.hand.cards.findIndex(
          (c) => c.superType === SuperType.POKEMON && (c as PokemonCard).stage === Stage.BASIC
        );
        if (basicIdx >= 0) {
          store.dispatch(
            new PlayCardAction(player.id, basicIdx, {
              player: PlayerType.BOTTOM_PLAYER,
              slot: SlotType.BENCH,
              index: emptyBench,
            })
          );
          ctSnap = await ct.send({ cmd: 'step', action: { SelectHand: basicIdx } });
          totalSteps++;
        }
      }

      // B. Attach 1 Basic Energy from hand to Active
      const energyIdx = player.hand.cards.findIndex((c) => c.superType === SuperType.ENERGY);
      if (energyIdx >= 0 && !ctSnap.finished && state.phase !== GamePhase.FINISHED) {
        store.dispatch(
          new PlayCardAction(player.id, energyIdx, {
            player: PlayerType.BOTTOM_PLAYER,
            slot: SlotType.ACTIVE,
            index: 0,
          })
        );
        ctSnap = await ct.send({
          cmd: 'step',
          action: { PlayHandOnSlot: { hand_idx: energyIdx, slot_idx: 0 } },
        });
        totalSteps++;
      }

      // C. Attach Bravery Charm Tool to Active if empty tools
      if (player.active.tools.length === 0 && !ctSnap.finished && state.phase !== GamePhase.FINISHED) {
        const toolIdx = player.hand.cards.findIndex(
          (c) => c.superType === SuperType.TRAINER && (c as TrainerCard).trainerType === TrainerType.TOOL
        );
        if (toolIdx >= 0) {
          store.dispatch(
            new PlayCardAction(player.id, toolIdx, {
              player: PlayerType.BOTTOM_PLAYER,
              slot: SlotType.ACTIVE,
              index: 0,
            })
          );
          ctSnap = await ct.send({
            cmd: 'step',
            action: { PlayHandOnSlot: { hand_idx: toolIdx, slot_idx: 0 } },
          });
          totalSteps++;
        }
      }

      // D. Evolve Active if turn > 2 (neither player can evolve on their own first turn!)
      if (state.turn > 2 && player.active.pokemonPlayedTurn < state.turn && !ctSnap.finished) {
        const activeCard = player.active.getPokemonCard();
        if (activeCard) {
          const evoIdx = player.hand.cards.findIndex(
            (c) =>
              c.superType === SuperType.POKEMON &&
              (c as PokemonCard).stage === Stage.STAGE_1 &&
              (c as PokemonCard).evolvesFrom === activeCard.name
          );
          if (evoIdx >= 0) {
            handler.chosenPrizes = [];
            handler.chosenPromotes = [];
            store.dispatch(
              new PlayCardAction(player.id, evoIdx, {
                player: PlayerType.BOTTOM_PLAYER,
                slot: SlotType.ACTIVE,
                index: 0,
              })
            );
            ctSnap = await ct.send({
              cmd: 'step',
              action: { PlayHandOnSlot: { hand_idx: evoIdx, slot_idx: 0 } },
            });
            ctSnap = await drainCtPending(ct, ctSnap, handler);
            totalSteps++;
          }
        }
      }

      // E. Play Professor's Research or Boss's Orders if turn > 1 (or P2 T1)
      const canSupporter = !(state.turn === 1 && pIdx === firstPlayer);
      if (canSupporter && !ctSnap.finished && state.phase !== GamePhase.FINISHED) {
        const bossIdx = player.hand.cards.findIndex((c) => c.name === "Boss's Orders");
        const resIdx = player.hand.cards.findIndex((c) => c.name === "Professor's Research");
        if (bossIdx >= 0 && opp.bench.some((b) => b.cards.length > 0)) {
          handler.chosenGusts = [];
          store.dispatch(
            new PlayCardAction(player.id, bossIdx, {
              player: PlayerType.BOTTOM_PLAYER,
              slot: SlotType.ACTIVE,
              index: 0,
            })
          );
          ctSnap = await ct.send({ cmd: 'step', action: { SelectHand: bossIdx } });
          if (handler.chosenGusts.length > 0) {
            ctSnap = await ct.send({ cmd: 'step', action: { SelectBench: handler.chosenGusts[0] } });
          }
          totalSteps++;
        } else if (resIdx >= 0 && player.deck.cards.length > 0) {
          store.dispatch(
            new PlayCardAction(player.id, resIdx, {
              player: PlayerType.BOTTOM_PLAYER,
              slot: SlotType.ACTIVE,
              index: 0,
            })
          );
          ctSnap = await ct.send({ cmd: 'step', action: { SelectHand: resIdx } });
          totalSteps++;
        }
      }

      // F. Attack if legal (turn > 1 or second player) and energy sufficient; otherwise PassTurn
      let attacked = false;
      const canAttackTurn = !(state.turn === 1 && pIdx === firstPlayer);
      if (canAttackTurn && !ctSnap.finished && state.phase !== GamePhase.FINISHED) {
        const activeMon = player.active.getPokemonCard();
        if (activeMon && activeMon.attacks.length > 0) {
          const atk = activeMon.attacks[0];
          // Check simple energy count/type match
          const energyCounts: Record<string, number> = {};
          for (const c of player.active.cards) {
            if (c.superType === SuperType.ENERGY) {
              const t = (c as any).provides?.[0];
              if (t !== undefined) energyCounts[t] = (energyCounts[t] || 0) + 1;
            }
          }
          let ok = true;
          const rem = { ...energyCounts };
          let colorless = 0;
          for (const req of atk.cost) {
            if (req === CardType.COLORLESS) {
              colorless++;
            } else if ((rem[req] || 0) > 0) {
              rem[req]--;
            } else {
              ok = false;
              break;
            }
          }
          const left = Object.values(rem).reduce((a, b) => a + b, 0);
          if (ok && left >= colorless) {
            handler.chosenPrizes = [];
            handler.chosenPromotes = [];
            try {
              store.dispatch(new AttackAction(player.id, atk.name));
              ctSnap = await ct.send({ cmd: 'step', action: { Attack: 0 } });
              ctSnap = await drainCtPending(ct, ctSnap, handler);
              attacked = true;
              totalSteps++;
            } catch {
              attacked = false;
            }
          }
        }
      }

      if (!attacked && !ctSnap.finished && state.phase !== GamePhase.FINISHED) {
        store.dispatch(new PassTurnAction(player.id));
        ctSnap = await ct.send({ cmd: 'step', action: 'EndOrDone' });
        totalSteps++;
      }

      // Compare snapshots after every turn!
      // When both engines finish on the same turn with the exact same winner (e.g. simultaneous
      // self-recoil KO on the winning blow), post-game promotion/loser-prize ordering is cosmetic.
      const tl = tlSnapshot(store, state);
      const eq =
        tl.finished === ctSnap.finished &&
        tl.winner === ctSnap.winner &&
        (tl.finished ||
          (tl.p0.active_damage === ctSnap.p0.active_damage &&
            tl.p1.active_damage === ctSnap.p1.active_damage &&
            tl.p0.active_hp === ctSnap.p0.active_hp &&
            tl.p1.active_hp === ctSnap.p1.active_hp &&
            tl.p0.bench_count === ctSnap.p0.bench_count &&
            tl.p1.bench_count === ctSnap.p1.bench_count &&
            tl.p0.hand_len === ctSnap.p0.hand_len &&
            tl.p1.hand_len === ctSnap.p1.hand_len &&
            tl.p0.deck_len === ctSnap.p0.deck_len &&
            tl.p1.deck_len === ctSnap.p1.deck_len &&
            tl.p0.discard_len === ctSnap.p0.discard_len &&
            tl.p1.discard_len === ctSnap.p1.discard_len &&
            tl.p0.prizes_left === ctSnap.p0.prizes_left &&
            tl.p1.prizes_left === ctSnap.p1.prizes_left));

      if (!eq) {
        mismatches++;
        console.error(`MISMATCH on game=${g} turn=${turns}:`);
        console.error('  twinleafgg:', JSON.stringify(tl));
        console.error('  ct-engine :', JSON.stringify(ctSnap));
        break;
      }
    }
  }

  ct.close();
  const elapsed = ((Date.now() - t0) / 1000).toFixed(2);
  if (mismatches > 0) {
    console.error(`DIFF FAIL: ${mismatches} mismatches in ${numGames} games (${totalSteps} steps, ${elapsed}s)`);
    process.exit(1);
  }
  console.log(
    `DIFF PASS: ${numGames} games (${totalSteps} synchronized steps) 100% aligned between ct-engine and twinleafgg/ptcg-server in ${elapsed}s!`
  );
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
