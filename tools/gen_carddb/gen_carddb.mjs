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

// Ensure tcgdex/cards-database sparse checkout exists if missing
if (!fs.existsSync(path.join(tcgdexDir, 'data', 'Scarlet & Violet'))) {
  console.log(`Cloning tcgdex/cards-database (Scarlet & Violet) into ${tcgdexDir}...`);
  fs.mkdirSync(path.dirname(tcgdexDir), { recursive: true });
  execSync(
    `git clone --depth 1 --filter=blob:none --sparse https://github.com/tcgdex/cards-database.git "${tcgdexDir}"`,
    { stdio: 'inherit' }
  );
  execSync(`git -C "${tcgdexDir}" sparse-checkout set "data/Scarlet & Violet"`, {
    stdio: 'inherit',
  });
}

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

const VALID_REG_MARKS = new Set(['G', 'H', 'I']);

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

// Collect all cards across SV sets
const svRoot = path.join(tcgdexDir, 'data', 'Scarlet & Violet');
const rawPrints = [];

for (const [folder, setCode] of Object.entries(SET_FOLDER_TO_CODE)) {
  const dir = path.join(svRoot, folder);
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
    const regMark = card.regulationMark || '';

    // Allow Basic Energies regardless of regMark, otherwise require G/H/I
    const isBasicEnergy =
      category === 'Energy' &&
      (card.energyType === 'Normal' || name in BASIC_ENERGY_NAME_TO_ID);
    if (!isBasicEnergy && !VALID_REG_MARKS.has(regMark)) {
      continue;
    }

    rawPrints.push({ setCode, number, name, card, isBasicEnergy });
  }
}

console.log(`Parsed ${rawPrints.length} raw Standard prints from tcgdex.`);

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
  const { setCode, number, name, card, isBasicEnergy } = p;

  if (isBasicEnergy && name in BASIC_ENERGY_NAME_TO_ID) {
    printIndex.push([setCode, number, BASIC_ENERGY_NAME_TO_ID[name]]);
    continue;
  }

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
    functionalCards.push({ defId, setCode, number, name, card });
  }
  printIndex.push([setCode, number, defId]);
}

console.log(
  `Merged ${rawPrints.length} prints into ${functionalCards.length} unique Functional Standard cards (+ 19 builtin/basic energy IDs = ${19 + functionalCards.length} total).`
);

// Helper: detect flags from tcgdex data
function computeFlags(card, name) {
  const flags = [];
  const isEx = card.suffix === 'EX' || card.suffix === 'ex' || /\bex$/.test(name);
  if (isEx) {
    flags.push('CardFlags::IS_EX');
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

// Emit attack slices for functional cards that have attacks
for (const fc of functionalCards) {
  const attacks = (fc.card.attacks || []).slice(0, 3);
  if (attacks.length === 0) continue;
  lines.push(`static ATK_${fc.defId}: [AttackDef; ${attacks.length}] = [`);
  for (const a of attacks) {
    const cost = (a.cost || [])
      .map((c) => ENERGY_MAP[c] || 'EnergyType::Colorless')
      .join(', ');
    const dmg = parseDamage(a.damage);
    lines.push(`    AttackDef { name: ${rustStr(getEn(a.name) || 'Attack')}, cost: &[${cost}], damage: ${dmg}, extra: AttackExtra::None },`);
  }
  lines.push('];');
}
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
    c.category === 'Pokemon' && c.types && c.types[0] && ENERGY_MAP[c.types[0]]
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
  const prizeVal = c.category === 'Pokemon' ? (isEx ? 2 : 1) : 0;
  const flags = computeFlags(c, fc.name);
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
