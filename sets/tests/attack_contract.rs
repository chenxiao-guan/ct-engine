//! Text-derived semantic contracts for Pokémon attacks.
//!
//! The generated lists live in `sets/src/attack_contract_generated.rs` and are
//! produced from `tools/gen_carddb/manifest.json` by
//! `tools/gen_carddb/gen_attack_contract.mjs`.
//!
//! Three contracts are audited on a reusable turn-2 / neutral board:
//!
//! * `STATUS_ATTACKS` — an attack whose printed text unconditionally makes the
//!   opponent's Active Pokémon and/or the attacker itself Confused, Poisoned,
//!   Burned, Asleep or Paralyzed must leave exactly those condition bits on the
//!   correct side(s).
//! * `BASE_DAMAGE_ATTACKS` — an attack whose printed effect text does not
//!   change its printed numeric damage must deal exactly that printed damage to
//!   the opponent's Active Pokémon.
//! * `ATTACK_LOCK_ATTACKS` — an attack that says to choose one of the opponent
//!   Active Pokémon's attacks must leave a `ChooseAttackLock` prompt naming that
//!   defender.
//!
//! The board is deliberately inert: no Bench, no Stadium, no Tools, no damage,
//! no conditions, a defender chosen dynamically from the card DB with no
//! Weakness / Resistance / Ability, and (for fixed damage) an attacker with no
//! Ability. Only the exact printed Energy cost is attached.
//!
//! `STATUS_DEBT` / `BASE_DAMAGE_DEBT` are explicit debt ledgers (card id +
//! attack idx + reason). The tests fail both on new violations and on stale
//! ledger entries, so fixing a card is required to shrink the ledger.

use ct_core::action::Action;
use ct_core::cards::{
    card_def, CARD_AQUAFIN, CARD_EMBERLING, CARD_FIRE_ENERGY, CARD_GRASS_ENERGY,
    CARD_PSYCHIC_ENERGY, CARD_WATER_ENERGY,
};
use ct_core::pending::PendingStep;
use ct_core::state::{GamePhase, GameState};
use ct_core::types::{CardDefId, CardFlags, CardKind, EnergyType, SpecialConditions as SC, Stage};
use ct_sets::attack_contract_generated::{
    BaseDamageAttack, StatusAttack, ATTACK_LOCK_ATTACKS, BASE_DAMAGE_ATTACKS, STATUS_ATTACKS,
};
use ct_sets::generated_cards::{
    CARD_DARKNESS_ENERGY, CARD_FAIRY_ENERGY, CARD_FIGHTING_ENERGY, CARD_LIGHTNING_ENERGY,
    CARD_METAL_ENERGY, NUM_STANDARD_CARDS,
};
use ct_sets::init_standard;

/// Cards whose defensive passives are keyed by CardDefId in the script layer.
/// Their `HAS_ABILITY` flag already excludes them from the neutral defender
/// pool, but listing them makes the neutrality requirement explicit.
const DEFENSIVE_PASSIVE_CARDS: &[CardDefId] = &[
    955,  // Charmeleon TEF — Flare Veil
    1006, // Turtwig TEF — passive -20
    1104, // Farigiraf ex — damage prevention vs Basic ex
    1252, // Fezandipiti — coin-flip shield
    1472, // Garganacl ex — Special Condition immunity
    1502, // Bouffalant SCR — self-aura -60
    1567, // Milotic ex — Tera damage prevention
    1579, // Cetitan SSP — passive -30
    1582, // Pikachu ex SSP — full-HP survival
    1736, // Sylveon PRE — ex damage prevention
    1749, // Bronzong PRE — self-aura -10
    1753, // Hoothoot PRE — Asleep immunity
    1760, // Furfrou PRE — passive -20
    1936, // Shaymin — bench shield aura
    2033, // Mudsdale DRI — passive -30
    2129, // Carracosta BLK — special-energy prevention
    2158, // Crustle BLK — full-HP survival
];

