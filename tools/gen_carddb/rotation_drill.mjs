#!/usr/bin/env node
/**
 * M4 "new series + rotation" drill.
 *
 * Proves the two contracts that make rotation cheap and safe:
 *   1. Switching the active regulation marks only flips `IS_ROTATED` flags;
 *      every existing Functional Card ID and name stays identical.
 *   2. Adding a new set through an overlay appends new IDs at the end and
 *      never renumbers an existing card.
 *
 * Usage: node tools/gen_carddb/rotation_drill.mjs
 */
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFileSync } from 'node:child_process';

const root = process.cwd();
const gen = path.join(root, 'tools/gen_carddb/gen_carddb.mjs');
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'ct-rotation-drill-'));

function run(out, extra = []) {
  const manifest = path.join(tmp, path.basename(out) + '.manifest.json');
  const stdout = execFileSync(
    process.execPath,
    [gen, '--out', out, '--manifest', manifest, ...extra],
    { cwd: root, encoding: 'utf8' }
  );
  return { stdout, manifest };
}

function parseCards(file) {
  const src = fs.readFileSync(file, 'utf8');
  const cards = [];
  for (const m of src.matchAll(
    /CardDef \{ id: (\d+), name_id: \d+, name: ("(?:[^"\\]|\\.)*"), kind: [^,]+,.*?flags: ([^,]+(?:\.[a-z_]+\([^)]*\))*), attacks:/g
  )) {
    cards.push({ id: parseInt(m[1], 10), name: m[2], flags: m[3] });
  }
  return cards;
}

function constNum(file, name) {
  const src = fs.readFileSync(file, 'utf8');
  const m = src.match(new RegExp(`pub const ${name}: (?:usize|u32) = (\\d+);`));
  return m ? parseInt(m[1], 10) : null;
}

function digestIds(cards) {
  return cards.map((c) => `${c.id}:${c.name}`).join('|');
}

const baseOut = path.join(tmp, 'base.rs');
const rotatedOut = path.join(tmp, 'rotated.rs');
const newSetOut = path.join(tmp, 'newset.rs');

const baseResult = run(baseOut);
run(rotatedOut, ['--rotation', 'standard-2026']);
run(newSetOut, ['--overlay', 'tools/gen_carddb/fixtures/overlays']);

const base = parseCards(baseOut);
const rotated = parseCards(rotatedOut);
const newSet = parseCards(newSetOut);

let failures = 0;
function check(name, ok, detail = '') {
  console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${detail ? `  (${detail})` : ''}`);
  if (!ok) failures += 1;
}

const checkedIn = path.join(root, 'sets/src/generated_cards.rs');
check(
  'checked-in generated_cards.rs is reproducible',
  fs.readFileSync(baseOut, 'utf8') === fs.readFileSync(checkedIn, 'utf8'),
  'run `node tools/gen_carddb/gen_carddb.mjs` if this fails'
);

const baseManifest = JSON.parse(fs.readFileSync(baseResult.manifest, 'utf8'));
const blankTrainers = baseManifest.filter(
  (e) => e.category === 'Trainer' && !(e.effect || '').trim()
);
check(
  'every Standard Trainer needing a script has text',
  blankTrainers.length === 0,
  blankTrainers.map((e) => `${e.set} ${e.num} ${e.name}`).join(', ')
);

check('rotation keeps every ID + name stable', digestIds(base) === digestIds(rotated));
const baseRotated = constNum(baseOut, 'ROTATED_CARD_COUNT');
const rotatedRotated = constNum(rotatedOut, 'ROTATED_CARD_COUNT');
check(
  'standard-2026 flags a non-empty rotated set',
  rotatedRotated > 0 && rotatedRotated > baseRotated,
  `current=${baseRotated}, 2026=${rotatedRotated}`
);
const zard = rotated.find((c) => c.id === 700);
check(
  'G-mark Charizard ex is rotated in standard-2026',
  !!zard && /CardFlags::IS_ROTATED/.test(zard.flags),
  zard ? zard.name : 'card 700 missing'
);

const baseCount = constNum(baseOut, 'NUM_STANDARD_CARDS');
const newCount = constNum(newSetOut, 'NUM_STANDARD_CARDS');
check(
  'new-series overlay appends only new IDs',
  newCount === baseCount + 2 &&
    newSet.length === base.length + 2 &&
    digestIds(base) === digestIds(newSet.slice(0, base.length)),
  `base=${baseCount}, new=${newCount}`
);
check(
  'new-series overlay cards are visible at the tail',
  newSet.some((c) => c.id >= baseCount && c.name.includes('Drill Test')),
  newSet.slice(baseCount).map((c) => `${c.id}:${c.name}`).join(', ')
);

console.log(
  failures === 0
    ? '\nROTATION DRILL PASS: ID-stable rotation + append-only new-set sync.'
    : `\nROTATION DRILL FAIL: ${failures} check(s) failed.`
);
fs.rmSync(tmp, { recursive: true, force: true });
process.exit(failures === 0 ? 0 : 1);
