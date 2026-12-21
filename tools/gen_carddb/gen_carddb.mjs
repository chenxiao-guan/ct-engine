#!/usr/bin/env node
/**
 * tools/gen_carddb/gen_carddb.mjs
 *
 * Parses Scarlet & Violet Standard-format cards from tcgdex/cards-database,
 * merges functionally identical reprints into Functional Card IDs, and generates
 * `sets/src/generated_cards.rs` for zero-overhead static compilation in Rust.
 *
 * Usage:
 *   node tools/gen_carddb/gen_carddb.mjs [--tcgdex .cache/tcgdex] [--out sets/src/generated_cards.rs]
 */

import fs from 'node:fs';
import path from 'node:path';
import { execSync } from 'node:child_process';

const args = process.argv.slice(2);
function getArg(flag, fallback) {
  const idx = args.indexOf(flag);
  return idx !== -1 && args[idx + 1] ? args[idx + 1] : fallback;
}

const tcgdexDir = getArg('--tcgdex', '.cache/tcgdex');
const outPath = getArg('--out', 'sets/src/generated_cards.rs');
const manifestPath = getArg('--manifest', 'tools/gen_carddb/manifest.json');
const rotationPath = getArg('--rotation-config', 'tools/gen_carddb/rotation.json');
const overlayDir = getArg('--overlay', 'tools/gen_carddb/overlays');
const rotationProfile = getArg('--rotation', '');
const tcgdexLockPath = getArg('--tcgdex-lock', 'tools/gen_carddb/tcgdex.lock.json');

// Pinned tcgdex revision. The generator output must be byte-reproducible in CI,
// so both the commit and the sparse series list are part of the pipeline
// contract. Bump the lock file intentionally when syncing upstream data.
let tcgdexLock = {
  repository: 'https://github.com/tcgdex/cards-database.git',
  rev: '',
};
if (fs.existsSync(tcgdexLockPath)) {
  tcgdexLock = { ...tcgdexLock, ...JSON.parse(fs.readFileSync(tcgdexLockPath, 'utf8')) };
}
const tcgdexRepo = process.env.CT_TCGDEX_REPO || tcgdexLock.repository;
const tcgdexRev = getArg('--tcgdex-rev', tcgdexLock.rev || '');
const tcgdexSeries = [
  'data/Scarlet & Violet',
  // Mega Evolution is a separate top-level series folder. Omitting it here is
  // what made a clean CI checkout generate only 2,371 cards instead of 3,229.
  'data/Mega Evolution',
  // Sun & Moon series: only the base set ("Sun & Moon", code SUM) is part of
  // the historical pilot. The remaining Sun & Moon sets live in the same
  // folder but are intentionally not mapped or generated yet.
  'data/Sun & Moon',
];

function tcgdexMissingSeries() {
  return tcgdexSeries.filter((d) => !fs.existsSync(path.join(tcgdexDir, d)));
}

function ensureTcgdex() {
  const gitDir = path.join(tcgdexDir, '.git');
  if (!fs.existsSync(gitDir)) {
    const missing = tcgdexMissingSeries();
    if (missing.length === 0) return; // externally supplied read-only fixture
    console.log(`Cloning tcgdex/cards-database into ${tcgdexDir}...`);
    fs.mkdirSync(path.dirname(tcgdexDir), { recursive: true });
    execSync(
      `git clone --depth 1 --filter=blob:none --sparse "${tcgdexRepo}" "${tcgdexDir}"`,
      { stdio: 'inherit' }
    );
  }

  if (tcgdexRev) {
    const current = execSync(`git -C "${tcgdexDir}" rev-parse HEAD`, {
      encoding: 'utf8',
    }).trim();
    if (current !== tcgdexRev) {
      console.log(`Checking out pinned tcgdex ${tcgdexRev}...`);
      execSync(`git -C "${tcgdexDir}" fetch --depth 1 origin "${tcgdexRev}"`, {
        stdio: 'inherit',
      });
      execSync(`git -C "${tcgdexDir}" checkout --detach "${tcgdexRev}"`, {
        stdio: 'inherit',
      });
    }
  }

  // Idempotent: also repairs caches created by older generator versions that
  // only sparse-checked out Scarlet & Violet.
  console.log(`Sparse-checkout tcgdex series: ${tcgdexSeries.join(', ')}`);
  execSync(
    `git -C "${tcgdexDir}" sparse-checkout set ${tcgdexSeries
      .map((d) => `"${d}"`)
      .join(' ')}`,
    { stdio: 'inherit' }
  );
}

ensureTcgdex();

// Official PTCGL / LimitlessTCG set codes for Scarlet & Violet series
const SET_FOLDER_TO_CODE = {
  'Scarlet & Violet': 'SVI',
  'Paldea Evolved': 'PAL',
  'Obsidian Flames': 'OBF',
  '151': 'MEW',
  'Paradox Rift': 'PAR',
  'Paldean Fates': 'PAF',
  'Temporal Forces': 'TEF',
  'Twilight Masquerade': 'TWM',
  'Shrouded Fable': 'SFA',
  'Stellar Crown': 'SCR',
  'Surging Sparks': 'SSP',
  'Prismatic Evolutions': 'PRE',
  'Journey Together': 'JTG',
  'Destined Rivals': 'DRI',
  'Black Bolt': 'BLK',
  'White Flare': 'WHT',
  'Scarlet & Violet Energy': 'SVE',
  'SVP Black Star Promos': 'PR-SV',
};