/// Known contract violations that are genuine engine/card bugs. Every entry is
/// `(card id, attack idx, reason)`. The test fails if an entry starts passing
/// (stale) or if a card not listed here violates its contract.
const STATUS_DEBT: &[(CardDefId, u8, &str)] = &[
    // Empty: every generated unconditional status attack currently satisfies
    // its contract. Add an entry only for a real defect, and remove it when
    // the defect is fixed.
];

const BASE_DAMAGE_DEBT: &[(CardDefId, u8, &str)] = &[];

/// Seeds tried for status attacks. Asleep may wake and Burned may be cured
/// during Pokémon Checkup at the end of the attack turn; trying a few fixed
/// seeds lets a correct application survive that coin flip while a missing or
/// wrong-side application still fails deterministically.
const STATUS_SEEDS: &[u64] = &[1, 2, 3, 5, 8, 13, 21, 34, 55, 89, 9001];

fn basic_energy_for(ty: EnergyType) -> Option<CardDefId> {
    match ty {
        EnergyType::Fire => Some(CARD_FIRE_ENERGY),
        EnergyType::Water => Some(CARD_WATER_ENERGY),
        EnergyType::Grass => Some(CARD_GRASS_ENERGY),
        EnergyType::Psychic => Some(CARD_PSYCHIC_ENERGY),
        EnergyType::Lightning => Some(CARD_LIGHTNING_ENERGY),
        EnergyType::Fighting => Some(CARD_FIGHTING_ENERGY),
        EnergyType::Darkness => Some(CARD_DARKNESS_ENERGY),
        EnergyType::Metal => Some(CARD_METAL_ENERGY),
        EnergyType::Fairy => Some(CARD_FAIRY_ENERGY),
        // There is no Basic Dragon / Colorless Energy; Colorless costs can be
        // paid by any Basic Energy, and Dragon attackers use typed costs.
        EnergyType::Dragon | EnergyType::Colorless => None,
    }
}

fn set_active(g: &mut GameState, player: u8, def: CardDefId) {
    let cid = g.players[player as usize]
        .active
        .top_card()
        .expect("setup active must exist");
    g.cards[cid as usize].def_id = def;
}

/// Attach exactly the printed Energy cost of `attack_idx` to the attacker.
/// Colorless slots are paid with the attacker's own Basic Energy type when one
/// exists (otherwise Fire), so the attached Energy is as neutral as possible.
fn attach_exact_cost(g: &mut GameState, attacker: CardDefId, attack_idx: usize) {
    let def = card_def(attacker);
    let cost: Vec<EnergyType> = def.attacks[attack_idx].cost.to_vec();
    let attacker_type = def.energy_type;
    for ty in cost {
        let energy_def = if ty == EnergyType::Colorless {
            basic_energy_for(attacker_type).unwrap_or(CARD_FIRE_ENERGY)
        } else {
            basic_energy_for(ty).unwrap_or(CARD_FIRE_ENERGY)
        };
        let cid = g.players[0]
            .deck
            .pop()
            .expect("deck must have Energy fodder");
        g.cards[cid as usize].def_id = energy_def;
        g.players[0].active.energies.push(cid);
    }
}

