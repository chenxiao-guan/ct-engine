//! Mega Evolution (I/J/PFL/ASC/POR/CHR/MEG) Pokémon shard A
//! (`tools/gen_carddb/shards/mega_pokemon_a.json`).
//!
//! 250 cards: all 229 hand-written attack scripts from the manifest, 24
//! activatable Abilities, 9 evolution-triggered Abilities, 1 bench-triggered
//! Ability, and 6 passive stat/query Abilities. Every card in the shard gets
//! `script = id`, so the remaining (auto-generated) attacks resolve through the
//! pure-data `AttackExtra` path in `ct-core`.
//!
//! Design rules (identical to the other shards):
//! * only integer `CardDefId` matching — no string lookups, no name comparisons;
//! * zero heap allocation and zero closures on the hot path (`match` on ids,
//!   fixed-size loops over `CardStack`/`ModList`, pure-data `PendingStep` pushes);
//! * every effect is state-guarded, so an empty deck / hand / bench / discard pile
//!   never pushes a dead `PendingStep`;
//! * attacks not listed here fall through to the pure-data `AttackExtra` path in
//!   `ct-core` (the callback returns `false`).

use ct_core::cards::{CardDef, card_def};
use ct_core::effect::{
    get_slot, get_slot_mut, matches_card_filter, query_max_hp as core_max_hp,
    resolve_put_damage_hooks,
};
use ct_core::pending::{CardFilter, PendingStep, SlotFilter};
use ct_core::state::{Expiry, GameState, ModifierKind, TimedModifier};
use ct_core::types::{
    CardDefId, CardFlags, CardKind, EnergyType, PlayerId, SlotRef,
    SpecialConditions as SC, Stage, MAX_BENCH, MAX_SLOTS, PRIZE_COUNT, opponent,
};

use crate::generated_cards::NUM_STANDARD_CARDS;
use crate::primitives;

// ---------------------------------------------------------------------------
// Card IDs owned by this shard
// ---------------------------------------------------------------------------

const MEGA_VENUSAUR_EX: CardDefId = 2373;
const EXEGGCUTE: CardDefId = 2374;
const EXEGGUTOR: CardDefId = 2375;
const TANGROWTH: CardDefId = 2377;
const BAYLEEF: CardDefId = 2379;
const MEGANIUM: CardDefId = 2380;
const SHUCKLE: CardDefId = 2381;
const CELEBI: CardDefId = 2382;
const SHIFTRY: CardDefId = 2385;
const NINJASK: CardDefId = 2387;
const DHELMISE: CardDefId = 2388;
const NINETALES: CardDefId = 2390;
const NUMEL: CardDefId = 2391;
const MEGA_CAMERUPT_EX: CardDefId = 2392;
const PYROAR: CardDefId = 2394;
const VOLCANION: CardDefId = 2395;
const RABOOT: CardDefId = 2397;
const CINDERACE: CardDefId = 2398;
const CENTISKORCH: CardDefId = 2400;
const CHI_YU: CardDefId = 2401;
const MANTINE: CardDefId = 2402;
const KYOGRE: CardDefId = 2404;
const MEGA_ABOMASNOW_EX: CardDefId = 2406;
const CLAWITZER: CardDefId = 2408;
const INTELEON: CardDefId = 2411;
const SNOM: CardDefId = 2412;
const FROSMOTH: CardDefId = 2413;
const MAGNEZONE: CardDefId = 2417;
const RAIKOU: CardDefId = 2418;
const MEGA_MANECTRIC_EX: CardDefId = 2420;
const PACHIRISU: CardDefId = 2421;
const KADABRA: CardDefId = 2425;
const ALAKAZAM: CardDefId = 2426;
const JYNX: CardDefId = 2427;
const KIRLIA: CardDefId = 2429;
const MEGA_GARDEVOIR_EX: CardDefId = 2430;
const SHEDINJA: CardDefId = 2431;
const GRUMPIG: CardDefId = 2433;
const XERNEAS: CardDefId = 2434;
const HOUNDSTONE: CardDefId = 2436;
const SANDSLASH: CardDefId = 2439;
const TYROGUE: CardDefId = 2441;
const HARIYAMA: CardDefId = 2443;
const LUNATONE: CardDefId = 2444;
const SOLROCK: CardDefId = 2445;
const MEGA_LUCARIO_EX: CardDefId = 2447;
const MARSHADOW: CardDefId = 2450;
const NACLSTACK: CardDefId = 2453;
const GARGANACL: CardDefId = 2454;
const CRAWDAUNT: CardDefId = 2455;
const MEGA_ABSOL_EX: CardDefId = 2456;
const SPIRITOMB: CardDefId = 2457;
const THIEVUL: CardDefId = 2460;
const GRAFAIAI: CardDefId = 2462;
const STEELIX: CardDefId = 2463;
const MEGA_MAWILE_EX: CardDefId = 2464;
const DIALGA: CardDefId = 2465;
const TINKATUFF: CardDefId = 2467;
const TINKATON: CardDefId = 2468;
const GHOLDENGO: CardDefId = 2469;
const MEGA_LATIAS_EX: CardDefId = 2470;
const LATIOS: CardDefId = 2471;
const SPEAROW: CardDefId = 2472;
const MEGA_KANGASKHAN_EX: CardDefId = 2474;
const DELIBIRD: CardDefId = 2475;
const MILTANK: CardDefId = 2476;
const BUNEARY: CardDefId = 2477;
const LOPUNNY: CardDefId = 2478;
const GUMSHOOS: CardDefId = 2480;
const BEWEAR: CardDefId = 2482;
const GLOOM: CardDefId = 2499;
const VILEPLUME: CardDefId = 2500;
const MEGA_HERACROSS_EX: CardDefId = 2501;
const LUDICOLO: CardDefId = 2504;
const GENESECT: CardDefId = 2505;
const LOKIX: CardDefId = 2507;
const CHARMANDER: CardDefId = 2508;
const MEGA_CHARIZARD_X_EX: CardDefId = 2510;
const MOLTRES: CardDefId = 2511;
const DARUMAKA: CardDefId = 2512;
const DARMANITAN: CardDefId = 2513;
const ORICORIO_EX: CardDefId = 2515;
const CHARCADET: CardDefId = 2516;
const CERULEDGE: CardDefId = 2517;
const DEWGONG: CardDefId = 2519;
const MAMOSWINE: CardDefId = 2522;
const SUICUNE: CardDefId = 2523;
const PIPLUP: CardDefId = 2524;
const PRINPLUP: CardDefId = 2525;
const ROTOM_EX: CardDefId = 2526;
const PAWMI: CardDefId = 2529;
const PAWMOT: CardDefId = 2531;
const MISMAGIUS_EX: CardDefId = 2533;
const GRANBULL: CardDefId = 2535;
const CRESSELIA: CardDefId = 2536;
const MELOETTA: CardDefId = 2537;
const MEGA_DIANCIE_EX: CardDefId = 2538;
const MIMIKYU: CardDefId = 2539;
const ALCREMIE: CardDefId = 2541;
const ZACIAN: CardDefId = 2542;
const BRAMBLIN: CardDefId = 2543;
const BRAMBLEGHAST: CardDefId = 2544;
const PALDEAN_TAUROS: CardDefId = 2545;
const GLISCOR: CardDefId = 2547;
const FLYGON: CardDefId = 2550;
const MEGA_GENGAR_EX: CardDefId = 2553;
const HONCHKROW: CardDefId = 2555;
const SABLEYE: CardDefId = 2556;
const MEGA_SHARPEDO_EX: CardDefId = 2558;
const SEVIPER: CardDefId = 2559;
const KROOKODILE: CardDefId = 2563;
const TOXEL: CardDefId = 2564;
const TOXTRICITY: CardDefId = 2565;
const ETERNATUS: CardDefId = 2566;
const EMPOLEON_EX: CardDefId = 2567;
const BRONZOR: CardDefId = 2568;
const BRONZONG: CardDefId = 2569;
const TOGEDEMARU: CardDefId = 2570;
const DURALUDON: CardDefId = 2571;
const ARCHALUDON: CardDefId = 2572;
const WIGGLYTUFF: CardDefId = 2574;
const AIPOM: CardDefId = 2575;
const AMBIPOM: CardDefId = 2576;
const SMEARGLE: CardDefId = 2577;
const LINOONE: CardDefId = 2579;
const MEGA_LOPUNNY_EX: CardDefId = 2581;
const ERIKA_S_VILEPLUME_EX: CardDefId = 2594;
const ERIKA_S_VICTREEBEL: CardDefId = 2597;
const ERIKA_S_TANGELA: CardDefId = 2598;
const CHIKORITA: CardDefId = 2599;
const MEGA_MEGANIUM_EX: CardDefId = 2601;
const SILCOON: CardDefId = 2603;
const BEAUTIFLY: CardDefId = 2604;
const DUSTOX: CardDefId = 2606;
const MEGA_CHARIZARD_Y_EX: CardDefId = 2609;
const ENTEI: CardDefId = 2610;
const NUMEL_1: CardDefId = 2611;
const CAMERUPT: CardDefId = 2612;
const PSYDUCK: CardDefId = 2616;
const GOLDUCK: CardDefId = 2617;
const CROCONAW: CardDefId = 2619;
const MEGA_FERALIGATR_EX: CardDefId = 2620;
const MEGA_FROSLASS_EX: CardDefId = 2622;
const REGICE_EX: CardDefId = 2623;
const N_S_VANILLITE: CardDefId = 2624;
const N_S_VANILLISH: CardDefId = 2625;
const N_S_VANILLUXE: CardDefId = 2626;
const FROSMOTH_1: CardDefId = 2628;
const RAICHU: CardDefId = 2631;
const VOLTORB_EX: CardDefId = 2632;
const EELEKTRIK: CardDefId = 2634;
const MEGA_EELEKTROSS_EX: CardDefId = 2635;
const STUNFISK: CardDefId = 2636;
const HELIOLISK: CardDefId = 2638;
const TAPU_KOKO: CardDefId = 2639;
const HOP_S_PINCURCHIN_EX: CardDefId = 2640;
const MIRAIDON_EX: CardDefId = 2641;
const TEAM_ROCKET_S_EXEGGUTOR: CardDefId = 2643;
const MARILL: CardDefId = 2644;
const AZUMARILL_EX: CardDefId = 2645;
const MISDREAVUS: CardDefId = 2646;
const MISMAGIUS: CardDefId = 2647;
const ROTOM: CardDefId = 2648;
const HOP_S_PHANTUMP: CardDefId = 2651;
const HOP_S_TREVENANT: CardDefId = 2652;
const SPECTRIER: CardDefId = 2653;
const TEAM_ROCKET_S_DIGLETT: CardDefId = 2654;
const TEAM_ROCKET_S_DUGTRIO: CardDefId = 2655;
const HITMONTOP: CardDefId = 2656;
const MEDICHAM: CardDefId = 2658;
const STUNFISK_EX: CardDefId = 2660;
const MEGA_HAWLUCHA_EX: CardDefId = 2662;
const CARBINK: CardDefId = 2663;
const COALOSSAL: CardDefId = 2666;
const KORAIDON_EX: CardDefId = 2667;
const OKIDOGI: CardDefId = 2668;
const TEAM_ROCKET_S_HONCHKROW: CardDefId = 2669;
const SCRAGGY: CardDefId = 2673;
const MEGA_SCRAFTY_EX: CardDefId = 2674;
const MANDIBUZZ_EX: CardDefId = 2676;
const PANGORO: CardDefId = 2677;
const PECHARUNT: CardDefId = 2679;
const MAWILE: CardDefId = 2680;
const REGISTEEL_EX: CardDefId = 2681;
const PAWNIARD: CardDefId = 2682;
const KINGAMBIT: CardDefId = 2684;
const TOGEDEMARU_EX: CardDefId = 2685;
const DRAGONAIR: CardDefId = 2687;
const MEGA_DRAGONITE_EX: CardDefId = 2688;
const RAYQUAZA: CardDefId = 2689;
const N_S_ZEKROM: CardDefId = 2690;
const NOIBAT: CardDefId = 2691;
const NOIVERN: CardDefId = 2692;
const TEAM_ROCKET_S_KANGASKHAN_EX: CardDefId = 2693;
const LARRY_S_DUDUNSPARCE_EX: CardDefId = 2695;
const DELCATTY: CardDefId = 2697;
const LARRY_S_STARLY: CardDefId = 2699;
const LARRY_S_STARAPTOR: CardDefId = 2701;
const MEGA_AUDINO_EX: CardDefId = 2702;
const LARRY_S_RUFFLET: CardDefId = 2703;
const LARRY_S_KOMALA: CardDefId = 2705;
const ARIADOS: CardDefId = 2717;
const SHAYMIN: CardDefId = 2718;
const SERPERIOR: CardDefId = 2721;
const SPEWPA: CardDefId = 2723;
const VIVILLON: CardDefId = 2724;
const ROWLET: CardDefId = 2725;
const DARTRIX: CardDefId = 2726;
const DECIDUEYE_EX: CardDefId = 2727;
const TALONFLAME: CardDefId = 2729;
const SALAZZLE_EX: CardDefId = 2731;
const TURTONATOR: CardDefId = 2732;
const DEWGONG_1: CardDefId = 2734;
const MEGA_STARMIE_EX: CardDefId = 2736;
const LAPRAS_EX: CardDefId = 2737;
const AURORUS: CardDefId = 2739;
const VOLCANION_1: CardDefId = 2740;
const LUXIO: CardDefId = 2742;
const LUXRAY: CardDefId = 2743;
const DEDENNE: CardDefId = 2744;
const CLEFAIRY: CardDefId = 2745;
const MEGA_CLEFABLE_EX: CardDefId = 2746;
const MAWILE_1: CardDefId = 2747;
const MEOWSTIC: CardDefId = 2749;
const SPRITZEE: CardDefId = 2750;
const AROMATISSE: CardDefId = 2751;
const HIPPOPOTAS: CardDefId = 2754;
const HIPPOWDON: CardDefId = 2755;
const LANDORUS: CardDefId = 2756;
const BARBARACLE: CardDefId = 2758;
const TYRANTRUM: CardDefId = 2760;
const HAWLUCHA: CardDefId = 2761;
const MEGA_ZYGARDE_EX: CardDefId = 2762;
const HAUNTER: CardDefId = 2764;
const GENGAR: CardDefId = 2765;
const DRAPION: CardDefId = 2767;
const YVELTAL_EX: CardDefId = 2768;
const CHIEN_PAO: CardDefId = 2769;
const MEGA_SKARMORY_EX: CardDefId = 2770;
const DOUBLADE: CardDefId = 2772;
const KLEFKI: CardDefId = 2774;
const RATICATE: CardDefId = 2776;
const MEOWTH_EX: CardDefId = 2777;
const SNORLAX: CardDefId = 2778;
const DIGGERSBY: CardDefId = 2780;
const FLETCHLING: CardDefId = 2781;
const FURFROU: CardDefId = 2782;
const KAKUNA: CardDefId = 2798;
const BEEDRILL_EX: CardDefId = 2799;
const CARNIVINE: CardDefId = 2800;

/// Cards whose attack list contains the `Round` attack (BLK/PR-SV round attackers).
const ROUND_ATTACK_IDS: [CardDefId; 4] = [2125, 2126, 2127, 2574];

/// Functional `name_id`s of every Mega Evolution Pokémon ex in the pool.
const MEGA_EX_NAME_IDS: [u16; 45] = [1205, 1211, 1214, 1219, 1220, 1223, 1225, 1226, 1227, 1228, 1229, 1230, 1238, 1240, 1241, 1244, 1252, 1258, 1259, 1260, 1261, 1268, 1280, 1286, 1291, 1301, 1307, 1311, 1317, 1321, 1330, 1331, 1334, 1336, 1343, 1349, 1354, 1355, 1356, 1360, 1365, 1371, 1377, 1379, 1384];
const MAGNETON_NAME_ID: u16 = 101;
const SOLROCK_NAME_ID: u16 = 471;
const LUNATONE_NAME_ID: u16 = 470;
const SHEDINJA_NAME_ID: u16 = 1221;
const SILCOON_CASCOON_NAME_IDS: [u16; 2] = [1254, 1256];
const PANCHAM_NAME_ID: u16 = 866;
const RATTATA_NAME_ID: u16 = 38;
const TAUROS_NAME_ID: u16 = 147;
const ROTOM_NAME_IDS: [u16; 7] = [227, 636, 840, 884, 1071, 1235, 1372];
const BEEDRILL_NAME_IDS: [u16; 2] = [34, 1323];
const HONEDGE_LINE_NAME_IDS: [u16; 3] = [614, 615, 616];
const ERIKAS_NAME_IDS: [u16; 7] = [1245, 1246, 1247, 1248, 1249, 1250, 1251];
const TEAM_ROCKET_SUPPORTER_NAME_IDS: [u16; 5] = [2094, 2095, 2098, 2100, 2101];
const HOPS_NAME_IDS: [u16; 13] = [1006, 1007, 1017, 1018, 1019, 1025, 1031, 1032, 1033, 1034, 1269, 1273, 1274];
const LARRYS_NAME_IDS: [u16; 8] = [1295, 1296, 1298, 1299, 1300, 1302, 1303, 1304];
const ROSAS_ENCOURAGEMENT_NAME_ID: u16 = 2792;
const TARRAGON_NAME_ID: u16 = 2793;

// ---------------------------------------------------------------------------
// Script registration table: (CardDefId, extra flags)
// ---------------------------------------------------------------------------