const MEGA_FOLDER_TO_CODE = {
  'Mega Evolution': 'MEG',
  'Phantasmal Flames': 'PFL',
  'Ascended Heroes': 'ASC',
  'Perfect Order': 'POR',
  'Chaos Rising': 'CHR',
  'Pitch Black': 'PBL',
  'Delta Reign': 'DLR',
  '30th Celebration': '30TH',
  'Mega Evolution Energy': 'MEE',
  'MEP Black Star Promos': 'MEP',
};

// Sun & Moon series (legacy). Only the base Sun & Moon set is enabled for the
// historical pilot; other Sun & Moon expansions are intentionally left out of
// this map so they do not enter the generated database.
const SUN_MOON_FOLDER_TO_CODE = {
  'Sun & Moon': 'SUM',
};

// Marks parsed into the database. This set is intentionally *wider* than the
// active rotation: Functional Card IDs must remain stable when a rotation
// happens, so rotated cards stay in the table and are only flagged.
// "A" is the legacy Sun & Moon regulation mark (tcgdex omits the field on
// those cards; the parser assigns it for the Sun & Moon series).
const PARSE_REG_MARKS = new Set(['A', 'G', 'H', 'I', 'J']);

// Rotation profile configuration (see tools/gen_carddb/rotation.json).
let rotationConfig = {
  default_profile: 'current',
  profiles: { current: ['G', 'H', 'I', 'J'] },
};
if (fs.existsSync(rotationPath)) {
  rotationConfig = JSON.parse(fs.readFileSync(rotationPath, 'utf8'));
}
const activeProfile = rotationProfile || rotationConfig.default_profile || 'current';
const profileMarks =
  (rotationConfig.profiles || {})[activeProfile] ||
  (activeProfile === (rotationConfig.default_profile || 'current')
    ? rotationConfig.active_regulation_marks
    : undefined);
if (!profileMarks) {
  throw new Error(
    `unknown rotation profile '${activeProfile}'; available: ${Object.keys(
      rotationConfig.profiles || {}
    ).join(', ')}`
  );
}
const activeMarks = new Set(profileMarks);
if (activeMarks.size === 0) {
  throw new Error(`rotation profile '${activeProfile}' has no active regulation marks`);
}

const ENERGY_MAP = {
  Grass: 'EnergyType::Grass',
  Fire: 'EnergyType::Fire',
  Water: 'EnergyType::Water',
  Lightning: 'EnergyType::Lightning',
  Psychic: 'EnergyType::Psychic',
  Fighting: 'EnergyType::Fighting',
  Darkness: 'EnergyType::Darkness',
  Metal: 'EnergyType::Metal',
  Dragon: 'EnergyType::Dragon',
  Colorless: 'EnergyType::Colorless',
  Fairy: 'EnergyType::Fairy',
};

// Builtin M1 IDs 0..15 are reserved; IDs 0..3 are Fire, Water, Grass, Psychic Basic Energies.
// IDs 15..18 are Lightning, Fighting, Darkness, Metal Basic Energies.
const BASIC_ENERGY_NAME_TO_ID = {
  'Basic Fire Energy': 0,
  'Basic Water Energy': 1,
  'Basic Grass Energy': 2,
  'Basic Psychic Energy': 3,
  'Basic Lightning Energy': 15,
  'Basic Fighting Energy': 16,
  'Basic Darkness Energy': 17,
  'Basic Metal Energy': 18,
  'Fire Energy': 0,
  'Water Energy': 1,
  'Grass Energy': 2,
  'Psychic Energy': 3,
  'Lightning Energy': 15,
  'Fighting Energy': 16,
  'Darkness Energy': 17,
  'Metal Energy': 18,
};

// Basic Energies that have no reserved builtin ID yet. They are appended as
// regular append-only Functional Card IDs and flagged IS_BASIC_ENERGY in the
// generated data. (Fairy Energy arrives with the Sun & Moon base set; tcgdex
// occasionally mislabels a Special Energy as energyType "Normal", so this is an
// explicit allow-list rather than "every Energy with energyType Normal".)
const APPENDED_BASIC_ENERGY_NAMES = new Set(['Fairy Energy']);

function parseCardTs(filePath) {
  const raw = fs.readFileSync(filePath, 'utf8');
  // Strip TS imports, type annotations, and `export default card`
  let js = raw
    .replace(/import\s+.*?from\s+['"][^'"]+['"]\s*;?/g, '')
    .replace(/const\s+card\s*:\s*Card\s*=/, 'const card =')
    .replace(/export\s+default\s+card\s*;?/, 'return card;');
  try {
    const fn = new Function('Set', js);
    return fn({});
  } catch (err) {
    return null;
  }
}

function getEn(val) {
  if (!val) return '';
  if (typeof val === 'string') return val;
  return val.en || '';
}

function parseDamage(dmg) {
  if (dmg === undefined || dmg === null) return 0;
  if (typeof dmg === 'number') return dmg;
  const m = String(dmg).match(/(\d+)/);
  return m ? parseInt(m[1], 10) : 0;
}

function parseStage(stage) {
  if (stage === 'Stage1') return 'Stage::Stage1';
  if (stage === 'Stage2') return 'Stage::Stage2';
  return 'Stage::Basic';
}

function parseTrainerKind(t) {
  if (t === 'Item') return 'Some(TrainerKind::Item)';
  if (t === 'Supporter') return 'Some(TrainerKind::Supporter)';
  if (t === 'Stadium') return 'Some(TrainerKind::Stadium)';
  if (t === 'Tool') return 'Some(TrainerKind::Tool)';
  return 'None';
}