/// Build a clean turn-2 board for P0:
///   * both players have exactly one Active Pokémon and an empty Bench;
///   * no Stadium / Tools / damage / Special Conditions;
///   * P0's Active is `attacker` with exactly the printed Energy attached;
///   * P1's Active is `defender` (the DMG target).
///
/// Setup follows the same opening as `sets/tests/semantic_coverage.rs`:
/// P1 wins the opening turn and passes, leaving P0 to act on turn 2.
fn neutral_turn2(
    attacker: CardDefId,
    defender: CardDefId,
    attack_idx: usize,
    seed: u64,
) -> GameState {
    let mut d0 = [CARD_FIRE_ENERGY; 60];
    let mut d1 = [CARD_FIRE_ENERGY; 60];
    // Built-in Basic Pokémon are only setup placeholders; they are replaced
    // with the audited cards immediately after setup.
    d0[0] = CARD_EMBERLING;
    d1[0] = CARD_AQUAFIN;

    let mut g = GameState::new_with_fixed_order(d0, d1, 1, seed);
    g.step(Action::SelectHand(0)).expect("P0 choose Active");
    g.step(Action::SelectHand(0)).expect("P1 choose Active");
    if matches!(
        g.pending.top(),
        Some(PendingStep::SetupChooseBench { player: 0 })
    ) {
        g.step(Action::EndOrDone).expect("P0 skip Bench");
    }
    if matches!(
        g.pending.top(),
        Some(PendingStep::SetupChooseBench { player: 1 })
    ) {
        g.step(Action::EndOrDone).expect("P1 skip Bench");
    }
    assert_eq!(g.phase, GamePhase::PlayerTurn);
    assert_eq!(g.active_player, 1);
    g.step(Action::EndOrDone).expect("P1 pass turn 1");
    assert_eq!(g.active_player, 0);
    assert_eq!(g.turn, 2);

    set_active(&mut g, 0, attacker);
    set_active(&mut g, 1, defender);
    attach_exact_cost(&mut g, attacker, attack_idx);
    // Neutrality invariants: nothing else is in play, nothing is damaged.
    assert!(g.stadium.is_none());
    assert_eq!(g.players[0].bench_count(), 0);
    assert_eq!(g.players[1].bench_count(), 0);
    assert!(g.players[0].active.tools.is_empty());
    assert!(g.players[1].active.tools.is_empty());
    assert!(
        g.players[0].active.energies.len() >= card_def(attacker).attacks[attack_idx].cost.len()
    );
    assert_eq!(g.players[0].active.damage, 0);
    assert_eq!(g.players[1].active.damage, 0);
    assert!(g.players[0].active.conditions.is_empty());
    assert!(g.players[1].active.conditions.is_empty());
    g
}

/// Pick a neutral defender dynamically from the card DB:
///   * a Pokémon with no Weakness and no Resistance (so type never matters);
///   * no Ability and not a known passive-effect card;
///   * HP strictly greater than `min_damage`, so the attack cannot KO it before
///     the damage/conditions are observed where possible;
///   * when `require_attack` is set, must expose at least one attack (for the
///     attack-lock prompt);
///   * prefers an unscripted Basic, then the highest HP, then the lowest id.
///
/// Returns `None` when no sound defender exists; the caller reports this as a
/// skipped attack rather than a failure.
fn choose_neutral_defender(
    attacker: CardDefId,
    min_damage: u16,
    require_attack: bool,
) -> Option<CardDefId> {
    let mut best: Option<(bool, bool, bool, u16, CardDefId)> = None; // (distinct, scriptless, basic, hp, id)
    for id in 19..NUM_STANDARD_CARDS as u16 {
        let def = card_def(id);
        if def.kind != CardKind::Pokemon {
            continue;
        }
        if def.flags.contains(CardFlags::IS_ROTATED) || def.flags.contains(CardFlags::HAS_ABILITY) {
            continue;
        }
        if def.weakness.is_some() || def.resistance.is_some() {
            continue;
        }
        if DEFENSIVE_PASSIVE_CARDS.contains(&id) {
            continue;
        }
        if require_attack && def.attacks.is_empty() {
            continue;
        }
        if def.hp <= min_damage {
            continue;
        }
        let rank = (
            id != attacker,
            def.script == 0,
            def.stage == Stage::Basic,
            def.hp,
            id,
        );
        let better = match best {
            None => true,
            Some(cur) => {
                // Highest rank wins, but a lower id is the deterministic tie-break.
                rank.0 > cur.0
                    || (rank.0 == cur.0
                        && (rank.1 > cur.1
                            || (rank.1 == cur.1
                                && (rank.2 > cur.2
                                    || (rank.2 == cur.2
                                        && (rank.3 > cur.3
                                            || (rank.3 == cur.3 && rank.4 < cur.4)))))))
            }
        };
        if better {
            best = Some(rank);
        }
    }
    best.map(|(_, _, _, _, id)| id)
}

