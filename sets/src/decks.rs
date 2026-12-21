//! PTCGL / LimitlessTCG decklist text importer + 4 mainstream Standard meta decks.

use ct_core::cards::{
    CARD_FIRE_ENERGY, CARD_GRASS_ENERGY, CARD_PSYCHIC_ENERGY, CARD_WATER_ENERGY, card_def,
};
use ct_core::types::{CardDefId, CardFlags, DECK_SIZE};

use crate::generated_cards::{
    CARD_DARKNESS_ENERGY, CARD_FAIRY_ENERGY, CARD_FIGHTING_ENERGY, CARD_LIGHTNING_ENERGY,
    CARD_METAL_ENERGY, PRINT_INDEX,
};

/// Lookup a `(set_code, number)` pair in the sorted `PRINT_INDEX` (cold path only).
pub fn lookup_print(set_code: &str, number: &str) -> Option<CardDefId> {
    let code = match set_code {
        "SVP" => "PR-SV",
        other => other,
    };
    let num = number.trim_start_matches('0');
    let num = if num.is_empty() { "0" } else { num };
    PRINT_INDEX
        .binary_search_by(|(sc, n, _)| sc.cmp(&code).then_with(|| n.cmp(&num)))
        .ok()
        .map(|idx| PRINT_INDEX[idx].2)
}

fn lookup_basic_energy_by_name(name: &str) -> Option<CardDefId> {
    let lower = name.to_ascii_lowercase();
    if lower.contains("fire") || lower.contains("{r}") {
        Some(CARD_FIRE_ENERGY)
    } else if lower.contains("water") || lower.contains("{w}") {
        Some(CARD_WATER_ENERGY)
    } else if lower.contains("grass") || lower.contains("{g}") {
        Some(CARD_GRASS_ENERGY)
    } else if lower.contains("psychic") || lower.contains("{p}") {
        Some(CARD_PSYCHIC_ENERGY)
    } else if lower.contains("lightning") || lower.contains("{l}") {
        Some(CARD_LIGHTNING_ENERGY)
    } else if lower.contains("fighting") || lower.contains("{f}") {
        Some(CARD_FIGHTING_ENERGY)
    } else if lower.contains("darkness") || lower.contains("{d}") {
        Some(CARD_DARKNESS_ENERGY)
    } else if lower.contains("metal") || lower.contains("{m}") {
        Some(CARD_METAL_ENERGY)
    } else if lower.contains("fairy") || lower.contains("{y}") {
        Some(CARD_FAIRY_ENERGY)
    } else {
        None
    }
}

