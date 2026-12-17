#!/usr/bin/env node
/**
 * Card text template miner for the Standard pool.
 *
 * Reads `tools/gen_carddb/manifest.json` (printed English effect text of every
 * scripted Standard card) and groups texts into normalized templates. The
 * output is a deterministic, honest picture of how much printed text can be
 * captured by repeated templates, intended as input for a future declarative
 * effect DSL and its spec generator.
 *
 * No network, no cache, no LLM. Same manifest in => byte-identical output out.
 *
 * Usage (from the repo root):
 *   node tools/gen_carddb/card_text_clusters.mjs
 *       Analyze, print a summary, and (re)generate docs/CARD_TEXT_TEMPLATES.md.
 *   node tools/gen_carddb/card_text_clusters.mjs --check
 *       Do not write; fail if docs/CARD_TEXT_TEMPLATES.md is stale.
 *   node tools/gen_carddb/card_text_clusters.mjs --self-check
 *       Validate manifest + normalization invariants only; fail loudly.
 *   node tools/gen_carddb/card_text_clusters.mjs --json [path]
 *       Write machine-readable JSON (all templates, examples, slot values).
 *       With no path, print JSON to stdout (human summary goes to stderr).
 *
 * Options:
 *   --manifest <path>  Manifest to read (default: tools/gen_carddb/manifest.json)
 *   --out <path>       Markdown report path (default: docs/CARD_TEXT_TEMPLATES.md)
 *   --top <n>          Templates listed per category in the Markdown report (default: 20)
 *   --help             Show this usage.
 *
 * Normalization is deliberately conservative: it is better to leave a
 * repeated pattern unmerged than to conflate two different effects. Only the
 * placeholders documented in PLACEHOLDER_META are substituted; everything
 * else (verbs, conditions, card names, quantities expressed as words, general
 * singular/plural forms) stays literal.
 */
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import { fileURLToPath } from 'node:url';

const SCRIPT_PATH = fileURLToPath(import.meta.url);
const REPO_ROOT = path.resolve(path.dirname(SCRIPT_PATH), '..', '..');
const DEFAULT_MANIFEST_PATH = path.join(REPO_ROOT, 'tools', 'gen_carddb', 'manifest.json');
const DEFAULT_REPORT_PATH = path.join(REPO_ROOT, 'docs', 'CARD_TEXT_TEMPLATES.md');
const NORMALIZATION_VERSION = 1;
const REPORT_SCHEMA = 'ct-card-text-clusters/v1';
const CATEGORY_ORDER = ['trainer', 'attack', 'ability', 'energy'];
const CATEGORY_META = {
  trainer: { label: 'Trainer effects', short: 'Trainer', description: 'Trainer card `effect` text' },
  attack: { label: 'Attack effects', short: 'Attack', description: 'Attack `effect` text' },
  ability: { label: 'Ability effects', short: 'Ability', description: 'Ability `effect` text' },
  energy: {
    label: 'Energy effects',
    short: 'Energy',
    description: 'Special Energy card `effect` text (the `effect` field is also used by Energy cards)',
  },
};
const REPORT_EXAMPLE_LIMIT = 3;
const JSON_EXAMPLE_LIMIT = 5;
const REPORT_SLOT_VALUE_LIMIT = 8;

// ---------------------------------------------------------------------------
// Placeholder documentation
// ---------------------------------------------------------------------------

const PLACEHOLDER_META = [
  {
    key: 'NUM',
    label: '{NUM}',
    description:
      'Any integer quantity: damage, HP thresholds, card counts, coin counts, costs, card numbers, etc.',
  },
  {
    key: 'ENERGY',
    label: '{ENERGY}',
    description:
      'An energy type symbol. Canonicalized from {G}/{R}/... tokens, [G]/[R]/... alternate notation, HTML energy spans, and spelled-out type names when they qualify Energy or Pokémon.',
  },
  {
    key: 'STATUSES',
    label: '{STATUSES}',
    description:
      'A Special Condition or a conjunction of them (Asleep, Burned, Confused, Poisoned, Paralyzed); the exact phrase and order are kept as the slot value.',
  },
  {
    key: 'POKEMON',
    label: '{POKEMON}',
    description:
      'A Pokémon card-category filter phrase without a determiner/possessor: e.g. "Pokémon", "Basic Pokémon", "Stage 1 Pokémon", "Evolution Pokémon", "Pokémon ex", "{G} Pokémon", "Team Rocket\'s Pokémon".',
  },
  {
    key: 'TARGET',
    label: '{TARGET}',
    description:
      'A Pokémon in play being referred to: e.g. "your opponent\'s Active Pokémon", "this Pokémon", "that Pokémon", "the Pokémon this card is attached to", "the Attacking Pokémon". Determiners/quantifiers such as "1 of", "each of", "all", "both", "up to 2 of" stay outside the placeholder.',
  },
  {
    key: 'TRAINER',
    label: '{TRAINER}',
    description:
      'A Trainer-card category filter: "Item card", "Supporter card", "Stadium card", "Pokémon Tool card", "Trainer card", or a named combination such as "Item or Supporter". Standalone "Stadium" / "Pokémon Tool" (without "card") normalize to the same category.',
  },
  {
    key: 'ENERGY_CARD',
    label: '{ENERGY_CARD}',
    description:
      'An Energy filter phrase: "Energy", "Basic Energy", "Special Energy", "Basic {G} Energy", "{G} Energy", "Team Rocket\'s Energy". Energy type symbols stay visible inside the slot value.',
  },
];
const PLACEHOLDER_KEYS = PLACEHOLDER_META.map((p) => p.key);
const PLACEHOLDER_KEY_SET = new Set(PLACEHOLDER_KEYS);

// ---------------------------------------------------------------------------
// Canonicalization and normalization
// ---------------------------------------------------------------------------

const TYPE_SYMBOLS = Object.freeze({
  Grass: '{G}',
  Fire: '{R}',
  Water: '{W}',
  Lightning: '{L}',
  Psychic: '{P}',
  Fighting: '{F}',
  Darkness: '{D}',
  Metal: '{M}',
  Dragon: '{N}',
  Colorless: '{C}',
});
const TYPE_WORD_ALT = Object.keys(TYPE_SYMBOLS).join('|');
const TYPE_WORD_RE = new RegExp(
  `\\b(?:${TYPE_WORD_ALT})\\b(?=\\s+(?:Energy|Pokémon|Mega Evolution Pokémon))`,
  'g'
);
const HTML_ENERGY_SPAN_RE =
  /<span\b[^>]*class="energy-symbol ([A-Za-z]+)"[^>]*>([\s\S]*?)<\/span>/g;
const HTML_TAG_RE = /<[^>]*>/g;
const SQUARE_ENERGY_RE = /\[([A-Z])\]/g;
const WHITESPACE_RE = /\s+/g;

const ENERGY_TOKEN_SRC = String.raw`\{[A-Z]\}`;
const OWNER_SRC = String.raw`(?:Team Rocket|[A-Z][A-Za-z.'’-]*)'s`;
const STATUS_SRC = String.raw`(?:Asleep|Burned|Confused|Poisoned|Paralyzed)`;
const POKEMON_TAIL_SRC = String.raw`Pokémon(?! Checkup)(?: (?:ex|V))?(?![A-Za-z0-9_])`;

// Qualifiers that can sit between a determiner and "Pokémon" in a target phrase.
const TARGET_QUAL_ITEMS = [
  'Mega Evolution',
  'Stage [12]',
  `non-${ENERGY_TOKEN_SRC}`,
  ENERGY_TOKEN_SRC,
  STATUS_SRC,
  OWNER_SRC,
  'Basic',
  'Evolution',
  'Ancient',
  'Future',
  'Tera',
  'Active',
  'Benched',
  'Attacking',
  'Defending',
  'evolved',
  'other',
  'chosen',
  'newly',
  'new',
];
const TARGET_QUAL_SRC = `(?:(?:${TARGET_QUAL_ITEMS.join('|')})\\s+)*`;
const TARGET_DET_SRC = String.raw`(?:[Yy]our opponent's|[Tt]he opponent's|[Ee]ach player's|[Aa] player's|[Tt]hat player's|[Oo]pponent's|[Pp]layer's|[Yy]our|[Tt]heir|[Tt]he|[Tt]his|[Tt]hat|[Tt]hose|[Tt]hese)`;
const TARGET_LOC_SRC = String.raw`(?:Active|Benched|Attacking|Defending|(?:Asleep|Burned|Confused|Poisoned|Paralyzed))`;
const TARGET_RE = new RegExp(
  String.raw`(?<![A-Za-z0-9_])(?:(?:${TARGET_DET_SRC})\s+${TARGET_QUAL_SRC}${POKEMON_TAIL_SRC}(?: this card is attached to)?|(?:${TARGET_LOC_SRC})\s+${TARGET_QUAL_SRC}${POKEMON_TAIL_SRC}(?: this card is attached to)?)`,
  'g'
);