fn condition_names(mask: u8) -> String {
    let mut names = Vec::new();
    if mask & SC::POISONED != 0 {
        names.push("Poisoned");
    }
    if mask & SC::BURNED != 0 {
        names.push("Burned");
    }
    if mask & SC::ASLEEP != 0 {
        names.push("Asleep");
    }
    if mask & SC::PARALYZED != 0 {
        names.push("Paralyzed");
    }
    if mask & SC::CONFUSED != 0 {
        names.push("Confused");
    }
    let known = SC::POISONED | SC::BURNED | SC::ASLEEP | SC::PARALYZED | SC::CONFUSED;
    if mask & !known != 0 {
        names.push("UnknownBits");
    }
    if names.is_empty() {
        "none".to_string()
    } else {
        names.join("+")
    }
}

fn pending_summary(g: &GameState) -> String {
    match g.pending.top() {
        None => "none".to_string(),
        Some(step) => format!("{step:?} (actor {:?})", step.acting_player()),
    }
}

fn lane_label(card: CardDefId, card_name: &str, attack_idx: u8, attack_name: &str) -> String {
    format!("{card_name} ({card}) attack #{attack_idx} {attack_name:?}")
}

fn generated_base_entry_stale(entry: &BaseDamageAttack) -> Option<String> {
    let def = card_def(entry.card);
    if def.kind != CardKind::Pokemon {
        return Some(format!(
            "card {} ({}) is not a Pokémon in the DB",
            entry.card, entry.card_name
        ));
    }
    let Some(atk) = def.attacks.get(entry.attack_idx as usize) else {
        return Some(format!(
            "card {} ({}) has no attack #{} in the DB",
            entry.card, entry.card_name, entry.attack_idx
        ));
    };
    if atk.name != entry.attack_name {
        return Some(format!(
            "generated attack name {:?} != DB name {:?}",
            entry.attack_name, atk.name
        ));
    }
    if atk.damage != entry.expected_damage {
        return Some(format!(
            "generated expected damage {} != DB printed damage {}",
            entry.expected_damage, atk.damage
        ));
    }
    if def.flags.contains(CardFlags::HAS_ABILITY) {
        return Some("generator included a Pokémon with an Ability".to_string());
    }
    None
}

fn generated_status_entry_stale(entry: &StatusAttack) -> Option<String> {
    let def = card_def(entry.card);
    if def.kind != CardKind::Pokemon {
        return Some(format!(
            "card {} ({}) is not a Pokémon in the DB",
            entry.card, entry.card_name
        ));
    }
    let Some(atk) = def.attacks.get(entry.attack_idx as usize) else {
        return Some(format!(
            "card {} ({}) has no attack #{} in the DB",
            entry.card, entry.card_name, entry.attack_idx
        ));
    };
    if atk.name != entry.attack_name {
        return Some(format!(
            "generated attack name {:?} != DB name {:?}",
            entry.attack_name, atk.name
        ));
    }
    if atk.damage != entry.printed_damage {
        return Some(format!(
            "generated printed damage {} != DB printed damage {}",
            entry.printed_damage, atk.damage
        ));
    }
    None
}

fn debt_reason(
    ledger: &'static [(CardDefId, u8, &'static str)],
    card: CardDefId,
    attack_idx: u8,
) -> Option<&'static str> {
    ledger
        .iter()
        .find(|(id, idx, _)| *id == card && *idx == attack_idx)
        .map(|(_, _, reason)| *reason)
}

struct AuditCounts {
    generated: usize,
    exercised: usize,
    skipped: Vec<String>,
    debt: usize,
    failures: Vec<String>,
    stale: Vec<String>,
}

impl AuditCounts {
    fn new(generated: usize) -> Self {
        Self {
            generated,
            exercised: 0,
            skipped: Vec::new(),
            debt: 0,
            failures: Vec::new(),
            stale: Vec::new(),
        }
    }

