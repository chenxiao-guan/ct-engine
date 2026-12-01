#!/usr/bin/env node
/**
 * One-command "new set" sync:
 *   1. optionally fetch the latest tcgdex commit and bump tcgdex.lock.json,
 *   2. regenerate sets/src/generated_cards.rs + manifest at the pinned revision,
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
const lockPath = 'tools/gen_carddb/tcgdex.lock.json';
const lock = JSON.parse(fs.readFileSync(lockPath, 'utf8'));

if (pull) {
  if (!fs.existsSync(`${cache}/.git`)) {
    console.log('No tcgdex checkout yet; the generator will clone the pinned revision.');
  } else {
    console.log('Fetching latest tcgdex master...');
    execFileSync('git', ['-C', cache, 'fetch', '--depth', '1', 'origin', 'master'], {
      stdio: 'inherit',
    });
    const rev = execFileSync('git', ['-C', cache, 'rev-parse', 'FETCH_HEAD'], {
      encoding: 'utf8',
    }).trim();
    if (rev !== lock.rev) {
      const next = {
        ...lock,
        rev,
        updated_at: new Date().toISOString(),
      };
      fs.writeFileSync(lockPath, JSON.stringify(next, null, 2) + '\n');
      console.log(`Updated ${lockPath}: ${lock.rev} -> ${rev}`);
    } else {
      console.log(`Pinned tcgdex revision already current: ${rev}`);
    }
  }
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
