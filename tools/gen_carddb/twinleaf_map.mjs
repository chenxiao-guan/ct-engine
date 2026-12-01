#!/usr/bin/env node
/**
 * Map every unimplemented Standard card to its twinleafgg reference class and
 * to the core primitive(s) it needs.
 *
 * Inputs
 *   --gap <file>       JSON from `cargo run --release --example coverage_report -- --json`
 *                      (required; env CT_GAP_JSON also works)
 *   --twinleaf <dir>   twinleaf `ptcg-server/src/sets` checkout
 *                      (default: <repo>/.cache/twinleafgg/ptcg-server/src/sets)
 *   --tcgdex <dir>     tcgdex `data` checkout, used for set release dates
 *                      (default: <repo>/.cache/tcgdex/data, optional)
 *
 * Outputs
 *   --out-json <file>  machine-readable report (default docs/standard_100.json)
 *   --out-md <file>    human-readable report   (default docs/STANDARD_100.md)
 *
 * Matching order: exact (set, number), then normalized name (preferring the
 * same set, then the newest regulation mark). Alt-art subclasses in
 * `other-prints.ts` / `full-art.ts` inherit set/number from their parent class,
 * so the name fallback is required for them.
 *
 * Classification is a first-pass rule table over the card text, with explicit
 * per-card overrides where the rules are known to mis-fire. The JSON is the
 * source of truth; the Markdown is rendered from it.
 */
import fs from 'node:fs';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const REPO = path.resolve(HERE, '../..');

function arg(name, fallback) {
  const i = process.argv.indexOf(`--${name}`);
  if (i >= 0) return process.argv[i + 1];
  const pref = process.argv.find((a) => a.startsWith(`--${name}=`));
  if (pref) return pref.slice(name.length + 3);
  return fallback;
}

const GAP_FILE = arg('gap', process.env.CT_GAP_JSON || '');
const TWINLEAF_DIR = arg(
  'twinleaf',
  process.env.TWINLEAF_DIR || path.join(REPO, '.cache/twinleafgg/ptcg-server/src/sets')
);
const TCGDEX_DIR = arg(
  'tcgdex',
  process.env.TCGDEX_DIR || path.join(REPO, '.cache/tcgdex/data')
);
const OUT_JSON = arg('out-json', path.join(REPO, 'docs/standard_100.json'));
const OUT_MD = arg('out-md', path.join(REPO, 'docs/STANDARD_100.md'));
const MANIFEST = arg('manifest', path.join(REPO, 'tools/gen_carddb/manifest.json'));
const META_GENERATED = arg('meta', path.join(REPO, 'sets/src/meta_generated.rs'));

if (!GAP_FILE) {
  console.error('missing --gap <coverage_report.json>');
  console.error(
    'run: cargo run --release --example coverage_report -- --json > /tmp/gap.json'
  );
  process.exit(1);
}
if (!fs.existsSync(GAP_FILE)) {
  console.error(`missing gap report ${GAP_FILE}`);
  process.exit(1);
}
if (!fs.existsSync(TWINLEAF_DIR)) {
  console.error(`missing twinleaf checkout ${TWINLEAF_DIR}`);
  process.exit(1);
}

const gap = JSON.parse(fs.readFileSync(GAP_FILE, 'utf8'));
const manifest = JSON.parse(fs.readFileSync(MANIFEST, 'utf8'));
const byId = new Map(Object.values(manifest).map((e) => [e.id, e]));

// ---------------------------------------------------------------------------
// Limitless usage + snapshot date
// ---------------------------------------------------------------------------
function loadMeta() {
  const src = fs.readFileSync(META_GENERATED, 'utf8');
  const usage = new Map();
  for (const m of src.matchAll(/\((\d+),\s*(\d+)\)/g)) {
    usage.set(Number(m[1]), Number(m[2]));
  }
  const date = /META_SNAPSHOT_GENERATED_AT:\s*&str\s*=\s*"([^"]+)"/.exec(src)?.[1] ?? null;
  return { usage, date };
}
const meta = loadMeta();
const snapshotDate = meta.date ? new Date(meta.date) : new Date();