function normalizeNum(filename) {
  const base = path.basename(filename, '.ts');
  // Strip leading zeros for numeric card numbers (e.g. "004" -> "4"), keep promo prefixes like "SVP001"
  if (/^\d+$/.test(base)) {
    return String(parseInt(base, 10));
  }
  return base;
}

function rustStr(s) {
  return JSON.stringify(s);
}

// Collect all cards across Scarlet & Violet FIRST (preserves existing IDs),
// then Mega Evolution, then the Sun & Moon base set. New series always go at
// the END so existing Functional Card IDs never move.
const rawPrints = [];

const SERIES_LIST = [
  [path.join(tcgdexDir, 'data', 'Scarlet & Violet'), SET_FOLDER_TO_CODE, {}],
  [path.join(tcgdexDir, 'data', 'Mega Evolution'), MEGA_FOLDER_TO_CODE, {}],
  [
    path.join(tcgdexDir, 'data', 'Sun & Moon'),
    SUN_MOON_FOLDER_TO_CODE,
    { defaultRegMark: 'A' },
  ],
];

for (const [seriesRoot, folderMap, seriesOptions] of SERIES_LIST) {
  if (!fs.existsSync(seriesRoot)) continue;
  for (const [folder, setCode] of Object.entries(folderMap)) {
    const dir = path.join(seriesRoot, folder);
    if (!fs.existsSync(dir)) continue;
    const files = fs
      .readdirSync(dir)
      .filter((f) => f.endsWith('.ts'))
      .sort();

    for (const file of files) {
      const card = parseCardTs(path.join(dir, file));
      if (!card) continue;
      const name = getEn(card.name).trim();
      if (!name) continue;
      const number = normalizeNum(file);
      const category = card.category;
      // tcgdex omits regulationMark on legacy Sun & Moon cards; the series
      // carries the legacy "A" mark instead.
      const regMark = card.regulationMark || seriesOptions.defaultRegMark || '';

      // Allow Basic Energies regardless of regMark, otherwise require a parsed mark
      const isBasicEnergy =
        category === 'Energy' &&
        (card.energyType === 'Normal' || name in BASIC_ENERGY_NAME_TO_ID);
      if (!isBasicEnergy && !PARSE_REG_MARKS.has(regMark)) {
        continue;
      }

      rawPrints.push({
        setCode,
        number,
        name,
        card,
        isBasicEnergy,
        mark: regMark,
        source: 'tcgdex',
      });
    }
  }
}

// Apply hand-authored overlays. Overlays are the escape hatch for:
//  - cards/missing fields not yet present in the pinned tcgdex checkout,
//  - text corrections / errata,
//  - synthetic fixture prints used by the rotation drill.
// Every entry replaces a print with the same (set, number) or appends a new
// print. Appending a brand-new signature appends a new Functional Card ID,
// so existing IDs never move.
function loadOverlays(dir) {
  if (!dir || !fs.existsSync(dir)) return [];
  const files = fs
    .readdirSync(dir)
    .filter((f) => f.endsWith('.json'))
    .sort();
  const entries = [];
  for (const file of files) {
    const full = path.join(dir, file);
    const doc = JSON.parse(fs.readFileSync(full, 'utf8'));
    const list = Array.isArray(doc) ? doc : doc.prints || [];
    for (const e of list) {
      if (!e || !e.set || !e.num || !e.card) {
        throw new Error(`overlay ${file}: each print needs {set, num, card}`);
      }
      entries.push({ ...e, source: `overlay:${file}` });
    }
  }
  return entries;
}

const overlayEntries = loadOverlays(overlayDir);
const printKey = (sc, num) => `${sc}:${num}`;
const rawByPrint = new Map(rawPrints.map((p) => [printKey(p.setCode, p.number), p]));
for (const e of overlayEntries) {
  const setCode = String(e.set);
  const number = String(e.num);
  const card = e.card;
  const name = getEn(card.name).trim();
  if (!name) throw new Error(`overlay ${e.source}: missing card.name.en`);
  const isBasicEnergy =
    card.category === 'Energy' &&
    (card.energyType === 'Normal' || name in BASIC_ENERGY_NAME_TO_ID);
  const key = printKey(setCode, number);
  const previousMark = rawByPrint.get(key)?.mark || '';
  const next = {
    setCode,
    number,
    name,
    card,
    isBasicEnergy,
    mark: card.regulationMark || previousMark || '',
    source: e.source,
  };
  if (rawByPrint.has(key)) {
    const prev = rawByPrint.get(key);
    Object.assign(prev, next);
    console.log(`Overlay replace ${key}: ${name}`);
  } else {
    rawPrints.push(next);
    rawByPrint.set(key, next);
    console.log(`Overlay add ${key}: ${name}`);
  }
}

console.log(
  `Parsed ${rawPrints.length} raw Standard prints from tcgdex ` +
    `(+${overlayEntries.length} overlay entries, rotation=${activeProfile} [${[...activeMarks].join('')}]).`
);

// Build Functional Card table:
// IDs 0..15: BUILTIN_CARDS (from ct-core)
// IDs 15..19: Basic Lightning, Fighting, Darkness, Metal Energy
// IDs 19..: Functional Standard cards
const sigToId = new Map();
const functionalCards = []; // starts at ID 19
const printIndex = []; // [setCode, number, defId]
const nameToNameId = new Map();

// Reserve name IDs 0..19 for builtin cards + 4 extra basic energies
let nextNameId = 20;
function getNameId(name) {
  if (!nameToNameId.has(name)) {
    nameToNameId.set(name, nextNameId++);
  }
  return nameToNameId.get(name);
}

