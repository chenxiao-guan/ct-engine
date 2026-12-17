#!/usr/bin/env node
/**
 * Compile attack semantic contracts into a static Rust module:
 *   sets/src/attack_contract_generated.rs
 *
 * Source of truth: `tools/gen_carddb/manifest.json`.
 *
 * The manifest is the card pipeline's scripted-card record. Each Pokémon
 * record carries the printed English text (`effect`) and printed damage
 * (`damage`) for every attack that the pure-data `AttackExtra` compiler could
 * not handle on its own. Those are exactly the attacks whose semantics live in
 * handwritten scripts, so they are the ones a text-derived contract audit must
 * watch. (Attacks the compiler lowered to pure data are intentionally absent
 * from `manifest.json` and are outside this text-derived audit.)
 *
 * Two deterministic classes are derived from the printed text:
 *
 *   STATUS_ATTACKS
 *     Attacks that unconditionally make the opponent's Active Pokémon and/or
 *     the attacking Pokémon itself Confused / Poisoned / Burned / Asleep /
 *     Paralyzed. Conditional applications ("If heads", "Flip a coin",
 *     "If you go second", "You may ...") and applications to a switched-in
 *     "new Active Pokémon" are deliberately excluded: they cannot be asserted
 *     on a neutral board without encoding the trigger. The stored bitmask uses
 *     the `ct_core::types::SpecialConditions` bits.
 *
 *   BASE_DAMAGE_ATTACKS
 *     Attacks with a plain printed numeric damage (> 0) whose effect text does
 *     not change the attack's damage. Any text that can alter damage
 *     ("more damage", "for each", "does nothing", coin flips, "instead",
 *     "this attack does", "damage to ...", "damage counters", "if ...",
 *     Weakness/Resistance, etc.) is excluded, as are attacks that apply a
 *     Special Condition (a checkup would add damage before the fixture can
 *     observe the attack) and cards with any Ability (so no attacker ability
 *     can silently modify the number). The audit then asserts exact printed
 *     damage on a neutral board chosen dynamically from the Rust card DB.
 *
 * Usage (from the repository root):
 *   node tools/gen_carddb/gen_attack_contract.mjs
 *   node tools/gen_carddb/gen_attack_contract.mjs --check   # CI drift gate
 */
import fs from 'node:fs';

const manifestPath = 'tools/gen_carddb/manifest.json';
const outPath = 'sets/src/attack_contract_generated.rs';
const checkOnly = process.argv.includes('--check');

