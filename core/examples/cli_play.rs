use std::env;
use std::io::{self, Write};

use ct_core::action::Action;
use ct_core::cards::{card_def, sample_fire_deck, sample_water_grass_deck};
use ct_core::effect::query_max_hp;
use ct_core::rng::Rng;
use ct_core::state::{GameState, PokemonSlot};
use ct_core::types::{MAX_BENCH, PlayerId, SlotRef, SpecialConditions as SC};

fn fmt_slot(game: &GameState, owner: PlayerId, sref: SlotRef, slot: &PokemonSlot) -> String {
    let Some(top) = slot.top_card() else {
        return "[empty]".to_string();
    };
    let def = card_def(game.cards[top as usize].def_id);
    let max_hp = query_max_hp(game, owner, sref);
    let mut conds = Vec::new();
    if slot.conditions.has(SC::POISONED) {
        conds.push("PSN");
    }
    if slot.conditions.has(SC::BURNED) {
        conds.push("BRN");
    }
    if slot.conditions.has(SC::ASLEEP) {
        conds.push("SLP");
    }
    if slot.conditions.has(SC::PARALYZED) {
        conds.push("PAR");
    }
    if slot.conditions.has(SC::CONFUSED) {
        conds.push("CNF");
    }
    let cond_str = if conds.is_empty() {
        String::new()
    } else {
        format!(" [{}]", conds.join(","))
    };
    format!(
        "{} ({}/{} HP, {}E){}",
        def.name,
        max_hp.saturating_sub(slot.damage),
        max_hp,
        slot.energies.len(),
        cond_str
    )
}

fn describe_action(game: &GameState, player: PlayerId, act: Action) -> String {
    let pl = &game.players[player as usize];
    match act {
        Action::EndOrDone => "End Turn / Done".into(),
        Action::Attack(i) => {
            if let Some(top) = pl.active.top_card() {
                let def = card_def(game.cards[top as usize].def_id);
                if let Some(atk) = def.attacks.get(i as usize) {
                    return format!("Attack [{}]: {} ({} dmg)", i, atk.name, atk.damage);
                }
            }
            format!("Attack({i})")
        }
        Action::RetreatToBench(b) => format!("Retreat -> Bench[{b}]"),
        Action::SelectBench(b) => format!(
            "Select Bench[{b}]: {}",
            fmt_slot(game, player, SlotRef::Bench(b), &pl.bench[b as usize])
        ),
        Action::SelectPrize(p) => format!("Take Prize slot #{p}"),
        Action::SelectActiveEnergy(e) => {
            let name = pl
                .active
                .energies
                .get(e as usize)
                .map(|id| card_def(game.cards[id as usize].def_id).name)
                .unwrap_or("?");
            format!("Discard Active Energy[{e}]: {name}")
        }
        Action::SelectNumber(n) => format!("Draw {n} mulligan card(s)"),
        Action::SelectHand(h) => {
            let name = pl
                .hand
                .get(h as usize)
                .map(|id| card_def(game.cards[id as usize].def_id).name)
                .unwrap_or("?");
            format!("Hand[{h}]: {name}")
        }
        Action::PlayHandOnSlot { hand_idx, slot_idx } => {
            let name = pl
                .hand
                .get(hand_idx as usize)
                .map(|id| card_def(game.cards[id as usize].def_id).name)
                .unwrap_or("?");
            let tgt = if slot_idx == 0 {
                "Active".to_string()
            } else {
                format!("Bench[{}]", slot_idx - 1)
            };
            format!("Play/Attach Hand[{hand_idx}] ({name}) -> {tgt}")
        }
        Action::UseAbility(s) => format!("Use Ability on slot {s}"),
        Action::UseStadium => "Use Stadium effect".into(),
        Action::SelectSlot(s) => format!("Select Slot {s}"),
        Action::SelectDeck(d) => format!("Select Deck[{d}]"),
        Action::SelectDiscard(d) => format!("Select Discard[{d}]"),
    }
}

fn print_board(game: &GameState) {
    println!("\n========================================================");
    println!(
        "Turn {} | Phase: {:?} | ActivePlayer: P{} | Pending: {:?}",
        game.turn,
        game.phase,
        game.active_player,
        game.pending.top()
    );
    if let Some((owner, stad)) = game.stadium {
        println!(
            "Stadium: {} (owner P{})",
            card_def(game.cards[stad as usize].def_id).name,
            owner
        );
    }
    for p in 0..2u8 {
        let pl = &game.players[p as usize];
        println!(
            "--- P{} (Deck:{} Hand:{} Discard:{} Prizes:{} BenchLimit:{}) ---",
            p,
            pl.deck.len(),
            pl.hand.len(),
            pl.discard.len(),
            pl.prizes_left(),
            pl.bench_limit
        );
        println!("  Active: {}", fmt_slot(game, p, SlotRef::Active, &pl.active));
        let mut bench_parts = Vec::new();
        for b in 0..MAX_BENCH {
            if !pl.bench[b].is_empty() {
                bench_parts.push(format!(
                    "[{}]: {}",
                    b,
                    fmt_slot(game, p, SlotRef::Bench(b as u8), &pl.bench[b])
                ));
            }
        }
        if !bench_parts.is_empty() {
            println!("  Bench:  {}", bench_parts.join(" | "));
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let seed: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(42);
    let auto_bot = args.iter().any(|a| a == "--bot");

    let mut game = GameState::new(sample_fire_deck(), sample_water_grass_deck(), seed);
    let mut bot_rng = Rng::from_seed(seed ^ 0x1337);
    let stdin = io::stdin();

    println!("ct-core CLI (seed={seed}, mode={})", if auto_bot { "bot-vs-bot" } else { "human P0 vs bot P1" });

    while !game.is_over() {
        let actor = game.acting_player().unwrap();
        let mask = game.legal_mask();
        let legal: Vec<Action> = mask
            .iter()
            .enumerate()
            .filter_map(|(i, &b)| b.then(|| Action::decode(i).unwrap()))
            .collect();

        if auto_bot || actor == 1 {
            let pick = legal[bot_rng.gen_range(legal.len())];
            if auto_bot {
                println!("T{} P{}: {}", game.turn, actor, describe_action(&game, actor, pick));
            }
            game.step(pick).unwrap();
        } else {
            print_board(&game);
            println!("Legal actions for P0:");
            for (i, &act) in legal.iter().enumerate() {
                println!("  ({i}) {}", describe_action(&game, actor, act));
            }
            loop {
                print!("Choose action [0..{}]: ", legal.len() - 1);
                io::stdout().flush().unwrap();
                let mut line = String::new();
                if stdin.read_line(&mut line).unwrap() == 0 {
                    return;
                }
                if let Ok(idx) = line.trim().parse::<usize>() {
                    if idx < legal.len() {
                        game.step(legal[idx]).unwrap();
                        break;
                    }
                }
                println!("Invalid choice, try again.");
            }
        }
    }

    print_board(&game);
    println!("GAME OVER! Outcome: {:?}", game.winner);
}