/// Parse a PTCGL / LimitlessTCG standard 60-card decklist text into `[CardDefId; 60]`.
///
/// Enforces:
/// - Exactly 60 cards
/// - At most 4 copies of any non-Basic-Energy card (by functional `name_id`)
pub fn parse_ptcgl_decklist(text: &str) -> Result<[CardDefId; DECK_SIZE], String> {
    let mut cards: Vec<CardDefId> = Vec::with_capacity(DECK_SIZE);

    for (line_no, raw_line) in text.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty()
            || line.starts_with('#')
            || line.starts_with("//")
            || line.starts_with("Pokémon:")
            || line.starts_with("Pokemon:")
            || line.starts_with("Trainer:")
            || line.starts_with("Energy:")
            || line.starts_with("Total Cards:")
        {
            continue;
        }

        // Format: `<qty> <Card Name...> <SET> <NUM>` (or `<qty> Basic {R} Energy SVE 2`)
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.len() < 3 {
            return Err(format!("line {}: invalid decklist entry '{}'", line_no + 1, line));
        }
        let qty: usize = tokens[0]
            .parse()
            .map_err(|_| format!("line {}: invalid quantity '{}'", line_no + 1, tokens[0]))?;

        // Strip optional trailing foil/PH markers like "PH" if any
        let num_tok = tokens[tokens.len() - 1];
        let set_tok = tokens[tokens.len() - 2];
        let name_part = tokens[1..tokens.len() - 2].join(" ");

        let def_id = if let Some(id) = lookup_print(set_tok, num_tok) {
            id
        } else if name_part.to_ascii_lowercase().contains("energy") {
            lookup_basic_energy_by_name(&name_part).ok_or_else(|| {
                format!(
                    "line {}: unknown energy '{} {} {}'",
                    line_no + 1,
                    name_part,
                    set_tok,
                    num_tok
                )
            })?
        } else {
            return Err(format!(
                "line {}: unknown card '{} {} {}'",
                line_no + 1,
                name_part,
                set_tok,
                num_tok
            ));
        };

        for _ in 0..qty {
            cards.push(def_id);
        }
    }

    if cards.len() != DECK_SIZE {
        return Err(format!(
            "decklist must contain exactly {} cards, found {}",
            DECK_SIZE,
            cards.len()
        ));
    }

    // Validate 4-copy rule (exempting Basic Energies) and max-1 ACE SPEC rule
    let mut name_counts = std::collections::HashMap::<u16, usize>::new();
    let mut ace_spec_count = 0usize;
    for &id in &cards {
        let def = card_def(id);
        if def.flags.contains(CardFlags::IS_ACE_SPEC) {
            ace_spec_count += 1;
            if ace_spec_count > 1 {
                return Err(format!(
                    "decklist may contain at most 1 ACE SPEC card (second found: '{}')",
                    def.name
                ));
            }
        }
        if def.flags.contains(CardFlags::IS_BASIC_ENERGY) {
            continue;
        }
        let c = name_counts.entry(def.name_id).or_insert(0);
        *c += 1;
        if *c > 4 {
            return Err(format!(
                "more than 4 copies of '{}' in decklist",
                def.name
            ));
        }
    }

    let mut out = [0u16; DECK_SIZE];
    out.copy_from_slice(&cards);
    Ok(out)
}

/// Meta Deck 1: Charizard ex / Pidgeot ex / Dusknoir (60 cards)
pub const DECK_CHARIZARD_PIDGEOT: &str = r#"
Pokémon: 19
3 Charmander OBF 26
1 Charmander MEW 4
2 Charmeleon PAF 8
3 Charizard ex OBF 125
2 Pidgey OBF 162
1 Pidgeotto MEW 17
2 Pidgeot ex OBF 164
2 Duskull SFA 18
1 Dusclops SFA 19
1 Dusknoir SFA 20
1 Fezandipiti ex SFA 38

Trainer: 34
4 Buddy-Buddy Poffin TEF 144
4 Ultra Ball SVI 196
4 Rare Candy SVI 191
2 Nest Ball SVI 181
2 Super Rod PAL 188
2 Night Stretcher SFA 61
2 Counter Catcher PAR 160
1 Prime Catcher TEF 157
4 Arven SVI 166
4 Iono PAL 185
2 Boss's Orders PAL 172
1 Defiance Band SVI 169
1 Rescue Board TEF 159
1 Artazon PAL 171

Energy: 7
7 Basic {R} Energy SVE 2
"#;

/// Meta Deck 2: Dragapult ex / Drakloak / Budew (60 cards)
pub const DECK_DRAGAPULT: &str = r#"
Pokémon: 19
4 Dreepy TWM 128
4 Drakloak TWM 129
3 Dragapult ex TWM 130
2 Duskull SFA 18
1 Dusclops SFA 19
1 Dusknoir SFA 20
1 Hawlucha SVI 118
1 Budew PRE 4
1 Fezandipiti ex SFA 38
1 Cleffa OBF 80

Trainer: 33
4 Buddy-Buddy Poffin TEF 144
4 Ultra Ball SVI 196
2 Rare Candy SVI 191
2 Nest Ball SVI 181
2 Earthen Vessel PAR 163
2 Night Stretcher SFA 61
1 Super Rod PAL 188
2 Counter Catcher PAR 160
1 Switch SVI 194
4 Arven SVI 166
4 Iono PAL 185
2 Boss's Orders PAL 172
1 Rescue Board TEF 159
1 Sparkling Crystal SCR 142
1 Jamming Tower TWM 153

