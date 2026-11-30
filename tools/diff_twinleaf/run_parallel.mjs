#!/usr/bin/env node
/**
 * Parallel shard runner for `tools/diff_twinleaf/diff_test.ts`.
 * Usage: node tools/diff_twinleaf/run_parallel.mjs [total_games=10000] [workers=cpu_count]
 */

import { spawn } from 'node:child_process';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const totalGames = parseInt(process.argv[2] || '10000', 10);
const workers = Math.min(totalGames, parseInt(process.argv[3] || String(os.cpus().length), 10));

const tsxBin = path.join(__dirname, 'node_modules/.bin/tsx');
const scriptPath = path.join(__dirname, 'diff_test.ts');
const nodePath = path.join(__dirname, 'node_modules');

const t0 = Date.now();
const perWorker = Math.floor(totalGames / workers);
const rem = totalGames % workers;

let offset = 0;
const promises = [];

for (let w = 0; w < workers; w++) {
  const count = perWorker + (w < rem ? 1 : 0);
  const start = offset;
  offset += count;

  promises.push(
    new Promise((resolve, reject) => {
      const proc = spawn(tsxBin, [scriptPath, String(count), String(start)], {
        env: { ...process.env, NODE_PATH: nodePath },
        stdio: ['ignore', 'pipe', 'pipe'],
      });
      let out = '';
      let err = '';
      proc.stdout.on('data', (d) => (out += d.toString()));
      proc.stderr.on('data', (d) => (err += d.toString()));
      proc.on('close', (code) => {
        if (code !== 0) {
          reject(new Error(`Worker ${w} (start=${start}, count=${count}) failed:\n${err}\n${out}`));
        } else {
          const m = out.match(/\((\d+) synchronized steps\)/);
          resolve(m ? parseInt(m[1], 10) : 0);
        }
      });
    })
  );
}

try {
  const stepCounts = await Promise.all(promises);
  const totalSteps = stepCounts.reduce((a, b) => a + b, 0);
  const elapsed = ((Date.now() - t0) / 1000).toFixed(2);
  console.log(
    `PARALLEL DIFF PASS: ${totalGames} games (${totalSteps} synchronized steps) across ${workers} workers — 100% aligned between ct-engine and twinleafgg/ptcg-server in ${elapsed}s!`
  );
} catch (e) {
  console.error(e.message);
  process.exit(1);
}