// Qualifiers for a category phrase with no determiner/possessor.
const CATEGORY_QUAL_ITEMS = [
  'Mega Evolution',
  'Stage [12]',
  `non-${ENERGY_TOKEN_SRC}`,
  ENERGY_TOKEN_SRC,
  OWNER_SRC,
  'Basic',
  'Evolution',
  'Ancient',
  'Future',
  'Tera',
  'evolved',
  'other',
];
const CATEGORY_QUAL_SRC = `(?:(?:${CATEGORY_QUAL_ITEMS.join('|')})\\s+)*`;
const CATEGORY_RE = new RegExp(
  String.raw`(?<![A-Za-z0-9_])${CATEGORY_QUAL_SRC}${POKEMON_TAIL_SRC}`,
  'g'
);

const STATUS_RE = new RegExp(
  String.raw`\b${STATUS_SRC}(?:(?:,? and |, )${STATUS_SRC})*\b`,
  'g'
);
const NUMBER_RE = /\d+/g;

const DETERMINER_WORDS = new Set([
  'your',
  'the',
  'this',
  'that',
  'those',
  'these',
  'their',
  'each',
  'opponent\'s',
  'player\'s',
]);

/**
 * Canonicalize markup, unicode, and alternate energy notation before
 * placeholder substitution. No semantic changes are made here.
 */
export function preNormalize(raw) {
  let t = String(raw);
  // Raw HTML energy spans (e.g. <span class="energy-symbol Fire"...>Fire</span>)
  // are printed energy symbols; map them to the canonical token used elsewhere.
  t = t.replace(HTML_ENERGY_SPAN_RE, (match, type, content) => {
    if (TYPE_SYMBOLS[type]) return TYPE_SYMBOLS[type];
    const trimmed = String(content || '').trim();
    return trimmed;
  });
  // Remaining HTML is formatting only (<em>, <p>); drop the tags, keep content.
  t = t.replace(HTML_TAG_RE, '');
  // Unify whitespace and quote glyphs.
  t = t
    .replace(/[\u00a0\u2007\u202f\u2009]/g, ' ')
    .replace(/[’‘]/g, "'")
    .replace(/[“”]/g, '"');
  // "a"/"an" are phonologically conditioned allomorphs. Only normalize "an"
  // when it directly precedes a card-category phrase that a placeholder can
  // absorb (so "an Energy" / "an Item" / "an Evolution Pokémon" merge with
  // "a Basic Energy" / "a Supporter card" / "a Basic Pokémon"). Ordinary
  // phrases like "an attack" or "an effect" keep their natural printed form.
  t = t.replace(/\ban(?= (?:Energy|Item)\b)/g, 'a');
  t = t.replace(
    /\ban(?= (?:Evolution|Ancient|evolved|Basic|Stage 1|Stage 2|Future|Tera|Mega Evolution|Arven's|Ethan's|Erika's|Iono's|Lillie's|Cynthia's|Steven's|Marnie's|Larry's|Misty's|Hop's|N's|Team Rocket's)(?: [A-Z][A-Za-z.'’-]+)* Pokémon\b)/g,
    'a'
  );
  // Spelled-out type names that qualify Energy or Pokémon ("Fire Energy",
  // "Dragon Pokémon", "Colorless Mega Evolution Pokémon").
  t = t.replace(TYPE_WORD_RE, (match) => TYPE_SYMBOLS[match]);
  // Alternate printed energy notation: [R] / [L] / [C] -> {R} / {L} / {C}.
  t = t.replace(SQUARE_ENERGY_RE, (match, symbol) => `{${symbol}}`);
  return t.replace(WHITESPACE_RE, ' ').trim();
}

function lowerFirstWordIfDeterminer(value) {
  const idx = value.indexOf(' ');
  const first = (idx === -1 ? value : value.slice(0, idx)).toLowerCase();
  if (!DETERMINER_WORDS.has(first)) return value;
  return value.charAt(0).toLowerCase() + value.slice(1);
}

function applyRule(text, rule, slots) {
  return text.replace(rule.re, (match) => {
    const value = rule.value ? rule.value(match) : match;
    if (!slots[rule.ph]) slots[rule.ph] = [];
    slots[rule.ph].push(value);
    return `{${rule.ph}}`;
  });
}

const TRAINER_RULES = [
  {
    // "Item or Supporter cards", "Supporter and Stadium cards"
    re: /\b(?:Item|Supporter|Stadium|Pokémon Tool|Trainer)(?: or | and )(?:Item|Supporter|Stadium|Pokémon Tool|Trainer) cards?\b/g,
    ph: 'TRAINER',
    value: (m) => m.replace(/ cards?$/, ''),
  },
  {
    re: /\b(?:Item|Supporter|Stadium|Trainer|Pokémon Tool) cards?\b/g,
    ph: 'TRAINER',
    value: (m) => `${m.replace(/ cards?$/, '')} card`,
  },
  {
    // Standalone "Pokémon Tool(s)" without the word "card".
    re: /\bPokémon Tools?\b/g,
    ph: 'TRAINER',
    value: () => 'Pokémon Tool card',
  },
  {
    // Standalone "Stadium" (e.g. "a Stadium in play", "discard that Stadium").
    re: /\bStadium\b/g,
    ph: 'TRAINER',
    value: () => 'Stadium card',
  },
];