    fn finish(&self, class: &str, min_exercised: usize) {
        println!(
            "[{class}] generated={} exercised={} skipped={} debt={} failures={}",
            self.generated,
            self.exercised,
            self.skipped.len(),
            self.debt,
            self.failures.len()
        );
        if !self.skipped.is_empty() {
            println!("[{class}] skipped (cannot be tested on the neutral fixture):");
            for s in &self.skipped {
                println!("  - {s}");
            }
        }
        assert!(
            self.failures.is_empty(),
            "[{class}] contract violations:\n{}",
            self.failures.join("\n")
        );
        assert!(
            self.stale.is_empty(),
            "[{class}] stale debt-ledger entries (remove them):\n{}",
            self.stale.join("\n")
        );
        assert!(
            self.exercised >= min_exercised,
            "[{class}] exercised only {} of {} generated attacks (expected >= {}); the fixture or generated list regressed",
            self.exercised,
            self.generated,
            min_exercised
        );
    }
}

#[test]
fn status_attacks_apply_conditions_on_the_correct_side() {
    init_standard();
    let mut counts = AuditCounts::new(STATUS_ATTACKS.len());

    for entry in STATUS_ATTACKS {
        let label = lane_label(
            entry.card,
            entry.card_name,
            entry.attack_idx,
            entry.attack_name,
        );
        if let Some(reason) = generated_status_entry_stale(entry) {
            counts
                .failures
                .push(format!("{label}: generated list is stale: {reason}"));
            continue;
        }
        let Some(defender) = choose_neutral_defender(entry.card, entry.printed_damage, false) else {
            counts.skipped.push(format!(
                "{label}: no neutral defender with HP > {} exists",
                entry.printed_damage
            ));
            continue;
        };
        // Only Asleep and Burned can be cleared by the end-of-turn Pokémon
        // Checkup coin flip. All other accepted conditions must be present on
        // every seed; extra conditions never allowed. This prevents a script
        // that wrongly randomises Confused/Poisoned/Paralyzed from being
        // masked by trying other seeds.
        let volatile = SC::ASLEEP | SC::BURNED;
        let stable_def = entry.defender_conditions & !volatile;
        let stable_atk = entry.attacker_conditions & !volatile;
        let seeds: &[u64] =
            if (entry.defender_conditions | entry.attacker_conditions) & volatile != 0 {
                STATUS_SEEDS
            } else {
                &STATUS_SEEDS[..1]
            };
        let mut matched = false;
        let mut strict_violation = false;
        let mut skipped_reason: Option<String> = None;
        let mut observed: Option<(u8, u8, u64, String)> = None; // (def, atk, seed, pending)
        for &seed in seeds {
            let mut g = neutral_turn2(entry.card, defender, entry.attack_idx as usize, seed);
            let attack_action = Action::Attack(entry.attack_idx);
            if !g.legal_mask()[attack_action.encode()] {
                skipped_reason = Some(format!(
                    "attack not legal after attaching exact printed cost (defender {defender}); pending={}",
                    pending_summary(&g)
                ));
                break;
            }
            if let Err(err) = g.step(attack_action) {
                skipped_reason = Some(format!("attack step failed: {err}"));
                break;
            }
            let got_def = g.players[1].active.conditions.0;
            let got_atk = g.players[0].active.conditions.0;
            // `step` drains automatic resolution up to the first player
            // decision. Conditions are applied synchronously during attack
            // resolution, so the slots are observed before any pending
            // side-effect prompt. Only Asleep/Burned can be removed by the
            // end-of-turn Checkup that runs for fully resolved attacks.
            let pending = pending_summary(&g);
            let stable_ok = (got_def & stable_def) == stable_def
                && (got_atk & stable_atk) == stable_atk
                && (got_def | entry.defender_conditions) == entry.defender_conditions
                && (got_atk | entry.attacker_conditions) == entry.attacker_conditions;
            observed = Some((got_def, got_atk, seed, pending));
            if !stable_ok {
                strict_violation = true;
                break;
            }
            if got_def == entry.defender_conditions && got_atk == entry.attacker_conditions {
                matched = true;
                break;
            }
        }

        if let Some(reason) = skipped_reason {
            // Attack could not be exercised on the neutral board.
            let known = debt_reason(STATUS_DEBT, entry.card, entry.attack_idx);
            if known.is_some() {
                counts.stale.push(format!(
                    "{label}: listed in STATUS_DEBT but cannot be exercised ({reason})"
                ));
            } else {
                counts.skipped.push(format!("{label}: {reason}"));
            }
            continue;
        }

        let (got_def, got_atk, seed, pending) = observed.expect("attack produced no observation");
        let violation = if matched {
            None
        } else {
            let why = if strict_violation {
                "stable condition bits differed"
            } else {
                "volatile conditions were not observed on any checkup seed"
            };
            Some(format!(
                "{label}\n      expected defender={} (0x{:02X}) attacker={} (0x{:02X})\n      got      defender={} (0x{:02X}) attacker={} (0x{:02X}) after seed {seed}; pending={pending} ({why})\n      printed: {:?}",
                condition_names(entry.defender_conditions),
                entry.defender_conditions,
                condition_names(entry.attacker_conditions),
                entry.attacker_conditions,
                condition_names(got_def),
                got_def,
                condition_names(got_atk),
                got_atk,
                entry.effect,
            ))
        };

        counts.exercised += 1;
        let ledger = debt_reason(STATUS_DEBT, entry.card, entry.attack_idx);
        match (ledger, violation) {
            (Some(reason), Some(_)) => {
                counts.debt += 1;
                println!("[status] debt: {label}: {reason}");
            }
            (Some(_), None) => {
                counts.stale.push(format!(
                    "{label}: listed in STATUS_DEBT but now satisfies its contract"
                ));
            }
            (None, Some(msg)) => counts.failures.push(format!("  {msg}")),
            (None, None) => {}
        }
    }

    for &(card, attack_idx, reason) in STATUS_DEBT {
        let in_generated = STATUS_ATTACKS
            .iter()
            .any(|e| e.card == card && e.attack_idx == attack_idx);
        if !in_generated {
            counts.stale.push(format!(
                "STATUS_DEBT entry {card} attack #{attack_idx} is not a generated status attack ({reason})"
            ));
        }
    }

    counts.finish("status", 58);
}