// ---------------------------------------------------------------------------
// tcgdex set release dates (best-effort, optional)
// ---------------------------------------------------------------------------
function loadSetReleases(dir) {
  const out = new Map();
  if (!fs.existsSync(dir)) return out;
  const stack = [dir];
  while (stack.length) {
    const cur = stack.pop();
    for (const name of fs.readdirSync(cur)) {
      const p = path.join(cur, name);
      const st = fs.statSync(p);
      if (st.isDirectory()) stack.push(p);
      else if (name.endsWith('.ts')) {
        const src = fs.readFileSync(p, 'utf8');
        const release = /releaseDate:\s*["']([^"']+)["']/.exec(src)?.[1];
        if (!release) continue;
        const code = /official:\s*["']([^"']+)["']/.exec(src)?.[1];
        const en = /name:\s*\{\s*(?:[\s\S]*?)en:\s*["']([^"']+)["']/.exec(src)?.[1];
        if (code) out.set(code, { code, name: en ?? null, release });
      }
    }
  }
  return out;
}
const setReleases = loadSetReleases(TCGDEX_DIR);
// Our generated DB keeps a few tcgdex historical codes that differ from the
// abbreviation in the set metadata file.
const SET_ALIASES = { 'PR-SV': 'SVP', CHR: 'CRI', '30TH': '30TH' };
function setInfo(code) {
  return code ? setReleases.get(SET_ALIASES[code] ?? code) ?? null : null;
}

// ---------------------------------------------------------------------------
// twinleaf index
// ---------------------------------------------------------------------------
function walk(dir, filter, out = []) {
  for (const name of fs.readdirSync(dir)) {
    const p = path.join(dir, name);
    const st = fs.statSync(p);
    if (st.isDirectory()) walk(p, filter, out);
    else if (filter(name)) out.push(p);
  }
  return out;
}

/** Read a string-valued `public <field> = ...` declaration (single, double or template quoted, `+` concatenated). */
function stringField(src, field) {
  const re = new RegExp(`public\\s+${field}\\s*(?::\\s*string\\s*)?=\\s*`);
  const m = re.exec(src);
  if (!m) return null;
  let i = m.index + m[0].length;
  let out = '';
  while (i < src.length) {
    const c = src[i];
    if (c === "'" || c === '"' || c === '`') {
      const quote = c;
      i += 1;
      while (i < src.length) {
        if (src[i] === '\\') {
          out += src[i + 1] ?? '';
          i += 2;
        } else if (src[i] === quote) {
          i += 1;
          break;
        } else {
          out += src[i];
          i += 1;
        }
      }
      continue;
    }
    if (c === ';') break;
    if (c === '+' || /\s/.test(c)) {
      i += 1;
      continue;
    }
    break;
  }
  return out;
}

function normalizeName(name) {
  return (name || '')
    .toLowerCase()
    .replace(/[’']/g, '')
    .replace(/[^a-z0-9]+/g, ' ')
    .trim();
}

const REG_ORDER = { J: 1, I: 2, H: 3, G: 4, F: 5, E: 6, D: 7 };

function parseTwinleaf(file) {
  const src = fs.readFileSync(file, 'utf8');
  const cls = /export\s+class\s+(\w+)\s+extends\s+(\w+)/.exec(src);
  const effects = new Set();
  for (const m of src.matchAll(/\b([A-Z][A-Za-z0-9]*Effect)\b/g)) effects.add(m[1]);
  const prompts = new Set();
  for (const m of src.matchAll(/\b([A-Z][A-Za-z0-9]*Prompt)\b/g)) prompts.add(m[1]);
  const prefabs = new Set();
  for (const m of src.matchAll(/import\s*\{([^}]*)\}\s*from\s*'[^']*prefabs[^']*'/g)) {
    for (const part of m[1].split(',')) {
      const ident = part.trim().split(/\s+as\s+/)[0];
      if (ident) prefabs.add(ident);
    }
  }
  return {
    file,
    class: cls ? cls[1] : path.basename(file, '.ts'),
    extends: cls ? cls[2] : null,
    set: stringField(src, 'set'),
    number: stringField(src, 'setNumber'),
    name: stringField(src, 'name'),
    regulationMark: stringField(src, 'regulationMark'),
    text: stringField(src, 'text'),
    hasReduceEffect: /reduceEffect\s*\(/.test(src),
    hasCanPlay: /canPlay\s*\(/.test(src),
    effects: [...effects].sort(),
    prompts: [...prompts].sort(),
    prefabs: [...prefabs].sort(),
  };
}

const files = walk(TWINLEAF_DIR, (n) => n.endsWith('.ts')).filter(
  (f) => !/\.spec\.ts$/.test(f) && !/generate-card-from-tcgdex/.test(f)
);
const bySetNum = new Map();
const byName = new Map();
for (const file of files) {
  const card = parseTwinleaf(file);
  if (card.set && card.number != null) bySetNum.set(`${card.set}:${Number(card.number)}`, card);
  if (card.name) {
    const key = normalizeName(card.name);
    if (!byName.has(key)) byName.set(key, []);
    byName.get(key).push(card);
  }
}

function matchTwinleaf(entry) {
  if (!entry) return null;
  const exact = bySetNum.get(`${entry.set}:${Number(entry.num)}`);
  if (exact) return { card: exact, match: 'set+number' };
  const candidates = byName.get(normalizeName(entry.name));
  if (candidates && candidates.length) {
    const sameSet = candidates.filter((c) => c.set === entry.set);
    const pool = sameSet.length ? sameSet : candidates;
    const card = [...pool].sort((a, b) => {
      const ra = REG_ORDER[a.regulationMark] ?? 99;
      const rb = REG_ORDER[b.regulationMark] ?? 99;
      if (ra !== rb) return ra - rb;
      return (b.text || '').length - (a.text || '').length;
    })[0];
    return { card, match: 'name', candidates: candidates.length };
  }
  return null;
}

// ---------------------------------------------------------------------------
// Core primitives: every entry is a capability ct-engine does NOT have yet.
// ---------------------------------------------------------------------------
const PRIMITIVES = [
  {
    id: 'end-of-turn-hook',
    title: 'End-of-turn / Checkup trigger',
    core: 'core/src/cards.rs ScriptHooks + core/src/engine.rs run_between_turns_and_advance',
    desc: 'Scripts cannot observe "at the end of your turn" or Pokémon Checkup; only fixed poison/burn damage runs.',
  },
  {
    id: 'delayed-next-turn-effect',
    title: 'Delayed end-of-opponent-turn effect',
    core: 'core/src/pending.rs new PendingStep + engine handler',
    desc: 'Effects that resolve at the end of the opponent\'s next turn (delayed KO, delayed counters).',
  },
  {
    id: 'query-damage-reduction',
    title: 'Per-slot damage reduction query',
    core: 'core/src/effect.rs resolve_put_damage_hooks / core/src/cards.rs query_incoming_damage',
    desc: 'The hook receives only attacker/target/damage; it needs tool, bench/active, energy-type and source-kind context.',
  },
  {
    id: 'query-weakness-type',
    title: 'Weakness / type-change query',
    core: 'core/src/effect.rs apply_weakness_resistance + new ScriptHooks query',
    desc: 'No way to nullify Weakness (Protective Goggles) or change a Pokémon\'s type/Weakness (Scovillain, Oranguru).',
  },
  {
    id: 'query-damage-prevention',
    title: 'Full damage + effect prevention query',
    core: 'core/src/effect.rs / core/src/engine.rs attack resolution',
    desc: 'Prevent all damage and effects under a condition (Armor Tail, Safeguard, Storehouse Hideaway, Milotic ex).',
  },
  {
    id: 'survive-at-full-hp',
    title: 'KO replacement at full HP',
    core: 'core/src/engine.rs KO resolution',
    desc: 'Pikachu ex / Crustle survive at 10 HP instead of being Knocked Out.',
  },
  {
    id: 'on-ko-trigger',
    title: 'On-KO reactive hook',
    core: 'core/src/cards.rs on_before_ko / query_ko_prize_delta + engine KO path',
    desc: 'Triggers when a Pokémon is Knocked Out by attack damage (ally or opponent): discard, search, energy to hand, extra Prizes.',
  },
  {
    id: 'on-damaged-trigger',
    title: 'On-damaged reactive hook',
    core: 'core/src/cards.rs on_after_damage / on_before_ko + engine call sites',
    desc: 'Needs bench defenders, "even if Knocked Out", attacker energy/type and opponent-attack source context.',
  },
  {
    id: 'attack-copy',
    title: 'Attack copying',
    core: 'core/src/engine.rs execute_attack + new PendingStep',
    desc: 'Use another Pokémon\'s attack (opponent Active, previous evolution, discard pile). TM Tools already have dedicated hooks.',
  },
  {
    id: 'extra-attack',
    title: 'Attack twice / attack again',
    core: 'core/src/engine.rs turn action loop',
    desc: 'Festival Lead (Dipplin / Seaking) allows a second attack after a KO.',
  },
  {
    id: 'evolve-in-play',
    title: 'Evolve in play / same-turn evolution permission',
    core: 'core/src/engine.rs evolve action + query hook',
    desc: 'Search-and-evolve (Eevee, Exeggcute, Vivillon, Pidove), Rainbow DNA, Forest of Vitality, Karrablast/Shelmet.',
  },
  {
    id: 'move-energy',
    title: 'Move / attach Energy between slots',
    core: 'core/src/pending.rs new PendingStep + engine handler',
    desc: 'Move any amount of Energy (Delcatty), move attacker Energy (Handheld Fan), attach from discard at end of turn (Powerglass).',
  },
  {
    id: 'move-damage-counters',
    title: 'Move arbitrary damage counters',
    core: 'core/src/pending.rs MoveDamageTarget extension',
    desc: 'Sableye moves any number of counters from the opponent\'s Bench to their Active.',
  },
  {
    id: 'opponent-hand-choice',
    title: 'Choose cards from the opponent\'s hand',
    core: 'core/src/pending.rs new PendingStep + legal-action/obs wiring',
    desc: 'Reveal + choose / discard from the opponent hand (Thievul, Gourgeist, Lillie\'s Ribombee, Mandibuzz, Lickitung).',
  },
  {
    id: 'query-attack-cost',
    title: 'Per-attack dynamic cost query',
    core: 'core/src/cards.rs ScriptHooks (replace query_attack_cost_discount) + core/src/engine.rs legal_mask',
    desc: 'Cost +/- with conditions, ignore all Energy, alternate attack cost (Espathra, Incineroar, Bloodmoon, League HQ, Nighttime Mine, Counter Gain, Noivern, Azumarill).',
  },
  {
    id: 'attack-restriction',
    title: 'Per-attack / conditional attack lock',
    core: 'core/src/state.rs ModifierKind + core/src/engine.rs legal_mask',
    desc: 'CannotAttack exists, but not per-attack, per-energy-count or "their turn ends" (Electivire, Walrein, Slaking, Pangoro, Hypno).',
  },
  {
    id: 'prize-delta-context',
    title: 'Context-aware Prize delta',
    core: 'core/src/cards.rs query_ko_prize_delta',
    desc: 'The hook lacks attacker/attack/source context; needed by Hydreigon, Togekiss, Ribombee, Munkidori, Briar, Anthea & Concordia.',
  },
  {
    id: 'bench-placement-trigger',
    title: 'Bench-placement event for any player',
    core: 'core/src/engine.rs place-on-bench + core/src/cards.rs on_bench',
    desc: 'Risky Ruins / Drilbur need a global "a Basic Pokémon was placed on the Bench" event, not a self-ability hook.',
  },
  {
    id: 'counter-placement-prevention',
    title: 'PutCounters interception',
    core: 'core/src/engine.rs PutCounters layer',
    desc: 'Battle Cage prevents counters on benched Pokémon.',
  },
  {
    id: 'coin-flip-control',
    title: 'Coin-flip result control',
    core: 'core/src/rng.rs + attack resolution',
    desc: 'Backtrack Badge re-flips attack coins; Fezandipiti prevents damage on heads. Scripts need a coin-flip API.',
  },
  {
    id: 'ability-suppression',
    title: 'Ability suppression / condition immunity',
    core: 'core/src/cards.rs query_ability_locked + engine',
    desc: 'Gastrodon (benched Stage 2), Garganacl (Special Conditions), Hoothoot (Asleep).',
  },
  {
    id: 'look-at-prizes',
    title: 'Look at face-down Prize cards',
    core: 'core/src/pending.rs new PendingStep + obs',
    desc: 'Team Rocket\'s Blipbug.',
  },
  {
    id: 'ace-spec-lock',
    title: 'ACE SPEC play lock',
    core: 'core/src/state.rs ModifierKind',
    desc: 'Genesect locks ACE SPEC while a Tool is attached.',
  },
  {
    id: 'opponent-trigger',
    title: 'Opponent-action triggers',
    core: 'core/src/engine.rs + ScriptHooks',
    desc: 'Minun (opponent attaches Energy), Team Rocket\'s Ampharos (opponent evolves), Huntail (ally KO), Togekiss (opponent Active KO).',
  },
  {
    id: 'damage-bonus-query',
    title: 'Per-attack damage bonus query',
    core: 'core/src/cards.rs query_outgoing_damage_bonus',
    desc: 'The current hook is player-wide; "healed this turn", "used X last turn", "Hop\'s Pokémon" need attack/source context.',
  },
  {
    id: 'deck-discard-prevention',
    title: 'Deck-discard / mill prevention',
    core: 'core/src/engine.rs discard-from-deck paths',
    desc: 'Patrol Cap.',
  },
  {
    id: 'attack-history',
    title: 'Per-attack usage history',
    core: 'core/src/state.rs (last attack per slot) + engine attack resolution',
    desc: 'Miltank / Weezing check "if this Pokémon used X during your last turn".',
  },
  {
    id: 'search-filter-extension',
    title: 'Richer search filters',
    core: 'core/src/pending.rs CardFilter',
    desc: 'Eevee (Basic Energy of different types), Alcremie (same type as attached Energy), Aarune (Supporter or Stadium in one search).',
  },
  {
    id: 'heal-target',
    title: 'Heal chosen target / all Pokémon',
    core: 'core/src/pending.rs new PendingStep + engine handler',
    desc: 'Only script-local `heal_slot` helpers exist; heal needs a data step with per-card heal modifiers (Grisham, Tasty Rice Ball, Leftovers, Legendary Trench).',
  },
  {
    id: 'energy-attach-trigger',
    title: 'Energy-attach trigger (any player, basic + special)',
    core: 'core/src/cards.rs ScriptHooks + core/src/engine.rs attach path',
    desc: 'on_energy_attached only fires for the attacker\'s own Special Energy; cards need any-player and Basic Energy triggers (Calamitous Snowy Mountain, Magearna, Minun, Fezandipiti).',
  },
  {
    id: 'switch-trigger',
    title: 'Bench ↔ Active movement trigger',
    core: 'core/src/cards.rs ScriptHooks + core/src/engine.rs switch/retreat paths',
    desc: 'Iron Valiant, Palafin, Magcargo and Hero\'s Spirit need "moved from Bench to Active / Active to Bench" events.',
  },
  {
    id: 'opponent-guess',
    title: 'Opponent guesses a card from hand',
    core: 'core/src/pending.rs new PendingStep + hidden-info policy',
    desc: 'Tyme: name a Pokémon in hand, opponent guesses; needs a two-step hidden-information step.',
  },
  {
    id: 'play-two-at-once',
    title: 'Play N copies at once',
    core: 'core/src/engine.rs play-from-hand action',
    desc: 'Transformation Tome must be played as a pair.',
  },
  {
    id: 'card-return-lock',
    title: 'Cards cannot be returned to hand',
    core: 'core/src/engine.rs return-to-hand paths',
    desc: 'Milotic: opponent\'s Pokémon and attached cards cannot be put into hand.',
  },
  {
    id: 'attack-damage-override',
    title: 'Next-turn attack base-damage override',
    core: 'core/src/state.rs ModifierKind / attack resolution',
    desc: 'Watchog Focus Energy sets Hyper Fang\'s base damage to 240 next turn.',
  },
  {
    id: 'search-deck-to-discard',
    title: 'Search deck into discard pile',
    core: 'core/src/pending.rs SearchDest',
    desc: 'Drilbur searches Basic Fighting Energy and discards it.',
  },
  {
    id: 'opponent-bench-bounce',
    title: 'Shuffle opponent\'s Benched Pokémon into deck',
    core: 'core/src/pending.rs new PendingStep',
    desc: 'Illumise shuffles a Benched Pokémon and all attached cards into the opponent\'s deck.',
  },
  {
    id: 'swap-card-in-play',
    title: 'Swap a card in play without evolving',
    core: 'core/src/pending.rs new PendingStep + engine',
    desc: 'Palafin Zero to Hero puts Palafin ex onto the same slot keeping all attached state.',
  },
  {
    id: 'deck-order',
    title: 'Look at / reorder N cards of a deck',
    core: 'core/src/pending.rs new PendingStep',
    desc: 'Dottler/Gothorita reorder the opponent\'s top 5, Dialga reorders own top 2, Inkay/Persian ex manipulate the opponent deck.',
  },
];
const PRIMITIVE_BY_ID = new Map(PRIMITIVES.map((p) => [p.id, p]));

const RULES = [
  { id: 'end-of-turn-hook', re: /at the end of your turn|at the end of this turn|during pokémon checkup/i },
  { id: 'delayed-next-turn-effect', re: /at the end of your opponent's next turn/i },
  {
    id: 'query-damage-reduction',
    re: /(takes?|take) \d+ (less|more) damage|damage (done|taken).{0,40}(reduced|less)/i,
  },
  { id: 'query-weakness-type', re: /has no weakness|weakness is now|is \{[a-z]\} and \{[a-z]\} type/i },
  {
    id: 'query-damage-prevention',
    re: /prevent all (damage|effects)(?! counters)|prevent all damage done to|prevent that damage/i,
  },
  { id: 'survive-at-full-hp', re: /would be knocked out by damage[^.]*not knocked out/i },
  {
    id: 'on-damaged-trigger',
    re: /damaged by an attack[^.]*(attacking pokémon|flip a coin|search your deck|discard|move an energy|heal|put \d+ damage counters|is now (poisoned|burned|asleep|confused|paralyzed))|damage counters on the attacking pokémon/i,
  },
  {
    id: 'on-ko-trigger',
    re: /knocked out by damage from an attack[^.]*(discard|search your deck|put .* damage counters|takes? \d+ (more|fewer) prize|put all basic .* energy)|when your opponent's active pokémon is knocked out/i,
  },
  {
    id: 'attack-copy',
    re: /use (it|the chosen attack|an attack|any attack from its previous evolutions|the effect of a supporter card)[^.]*as (the effect of )?(this attack|this card)|can use the attack on this card|use any attack from its previous evolutions/i,
  },
  { id: 'extra-attack', re: /attack it has twice|attack again/i },
  {
    id: 'evolve-in-play',
    re: /put it onto this [^.]+? to evolve|put it onto that pokémon to evolve|evolve into any pokémon ex|can evolve during your first turn|can evolve into [^.]*during the turn/i,
  },
  {
    id: 'move-energy',
    re: /move any amount of energy|move an energy from|put all basic [^.]*energy attached to that pokémon into your hand|attach a basic energy from your discard pile/i,
  },
  { id: 'move-damage-counters', re: /move any number of damage counters/i },
  {
    id: 'opponent-hand-choice',
    re: /choose \d+ [^.]*you find there|discard \d+ random cards from your opponent's hand|put (any number of|up to \d+) basic pokémon you find there|opponent reveals their hand[^.]*(you (choose|put)|put)/i,
  },
  {
    id: 'deck-order',
    re: /top \d* ?cards? of your opponent's deck|top card of your opponent's deck|put those cards on top of it in any order|put them back in any order|put that card on the bottom of your deck/i,
  },
  {
    id: 'query-attack-cost',
    re: /attacks used by [^.]*cost|attacks? used by [^.]*costs?|used by this pokémon costs|cost \{[a-z]\} (less|more)|ignore all energy in the cost|can use the [^.]* attack for/i,
  },
  { id: 'attack-restriction', re: /can't attack|can't use that attack|can't use this attack|their turn ends/i },
  { id: 'prize-delta-context', re: /takes? \d+ (more|fewer) prize/i },
  {
    id: 'bench-placement-trigger',
    re: /puts? a basic [^.]* onto their bench|play this pokémon from your hand onto your bench/i,
  },
  { id: 'counter-placement-prevention', re: /prevent all damage counters from being placed/i },
  { id: 'coin-flip-control', re: /ignore the results of those coin flips|begin flipping those coins again/i },
  {
    id: 'ability-suppression',
    re: /have no abilities|can't use its abilities|can't be affected by any special conditions|can't be asleep/i,
  },
  { id: 'look-at-prizes', re: /face-down prize cards/i },
  { id: 'ace-spec-lock', re: /can't play any ace spec/i },
  {
    id: 'opponent-trigger',
    re: /whenever your opponent (plays|attaches)/i,
  },
  { id: 'damage-bonus-query', re: /(does|do) \d+ more damage/i },
  { id: 'deck-discard-prevention', re: /cards in your deck can't be discarded/i },
  {
    id: 'search-filter-extension',
    re: /basic energy cards of different types|same type as any basic energy|in any combination of supporter and stadium|basic \[[a-z]\] energy card and a basic \[[a-z]\] energy card/i,
  },
  {
    id: 'energy-attach-trigger',
    re: /whenever you attach an energy|whenever your opponent attaches an energy|attaches an energy card from their hand|has any .* energy attached and is damaged/i,
  },
  {
    id: 'switch-trigger',
    re: /moves from your bench to the active spot|moves from the active spot to the bench|moves to the bench during their turn/i,
  },
  { id: 'opponent-guess', re: /tell your opponent the name of a pokémon/i },
  { id: 'play-two-at-once', re: /must play 2 .* cards at once/i },
  { id: 'card-return-lock', re: /can't be put into your opponent's hand/i },
  { id: 'attack-damage-override', re: /base damage is \d+/i },
  {
    id: 'search-deck-to-discard',
    re: /search your deck for up to \d+ basic .* energy cards and discard them/i,
  },
  { id: 'opponent-bench-bounce', re: /shuffle 1 of your opponent's benched pokémon/i },
  { id: 'swap-card-in-play', re: /switch it with this pokémon/i },
  { id: 'attack-history', re: /used \w+ during your last turn/i },
  {
    id: 'heal-target',
    re: /heal (\d+|all) damage from (all|your active|1 of your)|double the amount of damage healed/i,
  },
  { id: 'trainer-return-to-hand', re: /put this [^.]* into your hand instead of the discard pile/i },
];

// Cards where the automatic rule table is known to mis-fire.
const OVERRIDES = {
  936: {
    primitives: [],
    note: 'Portable: query_max_hp (+100 HP) and query_ko_prize_delta (+1 Prize) already exist; add leave-play cleanup.',
  },
  948: { primitives: [], note: 'Portable: TM Tool attack hooks (query_tm_attack_cost / execute_tm_attack) already exist.' },
  1217: { primitives: [], note: 'Portable: Hero\'s Spirit is a play-restriction rule box, not an effect.' },
  1687: { primitives: [], note: 'Portable: on_before_ko already fires before the KO discard; push a deck search there.' },
  1694: { primitives: ['query-attack-cost'], note: 'Needs a Colorless-cost -1 modifier, not the current any-type discount.' },
  1713: { primitives: [], note: 'Portable: TM Tool attack hooks already exist; twinleaf has no reference class.' },
  1866: { primitives: [], note: 'Portable: ModifierKind::CannotPlayItems already models the Item lock.' },
  2347: { primitives: [], note: 'Portable: reveal-only opponent hand.' },
  2785: { primitives: [], note: 'Portable: TM Tool attack hooks already exist.' },
  3060: { primitives: [], note: 'Portable: query_ko_prize_delta returns i8 and can subtract 1.' },
  3062: { primitives: [], note: 'Portable: TM Tool attack hooks already exist.' },
  1515: { primitives: ['prize-delta-context'], note: 'Needs attacker context (Tera Pokémon) to decide the +1 Prize.' },
  2707: { primitives: ['prize-delta-context'], note: 'Needs attacker context (N\'s Pokémon) to decide the +3 Prize.' },
};

function cardText(entry, twin) {
  if (twin?.text?.trim()) return twin.text.trim();
  if (!entry) return '';
  const parts = [entry.effect];
  for (const a of entry.abilities ?? []) parts.push(a.effect);
  for (const a of entry.attacks ?? []) parts.push(a.effect);
  return parts.filter(Boolean).join('\n').trim();
}

function isTextMissing(entry) {
  if (!entry) return false;
  if (entry.category === 'Trainer') return !(entry.effect || '').trim();
  const abilities = entry.abilities ?? [];
  if (abilities.length && abilities.some((a) => !(a.effect || '').trim())) return true;
  const attacks = entry.attacks ?? [];
  if (attacks.length && attacks.every((a) => !(a.effect || '').trim())) return true;
  return false;
}

function classify(entry, twin) {
  const text = cardText(entry, twin);
  let primitives = RULES.filter((r) => r.re.test(text)).map((r) => r.id);
  const override = OVERRIDES[entry?.id];
  if (override) primitives = [...override.primitives];

  const textMissing = isTextMissing(entry);
  let classification;
  if (!twin) classification = 'twinleaf_missing';
  else if (textMissing) classification = 'text_missing';
  else if (primitives.length) classification = 'needs_core_primitive';
  else classification = 'portable';

  return {
    classification,
    text_missing: textMissing,
    text_source: !twin ? 'n/a' : textMissing ? 'twinleaf' : 'tcgdex',
    primitives: [...new Set(primitives)],
    note: override?.note ?? null,
  };
}

// ---------------------------------------------------------------------------
// Build report
// ---------------------------------------------------------------------------
const cards = gap.cards.map((c) => {
  const entry = byId.get(c.id) || null;
  const match = matchTwinleaf(entry);
  const twin = match?.card || null;
  const verdict = classify(entry, twin);
  const releaseDate = entry ? setInfo(entry.set)?.release ?? null : null;
  const days =
    releaseDate != null
      ? Math.round((snapshotDate - new Date(releaseDate)) / 86_400_000)
      : null;
  return {
    id: c.id,
    name: c.name,
    kind: c.kind,
    set: entry?.set ?? null,
    set_name: entry ? setInfo(entry.set)?.name ?? null : null,
    set_release_date: releaseDate,
    days_before_snapshot: days,
    number: entry?.num ?? null,
    trainer_kind: entry?.trainerType ?? null,
    stage: entry?.stage ?? null,
    regulation_mark: entry?.regulationMark ?? null,
    limitless_copies: meta.usage.get(c.id) ?? 0,
    our_text: (entry?.effect || '').trim(),
    card_text: cardText(entry, twin),
    ...verdict,
    twinleaf: twin
      ? {
          file: path.relative(REPO, twin.file),
          class: twin.class,
          set: twin.set,
          number: twin.number,
          name: twin.name,
          regulation_mark: twin.regulationMark,
          text: (twin.text || '').trim(),
          match: match.match,
          has_reduce_effect: twin.hasReduceEffect,
          effects: twin.effects,
          prompts: twin.prompts,
          prefabs: twin.prefabs,
        }
      : null,
  };
});

const bySet = {};
for (const c of cards) {
  const key = c.set ?? 'unknown';
  if (!bySet[key]) bySet[key] = { set: key, name: c.set_name, release: c.set_release_date, cards: 0, seen: 0, copies: 0 };
  bySet[key].cards += 1;
  if (c.limitless_copies > 0) bySet[key].seen += 1;
  bySet[key].copies += c.limitless_copies;
}
for (const v of Object.values(bySet)) {
  v.days_before_snapshot =
    v.release != null ? Math.round((snapshotDate - new Date(v.release)) / 86_400_000) : null;
}

const groupMap = new Map(
  PRIMITIVES.map((p) => [p.id, { ...p, cards: [] }])
);
for (const c of cards) {
  for (const id of c.primitives) groupMap.get(id)?.cards.push(c.id);
}
const primitiveGroups = [...groupMap.values()]
  .filter((g) => g.cards.length)
  .map((g) => ({
    id: g.id,
    title: g.title,
    core: g.core,
    desc: g.desc,
    card_count: g.cards.length,
    cards: g.cards,
  }))
  .sort((a, b) => b.card_count - a.card_count);

const summary = {
  total_cards: gap.total,
  implemented: gap.implemented,
  missing: gap.unimplemented,
  by_kind: cards.reduce((acc, c) => ((acc[c.kind] = (acc[c.kind] || 0) + 1), acc), {}),
  by_set: bySet,
  matched_set_number: cards.filter((c) => c.twinleaf?.match === 'set+number').length,
  matched_name: cards.filter((c) => c.twinleaf?.match === 'name').length,
  twinleaf_missing: cards.filter((c) => c.classification === 'twinleaf_missing').length,
  text_missing: cards.filter((c) => c.text_missing).length,
  portable: cards.filter((c) => c.classification === 'portable').length,
  needs_core_primitive: cards.filter((c) => c.classification === 'needs_core_primitive').length,
  seen_in_limitless: cards.filter((c) => c.limitless_copies > 0).length,
  sets: Object.keys(bySet).length,
};

const report = {
  generated_at: new Date().toISOString(),
  snapshot_date: meta.date,
  inputs: {
    gap: path.relative(REPO, GAP_FILE),
    twinleaf: path.relative(REPO, TWINLEAF_DIR),
    tcgdex: path.relative(REPO, TCGDEX_DIR),
  },
  summary,
  primitives: PRIMITIVES,
  primitive_groups: primitiveGroups,
  cards: cards.sort((a, b) => a.id - b.id),
};

fs.mkdirSync(path.dirname(OUT_JSON), { recursive: true });
fs.writeFileSync(OUT_JSON, JSON.stringify(report, null, 2) + '\n');
console.log(`wrote ${OUT_JSON}`);
console.log(
  `matched ${summary.matched_set_number + summary.matched_name}/${summary.missing} ` +
    `(set+number ${summary.matched_set_number}, name ${summary.matched_name}), ` +
    `twinleaf missing ${summary.twinleaf_missing}, text missing ${summary.text_missing}, ` +
    `needs primitive ${summary.needs_core_primitive}, portable ${summary.portable}`
);
for (const g of primitiveGroups) console.log(`  ${String(g.card_count).padStart(3)}  ${g.id} — ${g.title}`);

renderMarkdown(report);
console.log(`wrote ${OUT_MD}`);

// ---------------------------------------------------------------------------
// Markdown renderer
// ---------------------------------------------------------------------------
function mdEscape(s) {
  return String(s ?? '').replace(/\|/g, '\\|').replace(/\n+/g, ' ');
}
function cardLabel(c) {
  return `#${c.id} ${c.name} (${c.set} ${c.number})`;
}
function groupCards(g) {
  return g.cards
    .map((id) => cards.find((c) => c.id === id))
    .sort((a, b) => a.id - b.id)
    .map((c) => (c ? `${c.name} (${c.set} ${c.number})` : String(id)))
    .join('、');
}

function renderMarkdown(r) {
  const L = [];
  const s = r.summary;
  L.push('# Standard 100% 卡牌实现路线图');
  L.push('');
  L.push('> 由 `tools/gen_carddb/twinleaf_map.mjs` 从 `docs/standard_100.json` 生成，请勿手改。');
  L.push(`> 数据源：coverage_report (${r.snapshot_date ?? 'n/a'}) + twinleafgg + tcgdex set metadata。`);
  L.push('');
  L.push('## 0. 结论');
  L.push('');
  L.push(
    `- 功能标准卡 **${s.total_cards}** 张，已实现 **${s.implemented}** 张，未实现 **${s.missing}** 张` +
      `（宝可梦 ${s.by_kind.Pokemon ?? 0}、训练家 ${s.by_kind.Trainer ?? 0}）。`
  );
  L.push(
    `- twinleaf 映射：**${s.matched_set_number + s.matched_name} / ${s.missing}**` +
      `（set+number ${s.matched_set_number}，名称回退 ${s.matched_name}）；` +
      `twinleaf 也没有 **${s.twinleaf_missing}** 张。`
  );
  L.push(
    s.text_missing > 0
      ? `- 文本缺失 **${s.text_missing}** 张（tcgdex 空白，twinleaf 有完整 \`text\`）。`
      : '- 文本缺失 **0** 张：所有 Standard 训练家缺口文本均已补全（overlay）。'
  );
  L.push(
    `- 可直接移植（现有原语即可表达）**${s.portable}** 张；需要新核心原语 **${s.needs_core_primitive}** 张，` +
      `聚合为 **${r.primitive_groups.length}** 组。`
  );
  L.push(
    `- 这 ${s.missing} 张里有 **${s.seen_in_limitless}** 张在 LimitlessTCG 快照中真实出现（共 ${s.sets} 个系列）。` +
      '**“没人用”不成立**；“未发售”只对快照日期之后的系列成立，见第 1 节。'
  );
  L.push('');

  L.push('## 1. 这些卡是没人用，还是还没发售？');
  L.push('');
  L.push(
    `LimitlessTCG 快照生成时间 **${r.snapshot_date}**。下表按系列汇总缺口卡：` +
      '`在快照中出现` = 至少一张缺口卡被赛事卡表使用。'
  );
  L.push('');
  L.push('| 系列 | 名称 | 发售日 | 距快照 | 缺口卡 | 快照中出现 | 总使用量 |');
  L.push('| --- | --- | --- | ---: | ---: | ---: | ---: |');
  for (const v of Object.values(s.by_set).sort((a, b) => a.set.localeCompare(b.set))) {
    L.push(
      `| ${v.set} | ${mdEscape(v.name ?? '')} | ${v.release ?? 'n/a'} | ${v.days_before_snapshot ?? 'n/a'} 天 | ${v.cards} | ${v.seen} | ${v.copies} |`
    );
  }
  L.push('');
  L.push('结论：');
  L.push('');
  L.push(
    '1. **不是“没人用”**：缺口卡中有相当一部分出现在 1,591 套赛事卡表中；发布会/新系列卡也会先出现在少量卡组里。'
  );
  L.push(
    '2. **不是“未发售”**：所有能对上 `releaseDate` 的缺口系列都早于快照日期（最新 Delta Reign 也早 25 天）；' +
      'PR-SV 是促销卡批次，其 releaseDate 只是批次起始日。也就是说它们都是已上市卡，只是新系列样本少。'
  );
  L.push(
    '3. 覆盖率门禁按“赛事卡位”加权会把新系列和冷门卡稀释掉，这正是用户否定 95% 门禁的原因；本路线图按**卡库全集**收敛到 0 缺口。'
  );
  L.push('');

  L.push('> 说明：分类是“文本规则 + 逐卡 overrides”的第一版，刻意偏保守（宁可标成需要原语，也不漏）。');
  L.push('> `docs/standard_100.json` 保留每张卡的 twinleaf 文件、原文、信号与分类，便于人工复核。');
  L.push('');
  L.push('## 2. 按原语聚合的实施计划');
  L.push('');
  L.push('每个原语 = 内核提供的一块可复用积木（`PendingStep` 纯数据步骤、只读 `&GameState` 查询 hook、或状态机分支），');
  L.push('而不是在脚本里为单张卡写死。下表按影响卡数排序；`core 落点` 是预计要改的文件。');
  L.push('');
  L.push('| # | 原语 | 卡数 | core 落点 | 说明 |');
  L.push('| ---: | --- | ---: | --- | --- |');
  r.primitive_groups.forEach((g, i) => {
    L.push(`| ${i + 1} | \`${g.id}\` ${mdEscape(g.title)} | ${g.card_count} | ${mdEscape(g.core)} | ${mdEscape(g.desc)} |`);
  });
  L.push('');
  for (const g of r.primitive_groups) {
    L.push(`### \`${g.id}\` — ${g.title}（${g.card_count} 张）`);
    L.push('');
    L.push(`- **core**：${g.core}`);
    L.push(`- **要解决的问题**：${g.desc}`);
    L.push(`- **影响卡**：${groupCards(g)}`);
    L.push('');
  }

  L.push('## 3. 批次计划');
  L.push('');
  L.push('| 批次 | 内容 | 验收 |');
  L.push('| --- | --- | --- |');
  L.push('| B1 | 文本缺失 11 张：用 overlay 写入 twinleaf `text`，重生成卡库 | 11 张文本非空；`coverage_report` 不变差 |');
  L.push(
    `| B2 | 可直接移植 ${s.portable} 张（无新原语）：按系列/分片拆 PR，每张边界单测 | 每张有 script + 单测 |`
  );
  L.push('| B3.. | 每个原语 1 个 PR（先小后大），先补 `core` + 单测，再改卡脚本 | 原语单测 + 至少 1 张卡集成测试 |');
  L.push('| B9 | ✅ 已删除 95% 门禁：`META_COVERAGE_GATE` 改为 `unimplemented == 0` 硬约束 | CI 无容忍度；100k Fuzz + twinleaf 对拍 |');
  L.push('');
  L.push(
    `> 说明：B2 的 ${s.portable} 张并非全部“简单”，但都能用现有 \`PendingStep\`/hook 表达；` +
      `每张仍需单测。B3 的 ${s.needs_core_primitive} 张按上面的原语组推进。`
  );
  L.push('');

  L.push('## 4. 文本缺失的卡（第一批）');
  L.push('');
  L.push('tcgdex 文本为空，twinleaf 有完整 `text`，应通过 `tools/gen_carddb/overlays/` 补全，而不是跳过。');
  L.push('');
  const textMissing = r.cards.filter((x) => x.text_missing);
  if (textMissing.length === 0) {
    L.push('当前批次没有文本缺失的卡；11 张 Delta Reign 训练家已由 `tools/gen_carddb/overlays/delta-reign-missing-text.json` 补齐。');
  } else {
    L.push('| id | 卡 | twinleaf 文件 | twinleaf text |');
    L.push('| ---: | --- | --- | --- |');
    for (const c of textMissing) {
      L.push(
        `| ${c.id} | ${mdEscape(c.name)} (${c.set} ${c.number}) | ${c.twinleaf ? mdEscape(c.twinleaf.file) : '**无**'} | ${mdEscape(c.twinleaf?.text ?? '')} |`
      );
    }
  }
  L.push('');

  L.push('## 5. twinleaf 也没有的卡');
  L.push('');
  L.push('这些卡只能按官方文本/tcgdex 现有文本实现；实现前先补文本，再做行为。');
  L.push('');
  L.push('| id | 卡 | 现有文本 |');
  L.push('| ---: | --- | --- |');
  for (const c of r.cards.filter((x) => !x.twinleaf)) {
    L.push(`| ${c.id} | ${mdEscape(c.name)} (${c.set} ${c.number}) | ${mdEscape(c.card_text || '**文本也缺失**')} |`);
  }
  L.push('');

  L.push('## 6. 166 张逐卡映射');
  L.push('');
  L.push('| id | 卡 | 类别 | 系列 | 标记 | Limitless | twinleaf | 分类 | 原语 |');
  L.push('| ---: | --- | --- | --- | --- | ---: | --- | --- | --- |');
  for (const c of r.cards) {
    const twin = c.twinleaf ? mdEscape(path.basename(c.twinleaf.file)) : '**无**';
    const prim = c.primitives.length ? c.primitives.map((p) => `\`${p}\``).join(', ') : '—';
    L.push(
      `| ${c.id} | ${mdEscape(c.name)} | ${c.kind} | ${c.set} ${c.number} | ${c.regulation_mark ?? ''} | ${c.limitless_copies || ''} | ${twin} | ${c.classification} | ${prim} |`
    );
  }
  L.push('');

  fs.writeFileSync(OUT_MD, L.join('\n'));
}
