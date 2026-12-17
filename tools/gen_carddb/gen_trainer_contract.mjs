#!/usr/bin/env node
/**
 * Compile the Standard Trainer "contract audit" lists into a static Rust module:
 *   sets/src/trainer_contract_generated.rs
 *
 * The lists are derived ONLY from the printed card text in
 * `tools/gen_carddb/manifest.json` (never from `.cache` or the Rust scripts) so
 * that the audit is an independent statement of what the card *says*:
 *
 *   HAND_DISCARD_TRAINERS
 *     Item / Supporter cards whose printed text makes discarding cards from
 *     your own hand a mandatory play cost. `sets/tests/trainer_contract.rs`
 *     asserts that playing one on a hand with enough options produces a
 *     `DiscardHand` prompt for the acting player instead of silently
 *     auto-picking a card.
 *
 *   DRAW_TRAINERS
 *     Item / Supporter cards whose printed text starts with an unconditional
 *     fixed draw clause ("Draw N cards."). The audit checks that the deck
 *     shrinks by exactly N. Cards that reset/discard the hand first, draw
 *     "until you have N cards", draw dynamically ("for each ..."), or flip a
 *     coin for the count are intentionally excluded; see the notes below and
 *     the header of `sets/tests/trainer_contract.rs`.
 *
 * Scope notes (the generator's textual criteria are part of the contract):
 *   - Only `category == "Trainer"` and `trainerType` in {Item, Supporter}.
 *     Stadiums, Tools and Pokémon are audited elsewhere.
 *   - HAND_DISCARD only matches the mandatory cost sentence
 *     "You can use this card only if you discard ... from your hand".
 *     Excluded:
 *       * "Discard your hand" (all-hand effects): Professor's Research (373),
 *         Carmine (1301), Larry's Skill (1768), Amarys (1764).
 *       * Optional hand discards: Gwynn (2960, "up to 2 ... from your hand"),
 *         Naveen (2791, "you may discard any number of cards from your hand").
 *       * Hand-size based trimmers: Hand Trimmer (1144, "Each player discards
 *         cards from their hand until they have 5"; also discards the opponent
 *         first, so it is not a pure own-hand cost).
 *       * Opponent-hand discards: Eri (1141), Xerosic's Machinations (1387),
 *         Grabber (180), Energy Swatter (2786), Team Rocket's Bother-Bot
 *         (2096), etc.
 *       * Discards from deck / in play: Brilliant Blender (1689), Hole-Digging
 *         Shovel (2787), Super Potion (1925), Tool Scrapper (2273), Megaton
 *         Blower (1707), etc.
 *     Any matched clause containing "random", "all", or "opponent" is dropped
 *     defensively even though the current pool has no such cost clause.
 *   - DRAW requires a sentence-initial imperative "Draw N cards." clause (or
 *     "Draw N card." in the text) and then excludes any effect that discards or
 *     shuffles the hand or puts cards from hand into the deck, because in those
 *     cases the observable number of cards drawn is not the hand effect:
 *       * hand reset / shuffle: Judge (360), Iono (565), Katy (361),
 *         Youngster (380), Parasol Lady (939), Lacey (1522), Drasna (1698),
 *         Lillie's Determination (2487), Atticus (991), Lucian (1313),
 *         Harlequin (2271), Brassius (761), Unfair Stamp (1321),
 *         Team Rocket's Archer (2094).
 *       * hand discard / hand-to-deck before drawing: Professor's Research
 *         (373), Carmine (1301), Kofu (1521), Dendra (559).
 *       * hand-reducing follow-up: Amarys (1764, draws 4, then "discard your
 *         hand" at end of turn).
 *       * "draw cards until you have N cards in your hand": Grusha (564),
 *         Surfer (1712), Naveen (2791), Team Rocket's Ariana (2095), Mela
 *         (937). The effective target depends on board state and is not a
 *         fixed count.
 *       * dynamic "for each" draws: Awakening Drum (1136), Clive (992),
 *         Morty's Conviction (1149), Emma (2873), Jett (2961), Gwynn (2960).
 *       * coin-flip / conditional-only draws: Picnicker (2318), Drasna (1698),
 *         Tyme (1715), Lt. Surge's Bargain (2488), Team Rocket's Ariana (2095).
 *     Cards that keep the fixed first draw but have a *conditional extra* draw
 *     (Falkner, Norman, Billy & O'Nare, Emcee's Hype) ARE included with the
 *     base count; the audit fixture keeps those conditions false, and
 *     `sets/tests/trainer_contract.rs` asserts those fixture preconditions.
 *
 * Usage (from the repository root):
 *   node tools/gen_carddb/gen_trainer_contract.mjs
 *   node tools/gen_carddb/gen_trainer_contract.mjs --check   # CI drift gate
 */
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');
const manifestPath = path.join(repoRoot, 'tools/gen_carddb/manifest.json');
const outPath = path.join(repoRoot, 'sets/src/trainer_contract_generated.rs');
const checkOnly = process.argv.includes('--check');