// Pre-register names of all Pokemon so evolves_from resolves cleanly
for (const p of rawPrints) {
  if (p.card.category === 'Pokemon') {
    getNameId(p.name);
    const ef = getEn(p.card.evolveFrom).trim();
    if (ef) getNameId(ef);
  }
}

for (const p of rawPrints) {
  const { setCode, number, card, isBasicEnergy } = p;

  if (isBasicEnergy && p.name in BASIC_ENERGY_NAME_TO_ID) {
    printIndex.push([setCode, number, BASIC_ENERGY_NAME_TO_ID[p.name]]);
    continue;
  }

  // A Basic Energy outside the reserved builtin IDs (currently Fairy Energy)
  // is appended as a regular, append-only Functional Card ID so existing IDs
  // never move. Use the same "Basic <Type> Energy" display-name convention as
  // the builtin basic energies.
  const isAppendedBasicEnergy =
    isBasicEnergy && APPENDED_BASIC_ENERGY_NAMES.has(p.name);
  const name = isAppendedBasicEnergy ? `Basic ${p.name}` : p.name;

  let sig;
  if (card.category === 'Trainer') {
    const tk = card.trainerType || 'Item';
    sig = `T|${tk}|${name}`;
  } else if (card.category === 'Energy') {
    sig = `E|${name}`;
  } else if (card.category === 'Pokemon') {
    const atkSig = (card.attacks || [])
      .map((a) => `${getEn(a.name)}:${(a.cost || []).join(',')}:${a.damage ?? ''}`)
      .join(';');
    const abSig = (card.abilities || []).map((a) => getEn(a.name)).join(';');
    const wk = (card.weaknesses || []).map((w) => w.type).join(',');
    const rs = (card.resistances || []).map((r) => `${r.type}${r.value}`).join(',');
    sig = `P|${name}|${card.stage || 'Basic'}|${card.hp || 0}|${(card.types || []).join(',')}|${wk}|${rs}|${card.retreat ?? 0}|${abSig}|${atkSig}`;
  } else {
    continue;
  }

  let defId = sigToId.get(sig);
  if (defId === undefined) {
    defId = 19 + functionalCards.length;
    sigToId.set(sig, defId);
    functionalCards.push({
      defId,
      setCode,
      number,
      name,
      card,
      isBasicEnergy: isAppendedBasicEnergy,
      mark: p.mark || '',
      marks: new Set([p.mark || '']),
      source: p.source,
    });
  } else {
    const fc = functionalCards.find((f) => f.defId === defId);
    if (fc) {
      fc.marks.add(p.mark || '');
      fc.isBasicEnergy = fc.isBasicEnergy || isAppendedBasicEnergy;
      if (!fc.mark && p.mark) fc.mark = p.mark;
      if (p.source && p.source !== 'tcgdex') fc.source = p.source;
    }
  }
  printIndex.push([setCode, number, defId]);
}

console.log(
  `Merged ${rawPrints.length} prints into ${functionalCards.length} unique Functional Standard cards (+ 19 builtin/basic energy IDs = ${19 + functionalCards.length} total).`
);

// Helper: detect flags from tcgdex data
function computeFlags(card, name, needsScript, rotated, isBasicEnergy) {
  const flags = [];
  if (needsScript) flags.push('CardFlags::NEEDS_SCRIPT');
  if (rotated) flags.push('CardFlags::IS_ROTATED');
  if (isBasicEnergy) flags.push('CardFlags::IS_BASIC_ENERGY');
  const isEx = card.suffix === 'EX' || card.suffix === 'ex' || /\bex$/.test(name);
  if (isEx) {
    flags.push('CardFlags::IS_EX');
    flags.push('CardFlags::IS_RULE_BOX');
  }
  // GX Pokémon (Sun & Moon era) are Rule Box Pokémon worth 2 Prizes, but they
  // are *not* modern "ex" Pokémon (IS_EX stays false).
  const isGx = card.suffix === 'GX' || /\bGX$/.test(name);
  if (isGx) {
    flags.push('CardFlags::IS_GX');
    flags.push('CardFlags::IS_RULE_BOX');
  }
  // Tera detection: tcgdex puts Tera in effect/abilities or stage or we check text
  const allText = [
    getEn(card.effect),
    ...(card.abilities || []).map((a) => `${getEn(a.name)} ${getEn(a.effect)}`),
  ].join(' ');
  if (
    allText.includes('As long as this Pokémon is on your Bench, prevent all damage done to this Pokémon by attacks') ||
    name === 'Charizard ex' ||
    name === 'Dragapult ex' ||
    name === 'Teal Mask Ogerpon ex'
  ) {
    if (isEx && (card.types?.[0] === 'Darkness' && name === 'Charizard ex' || name === 'Dragapult ex' || name === 'Teal Mask Ogerpon ex' || allText.includes('prevent all damage done to this Pokémon by attacks'))) {
      flags.push('CardFlags::IS_TERA');
    }
  }
  if ((card.abilities || []).length > 0) {
    flags.push('CardFlags::HAS_ABILITY');
  }
  if (card.rarity === 'ACE SPEC Rare') {
    flags.push('CardFlags::IS_ACE_SPEC');
  }
  if (flags.length === 0) return 'CardFlags::NONE';
  return flags.reduce((acc, f) => `${acc}.union(${f})`);
}