const SCRIPTS: [(CardDefId, CardFlags); 250] = [
    (MEGA_VENUSAUR_EX, CardFlags::HAS_ACTIVE_ABILITY),
    (EXEGGCUTE, CardFlags::NONE),
    (EXEGGUTOR, CardFlags::NONE),
    (TANGROWTH, CardFlags::NONE),
    (BAYLEEF, CardFlags::NONE),
    (MEGANIUM, CardFlags::NONE),
    (SHUCKLE, CardFlags::HAS_ACTIVE_ABILITY),
    (CELEBI, CardFlags::NONE),
    (SHIFTRY, CardFlags::NONE),
    (NINJASK, CardFlags::HAS_ON_EVOLVE_ABILITY),
    (DHELMISE, CardFlags::NONE),
    (NINETALES, CardFlags::NONE),
    (NUMEL, CardFlags::NONE),
    (MEGA_CAMERUPT_EX, CardFlags::NONE),
    (PYROAR, CardFlags::NONE),
    (VOLCANION, CardFlags::NONE),
    (RABOOT, CardFlags::NONE),
    (CINDERACE, CardFlags::NONE),
    (CENTISKORCH, CardFlags::NONE),
    (CHI_YU, CardFlags::NONE),
    (MANTINE, CardFlags::NONE),
    (KYOGRE, CardFlags::NONE),
    (MEGA_ABOMASNOW_EX, CardFlags::NONE),
    (CLAWITZER, CardFlags::NONE),
    (INTELEON, CardFlags::NONE),
    (SNOM, CardFlags::NONE),
    (FROSMOTH, CardFlags::NONE),
    (MAGNEZONE, CardFlags::NONE),
    (RAIKOU, CardFlags::NONE),
    (MEGA_MANECTRIC_EX, CardFlags::NONE),
    (PACHIRISU, CardFlags::NONE),
    (KADABRA, CardFlags::HAS_ON_EVOLVE_ABILITY),
    (ALAKAZAM, CardFlags::HAS_ON_EVOLVE_ABILITY),
    (JYNX, CardFlags::NONE),
    (KIRLIA, CardFlags::NONE),
    (MEGA_GARDEVOIR_EX, CardFlags::NONE),
    (SHEDINJA, CardFlags::NONE),
    (GRUMPIG, CardFlags::HAS_ON_EVOLVE_ABILITY),
    (XERNEAS, CardFlags::NONE),
    (HOUNDSTONE, CardFlags::NONE),
    (SANDSLASH, CardFlags::NONE),
    (TYROGUE, CardFlags::NONE),
    (HARIYAMA, CardFlags::HAS_ON_EVOLVE_ABILITY),
    (LUNATONE, CardFlags::HAS_ACTIVE_ABILITY),
    (SOLROCK, CardFlags::NONE),
    (MEGA_LUCARIO_EX, CardFlags::NONE),
    (MARSHADOW, CardFlags::NONE),
    (NACLSTACK, CardFlags::NONE),
    (GARGANACL, CardFlags::NONE),
    (CRAWDAUNT, CardFlags::NONE),
    (MEGA_ABSOL_EX, CardFlags::NONE),
    (SPIRITOMB, CardFlags::NONE),
    (THIEVUL, CardFlags::NONE),
    (GRAFAIAI, CardFlags::NONE),
    (STEELIX, CardFlags::NONE),
    (MEGA_MAWILE_EX, CardFlags::NONE),
    (DIALGA, CardFlags::NONE),
    (TINKATUFF, CardFlags::HAS_ON_EVOLVE_ABILITY),
    (TINKATON, CardFlags::NONE),
    (GHOLDENGO, CardFlags::NONE),
    (MEGA_LATIAS_EX, CardFlags::NONE),
    (LATIOS, CardFlags::NONE),
    (SPEAROW, CardFlags::NONE),
    (MEGA_KANGASKHAN_EX, CardFlags::HAS_ACTIVE_ABILITY),
    (DELIBIRD, CardFlags::NONE),
    (MILTANK, CardFlags::NONE),
    (BUNEARY, CardFlags::NONE),
    (LOPUNNY, CardFlags::NONE),
    (GUMSHOOS, CardFlags::HAS_ACTIVE_ABILITY),
    (BEWEAR, CardFlags::NONE),
    (GLOOM, CardFlags::NONE),
    (VILEPLUME, CardFlags::NONE),
    (MEGA_HERACROSS_EX, CardFlags::NONE),
    (LUDICOLO, CardFlags::HAS_ACTIVE_ABILITY),
    (GENESECT, CardFlags::NONE),
    (LOKIX, CardFlags::NONE),
    (CHARMANDER, CardFlags::NONE),
    (MEGA_CHARIZARD_X_EX, CardFlags::NONE),
    (MOLTRES, CardFlags::NONE),
    (DARUMAKA, CardFlags::NONE),
    (DARMANITAN, CardFlags::NONE),
    (ORICORIO_EX, CardFlags::HAS_ACTIVE_ABILITY),
    (CHARCADET, CardFlags::NONE),
    (CERULEDGE, CardFlags::NONE),
    (DEWGONG, CardFlags::NONE),
    (MAMOSWINE, CardFlags::NONE),
    (SUICUNE, CardFlags::NONE),
    (PIPLUP, CardFlags::NONE),
    (PRINPLUP, CardFlags::NONE),
    (ROTOM_EX, CardFlags::NONE),
    (PAWMI, CardFlags::NONE),
    (PAWMOT, CardFlags::NONE),
    (MISMAGIUS_EX, CardFlags::NONE),
    (GRANBULL, CardFlags::NONE),
    (CRESSELIA, CardFlags::NONE),
    (MELOETTA, CardFlags::NONE),
    (MEGA_DIANCIE_EX, CardFlags::NONE),
    (MIMIKYU, CardFlags::NONE),
    (ALCREMIE, CardFlags::NONE),
    (ZACIAN, CardFlags::NONE),
    (BRAMBLIN, CardFlags::NONE),
    (BRAMBLEGHAST, CardFlags::HAS_ON_EVOLVE_ABILITY),
    (PALDEAN_TAUROS, CardFlags::NONE),
    (GLISCOR, CardFlags::NONE),
    (FLYGON, CardFlags::HAS_ON_EVOLVE_ABILITY),
    (MEGA_GENGAR_EX, CardFlags::NONE),
    (HONCHKROW, CardFlags::NONE),
    (SABLEYE, CardFlags::NONE),
    (MEGA_SHARPEDO_EX, CardFlags::NONE),
    (SEVIPER, CardFlags::NONE),
    (KROOKODILE, CardFlags::NONE),
    (TOXEL, CardFlags::NONE),
    (TOXTRICITY, CardFlags::HAS_ACTIVE_ABILITY),
    (ETERNATUS, CardFlags::NONE),
    (EMPOLEON_EX, CardFlags::NONE),
    (BRONZOR, CardFlags::NONE),
    (BRONZONG, CardFlags::NONE),
    (TOGEDEMARU, CardFlags::NONE),
    (DURALUDON, CardFlags::NONE),
    (ARCHALUDON, CardFlags::NONE),
    (WIGGLYTUFF, CardFlags::NONE),
    (AIPOM, CardFlags::NONE),
    (AMBIPOM, CardFlags::NONE),
    (SMEARGLE, CardFlags::NONE),
    (LINOONE, CardFlags::HAS_ACTIVE_ABILITY),
    (MEGA_LOPUNNY_EX, CardFlags::NONE),
    (ERIKA_S_VILEPLUME_EX, CardFlags::HAS_ACTIVE_ABILITY),
    (ERIKA_S_VICTREEBEL, CardFlags::NONE),
    (ERIKA_S_TANGELA, CardFlags::HAS_ACTIVE_ABILITY),
    (CHIKORITA, CardFlags::NONE),
    (MEGA_MEGANIUM_EX, CardFlags::NONE),
    (SILCOON, CardFlags::HAS_ON_EVOLVE_ABILITY),
    (BEAUTIFLY, CardFlags::NONE),
    (DUSTOX, CardFlags::HAS_ACTIVE_ABILITY),
    (MEGA_CHARIZARD_Y_EX, CardFlags::NONE),
    (ENTEI, CardFlags::NONE),
    (NUMEL_1, CardFlags::NONE),
    (CAMERUPT, CardFlags::NONE),
    (PSYDUCK, CardFlags::NONE),
    (GOLDUCK, CardFlags::NONE),
    (CROCONAW, CardFlags::NONE),
    (MEGA_FERALIGATR_EX, CardFlags::NONE),
    (MEGA_FROSLASS_EX, CardFlags::NONE),
    (REGICE_EX, CardFlags::NONE),
    (N_S_VANILLITE, CardFlags::NONE),
    (N_S_VANILLISH, CardFlags::NONE),
    (N_S_VANILLUXE, CardFlags::NONE),
    (FROSMOTH_1, CardFlags::HAS_ACTIVE_ABILITY),
    (RAICHU, CardFlags::NONE),
    (VOLTORB_EX, CardFlags::NONE),
    (EELEKTRIK, CardFlags::HAS_ACTIVE_ABILITY),
    (MEGA_EELEKTROSS_EX, CardFlags::NONE),
    (STUNFISK, CardFlags::NONE),
    (HELIOLISK, CardFlags::HAS_ACTIVE_ABILITY),
    (TAPU_KOKO, CardFlags::NONE),
    (HOP_S_PINCURCHIN_EX, CardFlags::NONE),
    (MIRAIDON_EX, CardFlags::NONE),
    (TEAM_ROCKET_S_EXEGGUTOR, CardFlags::NONE),
    (MARILL, CardFlags::NONE),
    (AZUMARILL_EX, CardFlags::HAS_ACTIVE_ABILITY),
    (MISDREAVUS, CardFlags::NONE),
    (MISMAGIUS, CardFlags::NONE),
    (ROTOM, CardFlags::NONE),
    (HOP_S_PHANTUMP, CardFlags::NONE),
    (HOP_S_TREVENANT, CardFlags::NONE),
    (SPECTRIER, CardFlags::NONE),
    (TEAM_ROCKET_S_DIGLETT, CardFlags::NONE),
    (TEAM_ROCKET_S_DUGTRIO, CardFlags::NONE),
    (HITMONTOP, CardFlags::NONE),
    (MEDICHAM, CardFlags::NONE),
    (STUNFISK_EX, CardFlags::NONE),
    (MEGA_HAWLUCHA_EX, CardFlags::NONE),
    (CARBINK, CardFlags::NONE),
    (COALOSSAL, CardFlags::NONE),
    (KORAIDON_EX, CardFlags::NONE),
    (OKIDOGI, CardFlags::NONE),
    (TEAM_ROCKET_S_HONCHKROW, CardFlags::NONE),
    (SCRAGGY, CardFlags::NONE),
    (MEGA_SCRAFTY_EX, CardFlags::NONE),
    (MANDIBUZZ_EX, CardFlags::NONE),
    (PANGORO, CardFlags::NONE),
    (PECHARUNT, CardFlags::NONE),
    (MAWILE, CardFlags::NONE),
    (REGISTEEL_EX, CardFlags::NONE),
    (PAWNIARD, CardFlags::NONE),
    (KINGAMBIT, CardFlags::NONE),
    (TOGEDEMARU_EX, CardFlags::NONE),
    (DRAGONAIR, CardFlags::HAS_ACTIVE_ABILITY),
    (MEGA_DRAGONITE_EX, CardFlags::HAS_ACTIVE_ABILITY),
    (RAYQUAZA, CardFlags::NONE),
    (N_S_ZEKROM, CardFlags::NONE),
    (NOIBAT, CardFlags::NONE),
    (NOIVERN, CardFlags::NONE),
    (TEAM_ROCKET_S_KANGASKHAN_EX, CardFlags::NONE),
    (LARRY_S_DUDUNSPARCE_EX, CardFlags::NONE),
    (DELCATTY, CardFlags::NONE),
    (LARRY_S_STARLY, CardFlags::NONE),
    (LARRY_S_STARAPTOR, CardFlags::NONE),
    (MEGA_AUDINO_EX, CardFlags::NONE),
    (LARRY_S_RUFFLET, CardFlags::NONE),
    (LARRY_S_KOMALA, CardFlags::HAS_ACTIVE_ABILITY),
    (ARIADOS, CardFlags::NONE),
    (SHAYMIN, CardFlags::NONE),
    (SERPERIOR, CardFlags::NONE),
    (SPEWPA, CardFlags::NONE),
    (VIVILLON, CardFlags::HAS_ACTIVE_ABILITY),
    (ROWLET, CardFlags::NONE),
    (DARTRIX, CardFlags::NONE),
    (DECIDUEYE_EX, CardFlags::NONE),
    (TALONFLAME, CardFlags::HAS_ACTIVE_ABILITY),
    (SALAZZLE_EX, CardFlags::NONE),
    (TURTONATOR, CardFlags::NONE),
    (DEWGONG_1, CardFlags::HAS_ACTIVE_ABILITY),
    (MEGA_STARMIE_EX, CardFlags::NONE),
    (LAPRAS_EX, CardFlags::NONE),
    (AURORUS, CardFlags::NONE),
    (VOLCANION_1, CardFlags::NONE),
    (LUXIO, CardFlags::NONE),
    (LUXRAY, CardFlags::NONE),
    (DEDENNE, CardFlags::NONE),
    (CLEFAIRY, CardFlags::NONE),
    (MEGA_CLEFABLE_EX, CardFlags::NONE),
    (MAWILE_1, CardFlags::NONE),
    (MEOWSTIC, CardFlags::NONE),
    (SPRITZEE, CardFlags::NONE),
    (AROMATISSE, CardFlags::HAS_ACTIVE_ABILITY),
    (HIPPOPOTAS, CardFlags::NONE),
    (HIPPOWDON, CardFlags::NONE),
    (LANDORUS, CardFlags::NONE),
    (BARBARACLE, CardFlags::HAS_ACTIVE_ABILITY),
    (TYRANTRUM, CardFlags::NONE),
    (HAWLUCHA, CardFlags::NONE),
    (MEGA_ZYGARDE_EX, CardFlags::NONE),
    (HAUNTER, CardFlags::NONE),
    (GENGAR, CardFlags::NONE),
    (DRAPION, CardFlags::NONE),
    (YVELTAL_EX, CardFlags::NONE),
    (CHIEN_PAO, CardFlags::NONE),
    (MEGA_SKARMORY_EX, CardFlags::NONE),
    (DOUBLADE, CardFlags::NONE),
    (KLEFKI, CardFlags::NONE),
    (RATICATE, CardFlags::NONE),
    (MEOWTH_EX, CardFlags::HAS_ON_BENCH_ABILITY),
    (SNORLAX, CardFlags::NONE),
    (DIGGERSBY, CardFlags::NONE),
    (FLETCHLING, CardFlags::NONE),
    (FURFROU, CardFlags::NONE),
    (KAKUNA, CardFlags::NONE),
    (BEEDRILL_EX, CardFlags::NONE),
    (CARNIVINE, CardFlags::NONE),
];

pub const fn patch(cards: &mut [CardDef; NUM_STANDARD_CARDS]) {
    let mut i = 0;
    while i < SCRIPTS.len() {
        let (id, flags) = SCRIPTS[i];
        cards[id as usize].script = id;
        cards[id as usize].flags = cards[id as usize].flags.union(flags);
        i += 1;
    }
}

// ---------------------------------------------------------------------------
// Read-only board queries (zero allocation, pure integer/def-table lookups)
// ---------------------------------------------------------------------------

#[inline]
fn hand_len(state: &GameState, p: PlayerId) -> u16 {
    state.players[p as usize].hand.len() as u16
}

#[inline]
fn bench_n(state: &GameState, p: PlayerId) -> u16 {
    state.players[p as usize].bench_count() as u16
}

#[inline]
fn prizes_taken(state: &GameState, p: PlayerId) -> u16 {
    (PRIZE_COUNT - state.players[p as usize].prizes_left()) as u16
}

#[inline]
fn active_id(state: &GameState, p: PlayerId) -> CardDefId {
    match state.players[p as usize].active.top_card() {
        Some(c) => state.cards[c as usize].def_id,
        None => 0,
    }
}

#[inline]
fn is_ex(def_id: CardDefId) -> bool {
    card_def(def_id).flags.contains(CardFlags::IS_EX)
}

#[inline]
fn opp_active_is_ex(state: &GameState, attacker: PlayerId) -> bool {
    is_ex(active_id(state, opponent(attacker)))
}

#[inline]
fn active_type(state: &GameState, p: PlayerId) -> EnergyType {
    card_def(active_id(state, p)).energy_type
}

#[inline]
fn n_energy(state: &GameState, p: PlayerId, slot: SlotRef) -> u16 {
    get_slot(state, p, slot).energies.len() as u16
}

#[inline]
fn n_energy_typed(state: &GameState, p: PlayerId, slot: SlotRef, et: EnergyType) -> u16 {
    let mut n = 0u16;
    for &e in get_slot(state, p, slot).energies.as_slice() {
        if card_def(state.cards[e as usize].def_id).energy_type == et {
            n += 1;
        }
    }
    n
}

#[inline]
fn n_basic_energy(state: &GameState, p: PlayerId, slot: SlotRef) -> u16 {
    let mut n = 0u16;
    for &e in get_slot(state, p, slot).energies.as_slice() {
        if card_def(state.cards[e as usize].def_id)
            .flags
            .contains(CardFlags::IS_BASIC_ENERGY)
        {
            n += 1;
        }
    }
    n
}

#[inline]
fn n_special_energy(state: &GameState, p: PlayerId, slot: SlotRef) -> u16 {
    n_energy(state, p, slot).saturating_sub(n_basic_energy(state, p, slot))
}

/// Total Energy cards attached to every Pokémon of `p` in play.
#[inline]
fn own_energy_total(state: &GameState, p: PlayerId) -> u16 {
    let mut n = get_slot(state, p, SlotRef::Active).energies.len() as u16;
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        n += get_slot(state, p, SlotRef::Bench(b)).energies.len() as u16;
        b += 1;
    }
    n
}

/// Total Energy cards of one type attached to every Pokémon of `p` in play.
#[inline]
fn own_energy_total_typed(state: &GameState, p: PlayerId, et: EnergyType) -> u16 {
    let mut n = n_energy_typed(state, p, SlotRef::Active, et);
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        n += n_energy_typed(state, p, SlotRef::Bench(b), et);
        b += 1;
    }
    n
}

/// Total Energy cards attached to every opposing Pokémon.
#[inline]
fn opp_energy_total(state: &GameState, attacker: PlayerId) -> u16 {
    own_energy_total(state, opponent(attacker))
}

#[inline]
fn first_bench_idx(state: &GameState, p: PlayerId) -> Option<u8> {
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        if !get_slot(state, p, SlotRef::Bench(b)).is_empty() {
            return Some(b);
        }
        b += 1;
    }
    None
}

#[inline]
fn opponent_has_bench(state: &GameState, p: PlayerId) -> bool {
    bench_n(state, opponent(p)) > 0
}

#[inline]
fn own_bench_has_damage(state: &GameState, p: PlayerId) -> bool {
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        if get_slot(state, p, SlotRef::Bench(b)).damage > 0 {
            return true;
        }
        b += 1;
    }
    false
}

/// Is any Pokémon of `p` in play (Active or Bench) whose functional name id is in `names`?
fn in_play_has_name(state: &GameState, p: PlayerId, names: &[u16]) -> bool {
    let mut s = 0usize;
    while s < MAX_SLOTS {
        if let Some(top) = get_slot(state, p, SlotRef::from_index(s).unwrap()).top_card() {
            if names.contains(&card_def(state.cards[top as usize].def_id).name_id) {
                return true;
            }
        }
        s += 1;
    }
    false
}

fn in_play_count_names(state: &GameState, p: PlayerId, names: &[u16]) -> u16 {
    let mut n = 0u16;
    let mut s = 0usize;
    while s < MAX_SLOTS {
        if let Some(top) = get_slot(state, p, SlotRef::from_index(s).unwrap()).top_card() {
            if names.contains(&card_def(state.cards[top as usize].def_id).name_id) {
                n += 1;
            }
        }
        s += 1;
    }
    n
}

/// Does `p` have an in-play Mega Evolution Pokémon ex of the given type?
fn in_play_mega_ex_of_type(state: &GameState, p: PlayerId, et: EnergyType) -> bool {
    let mut s = 0usize;
    while s < MAX_SLOTS {
        if let Some(top) = get_slot(state, p, SlotRef::from_index(s).unwrap()).top_card() {
            let def = card_def(state.cards[top as usize].def_id);
            if def.energy_type == et && MEGA_EX_NAME_IDS.contains(&def.name_id) {
                return true;
            }
        }
        s += 1;
    }
    false
}

fn in_play_any_mega_ex(state: &GameState, p: PlayerId) -> bool {
    let mut s = 0usize;
    while s < MAX_SLOTS {
        if let Some(top) = get_slot(state, p, SlotRef::from_index(s).unwrap()).top_card() {
            if MEGA_EX_NAME_IDS.contains(&card_def(state.cards[top as usize].def_id).name_id) {
                return true;
            }
        }
        s += 1;
    }
    false
}

/// Count Pokémon Tools attached to every Pokémon of `p`.
fn own_tools_count(state: &GameState, p: PlayerId) -> u16 {
    let mut n = get_slot(state, p, SlotRef::Active).tools.len() as u16;
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        n += get_slot(state, p, SlotRef::Bench(b)).tools.len() as u16;
        b += 1;
    }
    n
}

/// Count Pokémon Tools attached to every Pokémon in play (both players).
fn all_tools_count(state: &GameState) -> u16 {
    own_tools_count(state, 0) + own_tools_count(state, 1)
}

fn discard_n_basic_energy_typed(state: &GameState, p: PlayerId, et: EnergyType) -> u16 {
    state.players[p as usize]
        .discard
        .as_slice()
        .iter()
        .filter(|&&c| {
            matches_card_filter(
                state.cards[c as usize].def_id,
                CardFilter::BasicEnergyOfType(et),
            )
        })
        .count() as u16
}

fn hand_basic_energy_n_typed(state: &GameState, p: PlayerId, et: EnergyType) -> u16 {
    state.players[p as usize]
        .hand
        .as_slice()
        .iter()
        .filter(|&&c| {
            matches_card_filter(
                state.cards[c as usize].def_id,
                CardFilter::BasicEnergyOfType(et),
            )
        })
        .count() as u16
}

fn hand_basic_energy_n(state: &GameState, p: PlayerId) -> u16 {
    state.players[p as usize]
        .hand
        .as_slice()
        .iter()
        .filter(|&&c| {
            card_def(state.cards[c as usize].def_id)
                .flags
                .contains(CardFlags::IS_BASIC_ENERGY)
        })
        .count() as u16
}

fn active_has_name(state: &GameState, p: PlayerId, names: &[u16]) -> bool {
    match state.players[p as usize].active.top_card() {
        Some(top) => names.contains(&card_def(state.cards[top as usize].def_id).name_id),
        None => false,
    }
}

fn hand_energy_n(state: &GameState, p: PlayerId) -> u16 {
    state.players[p as usize]
        .hand
        .as_slice()
        .iter()
        .filter(|&&c| card_def(state.cards[c as usize].def_id).kind == CardKind::Energy)
        .count() as u16
}

fn hand_count_names(state: &GameState, p: PlayerId, names: &[u16]) -> u16 {
    state.players[p as usize]
        .hand
        .as_slice()
        .iter()
        .filter(|&&c| names.contains(&card_def(state.cards[c as usize].def_id).name_id))
        .count() as u16
}

fn discard_count_names(state: &GameState, p: PlayerId, names: &[u16]) -> u16 {
    state.players[p as usize]
        .discard
        .as_slice()
        .iter()
        .filter(|&&c| names.contains(&card_def(state.cards[c as usize].def_id).name_id))
        .count() as u16
}

/// Attack damage before shields (includes outgoing bonuses and Weakness/Resistance).
#[inline]
fn raw_damage(state: &GameState, attacker: PlayerId, base: u16) -> u16 {
    let bonus = ct_core::effect::has_outgoing_attack_bonus(state, attacker);
    let raw = ((base as i32) + (bonus as i32)).max(0) as u16;
    ct_core::effect::apply_weakness_resistance(state, attacker, opponent(attacker), raw)
}