const TRAINER_TYPES = new Set(['Item', 'Supporter']);

// --- HAND_DISCARD_TRAINERS -------------------------------------------------

/** Mandatory own-hand discard cost: "only if you discard ... from your hand". */
const HAND_DISCARD_COST = /only if you discard ([^.;\n]*?) from your hand/i;
/** Clauses we refuse to turn into a hand-choice contract. */
const HAND_DISCARD_UNSUPPORTED = /\brandom\b|\bopponent\b|\ball\b|discard your hand/i;

function parseHandDiscard(effect) {
  const m = effect.match(HAND_DISCARD_COST);
  if (!m) return null;
  const clause = m[1].trim();
  if (HAND_DISCARD_UNSUPPORTED.test(clause)) return null;
  const n = clause.match(/(\d+)\s+(?:other\s+)?cards?/i);
  const count = n ? Number(n[1]) : 1;
  if (!Number.isInteger(count) || count < 1 || count > 9) {
    throw new Error(`unexpected hand-discard cost clause: ${JSON.stringify(clause)}`);
  }
  return { count, clause };
}

// --- DRAW_TRAINERS ---------------------------------------------------------

/** Sentence-initial unconditional fixed draw: "Draw 2 cards." */
const FIXED_DRAW = /(?:^|[.!?]\s+|\n+)Draw (\d+) cards?\./i;
/** Effects that move/remove the hand around the draw, making a hand delta unsound. */
const HAND_MANIPULATION =
  /discard your hand|shuffle your hand|put (?:a|an|1|2|up to \d+|any number of) cards? from your hand/i;

function parseFixedDraw(effect) {
  const m = effect.match(FIXED_DRAW);
  if (!m) return null;
  if (HAND_MANIPULATION.test(effect)) return null;
  const count = Number(m[1]);
  if (!Number.isInteger(count) || count < 1) {
    throw new Error(`unexpected draw count: ${m[1]}`);
  }
  return { count, clause: m[0].trim() };
}

/** Extra note appended to DRAW comments when the card has a follow-up effect. */
function drawNote(effect) {
  if (/\bdraw \d+ more cards\b/i.test(effect)) {
    return '; extra draw is conditional — fixture keeps it off';
  }
  if (/from your discard pile into your hand/i.test(effect)) {
    return '; also recovers from discard — audit measures deck shrink';
  }
  if (/put this .* into your hand instead of the discard pile/i.test(effect)) {
    return '; conditional self-return — fixture keeps it off';
  }
  if (/shuffle this .* into your deck/i.test(effect)) {
    return '; conditional self-shuffle — fixture keeps it off';
  }
  if (/look at your face-down prize cards/i.test(effect)) {
    return '; also looks at prizes (no hand change)';
  }
  if (/switch out your opponent's active/i.test(effect)) {
    return '; also switches opponent Active';
  }
  return '';
}

// --- Build the lists -------------------------------------------------------

const manifest = JSON.parse(fs.readFileSync(manifestPath, 'utf8'));
if (!Array.isArray(manifest)) {
  throw new Error(`${manifestPath}: expected an array of card records`);
}

const cards = manifest
  .filter(
    (c) =>
      c &&
      c.category === 'Trainer' &&
      TRAINER_TYPES.has(c.trainerType) &&
      typeof c.effect === 'string',
  )
  .sort((a, b) => a.id - b.id);

const handDiscard = [];
const draw = [];
for (const card of cards) {
  if (!Number.isInteger(card.id) || typeof card.name !== 'string') {
    throw new Error(`manifest record without id/name: ${JSON.stringify(card)}`);
  }
  const effect = card.effect.replace(/\r\n?/g, '\n');

  const hd = parseHandDiscard(effect);
  if (hd) {
    handDiscard.push({ id: card.id, name: card.name, count: hd.count, clause: hd.clause });
  }

  const dr = parseFixedDraw(effect);
  if (dr) {
    draw.push({ id: card.id, name: card.name, count: dr.count, note: drawNote(effect) });
  }
}

