#!/usr/bin/env node
/**
 * Build a compact, checked-in LimitlessTCG Standard meta snapshot.
 *
 * Usage:
 *   node tools/meta/build_snapshot.mjs \
 *     [--input-dir .cache/limitless] [--out tools/meta/limitless_snapshot.json] \
 *     [--top 20] [--min-players 100] [--refresh]
 *
 * With `--refresh` (or an empty input dir) the script uses the public
 * LimitlessTCG API to download the 50 most recent Standard tournaments,
 * keeping events with >= --min-players and published decklists.
 *
 * The snapshot stores aggregate card usage plus one representative 60-card
 * list per archetype, never the full 1000+ deck corpus.
 */
import fs from 'node:fs';
import path from 'node:path';

const args = process.argv.slice(2);
function arg(flag, fallback) {
  const i = args.indexOf(flag);
  return i >= 0 && args[i + 1] ? args[i + 1] : fallback;
}
const inputDir = arg('--input-dir', '.cache/limitless');
const outPath = arg('--out', 'tools/meta/limitless_snapshot.json');
const topN = parseInt(arg('--top', '20'), 10);
const minPlayers = parseInt(arg('--min-players', '100'), 10);
const refresh = args.includes('--refresh');
const API = 'https://play.limitlesstcg.com/api';

// PTCGL / Limitless set-code aliases -> tcgdex / ct-engine set codes.
const SET_ALIASES = { CRI: 'CHR', '30C': '30TH', SVP: 'PR-SV' };

function normalizeCard(c) {
  const set = SET_ALIASES[c.set] || c.set;
  const rawNum = String(c.number);
  const number = /^\d+$/.test(rawNum) ? String(parseInt(rawNum, 10)) : rawNum;
  return { count: c.count, set, number, name: c.name };
}

function deckCards(pl) {
  const dl = pl.decklist;
  if (!dl) return null;
  const out = { pokemon: [], trainer: [], energy: [] };
  let total = 0;
  for (const sec of ['pokemon', 'trainer', 'energy']) {
    for (const c of dl[sec] || []) {
      const n = normalizeCard(c);
      out[sec].push(n);
      total += n.count;
    }
  }
  return total === 60 ? out : null;
}

async function getJson(url) {
  const res = await fetch(url, { headers: { accept: 'application/json' } });
  if (!res.ok) throw new Error(`${url} -> HTTP ${res.status}`);
  return res.json();
}

async function refreshCache() {
  fs.mkdirSync(inputDir, { recursive: true });
  const listing = await getJson(`${API}/tournaments?game=PTCG&format=STANDARD&limit=100`);
  const picked = listing.filter((t) => t.players >= minPlayers).slice(0, 24);
  fs.writeFileSync(path.join(inputDir, '_index.json'), JSON.stringify(listing, null, 2));
  for (const t of picked) {
    const file = path.join(inputDir, `${t.id}.json`);
    if (fs.existsSync(file)) continue;
    const standings = await getJson(`${API}/tournaments/${t.id}/standings`);
    fs.writeFileSync(file, JSON.stringify(standings));
    process.stdout.write(`fetched ${t.id} (${t.players}p)\n`);
  }
}

if (refresh || !fs.existsSync(inputDir)) await refreshCache();

const index = fs.existsSync(path.join(inputDir, '_index.json'))
  ? JSON.parse(fs.readFileSync(path.join(inputDir, '_index.json'), 'utf8'))
  : [];
const byId = new Map(index.map((t) => [t.id, t]));
const files = fs
  .readdirSync(inputDir)
  .filter((f) => f.endsWith('.json') && f !== '_index.json')
  .sort();

const archetypes = new Map();
const cardUsage = new Map();
const tournaments = [];
let totalDecks = 0;

for (const file of files) {
  const id = path.basename(file, '.json');
  const standings = JSON.parse(fs.readFileSync(path.join(inputDir, file), 'utf8'));
  const meta = byId.get(id) || {};
  let n = 0;
  for (const pl of standings) {
    if (!pl.decklist) continue;
    n += 1;
    totalDecks += 1;
    const arch = (pl.deck && pl.deck.name) || 'Unknown';
    let a = archetypes.get(arch);
    if (!a) {
      a = { name: arch, decks: 0, best: null, bestPlacing: Infinity };
      archetypes.set(arch, a);
    }
    a.decks += 1;
    const cards = deckCards(pl);
    if (cards && (pl.placing || 9999) < a.bestPlacing) {
      a.bestPlacing = pl.placing || 9999;
      a.best = cards;
    }
    for (const sec of ['pokemon', 'trainer', 'energy']) {
      for (const c of (pl.decklist[sec] || [])) {
        const key = `${SET_ALIASES[c.set] || c.set}|${c.number}|${c.name}`;
        const prev = cardUsage.get(key) || {
          set: SET_ALIASES[c.set] || c.set,
          number: /^\d+$/.test(String(c.number)) ? String(parseInt(c.number, 10)) : String(c.number),
          name: c.name,
          count: 0,
          decks: 0,
        };
        prev.count += c.count;
        prev.decks += 1;
        cardUsage.set(key, prev);
      }
    }
  }
  tournaments.push({
    id,
    name: meta.name || '',
    date: meta.date || '',
    players: meta.players || n,
    decklists: n,
  });
}

const ranked = [...archetypes.values()]
  .filter((a) => a.name !== 'Other' && a.name !== 'Unknown' && a.best)
  .sort((a, b) => b.decks - a.decks);
const top = ranked.slice(0, topN);
const topDecks = top.reduce((s, a) => s + a.decks, 0);

const snapshot = {
  $schema: 'ct-meta-snapshot/1',
  generated_at: new Date().toISOString(),
  source: 'LimitlessTCG public API (https://play.limitlesstcg.com/api)',
  format: 'STANDARD',
  tournaments,
  total_decks: totalDecks,
  top_archetypes: topN,
  top_archetype_decks: topDecks,
  archetypes: top.map((a) => ({
    name: a.name,
    decks: a.decks,
    share: +(a.decks / totalDecks).toFixed(5),
    sample_deck: a.best,
  })),
  card_usage: [...cardUsage.values()].sort((a, b) => b.count - a.count),
};

fs.mkdirSync(path.dirname(outPath), { recursive: true });
fs.writeFileSync(outPath, JSON.stringify(snapshot, null, 2) + '\n');
console.log(
  `Wrote ${outPath}: ${tournaments.length} tournaments, ${totalDecks} decks, ` +
    `${top.length} archetypes (${topDecks} decks), ${snapshot.card_usage.length} unique cards.`
);