// ---------------------------------------------------------------------------
// Damage primitives
// ---------------------------------------------------------------------------

#[inline]
fn hit(state: &mut GameState, attacker: PlayerId, dmg: u16) {
    if dmg > 0 && !state.players[opponent(attacker) as usize].active.is_empty() {
        state.deal_active_damage(attacker, dmg);
    }
}

/// Attack damage that ignores all effects on the Defending Pokémon (shields), but
/// still applies Weakness / Resistance (Shred, Nebula Beam, Spiky Hopper).
#[inline]
fn hit_no_shields(state: &mut GameState, attacker: PlayerId, base: u16) {
    let d = raw_damage(state, attacker, base);
    if d > 0 && !state.players[opponent(attacker) as usize].active.is_empty() {
        add_damage(state, opponent(attacker), SlotRef::Active, d);
    }
}

/// Attack damage that ignores Weakness / Resistance and shields (Cosmic Beam, Nebula Beam).
#[inline]
fn hit_ignore_wr(state: &mut GameState, attacker: PlayerId, base: u16) {
    if base > 0 && !state.players[opponent(attacker) as usize].active.is_empty() {
        add_damage(state, opponent(attacker), SlotRef::Active, base);
    }
}

/// Attack damage that ignores Resistance but not Weakness (Rock Hurl, Rock Tumble).
#[inline]
fn hit_ignore_res(state: &mut GameState, attacker: PlayerId, base: u16) {
    let opp = opponent(attacker);
    let mut d = raw_damage(state, attacker, base);
    if let (Some(a), Some(t)) = (
        state.players[attacker as usize].active.top_card(),
        state.players[opp as usize].active.top_card(),
    ) {
        let atk_type = card_def(state.cards[a as usize].def_id).energy_type;
        if let Some((res_type, res_val)) = card_def(state.cards[t as usize].def_id).resistance {
            if res_type == atk_type {
                d = d.saturating_add(res_val);
            }
        }
    }
    if d > 0 && !state.players[opp as usize].active.is_empty() {
        add_damage(state, opp, SlotRef::Active, d);
    }
}

#[inline]
fn recoil(state: &mut GameState, p: PlayerId, dmg: u16) {
    let s = &mut state.players[p as usize].active;
    s.damage = s.damage.saturating_add(dmg);
}

#[inline]
fn add_damage(state: &mut GameState, owner: PlayerId, slot: SlotRef, dmg: u16) {
    let s = get_slot_mut(state, owner, slot);
    if !s.is_empty() {
        s.damage = s.damage.saturating_add(dmg);
    }
}

#[inline]
fn ko_slot(state: &mut GameState, owner: PlayerId, slot: SlotRef) {
    let hp = core_max_hp(state, owner, slot);
    let s = get_slot_mut(state, owner, slot);
    if !s.is_empty() {
        s.damage = hp;
    }
}

fn damage_bench_slot(state: &mut GameState, attacker: PlayerId, b: u8, dmg: u16) {
    let opp = opponent(attacker);
    if get_slot(state, opp, SlotRef::Bench(b)).is_empty() {
        return;
    }
    if let Some(d) = resolve_put_damage_hooks(state, attacker, opp, SlotRef::Bench(b), dmg, true) {
        let s = get_slot_mut(state, opp, SlotRef::Bench(b));
        s.damage = s.damage.saturating_add(d);
    }
}

fn damage_bench_all(state: &mut GameState, attacker: PlayerId, dmg: u16) {
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        damage_bench_slot(state, attacker, b, dmg);
        b += 1;
    }
}

fn damage_all_own_bench(state: &mut GameState, p: PlayerId, dmg: u16) {
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        let s = get_slot_mut(state, p, SlotRef::Bench(b));
        if !s.is_empty() {
            s.damage = s.damage.saturating_add(dmg);
        }
        b += 1;
    }
}

fn counters_bench_slot(state: &mut GameState, attacker: PlayerId, b: u8, n: u16) {
    let s = get_slot_mut(state, opponent(attacker), SlotRef::Bench(b));
    if !s.is_empty() {
        s.damage = s.damage.saturating_add(n.saturating_mul(10));
    }
}

fn damage_first_bench(state: &mut GameState, attacker: PlayerId, dmg: u16) {
    let opp = opponent(attacker);
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        if !get_slot(state, opp, SlotRef::Bench(b)).is_empty() {
            damage_bench_slot(state, attacker, b, dmg);
            return;
        }
        b += 1;
    }
}

// ---------------------------------------------------------------------------
// Healing
// ---------------------------------------------------------------------------

#[inline]
fn heal_slot(state: &mut GameState, owner: PlayerId, slot: SlotRef, amt: u16) -> u16 {
    ct_core::effect::heal_slot(state, owner, slot, amt)
}

fn heal_all_own(state: &mut GameState, p: PlayerId, amt: u16) {
    let mut s = 0usize;
    while s < MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        if !get_slot(state, p, sref).is_empty() {
            heal_slot(state, p, sref, amt);
        }
        s += 1;
    }
}

fn heal_most_damaged(state: &mut GameState, p: PlayerId, amt: u16) -> bool {
    let mut best = usize::MAX;
    let mut best_dmg = 0u16;
    let mut s = 0usize;
    while s < MAX_SLOTS {
        let slot = get_slot(state, p, SlotRef::from_index(s).unwrap());
        if !slot.is_empty() && slot.damage > best_dmg {
            best_dmg = slot.damage;
            best = s;
        }
        s += 1;
    }
    if best == usize::MAX {
        return false;
    }
    heal_slot(state, p, SlotRef::from_index(best).unwrap(), amt);
    true
}

/// Heal the first Benched Pokémon of the given type.
fn heal_bench_typed(state: &mut GameState, p: PlayerId, et: EnergyType, amt: u16) -> bool {
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        let sref = SlotRef::Bench(b);
        if let Some(top) = get_slot(state, p, sref).top_card() {
            if card_def(state.cards[top as usize].def_id).energy_type == et {
                heal_slot(state, p, sref, amt);
                return true;
            }
        }
        b += 1;
    }
    false
}

// ---------------------------------------------------------------------------
// Status conditions / modifiers
// ---------------------------------------------------------------------------

#[inline]
fn status(state: &mut GameState, owner: PlayerId, cond: u8) {
    if !state.players[owner as usize].active.is_empty() {
        state.players[owner as usize].active.conditions.apply(cond);
    }
}

#[inline]
fn self_status(state: &mut GameState, p: PlayerId, cond: u8) {
    status(state, p, cond);
}

#[inline]
fn push_modifier(state: &mut GameState, owner: PlayerId, slot: SlotRef, m: TimedModifier) {
    get_slot_mut(state, owner, slot).modifiers.push(m);
}

fn protect_self(state: &mut GameState, p: PlayerId, source: CardDefId) {
    let opp = opponent(p);
    push_modifier(
        state,
        p,
        SlotRef::Active,
        TimedModifier {
            kind: ModifierKind::PreventAttackDamageNextTurn,
            expiry: Expiry::UntilLeaveActiveOrEvolve {
                player: opp,
                turns_remaining: 1,
            },
            source_card: source,
        },
    );
}

fn weaken_opp_active(state: &mut GameState, attacker: PlayerId, amt: u16, source: CardDefId) {
    let opp = opponent(attacker);
    push_modifier(
        state,
        opp,
        SlotRef::Active,
        TimedModifier {
            kind: ModifierKind::DamageReductionNextTurn(amt),
            expiry: Expiry::UntilLeaveActiveOrEvolve {
                player: opp,
                turns_remaining: 1,
            },
            source_card: source,
        },
    );
}

fn cannot_retreat_opp(state: &mut GameState, attacker: PlayerId, source: CardDefId) {
    let opp = opponent(attacker);
    push_modifier(
        state,
        opp,
        SlotRef::Active,
        TimedModifier {
            kind: ModifierKind::CannotRetreat,
            expiry: Expiry::UntilLeaveActiveOrEvolve {
                player: opp,
                turns_remaining: 1,
            },
            source_card: source,
        },
    );
}

fn cannot_attack_opp(state: &mut GameState, attacker: PlayerId, source: CardDefId) {
    let opp = opponent(attacker);
    push_modifier(
        state,
        opp,
        SlotRef::Active,
        TimedModifier {
            kind: ModifierKind::CannotAttack,
            expiry: Expiry::UntilLeaveActiveOrEvolve {
                player: opp,
                turns_remaining: 1,
            },
            source_card: source,
        },
    );
}

fn cannot_attack_self(state: &mut GameState, p: PlayerId, source: CardDefId) {
    push_modifier(
        state,
        p,
        SlotRef::Active,
        TimedModifier {
            kind: ModifierKind::CannotAttack,
            expiry: Expiry::UntilLeaveActiveOrEvolve {
                player: p,
                turns_remaining: 2,
            },
            source_card: source,
        },
    );
}

/// "During your next turn, this Pokémon's attacks do `amount` more damage."
fn bonus_next_turn(state: &mut GameState, p: PlayerId, amount: i16, source: CardDefId) {
    push_modifier(
        state,
        p,
        SlotRef::Active,
        TimedModifier {
            kind: ModifierKind::AttackDamageBonus(amount),
            expiry: Expiry::UntilLeaveActiveOrEvolve {
                player: p,
                turns_remaining: 2,
            },
            source_card: source,
        },
    );
}

/// Apply a random Special Condition (Grafaiai Miraculous Paint).
fn random_condition(state: &mut GameState) -> u8 {
    const POOL: [u8; 5] = [
        SC::POISONED,
        SC::BURNED,
        SC::ASLEEP,
        SC::PARALYZED,
        SC::CONFUSED,
    ];
    POOL[state.rng.gen_range(POOL.len())]
}

// ---------------------------------------------------------------------------
// Energy / card movement
// ---------------------------------------------------------------------------

fn discard_attached_n(state: &mut GameState, owner: PlayerId, slot: SlotRef, n: u8) -> u8 {
    let mut k = 0u8;
    while k < n {
        let Some(e) = get_slot_mut(state, owner, slot).energies.pop() else {
            break;
        };
        state.players[owner as usize].discard.push(e);
        k += 1;
    }
    k
}

fn discard_all_attached(state: &mut GameState, owner: PlayerId, slot: SlotRef) -> u8 {
    let n = get_slot(state, owner, slot).energies.len() as u8;
    discard_attached_n(state, owner, slot, n)
}

fn discard_typed_energy_n(
    state: &mut GameState,
    owner: PlayerId,
    slot: SlotRef,
    et: EnergyType,
    max: u8,
) -> u8 {
    let mut k = 0u8;
    while k < max {
        let mut idx = None;
        for (i, &e) in get_slot(state, owner, slot).energies.as_slice().iter().enumerate() {
            if card_def(state.cards[e as usize].def_id).energy_type == et {
                idx = Some(i);
                break;
            }
        }
        let Some(i) = idx else { break };
        let e = get_slot_mut(state, owner, slot).energies.remove_at(i).unwrap();
        state.players[owner as usize].discard.push(e);
        k += 1;
    }
    k
}

/// Discard every Basic Energy of one type from all of `p`'s Pokémon; returns the count.
fn discard_basic_energy_typed_all(state: &mut GameState, p: PlayerId, et: EnergyType) -> u8 {
    let mut k = 0u8;
    let mut s = 0usize;
    while s < MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        loop {
            let mut found = None;
            for (i, &e) in get_slot(state, p, sref).energies.as_slice().iter().enumerate() {
                if matches_card_filter(
                    state.cards[e as usize].def_id,
                    CardFilter::BasicEnergyOfType(et),
                ) {
                    found = Some(i);
                    break;
                }
            }
            let Some(i) = found else { break };
            let e = get_slot_mut(state, p, sref).energies.remove_at(i).unwrap();
            state.players[p as usize].discard.push(e);
            k += 1;
        }
        s += 1;
    }
    k
}

fn discard_opp_energy(state: &mut GameState, chooser: PlayerId) -> bool {
    let opp = opponent(chooser);
    if let Some(e) = get_slot_mut(state, opp, SlotRef::Active).energies.pop() {
        state.players[opp as usize].discard.push(e);
        return true;
    }
    false
}

fn discard_opp_energy_n(state: &mut GameState, chooser: PlayerId, n: u8) -> u8 {
    let mut k = 0u8;
    while k < n {
        if !discard_opp_energy(state, chooser) {
            break;
        }
        k += 1;
    }
    k
}

/// Put 1 Energy attached to the opponent's Active Pokémon into their hand.
fn bounce_opp_energy(state: &mut GameState, chooser: PlayerId) -> bool {
    let opp = opponent(chooser);
    if let Some(e) = get_slot_mut(state, opp, SlotRef::Active).energies.pop() {
        let ok = state.players[opp as usize].hand.push(e);
        if !ok {
            state.players[opp as usize].discard.push(e);
        }
        return true;
    }
    false
}

/// Move 1 Energy from the player's Active to the first occupied Bench slot.
fn move_energy_active_to_bench(state: &mut GameState, p: PlayerId) -> bool {
    let Some(e) = get_slot_mut(state, p, SlotRef::Active).energies.pop() else {
        return false;
    };
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        if !get_slot(state, p, SlotRef::Bench(b)).is_empty() {
            get_slot_mut(state, p, SlotRef::Bench(b)).energies.push(e);
            return true;
        }
        b += 1;
    }
    get_slot_mut(state, p, SlotRef::Active).energies.push(e);
    false
}

/// Move 1 Energy of one type from the player's Active to the first occupied Bench slot.
fn move_energy_typed_active_to_bench(
    state: &mut GameState,
    p: PlayerId,
    et: EnergyType,
) -> bool {
    let mut idx = None;
    for (i, &e) in get_slot(state, p, SlotRef::Active)
        .energies
        .as_slice()
        .iter()
        .enumerate()
    {
        if card_def(state.cards[e as usize].def_id).energy_type == et {
            idx = Some(i);
            break;
        }
    }
    let Some(i) = idx else { return false };
    let e = get_slot_mut(state, p, SlotRef::Active)
        .energies
        .remove_at(i)
        .unwrap();
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        if !get_slot(state, p, SlotRef::Bench(b)).is_empty() {
            get_slot_mut(state, p, SlotRef::Bench(b)).energies.push(e);
            return true;
        }
        b += 1;
    }
    get_slot_mut(state, p, SlotRef::Active).energies.push(e);
    false
}

/// Move 1 Energy of one type from any non-Active own Pokémon to the Active (or vice versa).
fn move_energy_to_active(state: &mut GameState, p: PlayerId, et: EnergyType) -> bool {
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        let sref = SlotRef::Bench(b);
        let mut idx = None;
        for (i, &e) in get_slot(state, p, sref).energies.as_slice().iter().enumerate() {
            if card_def(state.cards[e as usize].def_id).energy_type == et
                && card_def(state.cards[e as usize].def_id)
                    .flags
                    .contains(CardFlags::IS_BASIC_ENERGY)
            {
                idx = Some(i);
                break;
            }
        }
        if let Some(i) = idx {
            let e = get_slot_mut(state, p, sref).energies.remove_at(i).unwrap();
            get_slot_mut(state, p, SlotRef::Active).energies.push(e);
            return true;
        }
        b += 1;
    }
    false
}

/// Move 1 Energy from any other own Pokémon onto `slot` (Bubble Gathering).
fn move_energy_from_other(state: &mut GameState, p: PlayerId, slot: SlotRef) -> bool {
    let mut s = 0usize;
    while s < MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        if sref != slot {
            if let Some(e) = get_slot_mut(state, p, sref).energies.pop() {
                get_slot_mut(state, p, slot).energies.push(e);
                return true;
            }
        }
        s += 1;
    }
    false
}

/// Put 1 Energy attached to this player's Active Pokémon into their hand.
fn energy_to_hand_self(state: &mut GameState, p: PlayerId) -> bool {
    let Some(e) = get_slot_mut(state, p, SlotRef::Active).energies.pop() else {
        return false;
    };
    let ok = state.players[p as usize].hand.push(e);
    if !ok {
        state.players[p as usize].discard.push(e);
    }
    true
}

fn energy_typed_to_hand_self(state: &mut GameState, p: PlayerId, et: EnergyType, n: u8) -> u8 {
    let mut k = 0u8;
    while k < n {
        let mut idx = None;
        for (i, &e) in get_slot(state, p, SlotRef::Active)
            .energies
            .as_slice()
            .iter()
            .enumerate()
        {
            if card_def(state.cards[e as usize].def_id).energy_type == et {
                idx = Some(i);
                break;
            }
        }
        let Some(i) = idx else { break };
        let e = get_slot_mut(state, p, SlotRef::Active)
            .energies
            .remove_at(i)
            .unwrap();
        let ok = state.players[p as usize].hand.push(e);
        if !ok {
            state.players[p as usize].discard.push(e);
        }
        k += 1;
    }
    k
}

fn attach_basic_from_hand(
    state: &mut GameState,
    p: PlayerId,
    slot: SlotRef,
    et: Option<EnergyType>,
    n: u8,
) -> u8 {
    let mut k = 0u8;
    while k < n {
        let mut idx = None;
        for (i, &c) in state.players[p as usize].hand.as_slice().iter().enumerate() {
            let d = card_def(state.cards[c as usize].def_id);
            if d.flags.contains(CardFlags::IS_BASIC_ENERGY)
                && (et.is_none() || Some(d.energy_type) == et)
            {
                idx = Some(i);
                break;
            }
        }
        let Some(i) = idx else { break };
        let card = state.players[p as usize].hand.remove_at(i).unwrap();
        get_slot_mut(state, p, slot).energies.push(card);
        k += 1;
    }
    k
}

fn attach_basic_from_discard(
    state: &mut GameState,
    p: PlayerId,
    slot: SlotRef,
    et: Option<EnergyType>,
    n: u8,
) -> u8 {
    let mut k = 0u8;
    while k < n {
        let mut idx = None;
        for (i, &c) in state.players[p as usize].discard.as_slice().iter().enumerate() {
            let d = card_def(state.cards[c as usize].def_id);
            if d.flags.contains(CardFlags::IS_BASIC_ENERGY)
                && (et.is_none() || Some(d.energy_type) == et)
            {
                idx = Some(i);
                break;
            }
        }
        let Some(i) = idx else { break };
        let card = state.players[p as usize].discard.remove_at(i).unwrap();
        get_slot_mut(state, p, slot).energies.push(card);
        k += 1;
    }
    k
}

fn attach_basic_from_deck(
    state: &mut GameState,
    p: PlayerId,
    slot: SlotRef,
    et: Option<EnergyType>,
    n: u8,
) -> u8 {
    let mut k = 0u8;
    while k < n {
        let mut idx = None;
        for (i, &c) in state.players[p as usize].deck.as_slice().iter().enumerate() {
            let d = card_def(state.cards[c as usize].def_id);
            if d.flags.contains(CardFlags::IS_BASIC_ENERGY)
                && (et.is_none() || Some(d.energy_type) == et)
            {
                idx = Some(i);
                break;
            }
        }
        let Some(i) = idx else { break };
        let card = state.players[p as usize].deck.remove_at(i).unwrap();
        get_slot_mut(state, p, slot).energies.push(card);
        k += 1;
    }
    if k > 0 {
        state
            .rng
            .shuffle(state.players[p as usize].deck.as_mut_slice());
    }
    k
}

/// Attach Basic Energy found in the top `look` cards of the deck to `slot` (Grumpig).
fn attach_basic_from_top_deck(
    state: &mut GameState,
    p: PlayerId,
    slot: SlotRef,
    look: u8,
) -> u8 {
    let mut k = 0u8;
    let mut scanned = 0u8;
    let mut i = state.players[p as usize].deck.len();
    while i > 0 && scanned < look {
        i -= 1;
        scanned += 1;
        let c = state.players[p as usize].deck.get(i).unwrap();
        if card_def(state.cards[c as usize].def_id)
            .flags
            .contains(CardFlags::IS_BASIC_ENERGY)
        {
            let _ = state.players[p as usize].deck.remove_at(i);
            get_slot_mut(state, p, slot).energies.push(c);
            k += 1;
        }
    }
    if scanned > 0 {
        state
            .rng
            .shuffle(state.players[p as usize].deck.as_mut_slice());
    }
    k
}

fn discard_hand_basic_energy(
    state: &mut GameState,
    p: PlayerId,
    et: Option<EnergyType>,
    n: u8,
) -> u8 {
    let mut k = 0u8;
    while k < n {
        let mut idx = None;
        for (i, &c) in state.players[p as usize].hand.as_slice().iter().enumerate() {
            let d = card_def(state.cards[c as usize].def_id);
            if d.flags.contains(CardFlags::IS_BASIC_ENERGY)
                && (et.is_none() || Some(d.energy_type) == et)
            {
                idx = Some(i);
                break;
            }
        }
        let Some(i) = idx else { break };
        let card = state.players[p as usize].hand.remove_at(i).unwrap();
        state.players[p as usize].discard.push(card);
        k += 1;
    }
    k
}