// Guard against a silently empty or duplicated audit list.
for (const [label, list] of [
  ['HAND_DISCARD_TRAINERS', handDiscard],
  ['DRAW_TRAINERS', draw],
]) {
  if (list.length === 0) throw new Error(`${label} is empty — manifest shape changed?`);
  const ids = new Set();
  for (const entry of list) {
    if (ids.has(entry.id)) throw new Error(`${label}: duplicate card id ${entry.id}`);
    ids.add(entry.id);
  }
}

const hdLines = handDiscard.map(
  (e) => `    (${e.id}, ${e.count}), // ${e.name} — discard ${e.count} from hand ("${e.clause}")`,
);
const drLines = draw.map((e) => `    (${e.id}, ${e.count}), // ${e.name} — draw ${e.count}${e.note}`);

const out = `// @generated by tools/gen_carddb/gen_trainer_contract.mjs — do not edit by hand.
//! Generated audit lists for Standard Trainer contracts. Regenerate with:
//!   node tools/gen_carddb/gen_trainer_contract.mjs
//! (CI may run it with \`--check\` to fail on drift.)
//!
//! Derived only from printed card text in \`tools/gen_carddb/manifest.json\`;
//! see the generator's header for the full inclusion / exclusion rules.
//!
//! Scope summary:
//! * HAND_DISCARD_TRAINERS matches the mandatory cost sentence
//!   "You can use this card only if you discard ... from your hand".
//!   Excluded: "Discard your hand" (Professor's Research, Carmine, Larry's
//!   Skill, Amarys), optional hand discards (Gwynn, Naveen), the each-player
//!   Hand Trimmer, opponent-hand discards (Eri, Xerosic's Machinations, ...),
//!   and discards from the deck / Pokémon in play.
//! * DRAW_TRAINERS matches a sentence-initial unconditional fixed
//!   "Draw N cards." clause. Excluded: hand resets/shuffles (Judge, Iono,
//!   Katy, Youngster, ...), hand discards or hand-to-deck before drawing
//!   (Professor's Research, Carmine, Kofu, Dendra, Amarys), "draw cards until
//!   you have N" (Grusha, Surfer, Naveen, Team Rocket's Ariana, Mela), dynamic
//!   "for each" draws (Awakening Drum, Clive, Emma, Jett, Gwynn, Morty's
//!   Conviction), and coin-flip/conditional-only draws (Picnicker, Drasna,
//!   Tyme, Lt. Surge's Bargain, Team Rocket's Ariana).

use ct_core::types::CardDefId;

/// Item / Supporter cards whose printed text makes discarding cards from your
/// own hand a mandatory cost. The \`u8\` is the number of cards that must be
/// discarded (parsed from the cost clause).
///
/// Audited by \`sets/tests/trainer_contract.rs\`: playing one with enough hand
/// cards must ask the player via a \`DiscardHand\` prompt, not auto-pick.
pub const HAND_DISCARD_TRAINERS: &[(CardDefId, u8)] = &[
${hdLines.join('\n')}
];

/// Item / Supporter cards whose printed text starts with an unconditional fixed
/// draw clause ("Draw N cards."). The \`u8\` is the printed draw count.
///
/// Audited by \`sets/tests/trainer_contract.rs\`: the deck must shrink by
/// exactly that many cards after the card resolves. Excluded: hand resets,
/// hand discards, "draw until you have N", dynamic "for each" draws, and
/// coin-flip draws (see the module header and generator for card lists).
pub const DRAW_TRAINERS: &[(CardDefId, u8)] = &[
${drLines.join('\n')}
];
`;

if (checkOnly) {
  const current = fs.existsSync(outPath) ? fs.readFileSync(outPath, 'utf8') : '';
  if (current !== out) {
    console.error(
      `${path.relative(repoRoot, outPath)} is out of date; run: node tools/gen_carddb/gen_trainer_contract.mjs`,
    );
    process.exit(1);
  }
  console.log(
    `trainer contract list is up to date: ${handDiscard.length} hand-discard, ${draw.length} draw`,
  );
} else {
  fs.writeFileSync(outPath, out);
  console.log(
    `wrote ${path.relative(repoRoot, outPath)}: ${handDiscard.length} hand-discard, ${draw.length} draw`,
  );
}