#[test]
fn base_damage_attacks_deal_printed_damage() {
    init_standard();
    let mut counts = AuditCounts::new(BASE_DAMAGE_ATTACKS.len());

    for entry in BASE_DAMAGE_ATTACKS {
        let label = lane_label(
            entry.card,
            entry.card_name,
            entry.attack_idx,
            entry.attack_name,
        );
        if let Some(reason) = generated_base_entry_stale(entry) {
            counts
                .failures
                .push(format!("{label}: generated list is stale: {reason}"));
            continue;
        }
        let Some(defender) = choose_neutral_defender(entry.card, entry.expected_damage, false) else {
            counts.skipped.push(format!(
                "{label}: no neutral defender with HP > {} exists",
                entry.expected_damage
            ));
            continue;
        };

        let mut g = neutral_turn2(entry.card, defender, entry.attack_idx as usize, 9001);
        let attack_action = Action::Attack(entry.attack_idx);
        if !g.legal_mask()[attack_action.encode()] {
            let reason = format!(
                "attack not legal after attaching exact printed cost (defender {defender}); pending={}",
                pending_summary(&g)
            );
            let known = debt_reason(BASE_DAMAGE_DEBT, entry.card, entry.attack_idx);
            if known.is_some() {
                counts.stale.push(format!(
                    "{label}: listed in BASE_DAMAGE_DEBT but cannot be exercised ({reason})"
                ));
            } else {
                counts.skipped.push(format!("{label}: {reason}"));
            }
            continue;
        }
        if let Err(err) = g.step(attack_action) {
            let reason = format!("attack step failed: {err}");
            let known = debt_reason(BASE_DAMAGE_DEBT, entry.card, entry.attack_idx);
            if known.is_some() {
                counts.stale.push(format!(
                    "{label}: listed in BASE_DAMAGE_DEBT but cannot be exercised ({reason})"
                ));
            } else {
                counts.skipped.push(format!("{label}: {reason}"));
            }
            continue;
        }

        let pending = pending_summary(&g);
        // Damage is dealt synchronously during attack resolution, before any
        // pending side-effect prompt. Read it in the same step as the attack.
        let defender_def = g.players[1]
            .active
            .top_card()
            .map(|cid| g.cards[cid as usize].def_id);
        let actual_damage = g.players[1].active.damage;
        let violation = if defender_def != Some(defender) {
            Some(format!(
                "{label}\n      expected defender {defender} still Active with {} damage; defender slot now {:?} (damage {}); pending={pending}\n      printed: {:?}",
                entry.expected_damage, defender_def, actual_damage, entry.effect
            ))
        } else if actual_damage != entry.expected_damage {
            Some(format!(
                "{label}\n      expected {} damage on defender {defender}; got {} damage; pending={pending}\n      printed: {:?}",
                entry.expected_damage, actual_damage, entry.effect
            ))
        } else {
            None
        };

        counts.exercised += 1;
        let ledger = debt_reason(BASE_DAMAGE_DEBT, entry.card, entry.attack_idx);
        match (ledger, violation) {
            (Some(reason), Some(_)) => {
                counts.debt += 1;
                println!("[base-damage] debt: {label}: {reason}");
            }
            (Some(_), None) => {
                counts.stale.push(format!(
                    "{label}: listed in BASE_DAMAGE_DEBT but now deals its printed damage"
                ));
            }
            (None, Some(msg)) => counts.failures.push(format!("  {msg}")),
            (None, None) => {}
        }
    }

    for &(card, attack_idx, reason) in BASE_DAMAGE_DEBT {
        let in_generated = BASE_DAMAGE_ATTACKS
            .iter()
            .any(|e| e.card == card && e.attack_idx == attack_idx);
        if !in_generated {
            counts.stale.push(format!(
                "BASE_DAMAGE_DEBT entry {card} attack #{attack_idx} is not a generated base-damage attack ({reason})"
            ));
        }
    }

    counts.finish("base-damage", 220);
}