// Generate Rust source
const lines = [];
lines.push('// @generated by tools/gen_carddb/gen_carddb.mjs from tcgdex/cards-database');
lines.push('// Do not edit manually. Contains zero copyrighted artwork or client assets.');
lines.push('');
lines.push('use ct_core::cards::{AttackDef, AttackExtra, BUILTIN_CARDS, CardDef};');
lines.push('use ct_core::types::{CardDefId, CardFlags, CardKind, EnergyType, EventMask, Stage, TrainerKind, ZoneMask};');
lines.push('');
lines.push('pub const CARD_LIGHTNING_ENERGY: CardDefId = 15;');
lines.push('pub const CARD_FIGHTING_ENERGY: CardDefId = 16;');
lines.push('pub const CARD_DARKNESS_ENERGY: CardDefId = 17;');
lines.push('pub const CARD_METAL_ENERGY: CardDefId = 18;');
lines.push('');
lines.push(`pub const NUM_STANDARD_CARDS: usize = ${19 + functionalCards.length};`);
lines.push('');
// Pre-pass: determine implementation/rotation status before emitting header
// counters. The attack-emission loop below reuses these fields.
for (const fc of functionalCards) {
  const abilities = (fc.card.abilities || []).length;
  let hasUnhandledAttack = false;
  for (const a of (fc.card.attacks || []).slice(0, 3)) {
    if (!compileAttackExtra(a).handled) hasUnhandledAttack = true;
  }
  fc.needsScript =
    (!fc.isBasicEnergy && fc.card.category !== 'Pokemon') ||
    abilities > 0 ||
    hasUnhandledAttack;
  fc.rotated = ![...(fc.marks || new Set())].some((m) => m && activeMarks.has(m));
}

const rotatedCount = functionalCards.filter((f) => f.rotated).length;
const needsScriptCount = functionalCards.filter((f) => f.needsScript).length;
lines.push(`/// Rotation profile used to produce this database (see tools/gen_carddb/rotation.json).`);
lines.push(`pub const ROTATION_PROFILE: &str = ${rustStr(activeProfile)};`);
lines.push(`pub const ACTIVE_REGULATION_MARKS: [&str; ${activeMarks.size}] = [${[...activeMarks]
  .map(rustStr)
  .join(', ')}];`);
lines.push(`/// Cards flagged \`IS_ROTATED\` under \`ROTATION_PROFILE\` (still present for ID stability).`);
lines.push(`pub const ROTATED_CARD_COUNT: usize = ${rotatedCount};`);
lines.push(`/// Cards whose text still needs a hand-written script to be complete.`);
lines.push(`pub const NEEDS_SCRIPT_CARD_COUNT: usize = ${needsScriptCount};`);
lines.push('');