fn discard_hand_energy(state: &mut GameState, p: PlayerId, n: u8) -> u8 {
    let mut k = 0u8;
    while k < n {
        let mut idx = None;
        for (i, &c) in state.players[p as usize].hand.as_slice().iter().enumerate() {
            if card_def(state.cards[c as usize].def_id).kind == CardKind::Energy {
                idx = Some(i);
                break;
            }
        }
        let Some(i) = idx else { break };
        let card = state.players[p as usize].hand.remove_at(i).unwrap();
        state.players[p as usize].discard.push(card);
        k += 1;
    }
    k
}

/// Discard the top `n` cards of a player's deck.
fn mill(state: &mut GameState, owner: PlayerId, n: u8) {
    if ct_core::cards::script_hooks()
        .map(|h| (h.query_prevent_deck_discard)(state, owner))
        .unwrap_or(false)
    {
        return;
    }
    let mut k = 0u8;
    while k < n {
        let Some(c) = state.players[owner as usize].deck.pop() else {
            break;
        };
        state.players[owner as usize].discard.push(c);
        k += 1;
    }
}

fn mill_count_filter(state: &mut GameState, owner: PlayerId, n: u8, filter: CardFilter) -> u16 {
    let mut k = 0u8;
    let mut e = 0u16;
    while k < n {
        let Some(c) = state.players[owner as usize].deck.pop() else {
            break;
        };
        if matches_card_filter(state.cards[c as usize].def_id, filter) {
            e += 1;
        }
        state.players[owner as usize].discard.push(c);
        k += 1;
    }
    e
}

fn discard_random_opp(state: &mut GameState, chooser: PlayerId) -> bool {
    let opp = opponent(chooser);
    let len = state.players[opp as usize].hand.len();
    if len == 0 {
        return false;
    }
    let idx = state.rng.gen_range(len);
    let card = state.players[opp as usize].hand.remove_at(idx).unwrap();
    state.players[opp as usize].discard.push(card);
    true
}

/// Discard random cards from the opponent's hand until they hold `target` cards.
fn discard_random_opp_until(state: &mut GameState, chooser: PlayerId, target: u8) {
    while state.players[opponent(chooser) as usize].hand.len() > target as usize {
        if !discard_random_opp(state, chooser) {
            break;
        }
    }
}

fn shuffle_random_opp_hand_to_deck(state: &mut GameState, chooser: PlayerId) -> bool {
    let opp = opponent(chooser);
    let len = state.players[opp as usize].hand.len();
    if len == 0 {
        return false;
    }
    let idx = state.rng.gen_range(len);
    let card = state.players[opp as usize].hand.remove_at(idx).unwrap();
    let deck = &mut state.players[opp as usize].deck;
    deck.push(card);
    state
        .rng
        .shuffle(state.players[opp as usize].deck.as_mut_slice());
    true
}

fn discard_stadium(state: &mut GameState) -> bool {
    if let Some((owner, inst)) = state.stadium.take() {
        state.players[owner as usize].discard.push(inst);
        return true;
    }
    false
}

/// Discard the Stadium in play only when the opponent owns it.
fn discard_opp_stadium(state: &mut GameState, attacker: PlayerId) -> bool {
    match state.stadium {
        Some((owner, _)) if owner != attacker => discard_stadium(state),
        _ => false,
    }
}

fn discard_tools_opp_active(state: &mut GameState, attacker: PlayerId) -> bool {
    let opp = opponent(attacker);
    let mut any = false;
    while let Some(t) = get_slot_mut(state, opp, SlotRef::Active).tools.pop() {
        state.players[opp as usize].discard.push(t);
        any = true;
    }
    any
}

fn return_self_to_hand(state: &mut GameState, p: PlayerId, slot: SlotRef) {
    if ct_core::cards::script_hooks()
        .map(|h| (h.query_cannot_return_pokemon_to_hand)(state, p, slot))
        .unwrap_or(false)
    {
        return;
    }
    let mut s = *get_slot(state, p, slot);
    get_slot_mut(state, p, slot).reset_empty();
    while let Some(c) = s.tools.pop() {
        let ok = state.players[p as usize].hand.push(c);
        if !ok {
            state.players[p as usize].discard.push(c);
        }
    }
    while let Some(c) = s.energies.pop() {
        let ok = state.players[p as usize].hand.push(c);
        if !ok {
            state.players[p as usize].discard.push(c);
        }
    }
    while let Some(c) = s.pokemon_stack.pop() {
        let ok = state.players[p as usize].hand.push(c);
        if !ok {
            state.players[p as usize].discard.push(c);
        }
    }
}

fn shuffle_self_into_deck(state: &mut GameState, p: PlayerId, slot: SlotRef) {
    let mut s = *get_slot(state, p, slot);
    get_slot_mut(state, p, slot).reset_empty();
    while let Some(c) = s.tools.pop() {
        state.players[p as usize].deck.push(c);
    }
    while let Some(c) = s.energies.pop() {
        state.players[p as usize].deck.push(c);
    }
    while let Some(c) = s.pokemon_stack.pop() {
        state.players[p as usize].deck.push(c);
    }
    state
        .rng
        .shuffle(state.players[p as usize].deck.as_mut_slice());
}

fn swap_with_active(state: &mut GameState, p: PlayerId, slot: SlotRef) {
    let SlotRef::Bench(b) = slot else { return };
    if get_slot(state, p, slot).is_empty() {
        return;
    }
    let pl = &mut state.players[p as usize];
    let mut old = pl.active;
    old.clear_on_leave_active_or_evolve();
    let new = pl.bench[b as usize];
    pl.active = new;
    pl.bench[b as usize] = old;
    state.pending.push(PendingStep::RunCheckState);
}

/// Shuffle one opponent Pokémon slot (and everything attached) into their deck.
fn shuffle_opp_slot_to_deck(state: &mut GameState, attacker: PlayerId, slot: SlotRef) -> bool {
    let opp = opponent(attacker);
    if get_slot(state, opp, slot).is_empty() {
        return false;
    }
    let mut s = *get_slot(state, opp, slot);
    get_slot_mut(state, opp, slot).reset_empty();
    while let Some(c) = s.tools.pop() {
        state.players[opp as usize].deck.push(c);
    }
    while let Some(c) = s.energies.pop() {
        state.players[opp as usize].deck.push(c);
    }
    while let Some(c) = s.pokemon_stack.pop() {
        state.players[opp as usize].deck.push(c);
    }
    state
        .rng
        .shuffle(state.players[opp as usize].deck.as_mut_slice());
    state.pending.push(PendingStep::RunCheckState);
    true
}

/// Knock Out the in-play Pokémon with the lowest remaining HP, excluding `except_slot`
/// of the `chooser` player (Inteleon Bring Down).
fn ko_lowest_remaining(
    state: &mut GameState,
    chooser: PlayerId,
    except_slot: SlotRef,
) -> bool {
    let mut best: Option<(PlayerId, SlotRef)> = None;
    let mut best_rem = u16::MAX;
    let mut p = 0u8;
    while p < 2 {
        let mut s = 0usize;
        while s < MAX_SLOTS {
            let sref = SlotRef::from_index(s).unwrap();
            if !(p == chooser && sref == except_slot) {
                let slot = get_slot(state, p, sref);
                if !slot.is_empty() {
                    let hp = core_max_hp(state, p, sref);
                    let rem = hp.saturating_sub(slot.damage);
                    if rem < best_rem {
                        best_rem = rem;
                        best = Some((p, sref));
                    }
                }
            }
            s += 1;
        }
        p += 1;
    }
    let Some((owner, slot)) = best else { return false };
    ko_slot(state, owner, slot);
    true
}

/// Knock Out the opponent Pokémon with the lowest remaining HP (Team Rocket's Exeggutor).
fn ko_opp_lowest_remaining(state: &mut GameState, attacker: PlayerId) -> bool {
    let opp = opponent(attacker);
    let mut best: Option<SlotRef> = None;
    let mut best_rem = u16::MAX;
    let mut s = 0usize;
    while s < MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        let slot = get_slot(state, opp, sref);
        if !slot.is_empty() {
            let rem = core_max_hp(state, opp, sref).saturating_sub(slot.damage);
            if rem < best_rem {
                best_rem = rem;
                best = Some(sref);
            }
        }
        s += 1;
    }
    let Some(slot) = best else { return false };
    ko_slot(state, opp, slot);
    true
}

/// Knock Out every opponent Pokémon with `remaining <= limit` (Yveltal ex).
fn ko_opp_le_remaining(state: &mut GameState, attacker: PlayerId, limit: u16) -> u8 {
    let opp = opponent(attacker);
    let mut n = 0u8;
    let mut s = 0usize;
    while s < MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        let slot = get_slot(state, opp, sref);
        if !slot.is_empty() {
            let rem = core_max_hp(state, opp, sref).saturating_sub(slot.damage);
            if rem <= limit {
                ko_slot(state, opp, sref);
                n += 1;
            }
        }
        s += 1;
    }
    n
}

fn ko_exact_counters(state: &mut GameState, attacker: PlayerId, counters: u16) -> bool {
    let opp = opponent(attacker);
    let want = counters.saturating_mul(10);
    let mut s = 0usize;
    while s < MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        let slot = get_slot(state, opp, sref);
        if !slot.is_empty() && slot.damage == want {
            ko_slot(state, opp, sref);
            return true;
        }
        s += 1;
    }
    false
}

fn evolve_from_deck(state: &mut GameState, p: PlayerId, slot: SlotRef) -> bool {
    let Some(top) = get_slot(state, p, slot).top_card() else {
        return false;
    };
    let cur_name = card_def(state.cards[top as usize].def_id).name_id;
    let mut idx = None;
    for (i, &c) in state.players[p as usize].deck.as_slice().iter().enumerate() {
        if card_def(state.cards[c as usize].def_id).evolves_from == Some(cur_name) {
            idx = Some(i);
            break;
        }
    }
    let Some(i) = idx else { return false };
    let card = state.players[p as usize].deck.remove_at(i).unwrap();
    state
        .rng
        .shuffle(state.players[p as usize].deck.as_mut_slice());
    let cur_turn = state.turn;
    let s = get_slot_mut(state, p, slot);
    s.pokemon_stack.push(card);
    s.played_turn = cur_turn;
    s.clear_on_leave_active_or_evolve();
    state.pending.push(PendingStep::RunCheckState);
    true
}

fn bench_from_deck_by_names(state: &mut GameState, p: PlayerId, names: &[u16], n: u8) -> u8 {
    let mut placed = 0u8;
    while placed < n {
        let mut idx = None;
        for (i, &c) in state.players[p as usize].deck.as_slice().iter().enumerate() {
            if names.contains(&card_def(state.cards[c as usize].def_id).name_id) {
                idx = Some(i);
                break;
            }
        }
        let Some(i) = idx else { break };
        let Some(b) = state.players[p as usize].first_empty_bench() else {
            break;
        };
        let card = state.players[p as usize].deck.remove_at(i).unwrap();
        let slot = &mut state.players[p as usize].bench[b];
        slot.pokemon_stack.push(card);
        slot.played_turn = state.turn;
        placed += 1;
    }
    if placed > 0 {
        state
            .rng
            .shuffle(state.players[p as usize].deck.as_mut_slice());
    }
    placed
}

fn hand_from_deck_by_names(state: &mut GameState, p: PlayerId, names: &[u16], n: u8) -> u8 {
    let mut taken = 0u8;
    while taken < n {
        let mut idx = None;
        for (i, &c) in state.players[p as usize].deck.as_slice().iter().enumerate() {
            if names.contains(&card_def(state.cards[c as usize].def_id).name_id) {
                idx = Some(i);
                break;
            }
        }
        let Some(i) = idx else { break };
        let card = state.players[p as usize].deck.remove_at(i).unwrap();
        let ok = state.players[p as usize].hand.push(card);
        if !ok {
            state.players[p as usize].discard.push(card);
        }
        taken += 1;
    }
    if taken > 0 {
        state
            .rng
            .shuffle(state.players[p as usize].deck.as_mut_slice());
    }
    taken
}

/// Put up to `n` Pokémon with a Fighting Resistance from the deck into hand (Fletchling).
fn hand_from_deck_resist_fighting(state: &mut GameState, p: PlayerId, n: u8) -> u8 {
    let mut taken = 0u8;
    while taken < n {
        let mut idx = None;
        for (i, &c) in state.players[p as usize].deck.as_slice().iter().enumerate() {
            let d = card_def(state.cards[c as usize].def_id);
            if d.kind == CardKind::Pokemon
                && matches!(d.resistance, Some((EnergyType::Fighting, _)))
            {
                idx = Some(i);
                break;
            }
        }
        let Some(i) = idx else { break };
        let card = state.players[p as usize].deck.remove_at(i).unwrap();
        let ok = state.players[p as usize].hand.push(card);
        if !ok {
            state.players[p as usize].discard.push(card);
        }
        taken += 1;
    }
    if taken > 0 {
        state
            .rng
            .shuffle(state.players[p as usize].deck.as_mut_slice());
    }
    taken
}

/// Shuffle all Basic Energy of one type from the discard pile back into the deck.
fn shuffle_discard_typed_to_deck(state: &mut GameState, p: PlayerId, et: EnergyType) -> u8 {
    let mut n = 0u8;
    loop {
        let mut idx = None;
        for (i, &c) in state.players[p as usize].discard.as_slice().iter().enumerate() {
            if matches_card_filter(
                state.cards[c as usize].def_id,
                CardFilter::BasicEnergyOfType(et),
            ) {
                idx = Some(i);
                break;
            }
        }
        let Some(i) = idx else { break };
        let c = state.players[p as usize].discard.remove_at(i).unwrap();
        state.players[p as usize].deck.push(c);
        n += 1;
    }
    if n > 0 {
        state
            .rng
            .shuffle(state.players[p as usize].deck.as_mut_slice());
    }
    n
}

// ---------------------------------------------------------------------------
// Activatable Abilities
// ---------------------------------------------------------------------------

#[inline]
fn ability_available(state: &GameState, player: PlayerId, slot: SlotRef) -> bool {
    get_slot(state, player, slot).ability_used_turn != state.turn
}

/// Does the deck contain a Basic Energy of the given type?
fn deck_has_basic_energy(state: &GameState, p: PlayerId, et: EnergyType) -> bool {
    state.players[p as usize].deck.as_slice().iter().any(|&c| {
        matches_card_filter(
            state.cards[c as usize].def_id,
            CardFilter::BasicEnergyOfType(et),
        )
    })
}

/// First Bench slot whose Pokémon has the given type.
fn first_bench_typed(state: &GameState, p: PlayerId, et: EnergyType) -> Option<u8> {
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        if let Some(top) = get_slot(state, p, SlotRef::Bench(b)).top_card() {
            if card_def(state.cards[top as usize].def_id).energy_type == et {
                return Some(b);
            }
        }
        b += 1;
    }
    None
}

pub fn can_use_ability(
    state: &GameState,
    player: PlayerId,
    slot: SlotRef,
    def_id: CardDefId,
) -> bool {
    match def_id {
        // Solar Transfer — move a Basic {G} Energy from 1 of your Pokémon to another.
        MEGA_VENUSAUR_EX => {
            let mut b = 0u8;
            while b < MAX_BENCH as u8 {
                if n_energy_typed(state, player, SlotRef::Bench(b), EnergyType::Grass) > 0
                    && !state.players[player as usize].active.is_empty()
                {
                    return true;
                }
                b += 1;
            }
            false
        }
        // Fermented Juice — heal 30 from 1 of your Pokémon.
        SHUCKLE => {
            ability_available(state, player, slot)
                && n_energy_typed(state, player, slot, EnergyType::Grass) > 0
                && (0..MAX_SLOTS).any(|s| {
                    get_slot(state, player, SlotRef::from_index(s).unwrap()).damage > 0
                })
        }
        // Lunar Cycle — discard a Basic {F} Energy, draw 3 (needs Solrock in play).
        LUNATONE => {
            ability_available(state, player, slot)
                && in_play_has_name(state, player, &[SOLROCK_NAME_ID])
                && hand_basic_energy_n_typed(state, player, EnergyType::Fighting) > 0
                && !state.players[player as usize].deck.is_empty()
        }
        // Run Errand — draw 2 (Active only).
        MEGA_KANGASKHAN_EX => {
            ability_available(state, player, slot)
                && matches!(slot, SlotRef::Active)
                && !state.players[player as usize].deck.is_empty()
        }
        // Evidence Gathering — swap a card in hand with the top card of the deck.
        GUMSHOOS => {
            ability_available(state, player, slot)
                && !state.players[player as usize].hand.is_empty()
                && !state.players[player as usize].deck.is_empty()
        }
        // Excited Heal — heal 60 (needs a {G} Mega Evolution Pokémon ex in play).
        LUDICOLO => {
            ability_available(state, player, slot)
                && in_play_mega_ex_of_type(state, player, EnergyType::Grass)
                && (0..MAX_SLOTS).any(|s| {
                    get_slot(state, player, SlotRef::from_index(s).unwrap()).damage > 0
                })
        }
        // Excited Turbo — attach a Basic {R} Energy to a Benched {R} Pokémon.
        ORICORIO_EX => {
            in_play_mega_ex_of_type(state, player, EnergyType::Fire)
                && hand_basic_energy_n_typed(state, player, EnergyType::Fire) > 0
                && first_bench_typed(state, player, EnergyType::Fire).is_some()
        }
        // Sinister Surge — attach a Basic {D} Energy from the deck to a Benched {D} Pokémon.
        TOXTRICITY => {
            ability_available(state, player, slot)
                && deck_has_basic_energy(state, player, EnergyType::Darkness)
                && first_bench_typed(state, player, EnergyType::Darkness).is_some()
        }
        // Excited Dash — switch this Benched Pokémon with the Active.
        LINOONE => {
            ability_available(state, player, slot)
                && matches!(slot, SlotRef::Bench(_))
                && in_play_any_mega_ex(state, player)
        }
        // Boisterous Wind — flip a coin, heads: bounce an Energy from the opponent's Active.
        DUSTOX => {
            ability_available(state, player, slot)
                && !state.players[opponent(player) as usize]
                    .active
                    .energies
                    .is_empty()
        }
        // Alluring Wings — each player draws a card (Active only).
        FROSMOTH_1 => {
            ability_available(state, player, slot)
                && matches!(slot, SlotRef::Active)
                && !state.players[player as usize].deck.is_empty()
                && !state.players[opponent(player) as usize].deck.is_empty()
        }
        // Dynamotor — attach a Basic {L} Energy from the discard pile to a Benched Pokémon.
        EELEKTRIK => {
            ability_available(state, player, slot)
                && discard_n_basic_energy_typed(state, player, EnergyType::Lightning) > 0
                && first_bench_idx(state, player).is_some()
        }
        // Frilled Generator — search up to 2 Basic {L} Energy and attach them here.
        HELIOLISK => {
            ability_available(state, player, slot)
                && deck_has_basic_energy(state, player, EnergyType::Lightning)
        }
        // Bubble Gathering — move an Energy from another Pokémon to this one.
        AZUMARILL_EX => {
            let mut s = 0usize;
            while s < MAX_SLOTS {
                let sref = SlotRef::from_index(s).unwrap();
                if sref != slot && !get_slot(state, player, sref).energies.is_empty() {
                    return true;
                }
                s += 1;
            }
            false
        }
        // Evolutionary Guidance — search an Evolution Pokémon into hand (has Energy).
        DRAGONAIR => {
            ability_available(state, player, slot)
                && n_energy(state, player, slot) > 0
                && !state.players[player as usize].deck.is_empty()
        }
        // Sky Transport — switch the Active with a Benched Pokémon.
        MEGA_DRAGONITE_EX => ability_available(state, player, slot) && bench_n(state, player) > 0,
        // Lethargic Charge — attach an Energy from hand to the Active Larry's Pokémon.
        LARRY_S_KOMALA => {
            ability_available(state, player, slot)
                && matches!(slot, SlotRef::Bench(_))
                && hand_basic_energy_n(state, player) > 0
                && active_has_name(state, player, &LARRYS_NAME_IDS)
        }
        // Grand Wing — opponent bottoms their hand and draws 4.
        VIVILLON => {
            ability_available(state, player, slot)
                && !state.players[opponent(player) as usize].hand.is_empty()
        }
        // Sky Hunt — flip a coin, heads: discard a random card from the opponent's hand.
        TALONFLAME => {
            ability_available(state, player, slot)
                && !state.players[opponent(player) as usize].hand.is_empty()
        }
        // Lovely Fragrance — heal 30 from each of your Pokémon.
        ERIKA_S_VILEPLUME_EX => {
            ability_available(state, player, slot)
                && (0..MAX_SLOTS).any(|s| {
                    get_slot(state, player, SlotRef::from_index(s).unwrap()).damage > 0
                })
        }
        // Gathering of Blossoms — search an Erika's Pokémon into hand.
        ERIKA_S_TANGELA => {
            ability_available(state, player, slot)
                && !state.players[player as usize].deck.is_empty()
        }
        // Scent Collection — search up to 2 Basic {P} Energy into hand.
        AROMATISSE => {
            ability_available(state, player, slot)
                && deck_has_basic_energy(state, player, EnergyType::Psychic)
        }
        // Stone Arms — attach a Basic {F} Energy from hand to a {F} Pokémon.
        BARBARACLE => {
            ability_available(state, player, slot)
                && hand_basic_energy_n_typed(state, player, EnergyType::Fighting) > 0
                && (0..MAX_SLOTS).any(|s| {
                    let sref = SlotRef::from_index(s).unwrap();
                    !get_slot(state, player, sref).is_empty()
                        && card_def(
                            state.cards[get_slot(state, player, sref).top_card().unwrap() as usize]
                                .def_id,
                        )
                        .energy_type
                            == EnergyType::Fighting
                })
        }
        // Wash Out — move a {W} Energy from a Benched Pokémon to the Active.
        DEWGONG_1 => {
            let mut b = 0u8;
            while b < MAX_BENCH as u8 {
                if n_energy_typed(state, player, SlotRef::Bench(b), EnergyType::Water) > 0
                    && !state.players[player as usize].active.is_empty()
                {
                    return true;
                }
                b += 1;
            }
            false
        }
        _ => false,
    }
}