function rustStr(s) {
  return (
    '"' +
    String(s)
      .replace(/\\/g, '\\\\')
      .replace(/"/g, '\\"')
      .replace(/\r/g, '\\r')
      .replace(/\n/g, '\\n')
      .replace(/\t/g, '\\t') +
    '"'
  );
}

// tcgdex occasionally leaves raw HTML energy-symbol spans in the English text
// (Mega Evolution block). Strip the tags so the printed wording is what gets
// parsed and reported.
function cleanText(text) {
  return String(text ?? '')
    .replace(/<\/?span[^>]*>/gi, '')
    .replace(/\s+/g, ' ')
    .trim();
}

const CONDITIONS = {
  Poisoned: 'SC::POISONED',
  Burned: 'SC::BURNED',
  Asleep: 'SC::ASLEEP',
  Paralyzed: 'SC::PARALYZED',
  Confused: 'SC::CONFUSED',
};
const CONDITION_RE = 'Confused|Poisoned|Burned|Asleep|Paralyzed';

// "is/are now X [, Y, and Z]" — the printed unconditional application form.
const STATUS_CLAUSE_RE = new RegExp(
  `\\b(?:is|are) now ((?:${CONDITION_RE})(?:(?:,\\s*|\\s+and\\s+|,\\s*and\\s+)(?:${CONDITION_RE}))*)\\.?`,
  'gi'
);
const STATUS_SUBJECT_RE =
  /(Your opponent's Active Pokémon|Both Active Pokémon|This Pokémon|The new Active Pokémon|that Pokémon|it)\s*$/i;
// Any conditional wording in the same sentence before the status predicate means
// the application itself is conditional.
const CONDITIONAL_PREFIX_RE = /\b(?:if|unless|flip|coin|heads|tails|you may|when|whenever|exactly)\b/i;
// Conservative guard: if the effect text anywhere contains conditional wording,
// the attack is not treated as an unconditional status contract. This
// intentionally drops trailing checkup modifiers such as Altaria's "If either
// of them is tails, that Pokémon is still Asleep".
const CONDITIONAL_ANYWHERE_RE = /\b(?:if|unless|flip|coin|heads|tails|when|whenever)\b/i;

function parseStatus(effect) {
  const text = cleanText(effect);
  if (!text) return null;
  if (CONDITIONAL_ANYWHERE_RE.test(text)) return null;

  const defender = new Set();
  const attacker = new Set();
  let clauses = 0;
  let rejected = false;

  for (const sentence of text.split(/(?<=[.!?])\s+/)) {
    STATUS_CLAUSE_RE.lastIndex = 0;
    let match;
    while ((match = STATUS_CLAUSE_RE.exec(sentence))) {
      clauses += 1;
      const prefix = sentence.slice(0, match.index);
      if (CONDITIONAL_PREFIX_RE.test(prefix)) {
        rejected = true;
        continue;
      }
      const subjectMatch = prefix.match(STATUS_SUBJECT_RE);
      const subject = subjectMatch ? subjectMatch[1].toLowerCase() : null;
      if (!subject) {
        rejected = true;
        continue;
      }
      const conditions = match[1]
        .split(/,|\band\b/i)
        .map((s) => s.trim())
        .filter(Boolean);
      if (conditions.length === 0) {
        rejected = true;
        continue;
      }
      let target = null;
      if (subject === "your opponent's active pokémon") target = defender;
      else if (subject === 'this pokémon') target = attacker;
      else if (subject === 'both active pokémon') target = { add: (c) => { defender.add(c); attacker.add(c); } };
      else {
        // "The new Active Pokémon", "that Pokémon", "it": requires a switch /
        // conditional flow, so this attack is not a clean neutral-board contract.
        rejected = true;
        continue;
      }
      for (const cond of conditions) {
        if (CONDITIONS[cond]) target.add(cond);
        else rejected = true;
      }
    }
  }

  if (clauses === 0 || rejected) return null;
  if (defender.size === 0 && attacker.size === 0) return null;
  return {
    defender: [...defender].sort(),
    attacker: [...attacker].sort(),
  };
}

// Damage-altering / damage-dependent wording that disqualifies an attack from
// the fixed-base-damage class.
const BASE_REJECT = [
  /\bmore damage\b/i,
  /\bfor each\b/i,
  /\bdoes nothing\b/i,
  /\bflip\b/i,
  /\bcoin\b/i,
  /\bheads\b/i,
  /\btails\b/i,
  /\bdamage counter/i,
  /\binstead\b/i,
  /\bthis attack does\b/i,
  /\bdamage to (?:1|2|3|4|each|your|that|the new|all|both)\b/i,
  /\b(?:Confused|Poisoned|Burned|Asleep|Paralyzed)\b/i,
  /\bweakness\b/i,
  /\bresistance\b/i,
  /\badditional damage\b/i,
  /\bextra damage\b/i,
  /\bprevent\b/i,
  /\breduce\b/i,
  /\bless damage\b/i,
  /\bunless\b/i,
  /\bif\b/i,
  /\bput\b.*\bdamage\b/i,
  /\bplace\b.*\bdamage\b/i,
  /\bdoes? \d+ damage\b/i,
  /\bthis pokémon also does\b/i,
];

// "Choose 1 of your opponent's Active Pokémon's attacks." — the interactive
// attack-lock wording. We only accept the complete, unconditional sentence so
// the required prompt and target are unambiguous.
const ATTACK_LOCK_RE =
  /^Choose 1 of your opponent's Active Pokémon's attacks\. During your opponent's next turn, that Pokémon can't use that attack\.$/;

function parsePlainDamage(raw, allowZero = false) {
  const s = String(raw ?? '').trim();
  if (!/^\d+$/.test(s)) return null;
  const n = Number(s);
  if (!Number.isFinite(n) || (allowZero ? n < 0 : n <= 0)) return null;
  return n;
}

const manifest = JSON.parse(fs.readFileSync(manifestPath, 'utf8'));

const statusAttacks = [];
const baseAttacks = [];
const attackLockAttacks = [];
const excluded = {
  statusConditionalOrOther: 0,
  statusVariableDamage: 0,
  baseZeroDamage: 0,
  baseVariableDamage: 0,
  baseNoAbility: 0,
  baseDamageChanging: 0,
};

const seen = new Set();
for (const card of manifest) {
  if (card.category !== 'Pokemon') continue;
  const attacks = [...(card.attacks ?? [])].sort((a, b) => a.idx - b.idx);
  for (const atk of attacks) {
    const key = `${card.id}:${atk.idx}`;
    if (seen.has(key)) {
      throw new Error(`duplicate manifest attack ${key}`);
    }
    seen.add(key);

    const effect = cleanText(atk.effect);
    const rawDamage = String(atk.damage ?? '').trim();
    // Status attacks may legitimately print 0 damage; base-damage contracts
    // require a positive printed number.
    const printedDamage = parsePlainDamage(rawDamage, true);
    const positiveDamage =
      printedDamage !== null && printedDamage > 0 ? printedDamage : null;
    const mentionsCondition = new RegExp(`\\b(?:${CONDITION_RE})\\b`, 'i').test(effect);

    // ---- ATTACK_LOCK_ATTACKS -------------------------------------------
    // Also classified as fixed damage below when the printed damage is plain.
    if (ATTACK_LOCK_RE.test(effect) && printedDamage !== null) {
      attackLockAttacks.push({
        card: card.id,
        cardName: card.name,
        attackIdx: atk.idx,
        attackName: atk.name,
        effect,
        printedDamage,
      });
    }

    // ---- STATUS_ATTACKS -------------------------------------------------
    const status = parseStatus(effect);
    if (status) {
      if (printedDamage === null) {
        excluded.statusVariableDamage += 1;
      } else {
        statusAttacks.push({
          card: card.id,
          cardName: card.name,
          attackIdx: atk.idx,
          attackName: atk.name,
          effect,
          printedDamage,
          defender: status.defender,
          attacker: status.attacker,
        });
      }
      // A status attack is never also a fixed-base-damage contract: checkup
      // damage on the newly conditioned Pokémon would race the assertion.
      continue;
    }
    if (mentionsCondition) {
      // Conditional / non-application mention of a Special Condition (e.g.
      // "If heads ... is now Poisoned", or "If ... is Poisoned, this attack does
      // 120 more damage"): not an unconditional status contract and not a
      // damage-neutral attack either.
      excluded.statusConditionalOrOther += 1;
      continue;
    }

    // ---- BASE_DAMAGE_ATTACKS -------------------------------------------
    if (positiveDamage === null) {
      if (rawDamage === '' || (/^\d+$/.test(rawDamage) && Number(rawDamage) === 0)) {
        excluded.baseZeroDamage += 1;
      } else {
        excluded.baseVariableDamage += 1;
      }
      continue;
    }
    if ((card.abilities ?? []).length > 0) {
      excluded.baseNoAbility += 1;
      continue;
    }
    if (BASE_REJECT.some((re) => re.test(effect))) {
      excluded.baseDamageChanging += 1;
      continue;
    }
    baseAttacks.push({
      card: card.id,
      cardName: card.name,
      attackIdx: atk.idx,
      attackName: atk.name,
      effect,
      expectedDamage: positiveDamage,
    });
  }
}

statusAttacks.sort((a, b) => a.card - b.card || a.attackIdx - b.attackIdx);
baseAttacks.sort((a, b) => a.card - b.card || a.attackIdx - b.attackIdx);
attackLockAttacks.sort((a, b) => a.card - b.card || a.attackIdx - b.attackIdx);

function conditionExpr(list) {
  if (list.length === 0) return '0';
  return list.map((c) => CONDITIONS[c]).join(' | ');
}

function conditionComment(list) {
  return list.length === 0 ? 'none' : list.join(' + ');
}

const lines = [];
lines.push('// @generated by tools/gen_carddb/gen_attack_contract.mjs — do not edit by hand.');
lines.push('//! Text-derived semantic contracts for Pokémon attacks in the Standard pool.');
lines.push('//!');
lines.push('//! Source: `tools/gen_carddb/manifest.json` (scripted-card records and their');
lines.push('//! non-auto attack text). Audited by `sets/tests/attack_contract.rs`.');
lines.push('//!');
lines.push('//! `STATUS_ATTACKS` lists unconditional Special Condition applications.');
lines.push('//! `BASE_DAMAGE_ATTACKS` lists attacks whose printed numeric damage is not');
lines.push('//! altered by their effect text.');
lines.push('//! `ATTACK_LOCK_ATTACKS` lists attacks that must let the player choose one');
lines.push('//! of the opponent Active Pokémon\'s attacks to lock for the next turn.');
lines.push('');
lines.push('use ct_core::types::{CardDefId, SpecialConditions as SC};');
lines.push('');
lines.push('/// Unconditional Special Condition application contract.');
lines.push('///');
lines.push('/// `defender_conditions` / `attacker_conditions` are `SpecialConditions`');
lines.push('/// bitmasks that must be present immediately after the attack.');
lines.push('#[derive(Clone, Copy, Debug)]');
lines.push('pub struct StatusAttack {');
lines.push('    pub card: CardDefId,');
lines.push('    pub attack_idx: u8,');
lines.push('    pub card_name: &\'static str,');
lines.push('    pub attack_name: &\'static str,');
lines.push('    pub defender_conditions: u8,');
lines.push('    pub attacker_conditions: u8,');
lines.push('    pub printed_damage: u16,');
lines.push('    pub effect: &\'static str,');
lines.push('}');
lines.push('');
lines.push(`/// ${statusAttacks.length} unconditional status attacks derived from printed text.`);
lines.push('pub const STATUS_ATTACKS: &[StatusAttack] = &[');
for (const a of statusAttacks) {
  lines.push(`    // ${a.card} ${a.cardName} — ${a.attackName} (printed damage ${a.printedDamage})`);
  lines.push(`    //   defender: ${conditionComment(a.defender)}; attacker: ${conditionComment(a.attacker)}`);
  lines.push(`    //   text: ${JSON.stringify(a.effect)}`);
  lines.push(
    `    StatusAttack { card: ${a.card}, attack_idx: ${a.attackIdx}, card_name: ${rustStr(
      a.cardName
    )}, attack_name: ${rustStr(a.attackName)}, defender_conditions: ${conditionExpr(
      a.defender
    )}, attacker_conditions: ${conditionExpr(a.attacker)}, printed_damage: ${
      a.printedDamage
    }, effect: ${rustStr(a.effect)} },`
  );
}
lines.push('];');
lines.push('');
lines.push('/// Interactive attack-lock contract.');
lines.push('///');
lines.push('/// Attacking must leave a `PendingStep::ChooseAttackLock` for the attacker,');
lines.push('/// naming the Defending Pokémon as the attack source.');
lines.push('#[derive(Clone, Copy, Debug)]');
lines.push('pub struct AttackLockAttack {');
lines.push('    pub card: CardDefId,');
lines.push('    pub attack_idx: u8,');
lines.push('    pub card_name: &\'static str,');
lines.push('    pub attack_name: &\'static str,');
lines.push('    pub printed_damage: u16,');
lines.push('    pub effect: &\'static str,');
lines.push('}');
lines.push('');
lines.push(`/// ${attackLockAttacks.length} attack-lock attacks derived from printed text.`);
lines.push('pub const ATTACK_LOCK_ATTACKS: &[AttackLockAttack] = &[');
for (const a of attackLockAttacks) {
  lines.push(`    // ${a.card} ${a.cardName} — ${a.attackName} (printed damage ${a.printedDamage})`);
  lines.push(
    `    AttackLockAttack { card: ${a.card}, attack_idx: ${a.attackIdx}, card_name: ${rustStr(
      a.cardName
    )}, attack_name: ${rustStr(a.attackName)}, printed_damage: ${a.printedDamage}, effect: ${rustStr(
      a.effect
    )} },`
  );
}
lines.push('];');
lines.push('');
lines.push('/// Fixed printed-damage attack contract.');
lines.push('///');
lines.push('/// On a neutral turn-2 board the attack must deal exactly `expected_damage`');
lines.push('/// to the opponent\'s Active Pokémon (no Weakness / Resistance / Ability /');
lines.push('/// Tool modifiers).');
lines.push('#[derive(Clone, Copy, Debug)]');
lines.push('pub struct BaseDamageAttack {');
lines.push('    pub card: CardDefId,');
lines.push('    pub attack_idx: u8,');
lines.push('    pub card_name: &\'static str,');
lines.push('    pub attack_name: &\'static str,');
lines.push('    pub expected_damage: u16,');
lines.push('    pub effect: &\'static str,');
lines.push('}');
lines.push('');
lines.push(`/// ${baseAttacks.length} fixed-damage attacks derived from printed text.`);
lines.push('pub const BASE_DAMAGE_ATTACKS: &[BaseDamageAttack] = &[');
for (const a of baseAttacks) {
  lines.push(`    // ${a.card} ${a.cardName} — ${a.attackName}: expected ${a.expectedDamage}`);
  lines.push(`    //   text: ${JSON.stringify(a.effect)}`);
  lines.push(
    `    BaseDamageAttack { card: ${a.card}, attack_idx: ${a.attackIdx}, card_name: ${rustStr(
      a.cardName
    )}, attack_name: ${rustStr(a.attackName)}, expected_damage: ${a.expectedDamage}, effect: ${rustStr(
      a.effect
    )} },`
  );
}
lines.push('];');
lines.push('');

const output = lines.join('\n');
if (checkOnly) {
  const existing = fs.existsSync(outPath) ? fs.readFileSync(outPath, 'utf8') : '';
  if (existing !== output) {
    console.error(
      `${outPath} is stale — run: node tools/gen_carddb/gen_attack_contract.mjs`
    );
    process.exit(1);
  }
  console.log(
    `attack contract list is up to date: ${statusAttacks.length} status attacks, ${baseAttacks.length} fixed-damage attacks, ${attackLockAttacks.length} attack-lock attacks`
  );
} else {
  fs.writeFileSync(outPath, output);
  console.log(
    `wrote ${outPath}: ${statusAttacks.length} status attacks, ${baseAttacks.length} fixed-damage attacks, ${attackLockAttacks.length} attack-lock attacks`
  );
}
console.log(
  `  manifest scanned: ${seen.size} attacks across scripted Pokémon; excluded:`,
  JSON.stringify(excluded)
);