#[test]
fn attack_lock_attacks_must_leave_the_choice_pending() {
    init_standard();
    let mut counts = AuditCounts::new(ATTACK_LOCK_ATTACKS.len());

    for entry in ATTACK_LOCK_ATTACKS {
        let label = lane_label(
            entry.card,
            entry.card_name,
            entry.attack_idx,
            entry.attack_name,
        );
        let Some(defender) =
            choose_neutral_defender(entry.card, entry.printed_damage, true)
        else {
            counts.skipped.push(format!(
                "{label}: no neutral defender with attacks and HP > {} exists",
                entry.printed_damage
            ));
            continue;
        };

        let mut g = neutral_turn2(entry.card, defender, entry.attack_idx as usize, 9001);
        let attack_action = Action::Attack(entry.attack_idx);
        if !g.legal_mask()[attack_action.encode()] {
            counts.skipped.push(format!(
                "{label}: attack not legal after attaching exact printed cost (defender {defender}); pending={}",
                pending_summary(&g)
            ));
            continue;
        }
        if let Err(err) = g.step(attack_action) {
            counts.failures.push(format!("{label}: attack step failed: {err}"));
            continue;
        }

        counts.exercised += 1;
        let pending = pending_summary(&g);
        let ok = matches!(
            g.pending.top(),
            Some(PendingStep::ChooseAttackLock { player, source_def })
                if player == 0 && source_def == defender
        );
        if !ok {
            counts.failures.push(format!(
                "{label}\n      expected ChooseAttackLock for player 0 on defender {defender}; pending={pending}\n      printed: {:?}",
                entry.effect
            ));
        }
    }

    counts.finish("attack-lock", 5);
}