pub fn use_ability(
    state: &mut GameState,
    player: PlayerId,
    slot: SlotRef,
    def_id: CardDefId,
) -> bool {
    let cur_turn = state.turn;
    match def_id {
        MEGA_VENUSAUR_EX => move_energy_to_active(state, player, EnergyType::Grass),
        SHUCKLE => {
            if !ability_available(state, player, slot) {
                return false;
            }
            let ok = heal_most_damaged(state, player, 30);
            if ok {
                get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            }
            ok
        }
        LUNATONE => {
            if !ability_available(state, player, slot)
                || !in_play_has_name(state, player, &[SOLROCK_NAME_ID])
            {
                return false;
            }
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            // Discard a Basic {F} Energy (player choice), then draw 3.
            primitives::draw_cards(state, player, 3);
            state.pending.push(PendingStep::DiscardHandFiltered {
                player,
                filter: CardFilter::BasicEnergyOfType(EnergyType::Fighting),
                remaining: 1,
                allow_done: false,
            });
            true
        }
        MEGA_KANGASKHAN_EX => {
            if !ability_available(state, player, slot) || !matches!(slot, SlotRef::Active) {
                return false;
            }
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            primitives::draw_cards(state, player, 2);
            true
        }
        GUMSHOOS => {
            if !ability_available(state, player, slot)
                || state.players[player as usize].hand.is_empty()
            {
                return false;
            }
            let Some(top) = state.players[player as usize].deck.pop() else {
                return false;
            };
            if !state.players[player as usize].hand.push(top) {
                state.players[player as usize].deck.push(top);
                return false;
            }
            let Some(h) = state.players[player as usize].hand.pop() else {
                return false;
            };
            state.players[player as usize].deck.push(h);
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            true
        }
        LUDICOLO => {
            if !ability_available(state, player, slot)
                || !in_play_mega_ex_of_type(state, player, EnergyType::Grass)
            {
                return false;
            }
            let ok = heal_most_damaged(state, player, 60);
            if ok {
                get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            }
            ok
        }
        ORICORIO_EX => {
            if !in_play_mega_ex_of_type(state, player, EnergyType::Fire) {
                return false;
            }
            let Some(b) = first_bench_typed(state, player, EnergyType::Fire) else {
                return false;
            };
            attach_basic_from_hand(state, player, SlotRef::Bench(b), Some(EnergyType::Fire), 1) > 0
        }
        TOXTRICITY => {
            if !ability_available(state, player, slot) {
                return false;
            }
            let Some(b) = first_bench_typed(state, player, EnergyType::Darkness) else {
                return false;
            };
            let ok = attach_basic_from_deck(state, player, SlotRef::Bench(b), Some(EnergyType::Darkness), 1) > 0;
            if ok {
                get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            }
            ok
        }
        LINOONE => {
            if !ability_available(state, player, slot) || !matches!(slot, SlotRef::Bench(_)) {
                return false;
            }
            swap_with_active(state, player, slot);
            state.players[player as usize].active.ability_used_turn = cur_turn;
            true
        }
        DUSTOX => {
            if !ability_available(state, player, slot) {
                return false;
            }
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            if state.rng.flip_coin() {
                bounce_opp_energy(state, player);
            }
            true
        }
        FROSMOTH_1 => {
            if !ability_available(state, player, slot) || !matches!(slot, SlotRef::Active) {
                return false;
            }
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            primitives::draw_cards(state, opponent(player), 1);
            primitives::draw_cards(state, player, 1);
            true
        }
        EELEKTRIK => {
            if !ability_available(state, player, slot) {
                return false;
            }
            if discard_n_basic_energy_typed(state, player, EnergyType::Lightning) == 0
                || first_bench_idx(state, player).is_none()
            {
                return false;
            }
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            primitives::accelerate_energy_from_discard(
                state,
                player,
                CardFilter::BasicEnergyOfType(EnergyType::Lightning),
                SlotFilter::BenchOnly,
                1,
                0,
                0,
                false,
            );
            true
        }
        HELIOLISK => {
            if !ability_available(state, player, slot) {
                return false;
            }
            let n = attach_basic_from_deck(state, player, slot, Some(EnergyType::Lightning), 2);
            if n > 0 {
                get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            }
            n > 0
        }
        AZUMARILL_EX => move_energy_from_other(state, player, slot),
        DRAGONAIR => {
            if !ability_available(state, player, slot) || n_energy(state, player, slot) == 0 {
                return false;
            }
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            primitives::search_deck_to_hand(state, player, CardFilter::AnyPokemon, 1, true);
            true
        }
        MEGA_DRAGONITE_EX => {
            if !ability_available(state, player, slot) || bench_n(state, player) == 0 {
                return false;
            }
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            primitives::switch_self(state, player);
            true
        }
        ERIKA_S_VILEPLUME_EX => {
            if !ability_available(state, player, slot) {
                return false;
            }
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            heal_all_own(state, player, 30);
            true
        }
        ERIKA_S_TANGELA => {
            if !ability_available(state, player, slot) {
                return false;
            }
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            hand_from_deck_by_names(state, player, &ERIKAS_NAME_IDS, 1);
            true
        }
        LARRY_S_KOMALA => {
            if !ability_available(state, player, slot) || !matches!(slot, SlotRef::Bench(_)) {
                return false;
            }
            let n = attach_basic_from_hand(state, player, SlotRef::Active, None, 1);
            if n > 0 {
                get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            }
            n > 0
        }
        VIVILLON => {
            if !ability_available(state, player, slot)
                || state.players[opponent(player) as usize].hand.is_empty()
            {
                return false;
            }
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            state.pending.push(PendingStep::BottomHandAndDraw {
                player: opponent(player),
                count: 4,
            });
            true
        }
        TALONFLAME => {
            if !ability_available(state, player, slot)
                || state.players[opponent(player) as usize].hand.is_empty()
            {
                return false;
            }
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            if state.rng.flip_coin() {
                discard_random_opp(state, player);
            }
            true
        }
        AROMATISSE => {
            if !ability_available(state, player, slot) {
                return false;
            }
            get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            primitives::search_deck_to_hand(
                state,
                player,
                CardFilter::BasicEnergyOfType(EnergyType::Psychic),
                2,
                true,
            );
            true
        }
        BARBARACLE => {
            if !ability_available(state, player, slot)
                || hand_basic_energy_n_typed(state, player, EnergyType::Fighting) == 0
            {
                return false;
            }
            let mut s = 0usize;
            let mut target = None;
            while s < MAX_SLOTS {
                let sref = SlotRef::from_index(s).unwrap();
                if let Some(top) = get_slot(state, player, sref).top_card() {
                    if card_def(state.cards[top as usize].def_id).energy_type
                        == EnergyType::Fighting
                    {
                        target = Some(sref);
                        break;
                    }
                }
                s += 1;
            }
            let Some(sref) = target else { return false };
            let n = attach_basic_from_hand(state, player, sref, Some(EnergyType::Fighting), 1);
            if n > 0 {
                get_slot_mut(state, player, slot).ability_used_turn = cur_turn;
            }
            n > 0
        }
        DEWGONG_1 => move_energy_to_active(state, player, EnergyType::Water),
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// Evolution-triggered / bench-placement Abilities
// ---------------------------------------------------------------------------

pub fn on_evolve(
    state: &mut GameState,
    player: PlayerId,
    slot: SlotRef,
    def_id: CardDefId,
) -> bool {
    match def_id {
        NINJASK => {
            if state.players[player as usize].first_empty_bench().is_none() {
                return false;
            }
            bench_from_deck_by_names(state, player, &[SHEDINJA_NAME_ID], 1) > 0
        }
        KADABRA => {
            primitives::draw_cards(state, player, 2);
            true
        }
        ALAKAZAM => {
            primitives::draw_cards(state, player, 3);
            true
        }
        GRUMPIG => attach_basic_from_top_deck(state, player, slot, 4) > 0,
        HARIYAMA => {
            if !opponent_has_bench(state, player) {
                return false;
            }
            primitives::gust_switch_opponent(state, player);
            true
        }
        TINKATUFF => {
            if state.rng.flip_coin() {
                return discard_opp_energy(state, player);
            }
            false
        }
        BRAMBLEGHAST => {
            if state.players[opponent(player) as usize].active.is_empty() {
                return false;
            }
            status(state, opponent(player), SC::CONFUSED);
            true
        }
        FLYGON => {
            if state.players[opponent(player) as usize].deck.is_empty() {
                return false;
            }
            mill(state, opponent(player), 2);
            true
        }
        SILCOON => {
            if state.players[player as usize].first_empty_bench().is_none() {
                return false;
            }
            bench_from_deck_by_names(state, player, &SILCOON_CASCOON_NAME_IDS, 1) > 0
        }
        _ => false,
    }
}

pub fn on_bench(
    state: &mut GameState,
    player: PlayerId,
    slot: SlotRef,
    def_id: CardDefId,
) -> bool {
    let _ = slot;
    match def_id {
        MEOWTH_EX => {
            if state.players[player as usize].deck.is_empty() {
                return false;
            }
            primitives::search_deck_to_hand(state, player, CardFilter::Supporter, 1, true);
            true
        }
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// Attack scripts
// ---------------------------------------------------------------------------

pub fn execute_attack(
    state: &mut GameState,
    attacker: PlayerId,
    def_id: CardDefId,
    attack_idx: usize,
) -> bool {
    let defender = opponent(attacker);
    match (def_id, attack_idx) {
        (EXEGGCUTE, 0) => {
            attach_basic_from_deck(state, attacker, SlotRef::Active, Some(EnergyType::Grass), 1);
            true
        }
        (EXEGGUTOR, 1) => {
            let n = n_energy_typed(state, attacker, SlotRef::Active, EnergyType::Grass);
            hit(state, attacker, 60 + 30 * n);
            true
        }
        (TANGROWTH, 1) => {
            let n = n_energy(state, attacker, SlotRef::Active);
            hit(state, attacker, 120 + if n >= 6 { 140 } else { 0 });
            true
        }
        (BAYLEEF, 0) => {
            hit(state, attacker, 50);
            if opponent_has_bench(state, attacker) {
                state.pending.push(PendingStep::GustSwitch {
                    chooser: defender,
                    target_player: defender,
                });
            }
            true
        }
        (CELEBI, 0) => {
            if !state.players[attacker as usize].deck.is_empty() {
                primitives::search_deck_to_hand(state, attacker, CardFilter::Any, 3, true);
            }
            true
        }
        (SHIFTRY, 0) => {
            if state.rng.flip_coin() {
                if !state.players[defender as usize].active.is_empty() {
                    shuffle_opp_slot_to_deck(state, attacker, SlotRef::Active);
                } else if let Some(b) = first_bench_idx(state, defender) {
                    shuffle_opp_slot_to_deck(state, attacker, SlotRef::Bench(b));
                }
            }
            true
        }
        (DHELMISE, 0) => {
            let bonus = if state.stadium.is_some() { 50 } else { 0 };
            hit(state, attacker, 30 + bonus);
            true
        }
        (NINETALES, 0) => {
            let Some(card) = state.players[attacker as usize].deck.pop() else {
                return true;
            };
            let d = state.cards[card as usize].def_id;
            state.players[attacker as usize].discard.push(card);
            if card_def(d).kind == CardKind::Trainer
                && card_def(d).trainer_kind == Some(ct_core::types::TrainerKind::Supporter)
            {
                crate::scripts::play_trainer(state, attacker, d);
            }
            true
        }
        (NUMEL, 0) | (MANTINE, 0) | (TOXEL, 0) | (MAWILE, 0) => {
            if state.players[attacker as usize].first_empty_bench().is_some()
                && !state.players[attacker as usize].deck.is_empty()
            {
                primitives::search_deck_to_bench(
                    state,
                    attacker,
                    CardFilter::BasicPokemon,
                    2,
                    true,
                );
            }
            true
        }
        (MEGA_CAMERUPT_EX, 0) => {
            let burned = state.players[defender as usize].active.conditions.has(SC::BURNED);
            hit(state, attacker, 80 + if burned { 160 } else { 0 });
            true
        }
        (VOLCANION, 1) => {
            hit(state, attacker, 130);
            energy_typed_to_hand_self(state, attacker, EnergyType::Fire, 2);
            true
        }
        (RABOOT, 0) => {
            primitives::snipe_any_target(state, attacker, 40);
            true
        }
        (CINDERACE, 0) => {
            hit(state, attacker, 50);
            if !state.players[attacker as usize].deck.is_empty() {
                primitives::search_deck_and_attach(
                    state,
                    attacker,
                    CardFilter::BasicEnergy,
                    SlotFilter::BenchOnly,
                    3,
                    true,
                );
            }
            true
        }
        (CENTISKORCH, 0) => {
            hit(state, attacker, 50);
            let mut heads = 0u8;
            for _ in 0..2 {
                if state.rng.flip_coin() {
                    heads += 1;
                }
            }
            discard_opp_energy_n(state, attacker, heads);
            true
        }
        (CHI_YU, 0) => {
            hit(state, attacker, 40);
            discard_opp_stadium(state, attacker);
            true
        }
        (KYOGRE, 0) => {
            let n = discard_n_basic_energy_typed(state, attacker, EnergyType::Water);
            hit(state, attacker, 20 * n);
            shuffle_discard_typed_to_deck(state, attacker, EnergyType::Water);
            true
        }
        (MEGA_ABOMASNOW_EX, 0) => {
            let n = mill_count_filter(
                state,
                attacker,
                6,
                CardFilter::BasicEnergyOfType(EnergyType::Water),
            );
            hit(state, attacker, 100 * n);
            true
        }
        (CLAWITZER, 0) => {
            hit(state, attacker, 210);
            discard_all_attached(state, attacker, SlotRef::Active);
            true
        }
        (INTELEON, 0) => {
            ko_lowest_remaining(state, attacker, SlotRef::Active);
            true
        }
        (SNOM, 0) => {
            if state.rng.flip_coin() {
                protect_self(state, attacker, def_id);
            }
            true
        }
        (FROSMOTH, 0) => {
            if !state.players[defender as usize].active.is_empty() {
                hit(state, attacker, 20);
            }
            damage_bench_all(state, attacker, 20);
            status(state, defender, SC::ASLEEP);
            true
        }
        (MAGNEZONE, 0) => {
            let slot = &state.players[attacker as usize].active;
            let mut evolved = false;
            if slot.played_turn == state.turn && slot.pokemon_stack.len() >= 2 {
                let prev = slot.pokemon_stack.get(slot.pokemon_stack.len() - 2).unwrap();
                evolved =
                    card_def(state.cards[prev as usize].def_id).name_id == MAGNETON_NAME_ID;
            }
            let mut d = 50u16;
            if evolved {
                d += 120;
            }
            hit(state, attacker, d);
            true
        }
        (RAIKOU, 0) => {
            let bonus = if own_energy_total_typed(state, attacker, EnergyType::Lightning) >= 4 {
                90
            } else {
                0
            };
            hit(state, attacker, 30 + bonus);
            true
        }
        (MEGA_MANECTRIC_EX, 0) => {
            hit(state, attacker, 120);
            true
        }
        (MEGA_MANECTRIC_EX, 1) => {
            if n_energy(state, attacker, SlotRef::Active) > 0 {
                discard_all_attached(state, attacker, SlotRef::Active);
                hit(state, attacker, 330);
            } else {
                hit(state, attacker, 200);
            }
            true
        }
        (PACHIRISU, 0) => {
            hit(state, attacker, 10);
            true
        }
        (ALAKAZAM, 0) => {
            add_damage(state, defender, SlotRef::Active, 20 * hand_len(state, attacker));
            true
        }
        (JYNX, 0) => {
            let n = n_energy(state, defender, SlotRef::Active);
            hit(state, attacker, 30 + 30 * n);
            true
        }
        (KIRLIA, 0) => {
            if !state.players[attacker as usize].deck.is_empty() {
                primitives::search_deck_to_hand(state, attacker, CardFilter::AnyPokemon, 3, true);
            }
            true
        }
        (MEGA_GARDEVOIR_EX, 0) => {
            let mut b = 0u8;
            while b < MAX_BENCH as u8 {
                if !get_slot(state, attacker, SlotRef::Bench(b)).is_empty() {
                    attach_basic_from_deck(
                        state,
                        attacker,
                        SlotRef::Bench(b),
                        Some(EnergyType::Psychic),
                        1,
                    );
                }
                b += 1;
            }
            true
        }
        (MEGA_GARDEVOIR_EX, 1) => {
            let n = own_energy_total_typed(state, attacker, EnergyType::Psychic);
            hit(state, attacker, 50 * n);
            true
        }
        (XERNEAS, 0) => {
            if state.players[attacker as usize].first_empty_bench().is_some()
                && !state.players[attacker as usize].deck.is_empty()
            {
                primitives::search_deck_to_bench(
                    state,
                    attacker,
                    CardFilter::BasicPokemon,
                    3,
                    true,
                );
            }
            true
        }
        (HOUNDSTONE, 0) => {
            hit(state, attacker, 30);
            let mut heads = 0u8;
            while heads < 20 && state.rng.flip_coin() {
                heads += 1;
            }
            let mut k = 0u8;
            while k < heads {
                if !shuffle_random_opp_hand_to_deck(state, attacker) {
                    break;
                }
                k += 1;
            }
            true
        }
        (SANDSLASH, 0) => {
            hit(state, attacker, 50);
            true
        }
        (TYROGUE, 0) => {
            let mut heads = 0u16;
            while heads < 20 && state.rng.flip_coin() {
                heads += 1;
            }
            hit(state, attacker, 10 + 30 * heads);
            true
        }
        (SOLROCK, 0) => {
            let mut has_lunatone = false;
            let mut b = 0u8;
            while b < MAX_BENCH as u8 {
                if let Some(top) = get_slot(state, attacker, SlotRef::Bench(b)).top_card() {
                    if card_def(state.cards[top as usize].def_id).name_id == LUNATONE_NAME_ID {
                        has_lunatone = true;
                        break;
                    }
                }
                b += 1;
            }
            if has_lunatone {
                hit_ignore_wr(state, attacker, 70);
            }
            true
        }
        (MEGA_LUCARIO_EX, 0) => {
            hit(state, attacker, 130);
            primitives::accelerate_energy_from_discard(
                state,
                attacker,
                CardFilter::BasicEnergyOfType(EnergyType::Fighting),
                SlotFilter::BenchOnly,
                3,
                0,
                0,
                true,
            );
            true
        }
        (MARSHADOW, 0) => {
            hit(state, attacker, 60);
            let ko = !state.players[defender as usize].active.is_empty()
                && state.players[defender as usize].active.damage
                    >= core_max_hp(state, defender, SlotRef::Active);
            if ko {
                protect_self(state, attacker, def_id);
            }
            true
        }
        (NACLSTACK, 0) => {
            hit_ignore_res(state, attacker, 50);
            true
        }
        (CRAWDAUNT, 1) => {
            hit(state, attacker, 130);
            true
        }
        (MEGA_ABSOL_EX, 0) => {
            ko_exact_counters(state, attacker, 6);
            true
        }
        (MEGA_ABSOL_EX, 1) => {
            hit(state, attacker, 200);
            discard_random_opp(state, attacker);
            true
        }
        (THIEVUL, 0) => {
            hit(state, attacker, 20);
            primitives::draw_up_to(state, attacker, 6);
            true
        }
        (GRAFAIAI, 0) => {
            hit(state, attacker, 90);
            if state.rng.flip_coin() {
                let c = random_condition(state);
                status(state, defender, c);
            }
            true
        }
        (STEELIX, 0) => {
            let bonus = if state.players[attacker as usize].prizes_left() == PRIZE_COUNT {
                200
            } else {
                0
            };
            hit(state, attacker, 40 + bonus);
            true
        }
        (MEGA_MAWILE_EX, 0) => {
            hit(state, attacker, 80 * prizes_taken(state, attacker));
            true
        }
        (MEGA_MAWILE_EX, 1) => {
            let d = if state.players[defender as usize].active.damage > 0 {
                30
            } else {
                260
            };
            hit(state, attacker, d);
            true
        }
        (DIALGA, 1) => {
            if n_energy(state, attacker, SlotRef::Active) > 0 {
                while let Some(e) = get_slot_mut(state, attacker, SlotRef::Active)
                    .energies
                    .pop()
                {
                    state.players[attacker as usize].deck.push(e);
                }
                state
                    .rng
                    .shuffle(state.players[attacker as usize].deck.as_mut_slice());
                hit(state, attacker, 160);
            } else {
                hit(state, attacker, 80);
            }
            true
        }
        (TINKATON, 0) => {
            let n = n_energy(state, defender, SlotRef::Active);
            hit(state, attacker, 240u16.saturating_sub(60 * n));
            true
        }
        (GHOLDENGO, 0) => {
            let mut heads = 0u8;
            while heads < 20 && state.rng.flip_coin() {
                heads += 1;
            }
            if heads > 0 && !state.players[attacker as usize].deck.is_empty() {
                primitives::search_deck_to_hand(state, attacker, CardFilter::Any, heads, true);
            }
            true
        }
        (MEGA_LATIAS_EX, 0) => {
            hit(state, attacker, 40);
            if bench_n(state, attacker) > 0 {
                primitives::switch_self(state, attacker);
            }
            true
        }
        (MEGA_LATIAS_EX, 1) => {
            hit(state, attacker, 300);
            discard_all_attached(state, attacker, SlotRef::Active);
            true
        }
        (SPEAROW, 0) => {
            discard_tools_opp_active(state, attacker);
            hit(state, attacker, 10);
            true
        }
        (MEGA_KANGASKHAN_EX, 0) => {
            let mut heads = 0u16;
            while heads < 20 && state.rng.flip_coin() {
                heads += 1;
            }
            hit(state, attacker, 200 + 50 * heads);
            true
        }
        (DELIBIRD, 0) => {
            if !state.players[attacker as usize].deck.is_empty() {
                primitives::search_deck_to_hand(state, attacker, CardFilter::Any, 1, true);
            }
            true
        }
        (MILTANK, 0) => {
            let a = state.rng.flip_coin();
            let b = state.rng.flip_coin();
            if a && b {
                heal_most_damaged(state, attacker, u16::MAX);
            }
            true
        }
        (BUNEARY, 0) => {
            weaken_opp_active(state, attacker, 20, def_id);
            true
        }
        (LOPUNNY, 0) => {
            damage_first_bench(state, attacker, 50);
            true
        }
        (BEWEAR, 1) => {
            let a = state.rng.flip_coin();
            let b = state.rng.flip_coin();
            hit(state, attacker, if a && b { 200 } else { 100 });
            true
        }
        (GLOOM, 0) => {
            if !state.players[defender as usize].active.is_empty() {
                hit(state, attacker, 20);
            }
            damage_bench_all(state, attacker, 20);
            damage_all_own_bench(state, attacker, 20);
            true
        }
        (VILEPLUME, 0) => {
            hit(state, attacker, 30);
            status(state, defender, SC::ASLEEP);
            status(state, defender, SC::POISONED);
            true
        }
        (VILEPLUME, 1) => {
            hit(state, attacker, 60);
            true
        }
        (MEGA_HERACROSS_EX, 0) => {
            hit(state, attacker, 100);
            true
        }
        (GENESECT, 0) => {
            let n = n_energy_typed(state, attacker, SlotRef::Active, EnergyType::Grass);
            if n > 0 {
                primitives::snipe_any_target(state, attacker, 20 * n);
            }
            true
        }
        (LOKIX, 1) => {
            hit(state, attacker, 150);
            shuffle_self_into_deck(state, attacker, SlotRef::Active);
            true
        }
        (MEGA_CHARIZARD_X_EX, 0) => {
            let n = discard_basic_energy_typed_all(state, attacker, EnergyType::Fire);
            hit(state, attacker, 90 * n as u16);
            true
        }
        (MOLTRES, 0) => {
            let bonus = if opp_active_is_ex(state, attacker) { 90 } else { 0 };
            hit(state, attacker, 20 + bonus);
            true
        }
        (DARUMAKA, 0) => {
            let n = n_energy_typed(state, attacker, SlotRef::Active, EnergyType::Fire);
            hit(state, attacker, 10 + 20 * n);
            true
        }
        (DARMANITAN, 0) => {
            let n = n_energy_typed(state, attacker, SlotRef::Active, EnergyType::Fire);
            hit(state, attacker, 40 + 40 * n);
            true
        }
        (CHARCADET, 0) => {
            if !state.players[attacker as usize].deck.is_empty() {
                primitives::search_deck_to_hand(state, attacker, CardFilter::BasicEnergy, 2, true);
            }
            true
        }
        (CERULEDGE, 0) => {
            let fire_in_hand = state.players[attacker as usize]
                .hand
                .as_slice()
                .iter()
                .filter(|&&c| {
                    let d = card_def(state.cards[c as usize].def_id);
                    d.flags.contains(CardFlags::IS_BASIC_ENERGY) && d.energy_type == EnergyType::Fire
                })
                .count();
            if fire_in_hand >= 4 {
                discard_hand_basic_energy(state, attacker, Some(EnergyType::Fire), 4);
                hit(state, attacker, 220);
            }
            true
        }
        (MAMOSWINE, 0) => {
            let has = state.stadium.is_some();
            hit(state, attacker, 120 + if has { 120 } else { 0 });
            if has {
                discard_stadium(state);
            }
            true
        }
        (SUICUNE, 0) => {
            let bonus = if own_energy_total_typed(state, attacker, EnergyType::Water) >= 4 {
                90
            } else {
                0
            };
            hit(state, attacker, 30 + bonus);
            true
        }
        (PIPLUP, 0) => {
            if !state.players[attacker as usize].deck.is_empty() {
                primitives::search_deck_to_hand(state, attacker, CardFilter::Supporter, 1, true);
            }
            true
        }
        (PRINPLUP, 1) => {
            damage_first_bench(state, attacker, 70);
            true
        }
        (ROTOM_EX, 0) => {
            hit(state, attacker, 130);
            discard_all_attached(state, attacker, SlotRef::Active);
            true
        }
        (PAWMI, 0) => {
            weaken_opp_active(state, attacker, 30, def_id);
            true
        }
        (PAWMOT, 0) => {
            hit(state, attacker, 130);
            recoil(state, attacker, 60);
            status(state, defender, SC::PARALYZED);
            true
        }
        (MISMAGIUS_EX, 0) => {
            hit(state, attacker, 150);
            primitives::draw_up_to(state, attacker, 6);
            true
        }
        (GRANBULL, 1) => {
            let bonus = if state.players[defender as usize].active.damage > 0 {
                90
            } else {
                0
            };
            hit(state, attacker, 90 + bonus);
            true
        }
        (CRESSELIA, 0) => {
            attach_basic_from_deck(state, attacker, SlotRef::Active, Some(EnergyType::Psychic), 2);
            true
        }
        (MELOETTA, 0) => {
            heal_bench_typed(state, attacker, EnergyType::Psychic, 120);
            true
        }
        (MEGA_DIANCIE_EX, 0) => {
            let k = discard_attached_n(state, attacker, SlotRef::Active, 2);
            hit(state, attacker, 120 * k as u16);
            true
        }
        (MIMIKYU, 0) => {
            if state.players[attacker as usize].first_empty_bench().is_some()
                && !state.players[attacker as usize].deck.is_empty()
            {
                primitives::search_deck_to_bench(
                    state,
                    attacker,
                    CardFilter::BasicPokemon,
                    1,
                    true,
                );
            }
            true
        }
        (ALCREMIE, 0) => {
            let n = if state.players[attacker as usize].active.is_empty() {
                bench_n(state, attacker)
            } else {
                1 + bench_n(state, attacker)
            };
            hit(state, attacker, 20 * n);
            true
        }
        (ZACIAN, 0) => {
            let bonus = if state.players[defender as usize].prizes_left() <= 3 {
                90
            } else {
                0
            };
            hit(state, attacker, 50 + bonus);
            true
        }
        (BRAMBLIN, 0) => {
            primitives::place_damage_counters(state, attacker, defender, 1, false);
            true
        }
        (PALDEAN_TAUROS, 0) => {
            let mut n = 0u16;
            let mut s = 0usize;
            while s < MAX_SLOTS {
                let sref = SlotRef::from_index(s).unwrap();
                if let Some(top) = get_slot(state, attacker, sref).top_card() {
                    if card_def(state.cards[top as usize].def_id).name_id == TAUROS_NAME_ID
                        && get_slot(state, attacker, sref).damage > 0
                    {
                        n += 1;
                    }
                }
                s += 1;
            }
            hit(state, attacker, 40 * n);
            true
        }
        (GLISCOR, 0) => {
            hit(state, attacker, 50);
            status(state, defender, SC::POISONED);
            cannot_retreat_opp(state, attacker, def_id);
            true
        }
        (MEGA_GENGAR_EX, 0) => {
            hit(state, attacker, 230);
            move_energy_active_to_bench(state, attacker);
            true
        }
        (HONCHKROW, 1) => {
            let k = discard_attached_n(state, attacker, SlotRef::Active, 2);
            if k == 2 {
                primitives::snipe_any_target(state, attacker, 120);
            }
            true
        }
        (SABLEYE, 0) => {
            let mut stage2_dark = false;
            let mut b = 0u8;
            while b < MAX_BENCH as u8 {
                if let Some(top) = get_slot(state, attacker, SlotRef::Bench(b)).top_card() {
                    let d = card_def(state.cards[top as usize].def_id);
                    if d.stage == Stage::Stage2 && d.energy_type == EnergyType::Darkness {
                        stage2_dark = true;
                        break;
                    }
                }
                b += 1;
            }
            hit(state, attacker, 20 + if stage2_dark { 70 } else { 0 });
            true
        }
        (MEGA_SHARPEDO_EX, 1) => {
            let bonus = if state.players[attacker as usize].active.damage > 0 {
                150
            } else {
                0
            };
            hit(state, attacker, 120 + bonus);
            true
        }
        (KROOKODILE, 0) => {
            let bonus = if state.players[attacker as usize].last_ko_turn > 0
                && state.players[attacker as usize].last_ko_turn + 1 == state.turn
            {
                160
            } else {
                0
            };
            hit(state, attacker, 60 + bonus);
            true
        }
        (ETERNATUS, 0) => {
            hit(state, attacker, 50);
            discard_stadium(state);
            true
        }
        (ETERNATUS, 1) => {
            hit(state, attacker, 130);
            if !state.rng.flip_coin() {
                cannot_attack_self(state, attacker, def_id);
            }
            true
        }
        (BRONZOR, 0) => {
            if state.rng.flip_coin() {
                protect_self(state, attacker, def_id);
            }
            true
        }
        (BRONZONG, 1) => {
            hit(state, attacker, 40 * all_tools_count(state));
            true
        }
        (TOGEDEMARU, 0) => {
            if !state.players[attacker as usize].deck.is_empty() {
                primitives::search_deck_to_hand(state, attacker, CardFilter::AnyPokemon, 1, true);
            }
            true
        }
        (DURALUDON, 0) => {
            hit(state, attacker, 70);
            discard_opp_energy(state, attacker);
            true
        }
        (ARCHALUDON, 0) => {
            hit(state, attacker, 120);
            true
        }
        (WIGGLYTUFF, 0) => {
            let n = in_play_count_defs_owned(state, attacker, &ROUND_ATTACK_IDS);
            hit(state, attacker, 40 * n);
            true
        }
        (AIPOM, 0) => {
            hit(state, attacker, 20);
            shuffle_random_opp_hand_to_deck(state, attacker);
            true
        }
        (AMBIPOM, 1) => {
            let k = discard_attached_n(state, attacker, SlotRef::Active, 2);
            if k == 2 {
                primitives::snipe_any_target(state, attacker, 60);
                primitives::snipe_any_target(state, attacker, 60);
            }
            true
        }
        (SMEARGLE, 0) => {
            let mut heads = 0u8;
            for _ in 0..3 {
                if state.rng.flip_coin() {
                    heads += 1;
                }
            }
            if heads > 0 {
                if let Some(b) = first_bench_idx(state, attacker) {
                    attach_basic_from_discard(state, attacker, SlotRef::Bench(b), None, heads);
                }
            }
            true
        }
        (MEGA_LOPUNNY_EX, 0) => {
            let bonus = if retreated_or_switched_in(state, attacker) {
                170
            } else {
                0
            };
            hit(state, attacker, 60 + bonus);
            true
        }
        (MEGA_LOPUNNY_EX, 1) => {
            hit_no_shields(state, attacker, 160);
            true
        }
        (ERIKA_S_VILEPLUME_EX, 0) => {
            hit(state, attacker, 160);
            status(state, defender, SC::ASLEEP);
            status(state, defender, SC::POISONED);
            true
        }
        (ERIKA_S_VICTREEBEL, 0) => {
            let n = in_play_count_names(state, attacker, &ERIKAS_NAME_IDS);
            hit(state, attacker, 40 * n);
            true
        }
        (CHIKORITA, 0) => {
            weaken_opp_active(state, attacker, 20, def_id);
            true
        }
        (MEGA_MEGANIUM_EX, 0) => {
            let n = n_energy_typed(state, attacker, SlotRef::Active, EnergyType::Grass);
            hit(state, attacker, 70 + 50 * n);
            true
        }
        (BEAUTIFLY, 1) => {
            let n = hand_energy_n(state, defender);
            hit(state, attacker, 80 * n);
            true
        }
        (DUSTOX, 0) => {
            hit(state, attacker, 100);
            status(state, defender, SC::ASLEEP);
            status(state, defender, SC::POISONED);
            true
        }
        (MEGA_CHARIZARD_Y_EX, 0) => {
            if n_energy(state, attacker, SlotRef::Active) >= 3 {
                discard_attached_n(state, attacker, SlotRef::Active, 3);
                primitives::snipe_any_target(state, attacker, 280);
            }
            true
        }
        (ENTEI, 0) => {
            let bonus = if own_energy_total_typed(state, attacker, EnergyType::Fire) >= 4 {
                90
            } else {
                0
            };
            hit(state, attacker, 30 + bonus);
            true
        }
        (CAMERUPT, 0) => {
            if state.players[defender as usize].active.conditions.has(SC::BURNED) {
                hit(state, attacker, 110);
            }
            true
        }
        (GOLDUCK, 0) => {
            let n = n_energy_typed(state, attacker, SlotRef::Active, EnergyType::Water);
            hit(state, attacker, 60 + 20 * n);
            true
        }
        (CROCONAW, 0) => {
            hit(state, attacker, 50);
            if state.rng.flip_coin() {
                discard_opp_energy(state, attacker);
            }
            true
        }
        (MEGA_FERALIGATR_EX, 0) => {
            let bonus = if state.players[defender as usize].active.damage > 0 {
                200
            } else {
                0
            };
            hit(state, attacker, 200 + bonus);
            true
        }
        (MEGA_FROSLASS_EX, 0) => {
            hit(state, attacker, 50 * hand_len(state, defender));
            true
        }
        (REGICE_EX, 0) => {
            attach_basic_from_discard(state, attacker, SlotRef::Active, Some(EnergyType::Water), 2);
            true
        }
        (REGICE_EX, 1) => {
            discard_attached_n(state, attacker, SlotRef::Active, 2);
            hit(state, attacker, 140);
            status(state, defender, SC::PARALYZED);
            true
        }
        (N_S_VANILLITE, 0) => {
            if state.players[attacker as usize].first_empty_bench().is_some()
                && !state.players[attacker as usize].deck.is_empty()
            {
                primitives::search_deck_to_bench(
                    state,
                    attacker,
                    CardFilter::BasicPokemon,
                    2,
                    true,
                );
            }
            true
        }
        (N_S_VANILLISH, 1) => {
            hit(state, attacker, 60);
            cannot_attack_opp(state, attacker, def_id);
            true
        }
        (N_S_VANILLUXE, 0) => {
            add_damage(
                state,
                defender,
                SlotRef::Active,
                get_slot(state, defender, SlotRef::Active).damage,
            );
            let mut b = 0u8;
            while b < MAX_BENCH as u8 {
                let d = get_slot(state, defender, SlotRef::Bench(b)).damage;
                add_damage(state, defender, SlotRef::Bench(b), d);
                b += 1;
            }
            true
        }
        (N_S_VANILLUXE, 1) => {
            hit(state, attacker, 120);
            damage_bench_all(state, attacker, 10);
            true
        }
        (FROSMOTH_1, 0) => {
            hit(state, attacker, 90);
            move_energy_typed_active_to_bench(state, attacker, EnergyType::Water);
            true
        }
        (RAICHU, 1) => {
            hit(state, attacker, 150);
            discard_typed_energy_n(state, attacker, SlotRef::Active, EnergyType::Lightning, 1);
            true
        }
        (VOLTORB_EX, 0) => {
            let mut heads = 0u16;
            while heads < 20 && state.rng.flip_coin() {
                heads += 1;
            }
            hit(state, attacker, 100 + 100 * heads);
            true
        }
        (MEGA_EELEKTROSS_EX, 0) => {
            primitives::snipe_any_target(state, attacker, 60);
            primitives::snipe_any_target(state, attacker, 60);
            true
        }
        (MEGA_EELEKTROSS_EX, 1) => {
            hit(state, attacker, 190);
            if n_energy_typed(state, attacker, SlotRef::Active, EnergyType::Lightning) >= 2 {
                discard_typed_energy_n(state, attacker, SlotRef::Active, EnergyType::Lightning, 2);
                status(state, defender, SC::PARALYZED);
            }
            true
        }
        (STUNFISK, 0) => {
            hit(state, attacker, 30);
            cannot_retreat_opp(state, attacker, def_id);
            bonus_next_turn(state, attacker, 100, def_id);
            true
        }
        (HELIOLISK, 0) => {
            let flips = n_energy(state, attacker, SlotRef::Active);
            let mut heads = 0u16;
            let mut i = 0u16;
            while i < flips {
                if state.rng.flip_coin() {
                    heads += 1;
                }
                i += 1;
            }
            hit(state, attacker, 70 * heads);
            true
        }
        (TAPU_KOKO, 0) => {
            if state.players[attacker as usize].hand.is_empty() {
                primitives::draw_cards(state, attacker, 5);
            } else {
                primitives::discard_hand_and_draw(state, attacker, 5);
            }
            true
        }
        (MIRAIDON_EX, 1) => {
            let bonus = if opp_active_is_ex(state, attacker) { 120 } else { 0 };
            hit(state, attacker, 120 + bonus);
            true
        }
        (TEAM_ROCKET_S_EXEGGUTOR, 0) => {
            let mut heads = 0u8;
            for _ in 0..3 {
                if state.rng.flip_coin() {
                    heads += 1;
                }
            }
            if heads == 3 {
                ko_opp_lowest_remaining(state, attacker);
            }
            true
        }
        (MARILL, 0) => {
            if state.rng.flip_coin() {
                protect_self(state, attacker, def_id);
            }
            true
        }
        (AZUMARILL_EX, 0) => {
            let n = n_energy_typed(state, attacker, SlotRef::Active, EnergyType::Psychic);
            hit(state, attacker, 60 + 40 * n);
            true
        }
        (MISDREAVUS, 0) => {
            evolve_from_deck(state, attacker, SlotRef::Active);
            true
        }
        (MISMAGIUS, 0) => {
            hit(state, attacker, 60);
            let conditioned = !state.players[defender as usize].active.is_empty()
                && !state.players[defender as usize].active.conditions.is_empty();
            if conditioned {
                if let Some(b) = first_bench_idx(state, defender) {
                    counters_bench_slot(state, attacker, b, 6);
                }
            }
            true
        }
        (ROTOM, 0) => {
            let space = state.players[attacker as usize]
                .bench_limit
                .saturating_sub(bench_n(state, attacker) as u8);
            bench_from_deck_by_names(state, attacker, &ROTOM_NAME_IDS, space);
            true
        }
        (ROTOM, 1) => {
            hit(state, attacker, 30 * own_tools_count(state, attacker));
            true
        }
        (HOP_S_PHANTUMP, 0) => {
            hit(state, attacker, 10);
            if state.rng.flip_coin() {
                protect_self(state, attacker, def_id);
            }
            true
        }
        (HOP_S_TREVENANT, 0) => {
            let bonus = if state.players[attacker as usize].last_ko_turn > 0
                && state.players[attacker as usize].last_ko_turn + 1 == state.turn
                && in_play_count_names(state, attacker, &HOPS_NAME_IDS) > 0
            {
                100
            } else {
                0
            };
            hit(state, attacker, 30 + bonus);
            true
        }
        (SPECTRIER, 1) => {
            discard_all_attached(state, attacker, SlotRef::Active);
            primitives::place_damage_counters(state, attacker, defender, 12, false);
            true
        }
        (TEAM_ROCKET_S_DIGLETT, 0) => {
            let mut heads = 0u8;
            while heads < 20 && state.rng.flip_coin() {
                heads += 1;
            }
            mill(state, defender, heads);
            true
        }
        (HITMONTOP, 0) => {
            primitives::shuffle_hand_and_draw(state, attacker, 6);
            true
        }
        (MEDICHAM, 0) => {
            if hand_len(state, attacker) == 7 {
                hit(state, attacker, 150);
            }
            true
        }
        (STUNFISK_EX, 1) => {
            let bonus = if state.players[attacker as usize].active.damage > 0 {
                100
            } else {
                0
            };
            hit(state, attacker, 100 + bonus);
            true
        }
        (MEGA_HAWLUCHA_EX, 0) => {
            let has = state.stadium.is_some();
            hit(state, attacker, 120 + if has { 140 } else { 0 });
            if has {
                discard_stadium(state);
            }
            true
        }
        (CARBINK, 0) => {
            let bonus = if state.players[defender as usize].prizes_left() <= 2 {
                100
            } else {
                0
            };
            hit(state, attacker, 70 + bonus);
            true
        }
        (COALOSSAL, 0) => {
            if discard_n_basic_energy_typed(state, attacker, EnergyType::Fighting) >= 10 {
                primitives::snipe_any_target(state, attacker, 140);
            }
            true
        }
        (KORAIDON_EX, 0) => {
            let bonus = if state.players[attacker as usize].last_ko_turn > 0
                && state.players[attacker as usize].last_ko_turn + 1 == state.turn
            {
                120
            } else {
                0
            };
            hit(state, attacker, 50 + bonus);
            true
        }
        (OKIDOGI, 1) => {
            hit(state, attacker, 80);
            true
        }
        (TEAM_ROCKET_S_HONCHKROW, 0) => {
            let mut n = 0u8;
            loop {
                let mut idx = None;
                for (i, &c) in state.players[attacker as usize].hand.as_slice().iter().enumerate()
                {
                    if TEAM_ROCKET_SUPPORTER_NAME_IDS
                        .contains(&card_def(state.cards[c as usize].def_id).name_id)
                    {
                        idx = Some(i);
                        break;
                    }
                }
                let Some(i) = idx else { break };
                let c = state.players[attacker as usize].hand.remove_at(i).unwrap();
                state.players[attacker as usize].discard.push(c);
                n += 1;
            }
            hit(state, attacker, 60 * n as u16);
            true
        }
        (SCRAGGY, 0) => {
            hit(state, attacker, 20);
            discard_random_opp(state, attacker);
            true
        }
        (MEGA_SCRAFTY_EX, 0) => {
            hit(state, attacker, 160);
            discard_random_opp(state, attacker);
            mill(state, defender, 1);
            true
        }
        (MANDIBUZZ_EX, 0) => {
            primitives::snipe_any_target(state, attacker, 50);
            true
        }
        (MANDIBUZZ_EX, 1) => {
            hit(state, attacker, 160);
            discard_random_opp(state, attacker);
            true
        }
        (PANGORO, 1) => {
            let mut bonus = 0u16;
            let mut b = 0u8;
            while b < MAX_BENCH as u8 {
                let sref = SlotRef::Bench(b);
                if let Some(top) = get_slot(state, attacker, sref).top_card() {
                    if card_def(state.cards[top as usize].def_id).name_id == PANCHAM_NAME_ID
                        && get_slot(state, attacker, sref).damage > 0
                    {
                        bonus = 120;
                        break;
                    }
                }
                b += 1;
            }
            hit(state, attacker, 80 + bonus);
            true
        }
        (PECHARUNT, 0) => {
            hit(state, attacker, 20);
            bonus_next_turn(state, attacker, 50, def_id);
            true
        }
        (REGISTEEL_EX, 0) => {
            attach_basic_from_discard(state, attacker, SlotRef::Active, Some(EnergyType::Metal), 2);
            true
        }
        (PAWNIARD, 0) => {
            hit(state, attacker, 10);
            if opponent_has_bench(state, attacker) {
                state.pending.push(PendingStep::GustSwitch {
                    chooser: defender,
                    target_player: defender,
                });
            }
            true
        }
        (TOGEDEMARU_EX, 1) => {
            hit(state, attacker, 80);
            true
        }
        (RAYQUAZA, 0) => {
            let bonus = if retreated_or_switched_in(state, attacker) {
                90
            } else {
                0
            };
            hit(state, attacker, 20 + bonus);
            true
        }
        (N_S_ZEKROM, 0) => {
            hit_no_shields(state, attacker, 70);
            true
        }
        (NOIBAT, 0) => {
            if !state.players[attacker as usize].deck.is_empty() {
                primitives::search_deck_to_hand(state, attacker, CardFilter::Tool, 1, true);
            }
            true
        }
        (NOIVERN, 0) => {
            hit(state, attacker, 40);
            if state.rng.flip_coin() {
                protect_self(state, attacker, def_id);
            }
            true
        }
        (NOIVERN, 1) => {
            let has_tool = !get_slot(state, attacker, SlotRef::Active).tools.is_empty();
            hit(state, attacker, 70 + if has_tool { 70 } else { 0 });
            true
        }
        (TEAM_ROCKET_S_KANGASKHAN_EX, 1) => {
            let bonus = if state.players[attacker as usize].supporter_played_turn == state.turn {
                100
            } else {
                0
            };
            hit(state, attacker, 120 + bonus);
            true
        }
        (LARRY_S_DUDUNSPARCE_EX, 0) => {
            let flips = n_energy(state, attacker, SlotRef::Active);
            let mut heads = 0u16;
            let mut i = 0u16;
            while i < flips {
                if state.rng.flip_coin() {
                    heads += 1;
                }
                i += 1;
            }
            hit(state, attacker, 80 * heads);
            true
        }
        (DELCATTY, 1) => {
            hit(state, attacker, 40 * opp_energy_total(state, attacker));
            true
        }
        (LARRY_S_STARLY, 0) => {
            if !state.players[attacker as usize].deck.is_empty() {
                primitives::search_deck_to_hand(state, attacker, CardFilter::BasicEnergy, 2, true);
            }
            true
        }
        (LARRY_S_STARAPTOR, 0) => {
            let cond = state.players[attacker as usize].active.conditions;
            let bonus = if cond.has(SC::BURNED) || cond.has(SC::POISONED) {
                100
            } else {
                0
            };
            hit(state, attacker, 60 + bonus);
            true
        }
        (LARRY_S_STARAPTOR, 1) => {
            hit(state, attacker, 150);
            discard_attached_n(state, attacker, SlotRef::Active, 2);
            damage_first_bench(state, attacker, 50);
            true
        }
        (MEGA_AUDINO_EX, 0) => {
            let mut heads = 0u8;
            for _ in 0..3 {
                if state.rng.flip_coin() {
                    heads += 1;
                }
            }
            if heads > 0 {
                attach_basic_from_deck(
                    state,
                    attacker,
                    SlotRef::Active,
                    None,
                    2 * heads,
                );
            }
            true
        }
        (MEGA_AUDINO_EX, 1) => {
            let n = n_energy(state, defender, SlotRef::Active);
            hit(state, attacker, 20 + 80 * n);
            true
        }
        (LARRY_S_RUFFLET, 0) => {
            let bonus = if state.players[defender as usize].active.damage > 0 {
                80
            } else {
                0
            };
            hit(state, attacker, 20 + bonus);
            true
        }
        (LARRY_S_KOMALA, 0) => {
            self_status(state, attacker, SC::ASLEEP);
            primitives::draw_cards(state, attacker, 2);
            true
        }
        (ARIADOS, 0) => {
            hit(state, attacker, 50);
            status(state, defender, SC::POISONED);
            cannot_retreat_opp(state, attacker, def_id);
            true
        }
        (SHAYMIN, 0) => {
            if let Some(b) = first_bench_typed(state, attacker, EnergyType::Grass) {
                attach_basic_from_deck(state, attacker, SlotRef::Bench(b), None, 1);
            }
            true
        }
        (SERPERIOR, 0) => {
            let n = if state.players[attacker as usize].active.is_empty() {
                bench_n(state, attacker)
            } else {
                1 + bench_n(state, attacker)
            };
            hit(state, attacker, 20 * n);
            true
        }
        (SERPERIOR, 1) => {
            let bonus = if discard_count_names(state, attacker, &[ROSAS_ENCOURAGEMENT_NAME_ID]) > 0 {
                150
            } else {
                0
            };
            hit(state, attacker, 100 + bonus);
            true
        }
        (SPEWPA, 0) => {
            if state.rng.flip_coin() {
                protect_self(state, attacker, def_id);
            }
            true
        }
        (VIVILLON, 0) => {
            let bonus = if state.stadium.is_some() { 60 } else { 0 };
            hit(state, attacker, 60 + bonus);
            true
        }
        (ROWLET, 0) => {
            if !state.players[attacker as usize].deck.is_empty() {
                primitives::search_deck_to_hand(state, attacker, CardFilter::AnyPokemon, 1, true);
            }
            true
        }
        (DARTRIX, 1) => {
            discard_all_attached(state, attacker, SlotRef::Active);
            primitives::snipe_any_target(state, attacker, 90);
            true
        }
        (DECIDUEYE_EX, 0) => {
            hit(state, attacker, 240);
            discard_opp_energy(state, attacker);
            true
        }
        (SALAZZLE_EX, 0) => {
            if !state.players[attacker as usize].deck.is_empty() {
                primitives::search_deck_to_hand(state, attacker, CardFilter::Any, 2, true);
            }
            true
        }
        (SALAZZLE_EX, 1) => {
            hit(state, attacker, 100);
            status(state, defender, SC::BURNED);
            status(state, defender, SC::POISONED);
            if bench_n(state, attacker) > 0 {
                primitives::switch_self(state, attacker);
            }
            true
        }
        (MEGA_STARMIE_EX, 1) => {
            hit_ignore_wr(state, attacker, 210);
            true
        }
        (LAPRAS_EX, 0) => {
            let n = n_energy_typed(state, attacker, SlotRef::Active, EnergyType::Water);
            hit(state, attacker, 30 * n);
            if bench_n(state, attacker) > 0 {
                primitives::switch_self(state, attacker);
            }
            true
        }
        (AURORUS, 0) => {
            hit(state, attacker, 150);
            cannot_attack_opp(state, attacker, def_id);
            true
        }
        (VOLCANION_1, 1) => {
            let flips = n_energy_typed(state, attacker, SlotRef::Active, EnergyType::Water);
            let mut heads = 0u16;
            let mut i = 0u16;
            while i < flips {
                if state.rng.flip_coin() {
                    heads += 1;
                }
                i += 1;
            }
            hit(state, attacker, 90 * heads);
            true
        }
        (LUXRAY, 0) => {
            hit(state, attacker, 70 * prizes_taken(state, attacker));
            true
        }
        (DEDENNE, 0) => {
            let mut n = opp_energy_total(state, attacker);
            if n > 8 {
                n = 8;
            }
            if n > 0 {
                attach_basic_from_discard(
                    state,
                    attacker,
                    SlotRef::Active,
                    Some(EnergyType::Lightning),
                    n as u8,
                );
            }
            true
        }
        (CLEFAIRY, 0) => {
            if opponent_has_bench(state, attacker) {
                primitives::gust_switch_opponent(state, attacker);
            }
            true
        }
        (MEGA_CLEFABLE_EX, 0) => {
            let k = discard_hand_energy(state, attacker, 4);
            hit(state, attacker, 120 + 40 * k as u16);
            true
        }
        (MAWILE_1, 0) => {
            let k = discard_hand_energy(state, attacker, 2);
            hit(state, attacker, 60 * k as u16);
            true
        }
        (MEOWSTIC, 1) => {
            let n = n_energy(state, defender, SlotRef::Active);
            hit(state, attacker, 30 + 30 * n);
            true
        }
        (SPRITZEE, 0) => {
            heal_most_damaged(state, attacker, 30);
            true
        }
        (HIPPOPOTAS, 0) => {
            hit(state, attacker, 10);
            true
        }
        (HIPPOWDON, 0) => {
            hit(state, attacker, 80);
            if state.players[attacker as usize].supporter_played_turn == state.turn
                && discard_count_names(state, attacker, &[TARRAGON_NAME_ID]) > 0
            {
                mill(state, defender, 3);
            }
            true
        }
        (LANDORUS, 0) => {
            hit_ignore_res(state, attacker, 50);
            true
        }
        (LANDORUS, 1) => {
            hit(state, attacker, 120);
            energy_to_hand_self(state, attacker);
            true
        }
        (TYRANTRUM, 0) => {
            hit(state, attacker, 160);
            let mut heads = 0u8;
            while heads < 20 && state.rng.flip_coin() {
                heads += 1;
            }
            mill(state, defender, heads);
            true
        }
        (HAWLUCHA, 0) => {
            let bonus = if own_bench_has_damage(state, attacker) {
                60
            } else {
                0
            };
            hit(state, attacker, 30 + bonus);
            true
        }
        (MEGA_ZYGARDE_EX, 1) => {
            let mut s = 0usize;
            while s < MAX_SLOTS {
                let sref = SlotRef::from_index(s).unwrap();
                if !get_slot(state, defender, sref).is_empty() && state.rng.flip_coin() {
                    if s == 0 {
                        hit(state, attacker, 150);
                    } else {
                        damage_bench_slot(state, attacker, (s - 1) as u8, 150);
                    }
                }
                s += 1;
            }
            true
        }
        (HAUNTER, 0) => {
            add_damage(state, defender, SlotRef::Active, 30);
            true
        }
        (DRAPION, 1) => {
            hit(state, attacker, 100);
            recoil(state, attacker, 70);
            status(state, defender, SC::PARALYZED);
            status(state, defender, SC::POISONED);
            true
        }
        (YVELTAL_EX, 0) => {
            ko_opp_le_remaining(state, attacker, 50);
            true
        }
        (CHIEN_PAO, 0) => {
            hit(state, attacker, 20);
            if bench_n(state, attacker) > 0 {
                primitives::switch_self(state, attacker);
            }
            true
        }
        (CHIEN_PAO, 1) => {
            let bonus = if opp_active_is_ex(state, attacker) { 80 } else { 0 };
            hit(state, attacker, 80 + bonus);
            true
        }
        (MEGA_SKARMORY_EX, 0) => {
            while let Some(e) = get_slot_mut(state, attacker, SlotRef::Active)
                .energies
                .pop()
            {
                state.players[attacker as usize].deck.push(e);
            }
            state
                .rng
                .shuffle(state.players[attacker as usize].deck.as_mut_slice());
            primitives::snipe_any_target(state, attacker, 220);
            true
        }
        (DOUBLADE, 0) => {
            let n = hand_count_names(state, attacker, &HONEDGE_LINE_NAME_IDS);
            hit(state, attacker, 60 * n);
            true
        }
        (KLEFKI, 0) => {
            hit(state, attacker, 30);
            if let Some(top) = get_slot(state, defender, SlotRef::Active).top_card() {
                let source = state.cards[top as usize].def_id;
                state.pending.push(PendingStep::ChooseAttackLock {
                    player: attacker,
                    source_def: source,
                });
            }
            true
        }
        (RATICATE, 0) => {
            discard_tools_opp_active(state, attacker);
            hit(state, attacker, 20);
            true
        }
        (RATICATE, 1) => {
            let mut counters = 0u16;
            let mut b = 0u8;
            while b < MAX_BENCH as u8 {
                let sref = SlotRef::Bench(b);
                if let Some(top) = get_slot(state, attacker, sref).top_card() {
                    if card_def(state.cards[top as usize].def_id).name_id == RATTATA_NAME_ID {
                        counters += get_slot(state, attacker, sref).damage / 10;
                    }
                }
                b += 1;
            }
            hit(state, attacker, 40 * counters);
            true
        }
        (MEOWTH_EX, 0) => {
            hit(state, attacker, 60);
            return_self_to_hand(state, attacker, SlotRef::Active);
            true
        }
        (SNORLAX, 0) => {
            let mut heads = 0u8;
            while heads < 20 && state.rng.flip_coin() {
                heads += 1;
            }
            if heads > 0 {
                attach_basic_from_deck(state, attacker, SlotRef::Active, None, heads);
            }
            true
        }
        (SNORLAX, 1) => {
            hit(state, attacker, 160);
            self_status(state, attacker, SC::ASLEEP);
            true
        }
        (DIGGERSBY, 0) => {
            hit(state, attacker, 140);
            damage_all_own_bench(state, attacker, 30);
            true
        }
        (FLETCHLING, 0) => {
            hand_from_deck_resist_fighting(state, attacker, 2);
            true
        }
        (FURFROU, 0) => {
            discard_random_opp_until(state, attacker, 5);
            true
        }
        (BEEDRILL_EX, 0) => {
            let n = in_play_count_names(state, attacker, &BEEDRILL_NAME_IDS);
            hit(state, attacker, 110 * n);
            true
        }
        (CARNIVINE, 0) => {
            let bonus = if card_def(active_id(state, defender)).retreat_cost == 0 {
                80
            } else {
                0
            };
            hit(state, attacker, 80 + bonus);
            true
        }
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// Passive stat queries
// ---------------------------------------------------------------------------

/// Count `p`'s in-play Pokémon whose functional card id is in `ids`.
fn in_play_count_defs_owned(state: &GameState, p: PlayerId, ids: &[CardDefId]) -> u16 {
    let mut n = 0u16;
    let mut s = 0usize;
    while s < MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        if let Some(top) = get_slot(state, p, sref).top_card() {
            if ids.contains(&state.cards[top as usize].def_id) {
                n += 1;
            }
        }
        s += 1;
    }
    n
}

#[inline]
fn retreated_or_switched_in(state: &GameState, p: PlayerId) -> bool {
    state.players[p as usize].retreated_turn == state.turn
}

/// Tyrantrum: +150 HP while any Special Energy is attached.
pub fn query_max_hp(state: &GameState, owner: PlayerId, slot: SlotRef, hp: u16) -> u16 {
    let mut hp = hp;
    if let Some(top) = get_slot(state, owner, slot).top_card() {
        if state.cards[top as usize].def_id == TYRANTRUM && n_special_energy(state, owner, slot) > 0
        {
            hp = hp.saturating_add(150);
        }
    }
    hp
}

/// Charmander (PFL): Agile — no Energy means no Retreat Cost.
pub fn query_retreat_cost(state: &GameState, player: PlayerId, cost: u8) -> u8 {
    if let Some(top) = state.players[player as usize].active.top_card() {
        if state.cards[top as usize].def_id == CHARMANDER
            && state.players[player as usize].active.energies.is_empty()
        {
            return 0;
        }
    }
    cost
}

/// Outgoing damage modifiers:
/// * Pyroar (MEG) Intimidating Fang — opponent's Active attacks do 30 less while Pyroar is Active;
/// * Garganacl Powerful a-Salt — your {F} Active attacks do 30 more while Garganacl is in play;
/// * Seviper Excited Power — +120 while a {D} Mega Evolution Pokémon ex is in play;
/// * Kingambit Supreme Overlord — +30 per Prize card the opponent has taken.
pub fn query_outgoing_damage_bonus(state: &GameState, attacker: PlayerId, bonus: i16) -> i16 {
    let mut bonus = bonus;
    let opp = opponent(attacker);
    if let Some(top) = state.players[opp as usize].active.top_card() {
        if state.cards[top as usize].def_id == PYROAR {
            bonus = bonus.saturating_sub(30);
        }
    }
    if in_play_count_defs_owned(state, attacker, &[GARGANACL]) > 0
        && active_type(state, attacker) == EnergyType::Fighting
    {
        bonus = bonus.saturating_add(30);
    }
    if let Some(top) = state.players[attacker as usize].active.top_card() {
        if state.cards[top as usize].def_id == SEVIPER
            && in_play_mega_ex_of_type(state, attacker, EnergyType::Darkness)
        {
            bonus = bonus.saturating_add(120);
        }
    }
    if let Some(top) = state.players[attacker as usize].active.top_card() {
        if state.cards[top as usize].def_id == KINGAMBIT {
            let taken = prizes_taken(state, opp) as i16;
            bonus = bonus.saturating_add(30 * taken);
        }
    }
    bonus
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::standard::init_standard;
    use ct_core::action::Action;
    use ct_core::cards::{
        CARD_FIRE_ENERGY, CARD_GRASS_ENERGY, CARD_PSYCHIC_ENERGY, CARD_WATER_ENERGY,
    };
    use ct_core::invariants::check_invariants;
    use ct_core::rng::Rng;
    use ct_core::state::GamePhase;
    use crate::generated_cards::{
        CARD_DARKNESS_ENERGY, CARD_FIGHTING_ENERGY, CARD_LIGHTNING_ENERGY, CARD_METAL_ENERGY,
    };

    const DECK_BASICS: [CardDefId; 12] = [
        EXEGGCUTE,
        SHUCKLE,
        TYROGUE,
        SPEAROW,
        MILTANK,
        BUNEARY,
        SOLROCK,
        SNOM,
        MARILL,
        CLEFAIRY,
        SHAYMIN,
        KLEFKI,
    ];

    fn shard_deck() -> [CardDefId; 60] {
        let mut d = [CARD_PSYCHIC_ENERGY; 60];
        for (i, &id) in DECK_BASICS.iter().enumerate() {
            for k in 0..4 {
                d[i * 4 + k] = id;
            }
        }
        // Twelve mixed Basic Energies for deck-search scripts.
        let energies: [CardDefId; 6] = [
            CARD_GRASS_ENERGY,
            CARD_FIRE_ENERGY,
            CARD_WATER_ENERGY,
            CARD_PSYCHIC_ENERGY,
            CARD_LIGHTNING_ENERGY,
            CARD_FIGHTING_ENERGY,
        ];
        // `energy_def_for` fills the remaining Basic Energy types at test time.
        for (i, &e) in energies.iter().enumerate() {
            d[48 + i] = e;
            d[54 + i] = e;
        }
        d[48] = CARD_DARKNESS_ENERGY;
        d[49] = CARD_METAL_ENERGY;
        d[50] = CARD_GRASS_ENERGY;
        d[54] = CARD_DARKNESS_ENERGY;
        d[55] = CARD_METAL_ENERGY;
        d[56] = CARD_GRASS_ENERGY;
        d
    }

    fn finish_setup(g: &mut GameState) {
        let mut guard = 0;
        while g.phase == GamePhase::Setup && guard < 200 {
            guard += 1;
            let mask = g.legal_mask();
            if mask[Action::EndOrDone.encode()] {
                g.step(Action::EndOrDone).unwrap();
            } else {
                let idx = mask.iter().position(|&b| b).expect("setup deadlock");
                g.step_index(idx).unwrap();
            }
        }
        assert_eq!(g.phase, GamePhase::PlayerTurn);
    }

    fn started_game(seed: u64) -> GameState {
        let mut g = GameState::new(shard_deck(), shard_deck(), seed);
        finish_setup(&mut g);
        g
    }

    fn drive(g: &mut GameState) {
        for _ in 0..600 {
            if g.is_over() || g.pending.is_empty() {
                return;
            }
            let mask = g.legal_mask();
            let Some(idx) = mask.iter().position(|&b| b) else {
                return;
            };
            if g.step_index(idx).is_err() {
                return;
            }
        }
        panic!("pending steps never drained");
    }

    fn ensure_bench(g: &mut GameState, p: PlayerId) -> bool {
        if g.players[p as usize].bench_count() > 0 {
            return true;
        }
        let Some(b) = g.players[p as usize].first_empty_bench() else {
            return false;
        };
        let Some(card) = g.players[p as usize].deck.pop() else {
            return false;
        };
        g.cards[card as usize].def_id = SHUCKLE;
        let slot = &mut g.players[p as usize].bench[b];
        slot.pokemon_stack.push(card);
        slot.played_turn = g.turn;
        true
    }

    fn first_bench(state: &GameState, p: PlayerId) -> Option<u8> {
        let mut b = 0u8;
        while b < MAX_BENCH as u8 {
            if !get_slot(state, p, SlotRef::Bench(b)).is_empty() {
                return Some(b);
            }
            b += 1;
        }
        None
    }

    fn attach_energy(g: &mut GameState, p: PlayerId, slot: SlotRef, n: u8) {
        let mut k = 0u8;
        while k < n {
            let Some(card) = g.players[p as usize].deck.pop() else {
                return;
            };
            g.cards[card as usize].def_id = CARD_PSYCHIC_ENERGY;
            get_slot_mut(g, p, slot).energies.push(card);
            k += 1;
        }
    }

    fn energy_def_for(t: EnergyType) -> Option<CardDefId> {
        let mut d = 0u16;
        while d < 32 {
            let def = card_def(d);
            if def.kind == CardKind::Energy
                && def.flags.contains(CardFlags::IS_BASIC_ENERGY)
                && def.energy_type == t
            {
                return Some(d);
            }
            d += 1;
        }
        None
    }

    fn attach_all_types(g: &mut GameState, p: PlayerId, slot: SlotRef, n: u8) -> u8 {
        let mut total = 0u8;
        for t in [
            EnergyType::Grass,
            EnergyType::Fire,
            EnergyType::Water,
            EnergyType::Lightning,
            EnergyType::Psychic,
            EnergyType::Fighting,
            EnergyType::Darkness,
            EnergyType::Metal,
            EnergyType::Colorless,
        ] {
            let Some(def) = energy_def_for(t) else { continue };
            let mut k = 0u8;
            while k < n {
                let Some(card) = g.players[p as usize].deck.pop() else {
                    return total;
                };
                g.cards[card as usize].def_id = def;
                get_slot_mut(g, p, slot).energies.push(card);
                total += 1;
                k += 1;
            }
        }
        total
    }

    fn stock_hand_energy(g: &mut GameState, p: PlayerId, n: u8) {
        for t in [
            EnergyType::Grass,
            EnergyType::Fire,
            EnergyType::Water,
            EnergyType::Lightning,
            EnergyType::Psychic,
            EnergyType::Fighting,
            EnergyType::Darkness,
            EnergyType::Metal,
            EnergyType::Colorless,
        ] {
            let Some(def) = energy_def_for(t) else { continue };
            let mut k = 0u8;
            while k < n {
                let Some(card) = g.players[p as usize].deck.pop() else {
                    return;
                };
                g.cards[card as usize].def_id = def;
                let _ = g.players[p as usize].hand.push(card);
                k += 1;
            }
        }
    }

    fn stock_discard_energy(g: &mut GameState, p: PlayerId, n: u8) {
        for t in [
            EnergyType::Grass,
            EnergyType::Fire,
            EnergyType::Water,
            EnergyType::Lightning,
            EnergyType::Psychic,
            EnergyType::Fighting,
            EnergyType::Darkness,
            EnergyType::Metal,
            EnergyType::Colorless,
        ] {
            let Some(def) = energy_def_for(t) else { continue };
            let mut k = 0u8;
            while k < n {
                let Some(card) = g.players[p as usize].deck.pop() else {
                    return;
                };
                g.cards[card as usize].def_id = def;
                g.players[p as usize].discard.push(card);
                k += 1;
            }
        }
    }

    #[test]
    fn every_attack_script_executes_cleanly() {
        init_standard();
        let mut arms = 0usize;
        let mut skipped = 0usize;
        for &(id, _) in SCRIPTS.iter() {
            let n_attacks = card_def(id).attacks.len();
            for idx in 0..n_attacks {
                arms += 1;
                let mut g = started_game((id as u64) * 17 + idx as u64 + 11);
                ensure_bench(&mut g, 1);
                ensure_bench(&mut g, 0);
                if g.turn < 2 {
                    g.step(Action::EndOrDone).unwrap();
                }
                let p = g.active_player;
                let opp = opponent(p);
                let inst = g.players[p as usize].active.top_card().unwrap();
                g.cards[inst as usize].def_id = id;
                attach_all_types(&mut g, p, SlotRef::Active, 4);
                if let Some(b) = first_bench(&g, opp) {
                    attach_energy(&mut g, opp, SlotRef::Bench(b), 2);
                }
                let action = Action::Attack(idx as u8);
                if !g.legal_mask()[action.encode()] {
                    skipped += 1;
                    continue;
                }
                g.step(action)
                    .unwrap_or_else(|e| panic!("attack {id}/{idx} failed to start: {e}"));
                drive(&mut g);
                check_invariants(&g).unwrap_or_else(|e| panic!("attack {id}/{idx}: {e}"));
            }
        }
        eprintln!("attack arms: {arms}, skipped(unpayable): {skipped}");
        assert!(arms >= 229, "expected at least the 229 manifest attack arms");
        assert!(skipped < 30, "too many unpayable attacks: {skipped}");
    }

    #[test]
    fn every_ability_script_executes_cleanly() {
        init_standard();
        let mut fired = 0usize;
        let mut fired_cards = [false; 250];
        let mut considered = 0usize;
        for (script_idx, &(id, flags)) in SCRIPTS.iter().enumerate() {
            if !flags.contains(CardFlags::HAS_ACTIVE_ABILITY) {
                continue;
            }
            considered += 1;
            for scenario in 0..4usize {
                let mut g = started_game(id as u64 * 31 + scenario as u64 + 201);
                ensure_bench(&mut g, 1);
                ensure_bench(&mut g, 0);
                let mut guard = 0u8;
                while g.active_player != 0 && guard < 4 {
                    guard += 1;
                    if g.legal_mask()[Action::EndOrDone.encode()] {
                        let _ = g.step(Action::EndOrDone);
                    } else {
                        break;
                    }
                }
                if g.active_player != 0 {
                    continue;
                }
                attach_energy(&mut g, 1, SlotRef::Active, 1);
                let (slot, anchor) = match scenario {
                    0 => (SlotRef::Active, None),
                    1 => match first_bench(&g, 0) {
                        Some(b) => (SlotRef::Bench(b), Some(MEGA_VENUSAUR_EX)),
                        None => continue,
                    },
                    2 => match first_bench(&g, 0) {
                        Some(b) => (SlotRef::Bench(b), Some(MEGA_CHARIZARD_X_EX)),
                        None => continue,
                    },
                    _ => match first_bench(&g, 0) {
                        Some(b) => (SlotRef::Bench(b), Some(LARRY_S_STARLY)),
                        None => continue,
                    },
                };
                if let Some(anchor_id) = anchor {
                    if let Some(top) = g.players[0usize].active.top_card() {
                        g.cards[top as usize].def_id = anchor_id;
                    }
                }
                let Some(inst) = get_slot(&g, 0, slot).top_card() else {
                    continue;
                };
                g.cards[inst as usize].def_id = id;
                attach_all_types(&mut g, 0, slot, 1);
                stock_hand_energy(&mut g, 0, 1);
                stock_discard_energy(&mut g, 0, 1);
                g.players[0usize].active.damage = 40;
                // Helper Pokémon (Solrock) on a Bench slot other than the ability target:
                // satisfies "Solrock in play", "Benched Pokémon" and "another Pokémon with Energy".
                let target_b = match slot {
                    SlotRef::Bench(b) => Some(b),
                    SlotRef::Active => None,
                };
                let mut hb = 0u8;
                while hb < MAX_BENCH as u8 {
                    if Some(hb) != target_b
                        && get_slot(&g, 0, SlotRef::Bench(hb)).is_empty()
                    {
                        if let Some(card) = g.players[0usize].deck.pop() {
                            g.cards[card as usize].def_id = SOLROCK;
                            let slot_mut = &mut g.players[0usize].bench[hb as usize];
                            slot_mut.pokemon_stack.push(card);
                            slot_mut.played_turn = g.turn;
                            attach_all_types(&mut g, 0, SlotRef::Bench(hb), 1);
                        }
                        break;
                    }
                    hb += 1;
                }
                let action = Action::UseAbility(slot.to_index() as u8);
                if !g.legal_mask()[action.encode()] {
                    continue;
                }
                g.step(action)
                    .unwrap_or_else(|e| panic!("ability {id} failed to start: {e}"));
                drive(&mut g);
                check_invariants(&g).unwrap_or_else(|e| panic!("ability {id}: {e}"));
                fired += 1;
                fired_cards[script_idx] = true;
            }
        }
        eprintln!("ability scripts fired: {fired} of {considered} cards");
        assert_eq!(considered, 24, "expected 24 activatable Abilities");
        let distinct = fired_cards.iter().filter(|&&b| b).count();
        assert_eq!(distinct, 24, "only {distinct} of 24 abilities exercised ({fired} uses)");
    }

    /// Evolve the Active Pokémon into `id` through the real engine path, so the
    /// evolution-triggered Ability runs inside a drained step (automatic steps resolved).
    fn trigger_evolution(g: &mut GameState, id: CardDefId) -> bool {
        // Evolutions are only legal from turn 3 in this engine.
        let mut guard = 0u8;
        while (g.turn <= 2 || g.active_player != 0) && guard < 8 {
            guard += 1;
            if g.legal_mask()[Action::EndOrDone.encode()] {
                let _ = g.step(Action::EndOrDone);
            } else {
                break;
            }
        }
        if g.turn <= 2 || g.active_player != 0 {
            return false;
        }
        let Some(pre_name) = card_def(id).evolves_from else {
            return false;
        };
        let mut pre_def = None;
        let mut d = 19u16;
        while d < NUM_STANDARD_CARDS as u16 {
            let def = card_def(d);
            if def.kind == CardKind::Pokemon && def.name_id == pre_name {
                pre_def = Some(d);
                break;
            }
            d += 1;
        }
        let Some(pre) = pre_def else { return false };
        let Some(inst) = g.players[0].active.top_card() else {
            return false;
        };
        g.cards[inst as usize].def_id = pre;
        g.players[0].active.played_turn = 0;
        let Some(card) = g.players[0].deck.pop() else {
            return false;
        };
        g.cards[card as usize].def_id = id;
        let _ = g.players[0].hand.push(card);
        let hand_idx = (g.players[0].hand.len() - 1) as u8;
        let action = Action::PlayHandOnSlot {
            hand_idx,
            slot_idx: 0,
        };
        if !g.legal_mask()[action.encode()] {
            return false;
        }
        if g.step(action).is_err() {
            return false;
        }
        true
    }

    #[test]
    fn evolve_and_bench_scripts_execute_cleanly() {
        init_standard();
        let mut evolve_cards = 0usize;
        for &(id, flags) in SCRIPTS.iter() {
            if !flags.contains(CardFlags::HAS_ON_EVOLVE_ABILITY) {
                continue;
            }
            let mut g = started_game(id as u64 + 401);
            ensure_bench(&mut g, 1);
            if !trigger_evolution(&mut g, id) {
                continue;
            }
            evolve_cards += 1;
            drive(&mut g);
            check_invariants(&g).unwrap_or_else(|e| panic!("on_evolve {id}: {e}"));
        }
        assert_eq!(evolve_cards, 9, "expected 9 evolution-triggered Abilities");

        for &(id, flags) in SCRIPTS.iter() {
            if !flags.contains(CardFlags::HAS_ON_BENCH_ABILITY) {
                continue;
            }
            let mut g = started_game(id as u64 + 501);
            ensure_bench(&mut g, 1);
            if let Some(b) = first_bench(&g, 0) {
                let inst = get_slot(&g, 0, SlotRef::Bench(b)).top_card().unwrap();
                g.cards[inst as usize].def_id = id;
                on_bench(&mut g, 0, SlotRef::Bench(b), id);
                drive(&mut g);
                check_invariants(&g).unwrap_or_else(|e| panic!("on_bench {id}: {e}"));
            }
        }
    }

    #[test]
    fn shard_fuzz_keeps_invariants() {
        init_standard();
        for seed in 0..24u64 {
            let mut g = GameState::new(shard_deck(), shard_deck(), seed + 7);
            let mut act = Rng::from_seed(seed ^ 0xDEAD_BEEF);
            let mut steps = 0u32;
            while !g.is_over() {
                if let Err(e) = check_invariants(&g) {
                    panic!("invariant failed seed={seed} step={steps}: {e}");
                }
                let mask = g.legal_mask();
                let mut legal = [0usize; ct_core::N_ACTIONS];
                let mut count = 0usize;
                for (i, &ok) in mask.iter().enumerate() {
                    if ok {
                        legal[count] = i;
                        count += 1;
                    }
                }
                assert!(count > 0, "deadlock seed={seed} step={steps}");
                let chosen = legal[act.gen_range(count)];
                g.step_index(chosen)
                    .unwrap_or_else(|e| panic!("legal action failed seed={seed}: {e}"));
                steps += 1;
                assert!(steps < 5000, "loop seed={seed}");
            }
            check_invariants(&g).expect("post-game invariants");
        }
    }
}

// ---------------------------------------------------------------------------
// TODO(engine): mechanics this shard cannot express with the current hook surface
// ---------------------------------------------------------------------------
//
// Passive damage modifiers. `query_incoming_damage` is wired in `scripts/mod.rs`
// only to `special_mechanics` / `sv_extra_trainers` / `mega_trainers`, so this
// shard cannot reduce incoming attack damage. Pyroar is modelled through the
// outgoing-damage hook; the following are intentionally unscripted:
//   * Damage reduction: Dewgong (PFL 22) Thick Fat, Mega Diancie ex (PFL 41)
//     Diamond Coat, Aurorus (POR 24) Tundra Wall, Kakuna (CHR 2) Exoskeleton.
//   * Reactive damage: Spiritomb (MEG 87) Spiteful Swirl, Numel (ASC 27)
//     Incandescent Body, Hop's Pincurchin ex (ASC 68) Counterattack Quills,
//     Mega Scrafty ex (ASC 135) Counterattacking Crest, Turtonator (POR 17)
//     Shell Spikes (no `on_after_damage` dispatch for this shard).
//   * KO protection / prize changes: Mega Hawlucha ex Tenacious Body,
//     Shedinja Fragile Husk, Mega Gengar ex Shadowy Concealment, Gengar
//     Infinite Shadow (no `on_before_ko` / `query_ko_prize_delta` dispatch).
//   * Effects immunity: Empoleon ex Emperor's Stance, Mega Clefable ex
//     Luminous Wing (no "ignore attack/ability effects" hook).
//   * Ability suppression: Psyduck / Golduck Damp (needs an ability-locker pass).
//   * Energy/type/cost overrides: Meganium Wild Growth (Grass counts as {G}{G}),
//     Carbink Double Type, Decidueye ex Sniper's Eye, Luxio Fighting Roar,
//     Rotom ex Multi Adapter (2 Tools), Cinderace Explosiveness (setup placement).
//   * Move-triggered Abilities: Clawitzer Fall Back to Reload, Latios Lustrous
//     Assist, Team Rocket's Dugtrio Holes, Mismagius ex Swirling Prose (no
//     "moved to Bench during opponent's turn" dispatch).
//
// Attack clauses approximated deterministically:
//   * "flip a coin, if tails that attack doesn't happen" (Sandslash, Hippopotas)
//     is treated as plain damage: `ModifierKind` has no coin-gated attack lock.
//   * "isn't affected by Weakness/Resistance/effects" uses direct damage in
//     `hit_ignore_wr` / `hit_no_shields` / `hit_ignore_res`; because `deal_active
//     _damage` always applies shields, these bypass the full pipeline.
//   * "used last turn" attack history (Togedemaru ex Spiky Rolling) and
//     "Prize cards taken during their last turn" (Okidogi Settle the Score) have
//     no per-turn history; those bonuses evaluate to zero.
//   * "was healed this turn" (Vileplume Lively Flower) and "damaged by an attack
//     last turn" (Mega Heracross ex Juggernaut Horn) have no tracking.
//   * Supporter-name conditions (Heliolisk Frilled Generator, Hippowdon Twister
//     Spewing, Team Rocket's Kangaskhan ex Wicked Impact) check "a Supporter was
//     played this turn" plus the named card in the discard pile instead of exact
//     name/prefix resolution.
//   * "This attack can be used for {D}" (Crawdaunt Cutting Riposte) and
//     "ignore all {C} in costs" are cost overrides, not modelled.
//   * "Choose 1 of the opponent's attacks; it can't be used" (Klefki Memory Lock)
//     has no per-attack lock.
//   * "Your opponent can't play Stadium cards next turn" (Chi-Yu Scorching Earth)
//     has no `ModifierKind` for Stadium lock (only Items/Supporters).
//   * Multi-target choices ("1 of your opponent's Pokémon", "2 of them") are
//     resolved by the interactive `SnipeChooseTarget`/`PlaceDamageCounters`
//     steps; "switch in 1 of the opponent's Benched Pokémon" uses the
//     deterministic first Benched slot.
