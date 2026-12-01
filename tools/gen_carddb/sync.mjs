#!/usr/bin/env node
/**
 * One-command "new set" sync:
 *   1. refresh the pinned tcgdex sparse checkout (optional --pull),
 *   2. regenerate sets/src/generated_cards.rs + manifest,
 *   3. print the diff surface for review,
 *   4. run the ID-stability / rotation drill.
 *
 * Usage:
 *   node tools/gen_carddb/sync.mjs [--pull] [--rotation current]
 */
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';

const args = process.argv.slice(2);
const pull = args.includes('--pull');
const ri = args.indexOf('--rotation');
const rotation = ri >= 0 ? args[ri + 1] : null;

const cache = '.cache/tcgdex';
if (pull && fs.existsSync(cache)) {
  console.log('Refreshing tcgdex checkout...');
  execFileSync('git', ['-C', cache, 'pull', '--ff-only'], { stdio: 'inherit' });
}

const genArgs = ['tools/gen_carddb/gen_carddb.mjs'];
if (rotation) genArgs.push('--rotation', rotation);
console.log('Regenerating card database...');
execFileSync(process.execPath, genArgs, { stdio: 'inherit' });

console.log('\nDiff surface (review before committing):');
try {
  execFileSync('git', ['diff', '--stat', '--', 'sets/src/generated_cards.rs', 'tools/gen_carddb/manifest.json'], {
    stdio: 'inherit',
  });
  const added = execFileSync('git', ['diff', '--numstat', '--', 'sets/src/generated_cards.rs'], {
    encoding: 'utf8',
  }).trim();
  if (!added) console.log('  no changes (pin already up to date)');
} catch {
  // git not available / not a repo: not fatal for the data step.
}

console.log('\nRunning rotation + append-only drill...');
execFileSync(process.execPath, ['tools/gen_carddb/rotation_drill.mjs'], { stdio: 'inherit' });

console.log(
  '\nNext: implement new cards (see docs/CARD_PIPELINE.md), run `cargo test --release`,' +
    ' `fuzz_all_pool 10000`, and `meta_report`.'
);