Energy: 8
4 Basic {R} Energy SVE 2
4 Basic {P} Energy SVE 5
"#;

/// Meta Deck 3: Raging Bolt ex / Teal Mask Ogerpon ex (60 cards)
pub const DECK_RAGING_BOLT: &str = r#"
Pokémon: 13
4 Raging Bolt ex TEF 123
4 Teal Mask Ogerpon ex TWM 25
1 Squawkabilly ex PAL 169
1 Fezandipiti ex SFA 38
1 Mew ex MEW 151
1 Slither Wing PAR 107
1 Iron Thorns ex TWM 77

Trainer: 34
4 Nest Ball SVI 181
4 Ultra Ball SVI 196
4 Earthen Vessel PAR 163
3 Energy Retrieval SVI 171
2 Night Stretcher SFA 61
1 Super Rod PAL 188
1 Switch SVI 194
1 Prime Catcher TEF 157
4 Professor Sada's Vitality PAR 170
3 Professor's Research SVI 189
2 Boss's Orders PAL 172
2 Judge SVI 176
1 Bravery Charm PAL 173
2 Area Zero Underdepths SCR 131

Energy: 13
6 Basic {G} Energy SVE 1
4 Basic {L} Energy SVE 4
3 Basic {F} Energy SVE 6
"#;

/// Meta Deck 4: Gardevoir ex / Drifloon / Scream Tail / Munkidori (60 cards)
pub const DECK_GARDEVOIR: &str = r#"
Pokémon: 17
4 Ralts SVI 84
3 Kirlia SVI 85
2 Gardevoir ex SVI 86
2 Munkidori TWM 95
1 Drifloon SVI 89
1 Scream Tail PAR 86
1 Mew ex MEW 151
1 Fezandipiti ex SFA 38
1 Klefki SVI 96
1 Budew PRE 4

Trainer: 33
4 Buddy-Buddy Poffin TEF 144
4 Ultra Ball SVI 196
2 Nest Ball SVI 181
1 Secret Box TWM 163
2 Earthen Vessel PAR 163
2 Night Stretcher SFA 61
1 Super Rod PAL 188
2 Counter Catcher PAR 160
1 Rare Candy SVI 191
4 Iono PAL 185
4 Arven SVI 166
2 Professor's Research SVI 189
1 Boss's Orders PAL 172
2 Bravery Charm PAL 173
1 Artazon PAL 171

Energy: 10
7 Basic {P} Energy SVE 5
3 Basic {D} Energy SVE 7
"#;

/// All curated meta decks: the four hand-maintained M2 flagship lists plus the
/// 20 representative LimitlessTCG Standard archetypes captured in
/// `tools/meta/limitless_snapshot.json`.
pub fn all_meta_decks() -> Result<Vec<(&'static str, [CardDefId; DECK_SIZE])>, String> {
    let mut out = vec![
        (
            "Charizard/Pidgeot",
            parse_ptcgl_decklist(DECK_CHARIZARD_PIDGEOT)?,
        ),
        ("Dragapult", parse_ptcgl_decklist(DECK_DRAGAPULT)?),
        (
            "RagingBolt/Ogerpon",
            parse_ptcgl_decklist(DECK_RAGING_BOLT)?,
        ),
        ("Gardevoir", parse_ptcgl_decklist(DECK_GARDEVOIR)?),
    ];
    // Keep the four curated flagship lists authoritative when an archetype
    // name collides (e.g. "Dragapult"); still expose every distinct Limitless
    // archetype.
    let mut seen: std::collections::HashSet<&'static str> =
        out.iter().map(|(name, _)| *name).collect();
    for &(name, _, deck) in crate::meta::META_DECKS.iter() {
        if seen.insert(name) {
            out.push((name, deck));
        }
    }
    Ok(out)
}