// Compile common English PTCG attack effect text into pure-data AttackExtra variants
function compileAttackExtra(atk) {
  const txt = getEn(atk.effect).trim();
  const rawDmg = String(atk.damage ?? '');
  if (!txt) return { expr: 'AttackExtra::None', handled: true };

  let m;
  // Multi-coin damage: "Flip 3 coins. This attack does 40 damage for each heads."
  if ((m = txt.match(/^Flip (\d+) coins?\.\s*This attack does (\d+) damage for each heads\.?$/i))) {
    return { expr: `AttackExtra::MultiCoinDamage { flips: ${m[1]}, per_heads: ${m[2]} }`, handled: true };
  }
  // Flip until tails
  if ((m = txt.match(/^Flip a coin until you get tails\.\s*This attack does (\d+) damage for each heads\.?$/i))) {
    return { expr: `AttackExtra::FlipUntilTailsDamage(${m[1]})`, handled: true };
  }
  // Flip a coin. If heads, X more damage.
  if ((m = txt.match(/^Flip a coin\.\s*If heads, this attack does (\d+) more damage\.?$/i))) {
    return { expr: `AttackExtra::CoinFlipBonusDamage(${m[1]})`, handled: true };
  }
  // Flip a coin. If tails, this attack does nothing.
  if (/^Flip a coin\.\s*If tails, this attack does nothing\.?$/i.test(txt)) {
    return { expr: 'AttackExtra::CoinFlipOrNothing', handled: true };
  }
  // Coin flip special condition
  if ((m = txt.match(/^Flip a coin\.\s*If heads, your opponent's Active Pokémon is now (Poisoned|Burned|Asleep|Paralyzed|Confused)\.?$/i))) {
    const cond = m[1].toUpperCase();
    return { expr: `AttackExtra::CoinFlipCondition(ct_core::types::SpecialConditions::${cond})`, handled: true };
  }
  // Guaranteed special condition
  if ((m = txt.match(/^Your opponent's Active Pokémon is now (Poisoned|Burned|Asleep|Paralyzed|Confused)\.?$/i))) {
    const cond = m[1].toUpperCase();
    return { expr: `AttackExtra::ApplyCondition(ct_core::types::SpecialConditions::${cond})`, handled: true };
  }
  // Self recoil
  if ((m = txt.match(/^This Pokémon also does (\d+) damage to itself\.?$/i))) {
    return { expr: `AttackExtra::SelfRecoil(${m[1]})`, handled: true };
  }
  // Heal self
  if ((m = txt.match(/^Heal (\d+) damage from this Pokémon\.?$/i))) {
    return { expr: `AttackExtra::HealSelf(${m[1]})`, handled: true };
  }
  // Draw N cards
  if ((m = txt.match(/^Draw (?:a|(\d+)) cards?\.?$/i))) {
    const n = m[1] ? parseInt(m[1], 10) : 1;
    return { expr: `AttackExtra::DrawCards(${n})`, handled: true };
  }
  // Discard N energy from self
  if ((m = txt.match(/^Discard (?:an|(\d+)) Energy from this Pokémon\.?$/i))) {
    const n = m[1] ? parseInt(m[1], 10) : 1;
    return { expr: `AttackExtra::DiscardSelfEnergy(${n})`, handled: true };
  }
  // Damage reduction next turn
  if ((m = txt.match(/^During your opponent's next turn, this Pokémon takes (\d+) less damage from attacks/i))) {
    return { expr: `AttackExtra::SelfDamageReductionNextTurn(${m[1]})`, handled: true };
  }
  // Cannot retreat next turn
  if (/^During your opponent's next turn, the Defending Pokémon can't retreat\.?$/i.test(txt)) {
    return { expr: 'AttackExtra::CannotRetreatNextTurn', handled: true };
  }
  // Cannot attack next turn
  if (/^During your next turn, this Pokémon can't (?:attack|use )/i.test(txt)) {
    return { expr: 'AttackExtra::CannotAttackNextTurn', handled: true };
  }
  // Mill top N cards of opponent's deck
  if ((m = txt.match(/^Discard the top (?:card|(\d+) cards) of your opponent's deck\.?$/i))) {
    const n = m[1] ? parseInt(m[1], 10) : 1;
    return { expr: `AttackExtra::MillOpponentDeck(${n})`, handled: true };
  }
  // Switch self after attack
  if (/^Switch this Pokémon with 1 of your Benched Pokémon\.?$/i.test(txt)) {
    return { expr: 'AttackExtra::SwitchSelfAfterAttack', handled: true };
  }
  // Bench snipe damage
  if ((m = txt.match(/^This attack also does (\d+) damage to 1 of your opponent's Benched Pokémon/i))) {
    return { expr: `AttackExtra::SnipeBenchDamage(${m[1]})`, handled: true };
  }
  // Bonus per own bench
  if ((m = txt.match(/^This attack does (\d+) (?:more )?damage for each of your Benched Pokémon\.?$/i))) {
    return { expr: `AttackExtra::BonusPerOwnBench(${m[1]})`, handled: true, zeroBase: !rawDmg.includes('+') };
  }
  // Bonus per opp bench
  if ((m = txt.match(/^This attack does (\d+) (?:more )?damage for each of your opponent's Benched Pokémon\.?$/i))) {
    return { expr: `AttackExtra::BonusPerOppBench(${m[1]})`, handled: true, zeroBase: !rawDmg.includes('+') };
  }
  // Bonus per damage counter on self
  if ((m = txt.match(/^This attack does (\d+) (?:more )?damage for each damage counter on this Pokémon\.?$/i))) {
    return { expr: `AttackExtra::BonusPerSelfDamageCounter(${m[1]})`, handled: true, zeroBase: !rawDmg.includes('+') };
  }
  // Bonus per damage counter on opp active
  if ((m = txt.match(/^This attack does (\d+) (?:more )?damage for each damage counter on your opponent's Active Pokémon\.?$/i))) {
    return { expr: `AttackExtra::BonusPerOppDamageCounter(${m[1]})`, handled: true, zeroBase: !rawDmg.includes('+') };
  }
  // Bonus per prize opp has taken
  if ((m = txt.match(/^This attack does (\d+) more damage for each Prize card your opponent has taken\.?$/i))) {
    return { expr: `AttackExtra::BonusPerOppPrizeTaken(${m[1]})`, handled: true };
  }
  // Bonus per energy on both Active
  if ((m = txt.match(/^This attack does (\d+) (?:more )?damage for each Energy attached to both Active Pokémon\.?$/i))) {
    return { expr: `AttackExtra::BonusPerBothEnergy(${m[1]})`, handled: true, zeroBase: !rawDmg.includes('+') };
  }
  // Bonus per energy on self
  if ((m = txt.match(/^This attack does (\d+) (?:more )?damage for each Energy attached to this Pokémon\.?$/i))) {
    return { expr: `AttackExtra::BonusPerSelfEnergy(${m[1]})`, handled: true, zeroBase: !rawDmg.includes('+') };
  }

  return { expr: 'AttackExtra::None', handled: false };
}

// Emit attack slices for functional cards that have attacks
let autoCompiledAttacks = 0;
let remainingComplexAttacks = 0;
const manifest = [];

for (const fc of functionalCards) {
  const attacks = (fc.card.attacks || []).slice(0, 3);
  let hasUnhandledAttack = false;
  const atkMeta = [];
  if (attacks.length > 0) {
    lines.push(`static ATK_${fc.defId}: [AttackDef; ${attacks.length}] = [`);
    for (let ai = 0; ai < attacks.length; ai++) {
      const a = attacks[ai];
      const cost = (a.cost || [])
        .map((c) => ENERGY_MAP[c] || 'EnergyType::Colorless')
        .join(', ');
      const compiled = compileAttackExtra(a);
      const dmg = compiled.zeroBase ? 0 : parseDamage(a.damage);
      if (compiled.handled) {
        if (getEn(a.effect).trim()) autoCompiledAttacks++;
      } else {
        remainingComplexAttacks++;
        hasUnhandledAttack = true;
      }
      atkMeta.push({
        idx: ai,
        name: getEn(a.name) || 'Attack',
        cost: a.cost || [],
        damage: a.damage ?? 0,
        effect: getEn(a.effect).trim(),
        auto: compiled.handled,
      });
      const isGxAttack = /\sGX$/i.test(getEn(a.name) || '');
      lines.push(`    AttackDef { name: ${rustStr(getEn(a.name) || 'Attack')}, cost: &[${cost}], damage: ${dmg}, is_gx: ${isGxAttack ? 'true' : 'false'}, extra: ${compiled.expr} },`);
    }
    lines.push('];');
  }

  const abilities = (fc.card.abilities || []).map((ab) => ({
    name: getEn(ab.name),
    effect: getEn(ab.effect).trim(),
  }));
  const needsScript =
    (!fc.isBasicEnergy && fc.card.category !== 'Pokemon') ||
    abilities.length > 0 ||
    hasUnhandledAttack;
  fc.needsScript = needsScript;
  fc.rotated = ![...(fc.marks || new Set())].some(
    (m) => m && activeMarks.has(m)
  );
  if (needsScript) {
    manifest.push({
      id: fc.defId,
      set: fc.setCode,
      num: fc.number,
      name: fc.name,
      category: fc.card.category,
      trainerType: fc.card.trainerType || null,
      hp: fc.card.hp || 0,
      stage: fc.card.stage || 'Basic',
      effect: getEn(fc.card.effect).trim(),
      regulationMark: fc.mark || fc.card.regulationMark || '',
      rotated: !!fc.rotated,
      abilities,
      attacks: atkMeta.filter((x) => !x.auto),
    });
  }
}
console.log(
  `Auto-compiled ${autoCompiledAttacks} attack effects into AttackExtra! Remaining cards needing scripts: ${manifest.length} (complex attacks: ${remainingComplexAttacks}).`
);
fs.mkdirSync(path.dirname(manifestPath), { recursive: true });
fs.writeFileSync(manifestPath, JSON.stringify(manifest, null, 2), 'utf8');
lines.push('');

// Emit base generated CardDef array (scripts & flags overrides are applied by sets/src/standard.rs)
lines.push('pub const fn build_raw_standard_cards() -> [CardDef; NUM_STANDARD_CARDS] {');
lines.push('    [');
// 0..15: BUILTIN_CARDS
for (let i = 0; i < 15; i++) {
  lines.push(`        BUILTIN_CARDS[${i}],`);
}
// 15..19: Extra Basic Energies
const extraEnergies = [
  [15, 'Basic Lightning Energy', 'EnergyType::Lightning'],
  [16, 'Basic Fighting Energy', 'EnergyType::Fighting'],
  [17, 'Basic Darkness Energy', 'EnergyType::Darkness'],
  [18, 'Basic Metal Energy', 'EnergyType::Metal'],
];
for (const [id, ename, etype] of extraEnergies) {
  lines.push(`        CardDef { id: ${id}, name_id: ${id}, name: ${rustStr(ename)}, kind: CardKind::Energy, trainer_kind: None, stage: Stage::Basic, evolves_from: None, energy_type: ${etype}, hp: 0, weakness: None, resistance: None, retreat_cost: 0, prize_value: 0, flags: CardFlags::IS_BASIC_ENERGY, attacks: &[], listens: EventMask::NONE, zones: ZoneMask::NONE, script: 0 },`);
}

for (const fc of functionalCards) {
  const c = fc.card;
  const kind =
    c.category === 'Pokemon'
      ? 'CardKind::Pokemon'
      : c.category === 'Trainer'
        ? 'CardKind::Trainer'
        : 'CardKind::Energy';
  const tk = c.category === 'Trainer' ? parseTrainerKind(c.trainerType) : 'None';
  const stage = c.category === 'Pokemon' ? parseStage(c.stage) : 'Stage::Basic';
  const nameId = c.category === 'Pokemon' ? getNameId(fc.name) : fc.defId;
  const efName = getEn(c.evolveFrom).trim();
  const evolvesFrom = efName && nameToNameId.has(efName) ? `Some(${nameToNameId.get(efName)})` : 'None';
  const etype =
    (c.category === 'Pokemon' || c.category === 'Energy') &&
    c.types &&
    c.types[0] &&
    ENERGY_MAP[c.types[0]]
      ? ENERGY_MAP[c.types[0]]
      : 'EnergyType::Colorless';
  const hp = c.category === 'Pokemon' ? Number(c.hp || 0) : 0;
  const wk =
    c.weaknesses && c.weaknesses[0] && ENERGY_MAP[c.weaknesses[0].type]
      ? `Some(${ENERGY_MAP[c.weaknesses[0].type]})`
      : 'None';
  const rs =
    c.resistances && c.resistances[0] && ENERGY_MAP[c.resistances[0].type]
      ? `Some((${ENERGY_MAP[c.resistances[0].type]}, ${Math.abs(parseDamage(c.resistances[0].value) || 30)}))`
      : 'None';
  const retreat = c.category === 'Pokemon' ? Number(c.retreat ?? 0) : 0;
  const isEx = c.suffix === 'EX' || c.suffix === 'ex' || /\bex$/.test(fc.name);
  const isMegaEx = isEx && fc.name.startsWith('Mega ');
  const isGx = c.suffix === 'GX' || /\bGX$/.test(fc.name);
  const prizeVal = c.category === 'Pokemon' ? (isMegaEx ? 3 : isEx || isGx ? 2 : 1) : 0;
  const flags = computeFlags(c, fc.name, fc.needsScript, fc.rotated, fc.isBasicEnergy);
  const atkRef = (c.attacks || []).length > 0 ? `&ATK_${fc.defId}` : '&[]';

  lines.push(
    `        CardDef { id: ${fc.defId}, name_id: ${nameId}, name: ${rustStr(fc.name)}, kind: ${kind}, trainer_kind: ${tk}, stage: ${stage}, evolves_from: ${evolvesFrom}, energy_type: ${etype}, hp: ${hp}, weakness: ${wk}, resistance: ${rs}, retreat_cost: ${retreat}, prize_value: ${prizeVal}, flags: ${flags}, attacks: ${atkRef}, listens: EventMask::NONE, zones: ZoneMask::NONE, script: 0 },`
  );
}
lines.push('    ]');
lines.push('}');
lines.push('');

// Sort print index for binary search during decklist import (cold path only)
printIndex.sort((a, b) => (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : a[1] < b[1] ? -1 : a[1] > b[1] ? 1 : 0));
lines.push(`pub static PRINT_INDEX: [(&str, &str, CardDefId); ${printIndex.length}] = [`);
for (const [sc, num, id] of printIndex) {
  lines.push(`    (${rustStr(sc)}, ${rustStr(num)}, ${id}),`);
}
lines.push('];');
lines.push('');

// Emit lookup helper for key cards (compile-time constants via print lookup)
const KEY_CARDS = [
  ['CHARMANDER_OBF', 'OBF', '26'],
  ['CHARMANDER_MEW', 'MEW', '4'],
  ['CHARMELEON_PAF', 'PAF', '8'],
  ['CHARIZARD_EX_OBF', 'OBF', '125'],
  ['PIDGEY_OBF', 'OBF', '162'],
  ['PIDGEOTTO_MEW', 'MEW', '17'],
  ['PIDGEOT_EX_OBF', 'OBF', '164'],
  ['DUSKULL_SFA', 'SFA', '18'],
  ['DUSCLOPS_SFA', 'SFA', '19'],
  ['DUSKNOIR_SFA', 'SFA', '20'],
  ['DREEPY_TWM', 'TWM', '128'],
  ['DRAKLOAK_TWM', 'TWM', '129'],
  ['DRAGAPULT_EX_TWM', 'TWM', '130'],
  ['HAWLUCHA_SVI', 'SVI', '118'],
  ['BUDEW_PRE', 'PRE', '4'],
  ['FEZANDIPITI_EX_SFA', 'SFA', '38'],
  ['MEW_EX_MEW', 'MEW', '151'],
  ['CLEFFA_OBF', 'OBF', '80'],
  ['KLEFKI_SVI', 'SVI', '96'],
  ['IRON_THORNS_EX_TWM', 'TWM', '77'],
  ['RAGING_BOLT_EX_TEF', 'TEF', '123'],
  ['TEAL_MASK_OGERPON_EX_TWM', 'TWM', '25'],
  ['SQUAWKABILLY_EX_PAL', 'PAL', '169'],
  ['SLITHER_WING_PAR', 'PAR', '107'],
  ['RALTS_SVI', 'SVI', '84'],
  ['KIRLIA_SVI', 'SVI', '85'],
  ['GARDEVOIR_EX_SVI', 'SVI', '86'],
  ['DRIFLOON_SVI', 'SVI', '89'],
  ['SCREAM_TAIL_PAR', 'PAR', '86'],
  ['MUNKIDORI_TWM', 'TWM', '95'],
  // Sun & Moon base set (historical pilot)
  ['FAIRY_ENERGY', 'SUM', '172'],
  // Trainers
  ['BUDDY_BUDDY_POFFIN', 'TEF', '144'],
  ['NEST_BALL', 'SVI', '181'],
  ['ULTRA_BALL', 'SVI', '196'],
  ['RARE_CANDY', 'SVI', '191'],
  ['SUPER_ROD', 'PAL', '188'],
  ['NIGHT_STRETCHER', 'SFA', '61'],
  ['EARTHEN_VESSEL', 'PAR', '163'],
  ['ENERGY_RETRIEVAL', 'SVI', '171'],
  ['SWITCH', 'SVI', '194'],
  ['COUNTER_CATCHER', 'PAR', '160'],
  ['IONO', 'PAL', '185'],
  ['PROFESSORS_RESEARCH', 'SVI', '189'],
  ['BOSS_ORDERS', 'PAL', '172'],
  ['ARVEN', 'SVI', '166'],
  ['JUDGE', 'SVI', '176'],
  ['PROFESSOR_SADAS_VITALITY', 'PAR', '170'],
  ['BRAVERY_CHARM', 'PAL', '173'],
  ['DEFIANCE_BAND', 'SVI', '169'],
  ['RESCUE_BOARD', 'TEF', '159'],
  ['AREA_ZERO_UNDERDEPTHS', 'SCR', '131'],
  ['ARTAZON', 'PAL', '171'],
  ['JAMMING_TOWER', 'TWM', '153'],
  ['MESAGOZA', 'SVI', '178'],
  // ACE SPECs
  ['PRIME_CATCHER', 'TEF', '157'],
  ['UNFAIR_STAMP', 'TWM', '165'],
  ['SECRET_BOX', 'TWM', '163'],
  ['HEROS_CAPE', 'TEF', '152'],
  ['SPARKLING_CRYSTAL', 'SCR', '142'],
];

const printMap = new Map(printIndex.map(([sc, num, id]) => [`${sc}:${num}`, id]));
for (const [constName, sc, num] of KEY_CARDS) {
  const id = printMap.get(`${sc}:${num}`);
  if (id === undefined) {
    console.warn(`WARNING: key card ${constName} (${sc} ${num}) not found in tcgdex!`);
  } else {
    lines.push(`pub const CARD_${constName}: CardDefId = ${id};`);
  }
}

fs.mkdirSync(path.dirname(outPath), { recursive: true });
fs.writeFileSync(outPath, lines.join('\n') + '\n', 'utf8');
console.log(`Wrote ${outPath} (${lines.length} lines).`);