const ENERGY_CARD_RULES = [
  {
    // "Team Rocket's Energy"
    re: /\b(?:Team Rocket|[A-Z][A-Za-z.'’-]*)'s Energy(?: cards?)?\b/g,
    ph: 'ENERGY_CARD',
    value: (m) => m.replace(/ cards?$/, ''),
  },
  {
    // "Basic {R} Energy card", "{W} Energy", "{G}{G} Energy"
    re: /(?<![A-Za-z0-9_])(?:Basic )?(?:\{[A-Z]\})+ Energy(?: cards?)?\b/g,
    ph: 'ENERGY_CARD',
    value: (m) => m.replace(/ cards?$/, ''),
  },
  {
    re: /\bBasic Energy(?: cards?)?\b/g,
    ph: 'ENERGY_CARD',
    value: () => 'Basic Energy',
  },
  {
    re: /\bSpecial Energy(?: cards?)?\b/g,
    ph: 'ENERGY_CARD',
    value: () => 'Special Energy',
  },
  {
    re: /\bEnergy cards?\b/g,
    ph: 'ENERGY_CARD',
    value: () => 'Energy',
  },
  {
    // Generic "Energy" as an energy filter/unit. Card names such as
    // "Ancient Booster Energy Capsule" are protected so their names stay literal.
    re: /\bEnergy\b(?! Capsules?\b)/g,
    ph: 'ENERGY_CARD',
    value: () => 'Energy',
  },
];

const TARGET_RULES = [
  {
    re: TARGET_RE,
    ph: 'TARGET',
    value: (m) => lowerFirstWordIfDeterminer(m),
  },
];

const POKEMON_RULES = [
  {
    re: CATEGORY_RE,
    ph: 'POKEMON',
    value: (m) => m,
  },
];

const STATUS_RULES = [{ re: STATUS_RE, ph: 'STATUSES', value: (m) => m }];

const FINAL_RULES = [
  {
    // Remaining energy type symbols (costs, "provides {G}{G} Energy", etc.).
    re: new RegExp(ENERGY_TOKEN_SRC, 'g'),
    ph: 'ENERGY',
    value: (m) => m,
  },
  {
    re: NUMBER_RE,
    ph: 'NUM',
    value: (m) => m,
  },
];

/**
 * Normalize one printed effect string into a template plus the values bound to
 * each placeholder occurrence.
 *
 * Rule order matters:
 *   1. Trainer card categories -> {TRAINER}
 *   2. Energy card filters     -> {ENERGY_CARD} (before generic Energy tokens)
 *   3. Target phrases          -> {TARGET}     (before category phrases)
 *   4. Pokémon categories      -> {POKEMON}
 *   5. Special Conditions      -> {STATUSES}   (after target/category so
 *                                              "Poisoned Pokémon" stays a target)
 *   6. Remaining energy tokens -> {ENERGY}
 *   7. Numbers                 -> {NUM}
 * Target/category rules run before energy-token, status, and number
 * substitution so the slot values keep the concrete energy types, status
 * words, and "Stage 1"/"Stage 2" quality as printed.
 *
 * @param {string} raw
 * @returns {{ template: string, slots: Record<string, string[]> }}
 */
export function normalizeText(raw) {
  let text = preNormalize(raw);
  /** @type {Record<string, string[]>} */
  const slots = {};
  for (const rule of TRAINER_RULES) text = applyRule(text, rule, slots);
  for (const rule of ENERGY_CARD_RULES) text = applyRule(text, rule, slots);
  for (const rule of TARGET_RULES) text = applyRule(text, rule, slots);
  for (const rule of POKEMON_RULES) text = applyRule(text, rule, slots);
  for (const rule of STATUS_RULES) text = applyRule(text, rule, slots);
  for (const rule of FINAL_RULES) text = applyRule(text, rule, slots);
  text = text.replace(WHITESPACE_RE, ' ').trim();
  return { template: text, slots };
}

// ---------------------------------------------------------------------------
// Manifest extraction
// ---------------------------------------------------------------------------

function compareStrings(a, b) {
  return a < b ? -1 : a > b ? 1 : 0;
}

function asTrimmedString(value) {
  return typeof value === 'string' ? value.trim() : '';
}

/**
 * Extract every non-empty printed effect text, tagged by category and source.
 * The extraction is deliberately forgiving about missing optional fields; the
 * self-check separately fails if the whole manifest yields zero texts.
 */
export function extractTexts(manifest) {
  const entries = { trainer: [], attack: [], ability: [], energy: [] };
  if (!Array.isArray(manifest)) return entries;
  for (const card of manifest) {
    if (!card || typeof card !== 'object') continue;
    const name = typeof card.name === 'string' ? card.name : '';
    const set = typeof card.set === 'string' ? card.set : '';
    const num = card.num == null ? '' : String(card.num);
    if (card.category === 'Trainer') {
      const raw = asTrimmedString(card.effect);
      if (raw) {
        entries.trainer.push({
          category: 'trainer',
          card: name,
          set,
          num,
          source: 'Trainer effect',
          raw,
        });
      }
    }
    if (card.category === 'Energy') {
      const raw = asTrimmedString(card.effect);
      if (raw) {
        entries.energy.push({
          category: 'energy',
          card: name,
          set,
          num,
          source: 'Energy effect',
          raw,
        });
      }
    }
    for (const ability of Array.isArray(card.abilities) ? card.abilities : []) {
      if (!ability || typeof ability !== 'object') continue;
      const raw = asTrimmedString(ability.effect);
      if (!raw) continue;
      const abilityName = typeof ability.name === 'string' ? ability.name : '';
      entries.ability.push({
        category: 'ability',
        card: name,
        set,
        num,
        source: abilityName ? `Ability: ${abilityName}` : 'Ability',
        raw,
      });
    }
    for (const attack of Array.isArray(card.attacks) ? card.attacks : []) {
      if (!attack || typeof attack !== 'object') continue;
      const raw = asTrimmedString(attack.effect);
      if (!raw) continue;
      const attackName = typeof attack.name === 'string' ? attack.name : '';
      entries.attack.push({
        category: 'attack',
        card: name,
        set,
        num,
        source: attackName ? `Attack: ${attackName}` : 'Attack',
        raw,
      });
    }
  }
  return entries;
}

// ---------------------------------------------------------------------------
// Analysis
// ---------------------------------------------------------------------------

function summarizeCategory(list) {
  const groups = new Map();
  for (const entry of list) {
    const { template, slots } = normalizeText(entry.raw);
    let group = groups.get(template);
    if (!group) {
      group = { template, count: 0, entries: [], slotValues: new Map() };
      groups.set(template, group);
    }
    group.count += 1;
    group.entries.push(entry);
    for (const [key, values] of Object.entries(slots)) {
      let set = group.slotValues.get(key);
      if (!set) {
        set = new Set();
        group.slotValues.set(key, set);
      }
      for (const value of values) set.add(value);
    }
  }

  const templates = [...groups.values()].map((group) => buildTemplateRecord(group));
  templates.sort((a, b) => b.count - a.count || compareStrings(a.template, b.template));

  const texts = list.length;
  const uniqueRawTexts = new Set(list.map((e) => e.raw)).size;
  const repeated = templates.filter((t) => t.count >= 2);
  const textsInRepeated = repeated.reduce((sum, t) => sum + t.count, 0);
  const slotParameterized = repeated.filter((t) => t.distinctRawTexts >= 2);
  const textsInSlotParameterized = slotParameterized.reduce((sum, t) => sum + t.count, 0);
  const exactDuplicateOnly = repeated.filter((t) => t.distinctRawTexts === 1);
  const textsInExactDuplicateOnly = exactDuplicateOnly.reduce((sum, t) => sum + t.count, 0);
  const singletons = templates.filter((t) => t.count === 1);
  const textsInSingletonTemplates = singletons.reduce((sum, t) => sum + t.count, 0);

  return {
    key: null,
    texts,
    uniqueRawTexts,
    templateCount: templates.length,
    repeatedTemplateCount: repeated.length,
    textsInRepeatedTemplates: textsInRepeated,
    repeatCoveragePct: pct(textsInRepeated, texts),
    slotParameterizedTemplateCount: slotParameterized.length,
    textsInSlotParameterizedTemplates: textsInSlotParameterized,
    slotParameterizedCoveragePct: pct(textsInSlotParameterized, texts),
    exactDuplicateOnlyTemplateCount: exactDuplicateOnly.length,
    textsInExactDuplicateOnlyTemplates: textsInExactDuplicateOnly,
    singletonTemplateCount: singletons.length,
    textsInSingletonTemplates,
    templates,
    rawTexts: list,
  };
}

function buildTemplateRecord(group) {
  const sortedEntries = [...group.entries].sort(compareEntries);
  const rawTexts = [...new Set(group.entries.map((e) => e.raw))].sort(compareStrings);
  const slotValues = {};
  for (const key of PLACEHOLDER_KEYS) {
    if (!group.slotValues.has(key)) continue;
    slotValues[key] = [...group.slotValues.get(key)].sort(compareStrings);
  }
  return {
    template: group.template,
    count: group.count,
    distinctRawTexts: rawTexts.length,
    rawTexts,
    slotValues,
    examples: buildExamples(sortedEntries, JSON_EXAMPLE_LIMIT),
    _entries: sortedEntries,
  };
}

function compareEntries(a, b) {
  return (
    compareStrings(a.card, b.card) ||
    compareStrings(a.set, b.set) ||
    compareStrings(a.num, b.num) ||
    compareStrings(a.source, b.source) ||
    compareStrings(a.raw, b.raw)
  );
}

function buildExamples(sortedEntries, limit) {
  const examples = [];
  const seenCards = new Set();
  for (const entry of sortedEntries) {
    if (seenCards.has(entry.card)) continue;
    seenCards.add(entry.card);
    examples.push({
      card: entry.card,
      set: entry.set,
      num: entry.num,
      source: entry.source,
      text: entry.raw,
    });
    if (examples.length >= limit) break;
  }
  return examples;
}

function pct(part, whole) {
  if (!whole) return 0;
  return Math.round((part / whole) * 1000) / 10;
}

function stripInternalFields(categoryStats) {
  const cleanTemplates = categoryStats.templates.map(({ _entries, ...rest }) => rest);
  const { rawTexts, ...rest } = categoryStats;
  return { ...rest, templates: cleanTemplates };
}

// Effect families used by the "priority templates" section. Predicates are
// applied to the raw text (documented in the report); template aggregation is
// by normalized template string across all categories.
const FAMILIES = [
  {
    key: 'deck-search',
    label: 'Deck search / tutoring',
    predicateText: 'raw text contains "search(s) your/their/a/the deck"',
    re: /\bsearch(?:es)? (?:your|their|a|the) deck\b/i,
  },
  {
    key: 'draw',
    label: 'Drawing cards',
    predicateText: 'raw text contains "draw", "draws", or "drawing"',
    re: /\b(?:draw|draws|drawing)\b/i,
  },
  {
    key: 'discard',
    label: 'Discarding',
    predicateText: 'raw text contains "discard", "discards", "discarded", or "discarding"',
    re: /\bdiscard(?:s|ed|ing)?\b/i,
  },
  {
    key: 'energy-attach-move',
    label: 'Attaching / moving Energy',
    predicateText:
      'raw text mentions attach/move within 100 characters before an "Energy" mention',
    re: /\b(?:attach|move)[a-z]*\b[\s\S]{0,100}?\bEnergy\b/i,
  },
  {
    key: 'status',
    label: 'Special Conditions / status',
    predicateText:
      'raw text contains Asleep, Burned, Confused, Poisoned, Paralyzed, or Special Condition(s)',
    re: /\b(?:Asleep|Burned|Confused|Poisoned|Paralyzed|Special Conditions?)\b/,
  },
  {
    key: 'coin-flip',
    label: 'Coin flips',
    predicateText: 'raw text contains "flip" followed within 30 characters by "coin(s)"',
    re: /\bflips?\b[\s\S]{0,30}?\bcoins?\b/i,
  },
  {
    key: 'damage-counters',
    label: 'Damage counters',
    predicateText: 'raw text contains "damage counter(s)"',
    re: /\bdamage counters?\b/i,
  },
  {
    key: 'damage-modifier',
    label: 'Damage modifiers',
    predicateText: 'raw text contains "more damage" or "less damage"',
    re: /\b(?:more|less) damage\b/i,
  },
  {
    key: 'prize-cards',
    label: 'Prize cards',
    predicateText: 'raw text contains "Prize card(s)"',
    re: /\bPrize cards?\b/,
  },
];

function computeFamilyStats(allNormalized) {
  return FAMILIES.map((family) => {
    const matched = allNormalized.filter((item) => family.re.test(item.raw));
    const templateCounts = new Map();
    for (const item of matched) {
      templateCounts.set(item.template, (templateCounts.get(item.template) || 0) + 1);
    }
    const rankedTemplates = [...templateCounts.entries()].sort(
      (a, b) => b[1] - a[1] || compareStrings(a[0], b[0])
    );
    const top = rankedTemplates[0] || null;
    return {
      key: family.key,
      label: family.label,
      predicateText: family.predicateText,
      texts: matched.length,
      coveragePct: pct(matched.length, allNormalized.length),
      templateCount: templateCounts.size,
      topTemplate: top ? { template: top[0], count: top[1] } : null,
      matched,
    };
  });
}

function collectGlobalSlotValueSamples(categories) {
  const values = {};
  for (const key of CATEGORY_ORDER) {
    for (const template of categories[key].templates) {
      for (const [ph, vals] of Object.entries(template.slotValues)) {
        if (!values[ph]) values[ph] = new Set();
        for (const value of vals) values[ph].add(value);
      }
    }
  }
  const result = {};
  for (const key of PLACEHOLDER_KEYS) {
    if (!values[key]) continue;
    result[key] = [...values[key]].sort(compareStrings);
  }
  return result;
}

function collectDataQuirks(entries) {
  const all = [...entries.trainer, ...entries.attack, ...entries.ability];
  return {
    htmlTexts: all.filter((e) => /<[a-z/]/i.test(e.raw)).length,
    htmlEnergySpanTexts: all.filter((e) => e.raw.includes('class="energy-symbol')).length,
    squareEnergyTexts: all.filter((e) => /\[[A-Z]\]/.test(e.raw)).length,
    multilineTexts: all.filter((e) => /\n/.test(e.raw)).length,
    bulletTexts: all.filter((e) => e.raw.includes('•')).length,
    spelledTypeTexts: all.filter((e) =>
      /\b(?:Grass|Fire|Water|Lightning|Psychic|Fighting|Darkness|Metal|Dragon|Colorless)\b\s+(?:Energy|Pokémon|Mega Evolution Pokémon)/.test(
        e.raw
      )
    ).length,
  };
}

function countCrossCategorySharedRawTexts(entries) {
  const byText = new Map();
  for (const key of CATEGORY_ORDER) {
    for (const entry of entries[key]) {
      let set = byText.get(entry.raw);
      if (!set) {
        set = new Set();
        byText.set(entry.raw, set);
      }
      set.add(key);
    }
  }
  let shared = 0;
  for (const set of byText.values()) if (set.size > 1) shared += 1;
  return shared;
}

/**
 * Run the full deterministic analysis.
 */
export function analyzeManifest(manifest, options = {}) {
  const manifestSha256 = options.manifestSha256 || '';
  const manifestPathLabel = options.manifestPathLabel || '';
  const entries = extractTexts(manifest);
  const categories = {};
  for (const key of CATEGORY_ORDER) {
    categories[key] = summarizeCategory(entries[key]);
    categories[key].key = key;
    categories[key].label = CATEGORY_META[key].label;
    categories[key].short = CATEGORY_META[key].short;
    categories[key].description = CATEGORY_META[key].description;
  }

  const allTexts = CATEGORY_ORDER.reduce((sum, key) => sum + categories[key].texts, 0);
  const allUniqueRawTexts = new Set(
    CATEGORY_ORDER.flatMap((key) => entries[key].map((e) => e.raw))
  ).size;
  const allRepeatedTexts = CATEGORY_ORDER.reduce(
    (sum, key) => sum + categories[key].textsInRepeatedTemplates,
    0
  );
  const allSlotParameterizedTexts = CATEGORY_ORDER.reduce(
    (sum, key) => sum + categories[key].textsInSlotParameterizedTemplates,
    0
  );
  const allExactDuplicateTexts = CATEGORY_ORDER.reduce(
    (sum, key) => sum + categories[key].textsInExactDuplicateOnlyTemplates,
    0
  );

  const totals = {
    cards: Array.isArray(manifest) ? manifest.length : 0,
    texts: allTexts,
    uniqueRawTexts: allUniqueRawTexts,
    templateCount: CATEGORY_ORDER.reduce((sum, key) => sum + categories[key].templateCount, 0),
    repeatedTemplateCount: CATEGORY_ORDER.reduce(
      (sum, key) => sum + categories[key].repeatedTemplateCount,
      0
    ),
    textsInRepeatedTemplates: allRepeatedTexts,
    repeatCoveragePct: pct(allRepeatedTexts, allTexts),
    slotParameterizedTemplateCount: CATEGORY_ORDER.reduce(
      (sum, key) => sum + categories[key].slotParameterizedTemplateCount,
      0
    ),
    textsInSlotParameterizedTemplates: allSlotParameterizedTexts,
    slotParameterizedCoveragePct: pct(allSlotParameterizedTexts, allTexts),
    exactDuplicateOnlyTemplateCount: CATEGORY_ORDER.reduce(
      (sum, key) => sum + categories[key].exactDuplicateOnlyTemplateCount,
      0
    ),
    textsInExactDuplicateOnlyTemplates: allExactDuplicateTexts,
    singletonTemplateCount: CATEGORY_ORDER.reduce(
      (sum, key) => sum + categories[key].singletonTemplateCount,
      0
    ),
    textsInSingletonTemplates: CATEGORY_ORDER.reduce(
      (sum, key) => sum + categories[key].textsInSingletonTemplates,
      0
    ),
  };

  const allNormalized = [];
  for (const key of CATEGORY_ORDER) {
    for (const entry of entries[key]) {
      const { template } = normalizeText(entry.raw);
      allNormalized.push({ raw: entry.raw, template, category: key, card: entry.card });
    }
  }
  const families = computeFamilyStats(allNormalized);
  const quirks = collectDataQuirks(entries);
  const crossCategorySharedRawTexts = countCrossCategorySharedRawTexts(entries);
  const globalSlotValues = collectGlobalSlotValueSamples(categories);

  const analysis = {
    schema: REPORT_SCHEMA,
    normalizationVersion: NORMALIZATION_VERSION,
    manifest: {
      path: manifestPathLabel,
      sha256: manifestSha256,
      cards: Array.isArray(manifest) ? manifest.length : 0,
    },
    totals,
    categories,
    families,
    quirks,
    crossCategorySharedRawTexts,
    globalSlotValues,
    allNormalizedCount: allNormalized.length,
  };
  return analysis;
}

// ---------------------------------------------------------------------------
// Self-check
// ---------------------------------------------------------------------------

function checkManifestShape(manifest) {
  const problems = [];
  if (!Array.isArray(manifest)) {
    problems.push('manifest.json is not a JSON array');
    return problems;
  }
  if (manifest.length === 0) problems.push('manifest.json is an empty array');
  return problems;
}

/**
 * Validate analysis invariants. Returns a list of failure descriptions; empty
 * means all checks passed.
 */
export function runSelfChecks(manifest, analysis) {
  const failures = [];
  for (const problem of checkManifestShape(manifest)) failures.push(problem);

  const totalTexts = CATEGORY_ORDER.reduce((sum, key) => sum + analysis.categories[key].texts, 0);
  if (totalTexts === 0) {
    failures.push('manifest.json contains zero non-empty effect texts');
  }

  if (analysis.totals.texts !== totalTexts) {
    failures.push(`totals.texts (${analysis.totals.texts}) !== sum of category texts (${totalTexts})`);
  }

  for (const key of CATEGORY_ORDER) {
    const category = analysis.categories[key];
    const seenTexts = new Set();
    const textToTemplate = new Map();
    let occurrenceCount = 0;
    for (const template of category.templates) {
      occurrenceCount += template.count;
      if (!template.template) {
        failures.push(`${key}: empty normalized template`);
        continue;
      }
      if (template.rawTexts.length !== template.distinctRawTexts) {
        failures.push(`${key}: rawTexts/distinctRawTexts mismatch for ${template.template}`);
      }
      for (const raw of template.rawTexts) {
        seenTexts.add(raw);
        const previous = textToTemplate.get(raw);
        if (previous !== undefined && previous !== template.template) {
          failures.push(
            `${key}: raw text normalizes to multiple templates: ${raw} (${previous} vs ${template.template})`
          );
        }
        textToTemplate.set(raw, template.template);
      }
      if (template.count !== template._entries.length) {
        failures.push(`${key}: count !== entries for ${template.template}`);
      }
      if (template.count < 2 && template.distinctRawTexts !== 1) {
        failures.push(`${key}: singleton template has multiple raw texts: ${template.template}`);
      }
      // Placeholder syntax: only known {PLACEHOLDER} tokens may remain.
      const tokens = [...template.template.matchAll(/\{([^{}]*)\}/g)].map((m) => m[1]);
      for (const token of tokens) {
        if (!PLACEHOLDER_KEY_SET.has(token)) {
          failures.push(`${key}: unknown placeholder {${token}} in ${template.template}`);
        }
      }
      if (/[{}]/.test(template.template.replace(/\{[A-Z_]+\}/g, ''))) {
        failures.push(`${key}: unbalanced/unknown braces in ${template.template}`);
      }
      if (/<[a-z/!]/i.test(template.template)) {
        failures.push(`${key}: HTML tag survived normalization: ${template.template}`);
      }
      if (/\[[A-Z]\]/.test(template.template)) {
        failures.push(`${key}: square-bracket energy token survived: ${template.template}`);
      }
      // Every placeholder in the template must have collected values.
      for (const token of new Set(tokens)) {
        if (!template.slotValues[token] || template.slotValues[token].length === 0) {
          failures.push(`${key}: missing slot values for {${token}} in ${template.template}`);
        }
      }
      // No phantom slot values: every collected slot key must be visible in the
      // template. (A slot consumed into another placeholder's value would be
      // hidden from the template and is therefore not a usable slot.)
      for (const slotKey of Object.keys(template.slotValues)) {
        if (!tokens.includes(slotKey)) {
          failures.push(
            `${key}: slot values for {${slotKey}} collected but not present in template: ${template.template}`
          );
        }
      }
    }
    if (occurrenceCount !== category.texts) {
      failures.push(
        `${key}: summed template occurrences (${occurrenceCount}) !== category texts (${category.texts})`
      );
    }
    const actualRawTexts = new Set(category.rawTexts.map((e) => e.raw));
    for (const raw of actualRawTexts) {
      if (!seenTexts.has(raw)) failures.push(`${key}: raw text not covered by any template: ${raw}`);
    }
    for (const raw of seenTexts) {
      if (!actualRawTexts.has(raw)) failures.push(`${key}: template references unknown raw text: ${raw}`);
    }
    const repeatedSum = category.templates
      .filter((t) => t.count >= 2)
      .reduce((sum, t) => sum + t.count, 0);
    if (repeatedSum !== category.textsInRepeatedTemplates) {
      failures.push(`${key}: repeated-text sum mismatch`);
    }
    const slotParamSum = category.templates
      .filter((t) => t.count >= 2 && t.distinctRawTexts >= 2)
      .reduce((sum, t) => sum + t.count, 0);
    if (slotParamSum !== category.textsInSlotParameterizedTemplates) {
      failures.push(`${key}: slot-parameterized-text sum mismatch`);
    }
    const exactDupSum = category.templates
      .filter((t) => t.count >= 2 && t.distinctRawTexts === 1)
      .reduce((sum, t) => sum + t.count, 0);
    if (exactDupSum !== category.textsInExactDuplicateOnlyTemplates) {
      failures.push(`${key}: exact-duplicate-text sum mismatch`);
    }
    const singletonSum = category.templates
      .filter((t) => t.count === 1)
      .reduce((sum, t) => sum + t.count, 0);
    if (singletonSum !== category.textsInSingletonTemplates) {
      failures.push(`${key}: singleton-text sum mismatch`);
    }
    if (
      repeatedSum + singletonSum !== category.texts ||
      slotParamSum + exactDupSum !== repeatedSum
    ) {
      failures.push(`${key}: coverage partitions do not add up to category texts`);
    }
  }
  return failures;
}

// ---------------------------------------------------------------------------
// Markdown report
// ---------------------------------------------------------------------------

function mdCode(value) {
  return '`' + String(value).replace(/`/g, '\\`') + '`';
}

function mdTableCellCode(value) {
  return '`' + String(value).replace(/\|/g, '\\|').replace(/`/g, '\\`') + '`';
}

function mdTableCell(value) {
  return String(value).replace(/\|/g, '\\|');
}

function formatPct(value) {
  return `${value.toFixed(1)}%`;
}

function formatNumber(value) {
  return String(Math.trunc(Number(value))).replace(/\B(?=(\d{3})+(?!\d))/g, ',');
}

function formatValueSample(values, limit) {
  const shown = values.slice(0, limit).map(mdTableCellCode);
  if (values.length > limit) shown.push(`… (${values.length} total)`);
  return shown.join(', ');
}

function renderExampleCards(template) {
  return template.examples
    .slice(0, REPORT_EXAMPLE_LIMIT)
    .map((e) => e.card)
    .join(', ');
}

function renderPlaceholderTable(analysis) {
  const lines = [];
  lines.push('| Placeholder | Meaning | Observed values in this corpus |');
  lines.push('| :--- | :--- | :--- |');
  for (const meta of PLACEHOLDER_META) {
    const rawValues = analysis.globalSlotValues[meta.key] || [];
    const values =
      meta.key === 'NUM'
        ? [...rawValues].sort((a, b) => Number(a) - Number(b) || compareStrings(a, b))
        : rawValues;
    const sample =
      values.length === 0
        ? '_(none)_'
        : meta.key === 'NUM'
          ? `${formatValueSample(values.slice(0, REPORT_SLOT_VALUE_LIMIT), REPORT_SLOT_VALUE_LIMIT)} — ${values.length} distinct values`
          : formatValueSample(values, REPORT_SLOT_VALUE_LIMIT);
    lines.push(`| ${mdTableCellCode(meta.label)} | ${mdTableCell(meta.description)} | ${sample} |`);
  }
  return lines.join('\n');
}

function renderHeadlineTables(analysis) {
  const lines = [];
  lines.push('### Coverage by category');
  lines.push('');
  lines.push(
    '| Category | Texts | Unique raw texts | Templates | Repeated templates (≥ 2) | Texts in repeated templates | Repeat coverage |'
  );
  lines.push('| :--- | ---: | ---: | ---: | ---: | ---: | ---: |');
  for (const key of CATEGORY_ORDER) {
    const c = analysis.categories[key];
    lines.push(
      `| ${c.short} | ${formatNumber(c.texts)} | ${formatNumber(c.uniqueRawTexts)} | ${formatNumber(c.templateCount)} | ${formatNumber(c.repeatedTemplateCount)} | ${formatNumber(c.textsInRepeatedTemplates)} | ${formatPct(c.repeatCoveragePct)} |`
    );
  }
  const t = analysis.totals;
  lines.push(
    `| **Total (sum of categories)** | **${formatNumber(t.texts)}** | **${formatNumber(t.uniqueRawTexts)}** | **${formatNumber(t.templateCount)}** | **${formatNumber(t.repeatedTemplateCount)}** | **${formatNumber(t.textsInRepeatedTemplates)}** | **${formatPct(t.repeatCoveragePct)}** |`
  );
  lines.push('');
  lines.push(
    `Global unique raw texts across all categories: **${formatNumber(t.uniqueRawTexts)}** (${formatNumber(analysis.crossCategorySharedRawTexts)} texts appear in more than one category and are mined once per category, so category unique counts do not sum to the global unique count).`
  );
  lines.push('');
  lines.push('### How much is genuine slot generalization?');
  lines.push('');
  lines.push(
    'Repeat coverage alone can be inflated by identical text printed on several cards. The table below separates a repeated template with only **one** distinct raw text (exact duplicate reuse) from a repeated template covering **two or more** distinct raw texts (the difference must lie in placeholder slots).'
  );
  lines.push('');
  lines.push(
    '| Category | Slot-parameterized templates (≥ 2 raw texts) | Texts in them | Exact-duplicate-only templates | Texts in them | Singleton templates | Texts in them | Slot-parameterized coverage |'
  );
  lines.push('| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |');
  for (const key of CATEGORY_ORDER) {
    const c = analysis.categories[key];
    lines.push(
      `| ${c.short} | ${formatNumber(c.slotParameterizedTemplateCount)} | ${formatNumber(c.textsInSlotParameterizedTemplates)} | ${formatNumber(c.exactDuplicateOnlyTemplateCount)} | ${formatNumber(c.textsInExactDuplicateOnlyTemplates)} | ${formatNumber(c.singletonTemplateCount)} | ${formatNumber(c.textsInSingletonTemplates)} | ${formatPct(c.slotParameterizedCoveragePct)} |`
    );
  }
  lines.push(
    `| **Total** | **${formatNumber(t.slotParameterizedTemplateCount)}** | **${formatNumber(t.textsInSlotParameterizedTemplates)}** | **${formatNumber(t.exactDuplicateOnlyTemplateCount)}** | **${formatNumber(t.textsInExactDuplicateOnlyTemplates)}** | **${formatNumber(t.singletonTemplateCount)}** | **${formatNumber(t.textsInSingletonTemplates)}** | **${formatPct(t.slotParameterizedCoveragePct)}** |`
  );
  return lines.join('\n');
}

function renderTopTemplates(analysis, topN) {
  const lines = [];
  for (const key of CATEGORY_ORDER) {
    const c = analysis.categories[key];
    const shown = c.templates.slice(0, topN);
    lines.push(`### ${c.label} (top ${shown.length} of ${formatNumber(c.templateCount)})`);
    lines.push('');
    if (c.templates.length === 0) {
      lines.push('_No texts in this category._');
      lines.push('');
      continue;
    }
    lines.push(
      `Source: ${c.description}. Count = number of effect texts matching the template; Raw variants = distinct raw texts; examples are distinct card names, sorted.`
    );
    lines.push('');
    lines.push('| # | Count | Raw variants | Template | Example cards |');
    lines.push('| ---: | ---: | ---: | :--- | :--- |');
    shown.forEach((template, index) => {
      lines.push(
        `| ${index + 1} | ${formatNumber(template.count)} | ${formatNumber(template.distinctRawTexts)} | ${mdTableCellCode(template.template)} | ${mdTableCell(renderExampleCards(template))} |`
      );
    });
    lines.push('');
  }
  return lines.join('\n');
}

function renderPrioritySection(analysis) {
  const lines = [];
  lines.push(
    'Families are selected by simple, documented predicates over the **raw** text (so a family is not affected by placeholder choices); template counts aggregate by normalized template string across all categories. Percentages are of all effect texts.'
  );
  lines.push('');
  lines.push('| Effect family | Predicate | Texts | % of all texts | Distinct templates | Most common template (count) |');
  lines.push('| :--- | :--- | ---: | ---: | ---: | :--- |');
  for (const family of analysis.families) {
    const top = family.topTemplate
      ? `${mdTableCellCode(family.topTemplate.template)} (${formatNumber(family.topTemplate.count)}×)`
      : '_none_';
    lines.push(
      `| ${mdTableCell(family.label)} | ${mdTableCell(family.predicateText)} | ${formatNumber(family.texts)} | ${formatPct(family.coveragePct)} | ${formatNumber(family.templateCount)} | ${top} |`
    );
  }
  lines.push('');

  // Concrete priority templates: for each family, show its most common template
  // plus aggregate slot values for that exact template across all categories.
  const templateAgg = new Map();
  for (const key of CATEGORY_ORDER) {
    for (const template of analysis.categories[key].templates) {
      let agg = templateAgg.get(template.template);
      if (!agg) {
        agg = { template: template.template, count: 0, rawTexts: new Set(), slotValues: new Map() };
        templateAgg.set(template.template, agg);
      }
      agg.count += template.count;
      for (const raw of template.rawTexts) agg.rawTexts.add(raw);
      for (const [ph, values] of Object.entries(template.slotValues)) {
        let set = agg.slotValues.get(ph);
        if (!set) {
          set = new Set();
          agg.slotValues.set(ph, set);
        }
        for (const value of values) set.add(value);
      }
    }
  }

  const selected = [];
  const seenTemplates = new Set();
  for (const family of analysis.families) {
    if (!family.topTemplate) continue;
    if (seenTemplates.has(family.topTemplate.template)) continue;
    seenTemplates.add(family.topTemplate.template);
    selected.push({ family, agg: templateAgg.get(family.topTemplate.template) });
  }

  lines.push('### Concrete first targets for a declarative DSL');
  lines.push('');
  lines.push(
    'One high-frequency template per family above, with the observed slot values for that template aggregated across categories. These are textual templates only: they describe structure, not whether the current engine scripts implement the effect correctly.'
  );
  lines.push('');
  for (const { family, agg } of selected) {
    const slotParts = [];
    for (const meta of PLACEHOLDER_META) {
      if (!agg.slotValues.has(meta.key)) continue;
      const values = [...agg.slotValues.get(meta.key)].sort(compareStrings);
      slotParts.push(
        `${mdCode(meta.label)} → ${formatValueSample(values, 6)}`
      );
    }
    lines.push(`- **${family.label}** — ${mdCode(agg.template)}`);
    lines.push(
      `  ${formatNumber(agg.count)} texts (${formatNumber(agg.rawTexts.size)} distinct ${agg.rawTexts.size === 1 ? 'raw text' : 'raw texts'}).` +
        (slotParts.length ? ` Slots: ${slotParts.join('; ')}.` : '')
    );
  }
  lines.push('');
  return lines.join('\n');
}

function renderQuirks(analysis) {
  const q = analysis.quirks;
  const lines = [];
  lines.push('| Quirk in printed text | Texts affected | Handling |');
  lines.push('| :--- | ---: | :--- |');
  lines.push(
    `| Contains raw HTML markup (e.g. \`<em>\`, \`<p>\`, energy \`<span>\`) | ${formatNumber(q.htmlTexts)} | Energy spans canonicalized to type tokens; other tags stripped, text kept |`
  );
  lines.push(
    `| HTML energy spans (\`<span class="energy-symbol …">\`) | ${formatNumber(q.htmlEnergySpanTexts)} | Canonicalized to the matching type token |`
  );
  lines.push(
    `| Alternate energy notation \`[R]\`, \`[L]\`, \`[C]\` | ${formatNumber(q.squareEnergyTexts)} | Canonicalized to \`{R}\`, \`{L}\`, \`{C}\` |`
  );
  lines.push(
    `| Spelled-out type name before Energy/Pokémon ("Fire Energy", "Dragon Pokémon") | ${formatNumber(q.spelledTypeTexts)} | Canonicalized to the matching type token |`
  );
  lines.push(
    `| Line breaks (multi-clause or bulleted effects) | ${formatNumber(q.multilineTexts)} | Collapsed to single spaces; bullet character kept |`
  );
  lines.push(`| Bullet character \`•\` | ${formatNumber(q.bulletTexts)} | Kept as a literal character |`);
  return lines.join('\n');
}

function renderCaveats(analysis) {
  const t = analysis.totals;
  const lines = [];
  lines.push(
    `1. **Coverage is text-level, not card-level.** Counts are effect texts: a text shared by several cards (or several attacks/Abilities) counts once per occurrence. ${formatNumber(t.texts)} texts come from ${formatNumber(t.cards)} cards in the manifest; the ${formatNumber(t.textsInRepeatedTemplates)} texts in repeated templates equal ${formatPct(t.repeatCoveragePct)} of texts.`
  );
  lines.push(
    '2. **The most common templates are not the whole story.** The full template list (including singletons) is available through `--json`; the Markdown report only lists the top templates per category.'
  );
  lines.push(
    `3. **Repeat coverage mixes duplicate reuse and slot generalization.** Of the ${formatNumber(t.textsInRepeatedTemplates)} texts in repeated templates, ${formatNumber(t.textsInExactDuplicateOnlyTemplates)} are in templates with a single raw text (the same wording printed more than once) and ${formatNumber(t.textsInSlotParameterizedTemplates)} are in templates covering at least two distinct raw texts (the wording differs only in placeholder slots). The second group is the measure of what placeholder normalization contributes; as a share of all texts it is ${formatPct(t.slotParameterizedCoveragePct)}.`
  );
  lines.push(
    '4. **Deliberate under-merging.** Placeholders cover only the categories documented above. The normalizer does not merge different verbs or conditions (`shuffle into your deck` vs `put on the bottom of your deck` vs `attach`), does not decompose multi-clause or multi-paragraph effects into separate primitives (so a repeated clause inside otherwise unique texts, such as the first sentence of several Energy cards, does not become a shared template), leaves card names and named-mechanic references literal (`Ancient Booster Energy Capsule`, `Pokémon Checkup`, `Rule Box`, `Special Conditions`), does not normalize most singular/plural forms, and does not spell out number words. These cases stay as separate templates even when they are semantically similar.'
  );
  lines.push(
    '5. **Known false-merge risks.** A repeated template can group effects whose only difference is a slot value; the slot values must be read to see the actual filter. In particular:'
  );
  lines.push(
    '   - `{POKEMON}` merges category filters such as `Basic Pokémon`, `Evolution Pokémon`, `Pokémon ex`, `{G} Pokémon`, and owner-qualified phrases such as `Team Rocket\'s Pokémon`; owner names and type symbols survive only in the slot value.'
  );
  lines.push(
    '   - `{TARGET}` merges target phrases such as `your opponent\'s Active Pokémon`, `this Pokémon`, `the Defending Pokémon`, and `the Pokémon this card is attached to`; quantifiers (`1 of`, `each of`, `all`, `both`) are kept outside the placeholder, and the full target phrase is the slot value.'
  );
  lines.push(
    '   - `{ENERGY_CARD}` merges energy filters such as `Energy`, `Basic Energy`, `Special Energy`, `Basic {G} Energy`, and `{G} Energy`; the concrete filter/type survives only in the slot value.'
  );
  lines.push(
    '   - `{TRAINER}` merges Trainer-card category filters such as `Item card`, `Supporter card`, `Stadium card`, `Pokémon Tool card`, `Trainer card`, and combinations such as `Item or Supporter`; the concrete category survives only in the slot value.'
  );
  lines.push(
    '   - `{ENERGY}` collapses all energy types, and `{NUM}` collapses all numeric quantities; both are meaningful parameters, not interchangeable values. Energy symbols (including Dragon `{N}`) appear only inside slot values, never as template placeholders.'
  );
  lines.push(
    '   - `{STATUSES}` preserves the exact status phrase and order as its slot value, but `Confused` and `Poisoned` share the same template shape as a single condition of the same sentence.'
  );
  lines.push(
    '   - Pronoun/referent phrases are also `{TARGET}` values. For example, `for each damage counter on {TARGET}` can be a counter on the attacker (`this Pokémon`) or on the target (`that Pokémon`); the template alone does not distinguish them, so the slot value must be read.'
  );
  lines.push(
    '   - Slot values are per-template sets, not positional bindings: when a template repeats a placeholder (for example two `{ENERGY}` slots in `it is {ENERGY} and {ENERGY} type`), only the set of values seen for that placeholder is reported. Individual occurrences are visible in `raw_texts` and `examples` in the JSON output.'
  );
  lines.push(
    `6. **Coverage is a textual upper bound for reuse, not a semantic guarantee.** Templates identify repeated wording; they do not prove that the current hand-written scripts implement the wording correctly or completely.`
  );
  lines.push(
    `7. **Rules are versioned and input-bound.** Normalization version ${NORMALIZATION_VERSION}; the report records the manifest SHA-256 so stale numbers are detectable. Changing normalization rules changes counts and requires regenerating this report.`
  );
  lines.push(
    '8. **Categories are mined separately.** A text that appears as both a Trainer effect and an Attack effect is counted in both categories; the category totals are sums, not cross-category deduplication. Energy-card `effect` texts are reported as a fourth category (see "Headline numbers").'
  );
  lines.push(
    '9. **English printed text only.** The manifest holds English text; localized prints are not considered.'
  );
  return lines.join('\n');
}

export function generateReport(analysis, options = {}) {
  const topN = options.topN || 20;
  const t = analysis.totals;
  const lines = [];
  lines.push('# Card Text Templates');
  lines.push('');
  lines.push(
    '<!-- Generated by `node tools/gen_carddb/card_text_clusters.mjs`; do not edit by hand. -->'
  );
  lines.push('');
  lines.push(
    'Deterministic mining of the printed English effect text in `tools/gen_carddb/manifest.json` into reusable text templates, for planning a declarative effect DSL. This is pure text mining: no LLM, no network, no cache.'
  );
  lines.push('');
  lines.push(`- Manifest: ${mdCode(analysis.manifest.path)} (${formatNumber(t.cards)} card records)`);
  lines.push(`- Manifest SHA-256: ${mdCode(analysis.manifest.sha256)}`);
  lines.push(`- Normalization version: ${NORMALIZATION_VERSION}`);
  lines.push(`- Report schema: ${mdCode(REPORT_SCHEMA)}`);
  lines.push(`- Regenerate with: ${mdCode('node tools/gen_carddb/card_text_clusters.mjs')}`);
  lines.push('');
  lines.push('## Headline numbers');
  lines.push('');
  lines.push(
    `The manifest yields **${formatNumber(t.texts)} non-empty effect texts** (Trainer ${formatNumber(analysis.categories.trainer.texts)}, Attack ${formatNumber(analysis.categories.attack.texts)}, Ability ${formatNumber(analysis.categories.ability.texts)}, Energy ${formatNumber(analysis.categories.energy.texts)}) across ${formatNumber(t.cards)} cards, with **${formatNumber(t.uniqueRawTexts)} distinct raw texts**.`
  );
  lines.push('');
  lines.push(
    `They normalize into **${formatNumber(t.templateCount)} templates** (categories mined separately). **${formatNumber(t.textsInRepeatedTemplates)} texts (${formatPct(t.repeatCoveragePct)})** sit in templates that occur at least twice; **${formatNumber(t.textsInSlotParameterizedTemplates)} texts (${formatPct(t.slotParameterizedCoveragePct)})** sit in repeated templates that cover two or more distinct raw texts.`
  );
  lines.push('');
  lines.push(
    `The manifest's \`effect\` field carries printed text for both Trainer cards and Special Energy cards. To cover all printed effect text, the ${formatNumber(analysis.categories.energy.texts)} Energy-card \`effect\` texts are mined as their own **Energy** category rather than being folded into Trainer effects; Attack and Ability texts come from \`attacks[].effect\` and \`abilities[].effect\`.`
  );
  lines.push('');
  lines.push(renderHeadlineTables(analysis));
  lines.push('');
  lines.push('## Normalization method');
  lines.push('');
  lines.push('Each printed text goes through this fixed pipeline:');
  lines.push('');
  lines.push(
    '1. **Canonicalize markup and notation.** Raw HTML energy spans (`<span class="energy-symbol …">`) become type tokens; other HTML tags are stripped while their text is kept. Unicode whitespace and quote glyphs are unified. `[R]`/`[L]`/`[C]` become `{R}`/`{L}`/`{C}`. Spelled-out type names qualifying Energy or Pokémon (`Fire Energy`, `Dragon Pokémon`, `Colorless … Pokémon`) become type tokens. `an` becomes `a` only before card-category phrases that a placeholder can absorb (`an Energy`, `an Item`, `an Evolution Pokémon`, an owner-qualified Pokémon); ordinary phrases such as `an attack` and `an effect` keep their printed form. Whitespace is collapsed.'
  );
  lines.push(
    '2. **Substitute placeholders in a fixed order:** Trainer card categories → Energy card filters → target phrases → Pokémon category phrases → Special Conditions → remaining energy tokens → numbers. `{TARGET}` and `{POKEMON}` run before energy-token, status, and number substitution so their slot values retain the concrete energy type, status word, and `Stage 1`/`Stage 2` quality (for example, `the Poisoned Pokémon this card is attached to` becomes a `{TARGET}` value rather than a separate status slot).'
  );
  lines.push(
    '3. **Group by normalized template, separately per category** (Trainer effect, Attack effect, Ability effect, Energy effect). Groups are sorted by occurrence count descending, then by template string. Examples and slot values are sorted deterministically.'
  );
  lines.push('');
  lines.push('### Placeholders');
  lines.push('');
  lines.push(renderPlaceholderTable(analysis));
  lines.push('');
  lines.push(
    'Slot values (in the JSON output and in the priority section below) are canonicalized labels: for example `Item card` for both `Item card` and `Item cards`; `Basic Energy` for `Basic Energy` and `Basic Energy card`; energy symbols and status words inside values remain as printed (`{G}`, `{R}`, `Poisoned`, …). Template placeholders are always multi-letter (`{NUM}`, `{ENERGY}`, …); single-letter braces such as `{G}` or `{N}` appear only inside slot values and denote energy types (Dragon is `{N}`).'
  );
  lines.push('');
  lines.push('### Data quirks in the printed text');
  lines.push('');
  lines.push(renderQuirks(analysis));
  lines.push('');
  lines.push(`## Top ${topN} templates per category`);
  lines.push('');
  lines.push(renderTopTemplates(analysis, topN));
  lines.push('## Priority templates for a declarative DSL');
  lines.push('');
  lines.push(renderPrioritySection(analysis));
  lines.push('## Caveats and limits');
  lines.push('');
  lines.push(renderCaveats(analysis));
  lines.push('');
  lines.push('## Reproducing and checking');
  lines.push('');
  lines.push('```bash');
  lines.push('# Regenerate this report from the manifest');
  lines.push('node tools/gen_carddb/card_text_clusters.mjs');
  lines.push('');
  lines.push('# Verify the checked-in report is byte-identical to a fresh run (CI-friendly)');
  lines.push('node tools/gen_carddb/card_text_clusters.mjs --check');
  lines.push('');
  lines.push('# Validate manifest + normalization invariants only');
  lines.push('node tools/gen_carddb/card_text_clusters.mjs --self-check');
  lines.push('');
  lines.push('# Write full machine-readable output for a spec generator');
  lines.push('node tools/gen_carddb/card_text_clusters.mjs --json /tmp/card_text_clusters.json');
  lines.push('```');
  lines.push('');
  lines.push(
    'The JSON output (`--json`, schema `ct-card-text-clusters/v1`) contains every template, including singletons, with counts, distinct raw texts, per-placeholder slot values, and examples (card, set, number, source, raw text). It is generated deterministically and is not checked in.'
  );
  lines.push('');
  return lines.join('\n');
}

// ---------------------------------------------------------------------------
// JSON output
// ---------------------------------------------------------------------------

export function buildJson(analysis) {
  const categories = {};
  for (const key of CATEGORY_ORDER) {
    categories[key] = stripInternalFields(analysis.categories[key]);
    delete categories[key].key;
    delete categories[key].label;
    delete categories[key].short;
    delete categories[key].description;
  }
  return {
    schema: REPORT_SCHEMA,
    normalization_version: NORMALIZATION_VERSION,
    manifest: analysis.manifest,
    placeholders: PLACEHOLDER_META.map((p) => ({
      placeholder: p.label,
      key: p.key,
      description: p.description,
    })),
    totals: analysis.totals,
    categories,
    families: analysis.families.map(({ matched, ...rest }) => rest),
    data_quirks: analysis.quirks,
    cross_category_shared_raw_texts: analysis.crossCategorySharedRawTexts,
  };
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

function parseArgs(argv) {
  const options = {
    manifest: null,
    out: null,
    top: 20,
    json: null,
    jsonToStdout: false,
    check: false,
    selfCheck: false,
    help: false,
  };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === '--help' || arg === '-h') {
      options.help = true;
    } else if (arg === '--check') {
      options.check = true;
    } else if (arg === '--self-check') {
      options.selfCheck = true;
    } else if (arg === '--manifest' || arg.startsWith('--manifest=')) {
      const value = arg.includes('=') ? arg.slice(arg.indexOf('=') + 1) : argv[++i];
      if (!value) throw new Error('--manifest requires a path');
      options.manifest = value;
    } else if (arg === '--out' || arg.startsWith('--out=')) {
      const value = arg.includes('=') ? arg.slice(arg.indexOf('=') + 1) : argv[++i];
      if (!value) throw new Error('--out requires a path');
      options.out = value;
    } else if (arg === '--top' || arg.startsWith('--top=')) {
      const value = arg.includes('=') ? arg.slice(arg.indexOf('=') + 1) : argv[++i];
      const parsed = Number(value);
      if (!Number.isInteger(parsed) || parsed < 1) throw new Error('--top requires a positive integer');
      options.top = parsed;
    } else if (arg === '--json' || arg.startsWith('--json=')) {
      if (arg.includes('=')) {
        const value = arg.slice(arg.indexOf('=') + 1);
        if (!value) throw new Error('--json= requires a path');
        options.json = value;
      } else {
        const next = argv[i + 1];
        if (next && !next.startsWith('-')) {
          options.json = next;
          i += 1;
        } else {
          options.jsonToStdout = true;
        }
      }
    } else {
      throw new Error(`unknown argument: ${arg}`);
    }
  }
  return options;
}

const USAGE = `Usage: node tools/gen_carddb/card_text_clusters.mjs [options]

Reads tools/gen_carddb/manifest.json and mines printed effect text into
deterministic templates. Regenerates docs/CARD_TEXT_TEMPLATES.md by default.

Options:
  --manifest <path>   Manifest to read (default: tools/gen_carddb/manifest.json)
  --out <path>        Markdown report path (default: docs/CARD_TEXT_TEMPLATES.md)
  --top <n>           Templates listed per category in the report (default: 20)
  --json [<path>]     Write full machine-readable JSON; with no path, print it to stdout
  --check             Do not write; fail if the checked-in report is stale
  --self-check        Run manifest + normalization self-checks only
  --help              Show this help
`;

function fail(message) {
  console.error(`SELF-CHECK FAILED: ${message}`);
  process.exitCode = 1;
}

function readManifest(manifestPath) {
  if (!fs.existsSync(manifestPath)) {
    throw new Error(`manifest not found: ${manifestPath}`);
  }
  const raw = fs.readFileSync(manifestPath, 'utf8');
  let parsed;
  try {
    parsed = JSON.parse(raw);
  } catch (error) {
    throw new Error(`manifest is not valid JSON (${manifestPath}): ${error.message}`);
  }
  const sha256 = crypto.createHash('sha256').update(raw, 'utf8').digest('hex');
  return { manifest: parsed, sha256 };
}

function displayPath(target) {
  const relative = path.relative(REPO_ROOT, target);
  if (!relative.startsWith('..') && !path.isAbsolute(relative)) return relative.split(path.sep).join('/');
  return target;
}

function printSelfCheckPasses(analysis, log = console.log) {
  const t = analysis.totals;
  log(
    `PASS manifest parsed: ${formatNumber(t.cards)} cards, ${formatNumber(t.texts)} non-empty effect texts`
  );
  log(
    `PASS texts accounted for: ${formatNumber(t.texts)} across ${formatNumber(t.templateCount)} templates`
  );
  log('PASS placeholders well-formed; no HTML tags or alternate energy tokens survived');
  log('PASS slot values collected for every placeholder occurrence, with no phantom slots');
  log('PASS category totals and repeated/slot-parameterized sums are consistent');
}

function printSummary(analysis, options) {
  const t = analysis.totals;
  const lines = [];
  lines.push('Card text template mining');
  lines.push(
    `  manifest: ${analysis.manifest.path} (sha256 ${analysis.manifest.sha256.slice(0, 12)}…, ${formatNumber(t.cards)} cards)`
  );
  lines.push(
    `  texts: ${formatNumber(t.texts)} (trainer ${formatNumber(analysis.categories.trainer.texts)}, attack ${formatNumber(analysis.categories.attack.texts)}, ability ${formatNumber(analysis.categories.ability.texts)}, energy ${formatNumber(analysis.categories.energy.texts)}); unique raw texts: ${formatNumber(t.uniqueRawTexts)}`
  );
  lines.push(
    `  templates: ${formatNumber(t.templateCount)} (trainer ${formatNumber(analysis.categories.trainer.templateCount)}, attack ${formatNumber(analysis.categories.attack.templateCount)}, ability ${formatNumber(analysis.categories.ability.templateCount)}, energy ${formatNumber(analysis.categories.energy.templateCount)})`
  );
  lines.push(
    `  repeated-template coverage: ${formatNumber(t.textsInRepeatedTemplates)}/${formatNumber(t.texts)} texts (${formatPct(t.repeatCoveragePct)})`
  );
  lines.push(
    `  slot-parameterized coverage: ${formatNumber(t.textsInSlotParameterizedTemplates)}/${formatNumber(t.texts)} texts (${formatPct(t.slotParameterizedCoveragePct)}); exact-duplicate-only: ${formatNumber(t.textsInExactDuplicateOnlyTemplates)} texts`
  );
  if (options.reportPath) lines.push(`  report: ${displayPath(options.reportPath)}`);
  if (options.jsonPath) lines.push(`  json: ${displayPath(options.jsonPath)}`);
  console.log(lines.join('\n'));
}

function main() {
  let options;
  try {
    options = parseArgs(process.argv.slice(2));
  } catch (error) {
    console.error(`error: ${error.message}`);
    console.error(USAGE);
    process.exitCode = 2;
    return;
  }
  if (options.help) {
    process.stdout.write(USAGE);
    return;
  }

  const manifestPath = options.manifest
    ? path.resolve(process.cwd(), options.manifest)
    : DEFAULT_MANIFEST_PATH;
  const reportPath = options.out ? path.resolve(process.cwd(), options.out) : DEFAULT_REPORT_PATH;
  const jsonPath = options.json ? path.resolve(process.cwd(), options.json) : null;
  const diagnosticsToStderr = options.jsonToStdout;
  const log = diagnosticsToStderr ? console.error : console.log;

  let loaded;
  try {
    loaded = readManifest(manifestPath);
  } catch (error) {
    fail(error.message);
    return;
  }

  const manifest = loaded.manifest;
  if (!Array.isArray(manifest)) {
    fail(`manifest is not a JSON array: ${manifestPath}`);
    return;
  }
  const probeEntries = extractTexts(manifest);
  const probeTextCount = CATEGORY_ORDER.reduce((sum, key) => sum + probeEntries[key].length, 0);
  if (probeTextCount === 0) {
    fail(`manifest contains zero non-empty effect texts: ${manifestPath}`);
    return;
  }

  const analysis = analyzeManifest(manifest, {
    manifestSha256: loaded.sha256,
    manifestPathLabel: displayPath(manifestPath),
  });

  const failures = runSelfChecks(manifest, analysis);
  if (failures.length > 0) {
    for (const failure of failures) console.error(`SELF-CHECK FAILED: ${failure}`);
    process.exitCode = 1;
    return;
  }

  if (options.selfCheck) {
    printSelfCheckPasses(analysis, diagnosticsToStderr ? console.error : console.log);
    if (options.json || options.jsonToStdout) {
      const payload = `${JSON.stringify(buildJson(analysis), null, 2)}\n`;
      if (options.jsonToStdout) process.stdout.write(payload);
      else {
        fs.mkdirSync(path.dirname(jsonPath), { recursive: true });
        fs.writeFileSync(jsonPath, payload, 'utf8');
      }
    }
    return;
  }

  const report = generateReport(analysis, { topN: options.top });
  const jsonPayload = options.json || options.jsonToStdout ? `${JSON.stringify(buildJson(analysis), null, 2)}\n` : null;

  if (jsonPayload && options.jsonToStdout) {
    // Keep stdout parseable JSON; summary/errors go to stderr.
    process.stdout.write(jsonPayload);
  } else if (jsonPayload && jsonPath) {
    fs.mkdirSync(path.dirname(jsonPath), { recursive: true });
    fs.writeFileSync(jsonPath, jsonPayload, 'utf8');
  }

  if (options.check) {
    if (!fs.existsSync(reportPath)) {
      fail(`report is missing: ${displayPath(reportPath)} (run without --check to generate it)`);
      return;
    }
    const existing = fs.readFileSync(reportPath, 'utf8');
    if (existing !== report) {
      fail(`report is stale: ${displayPath(reportPath)} differs from a fresh run`);
      return;
    }
    log(`PASS report is up to date: ${displayPath(reportPath)}`);
    if (!options.jsonToStdout) printSummary(analysis, { reportPath, jsonPath });
    return;
  }

  fs.mkdirSync(path.dirname(reportPath), { recursive: true });
  fs.writeFileSync(reportPath, report, 'utf8');
  if (!options.jsonToStdout) printSummary(analysis, { reportPath, jsonPath });
}

const invokedDirectly =
  process.argv[1] && path.resolve(process.argv[1]) === path.resolve(SCRIPT_PATH);
if (invokedDirectly) {
  main();
}
