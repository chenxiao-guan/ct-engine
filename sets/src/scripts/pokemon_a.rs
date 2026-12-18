//! Standard Pokémon scripts shard A (`tools/gen_carddb/shards/pokemon_a.json`).
//!
//! Covers the Standard-format Pokémon whose attacks could not be expressed as a
//! pure-data `AttackExtra` (MEW / SVI / PAL / OBF / PAR blocks), plus their
//! Abilities and a handful of passive HP / Retreat / damage modifiers.
//!
//! Dispatch is by integer `CardDefId` only (never by name), and nothing here
//! allocates: every effect is a `PendingStep` push or a direct mutation of the
//! fixed-size state.



// The shard keeps a named constant for every card it covers (readable match
// arms); a few are only dispatched through `SHARD_A_IDS`, so silence dead-code
// noise for this module's id table.
#![allow(dead_code)]

use ct_core::cards::{CardDef, card_def};
use ct_core::effect::{
    get_slot, get_slot_mut, matches_card_filter, query_max_hp as core_query_max_hp,
    query_retreat_cost as core_query_retreat_cost, resolve_put_damage_hooks,
};
use ct_core::pending::{
    AttachedCardDest, CardFilter, DiscardDest, OpponentHandDest, OptionPurpose, PendingStep,
    SearchDest, SlotFilter, SlotPurpose,
};
use ct_core::state::{Expiry, GameState, ModifierKind, TimedModifier};
use ct_core::types::{
    CardDefId, CardFlags, EnergyType, MAX_BENCH, MAX_SLOTS, PlayerId, SlotRef, Stage,
    SpecialConditions as SC, opponent,
};

use crate::generated_cards::NUM_STANDARD_CARDS;
use crate::primitives;

// ---- CardDefId constants for Standard Pokémon shard A ----
const VENUSAUR_EX_MEW_3: CardDefId = 21;
const CHARMANDER_MEW_4: CardDefId = 22;
const CHARIZARD_EX_MEW_6: CardDefId = 24;
const SQUIRTLE_MEW_7: CardDefId = 25;
const WARTORTLE_MEW_8: CardDefId = 26;
const BLASTOISE_EX_MEW_9: CardDefId = 27;
const CATERPIE_MEW_10: CardDefId = 28;
const METAPOD_MEW_11: CardDefId = 29;
const BUTTERFREE_MEW_12: CardDefId = 30;
const KAKUNA_MEW_14: CardDefId = 32;
const BEEDRILL_MEW_15: CardDefId = 33;
const PIDGEY_MEW_16: CardDefId = 34;
const PIDGEOT_MEW_18: CardDefId = 36;
const SPEAROW_MEW_21: CardDefId = 39;
const FEAROW_MEW_22: CardDefId = 40;
const EKANS_MEW_23: CardDefId = 41;
const ARBOK_EX_MEW_24: CardDefId = 42;
const PIKACHU_MEW_25: CardDefId = 43;
const RAICHU_MEW_26: CardDefId = 44;
const SANDSHREW_MEW_27: CardDefId = 45;
const SANDSLASH_MEW_28: CardDefId = 46;
const NIDORINA_MEW_30: CardDefId = 48;
const NIDOQUEEN_MEW_31: CardDefId = 49;
const NIDOKING_MEW_34: CardDefId = 52;
const CLEFAIRY_MEW_35: CardDefId = 53;
const CLEFABLE_MEW_36: CardDefId = 54;
const NINETALES_EX_MEW_38: CardDefId = 56;
const JIGGLYPUFF_MEW_39: CardDefId = 57;
const WIGGLYTUFF_EX_MEW_40: CardDefId = 58;
const ZUBAT_MEW_41: CardDefId = 59;
const GOLBAT_MEW_42: CardDefId = 60;
const GLOOM_MEW_44: CardDefId = 62;
const VILEPLUME_MEW_45: CardDefId = 63;
const PARASECT_MEW_47: CardDefId = 65;
const VENOMOTH_MEW_49: CardDefId = 67;
const MEOWTH_MEW_52: CardDefId = 70;
const PERSIAN_MEW_53: CardDefId = 71;
const PSYDUCK_MEW_54: CardDefId = 72;
const GOLDUCK_MEW_55: CardDefId = 73;
const MANKEY_MEW_56: CardDefId = 74;
const PRIMEAPE_MEW_57: CardDefId = 75;
const GROWLITHE_MEW_58: CardDefId = 76;
const ARCANINE_MEW_59: CardDefId = 77;
const ALAKAZAM_EX_MEW_65: CardDefId = 83;
const MACHAMP_MEW_68: CardDefId = 86;
const VICTREEBEL_MEW_71: CardDefId = 89;
const TENTACRUEL_MEW_73: CardDefId = 91;
const GOLEM_EX_MEW_76: CardDefId = 94;
const SLOWPOKE_MEW_79: CardDefId = 97;
const SLOWBRO_MEW_80: CardDefId = 98;
const MAGNETON_MEW_82: CardDefId = 100;
const DODRIO_MEW_85: CardDefId = 103;
const DEWGONG_MEW_87: CardDefId = 105;
const GRIMER_MEW_88: CardDefId = 106;
const MUK_MEW_89: CardDefId = 107;
const HAUNTER_MEW_93: CardDefId = 111;
const GENGAR_MEW_94: CardDefId = 112;
const ONIX_MEW_95: CardDefId = 113;
const HYPNO_MEW_97: CardDefId = 115;
const KRABBY_MEW_98: CardDefId = 116;
const ELECTRODE_MEW_101: CardDefId = 119;
const EXEGGUTOR_MEW_103: CardDefId = 121;
const CUBONE_MEW_104: CardDefId = 122;
const HITMONLEE_MEW_106: CardDefId = 124;
const HITMONCHAN_MEW_107: CardDefId = 125;
const LICKITUNG_MEW_108: CardDefId = 126;
const WEEZING_MEW_110: CardDefId = 128;
const RHYHORN_MEW_111: CardDefId = 129;
const RHYDON_MEW_112: CardDefId = 130;
const CHANSEY_MEW_113: CardDefId = 131;
const TANGELA_MEW_114: CardDefId = 132;
const SEADRA_MEW_117: CardDefId = 135;
const SEAKING_MEW_119: CardDefId = 137;
const STARYU_MEW_120: CardDefId = 138;
const STARMIE_MEW_121: CardDefId = 139;
const MR_MIME_MEW_122: CardDefId = 140;
const SCYTHER_MEW_123: CardDefId = 141;
const JYNX_EX_MEW_124: CardDefId = 142;
const ELECTABUZZ_MEW_125: CardDefId = 143;
const MAGMAR_MEW_126: CardDefId = 144;
const PINSIR_MEW_127: CardDefId = 145;
const TAUROS_MEW_128: CardDefId = 146;
const MAGIKARP_MEW_129: CardDefId = 147;
const GYARADOS_MEW_130: CardDefId = 148;
const LAPRAS_MEW_131: CardDefId = 149;
const DITTO_MEW_132: CardDefId = 150;
const EEVEE_MEW_133: CardDefId = 151;
const VAPOREON_MEW_134: CardDefId = 152;
const JOLTEON_MEW_135: CardDefId = 153;
const FLAREON_MEW_136: CardDefId = 154;
const PORYGON_MEW_137: CardDefId = 155;
const OMANYTE_MEW_138: CardDefId = 156;
const OMASTAR_MEW_139: CardDefId = 157;
const KABUTOPS_MEW_141: CardDefId = 159;
const AERODACTYL_MEW_142: CardDefId = 160;
const SNORLAX_MEW_143: CardDefId = 161;
const ARTICUNO_MEW_144: CardDefId = 162;
const ZAPDOS_EX_MEW_145: CardDefId = 163;
const MOLTRES_MEW_146: CardDefId = 164;
const DRAGONITE_MEW_149: CardDefId = 167;
const MEWTWO_MEW_150: CardDefId = 168;
const MEW_EX_MEW_151: CardDefId = 169;
const HERACROSS_SVI_2: CardDefId = 186;
const CACNEA_SVI_5: CardDefId = 189;
const CACTURNE_SVI_6: CardDefId = 190;
const TROPIUS_SVI_7: CardDefId = 191;
const SCATTERBUG_SVI_8: CardDefId = 192;
const SPEWPA_SVI_9: CardDefId = 193;
const VIVILLON_SVI_10: CardDefId = 194;
const MEOWSCARADA_SVI_15: CardDefId = 199;
const TAROUNTULA_SVI_16: CardDefId = 200;
const SPIDOPS_EX_SVI_19: CardDefId = 203;
const SMOLIV_SVI_21: CardDefId = 205;
const DOLLIV_SVI_22: CardDefId = 206;
const ARBOLIVA_SVI_23: CardDefId = 207;
const TOEDSCRUEL_SVI_26: CardDefId = 210;
const CAPSAKID_SVI_28: CardDefId = 212;
const SCOVILLAIN_SVI_29: CardDefId = 213;
const GROWLITHE_SVI_31: CardDefId = 215;
const ARCANINE_EX_SVI_32: CardDefId = 216;
const TORKOAL_SVI_35: CardDefId = 219;
const SKELEDIRGE_SVI_38: CardDefId = 222;
const ARMAROUGE_SVI_41: CardDefId = 225;
const SLOWPOKE_SVI_42: CardDefId = 226;
const SLOWBRO_SVI_43: CardDefId = 227;
const MAGIKARP_SVI_44: CardDefId = 228;
const GYARADOS_EX_SVI_45: CardDefId = 229;
const FLOATZEL_SVI_47: CardDefId = 231;
const BRUXISH_SVI_51: CardDefId = 235;
const QUAQUAVAL_SVI_54: CardDefId = 238;
const WIGLETT_SVI_55: CardDefId = 239;
const WIGLETT_SVI_56: CardDefId = 240;
const WUGTRIO_SVI_57: CardDefId = 241;
const CETITAN_SVI_60: CardDefId = 244;
const DONDOZO_SVI_61: CardDefId = 245;
const TATSUGIRI_SVI_62: CardDefId = 246;
const MAGNEZONE_EX_SVI_65: CardDefId = 249;
const PACHIRISU_SVI_68: CardDefId = 252;
const ROTOM_SVI_69: CardDefId = 253;
const ROTOM_SVI_70: CardDefId = 254;
const TOXTRICITY_SVI_72: CardDefId = 256;
const PAWMOT_SVI_76: CardDefId = 260;
const KILOWATTREL_SVI_79: CardDefId = 263;
const MIRAIDON_EX_SVI_81: CardDefId = 265;
const DROWZEE_SVI_82: CardDefId = 266;
const HYPNO_SVI_83: CardDefId = 267;
const KIRLIA_SVI_85: CardDefId = 269;
const GARDEVOIR_EX_SVI_86: CardDefId = 270;
const SHUPPET_SVI_87: CardDefId = 271;
const BANETTE_EX_SVI_88: CardDefId = 272;
const DRIFBLIM_SVI_90: CardDefId = 274;
const FLOETTE_SVI_92: CardDefId = 276;
const FLORGES_SVI_93: CardDefId = 277;
const DEDENNE_SVI_94: CardDefId = 278;
const KLEFKI_SVI_96: CardDefId = 280;
const DACHSBUN_SVI_99: CardDefId = 283;
const ESPATHRA_SVI_103: CardDefId = 287;
const GREAVARD_SVI_104: CardDefId = 288;
const GREAVARD_SVI_105: CardDefId = 289;
const HOUNDSTONE_SVI_106: CardDefId = 290;
const ANNIHILAPE_SVI_109: CardDefId = 293;
const MEDITITE_SVI_110: CardDefId = 294;
const MEDICHAM_SVI_111: CardDefId = 295;
const LUCARIO_SVI_114: CardDefId = 298;
const KROKOROK_SVI_116: CardDefId = 300;
const KROOKODILE_SVI_117: CardDefId = 301;
const HAWLUCHA_SVI_118: CardDefId = 302;
const SANDACONDA_SVI_120: CardDefId = 304;
const STONJOURNER_SVI_121: CardDefId = 305;
const KLAWF_SVI_122: CardDefId = 306;
const GREAT_TUSK_EX_SVI_123: CardDefId = 307;
const KORAIDON_EX_SVI_125: CardDefId = 309;
const MUK_SVI_127: CardDefId = 311;
const SEVIPER_SVI_128: CardDefId = 312;
const SPIRITOMB_SVI_129: CardDefId = 313;
const TOXICROAK_EX_SVI_131: CardDefId = 315;
const KINGAMBIT_SVI_134: CardDefId = 318;
const MASCHIFF_SVI_136: CardDefId = 320;
const MABOSSTIFF_SVI_137: CardDefId = 321;
const BOMBIRDIER_SVI_138: CardDefId = 322;
const REVAVROOM_SVI_142: CardDefId = 326;
const IRON_TREADS_EX_SVI_143: CardDefId = 327;
const BLISSEY_SVI_145: CardDefId = 329;
const ZANGOOSE_SVI_147: CardDefId = 331;
const STARAPTOR_SVI_150: CardDefId = 334;
const SKWOVET_SVI_151: CardDefId = 335;
const GREEDENT_SVI_152: CardDefId = 336;
const INDEEDEE_SVI_153: CardDefId = 337;
const LECHONK_SVI_154: CardDefId = 338;
const OINKOLOGNE_SVI_157: CardDefId = 341;
const OINKOLOGNE_EX_SVI_158: CardDefId = 342;
const MAUSHOLD_SVI_161: CardDefId = 345;
const SQUAWKABILLY_SVI_162: CardDefId = 346;
const HOPPIP_PAL_1: CardDefId = 381;
const SKIPLOOM_PAL_2: CardDefId = 382;
const JUMPLUFF_PAL_3: CardDefId = 383;
const FORRETRESS_EX_PAL_5: CardDefId = 385;
const HERACROSS_PAL_6: CardDefId = 386;
const TROPIUS_PAL_7: CardDefId = 387;
const VESPIQUEN_PAL_9: CardDefId = 389;
const ABOMASNOW_PAL_11: CardDefId = 391;
const SPRIGATITO_PAL_12: CardDefId = 392;
const FLORAGATO_PAL_14: CardDefId = 394;
const MEOWSCARADA_EX_PAL_15: CardDefId = 395;
const SPIDOPS_PAL_18: CardDefId = 398;
const NYMBLE_PAL_19: CardDefId = 399;
const LOKIX_PAL_21: CardDefId = 401;
const BRAMBLIN_PAL_22: CardDefId = 402;
const BRAMBLEGHAST_PAL_24: CardDefId = 404;
const WO_CHIEN_EX_PAL_27: CardDefId = 407;
const TALONFLAME_PAL_30: CardDefId = 410;
const LITLEO_PAL_31: CardDefId = 411;
const ORICORIO_PAL_33: CardDefId = 413;
const FUECOCO_PAL_35: CardDefId = 415;
const SKELEDIRGE_EX_PAL_37: CardDefId = 417;
const CHI_YU_EX_PAL_40: CardDefId = 420;
const PALDEAN_TAUROS_PAL_41: CardDefId = 421;
const MAGIKARP_PAL_42: CardDefId = 422;
const GYARADOS_PAL_43: CardDefId = 423;
const LUVDISC_PAL_47: CardDefId = 427;
const EISCUE_PAL_48: CardDefId = 428;
const QUAXLY_PAL_49: CardDefId = 429;
const QUAQUAVAL_EX_PAL_52: CardDefId = 432;
const CETODDLE_PAL_53: CardDefId = 433;
const CETODDLE_PAL_54: CardDefId = 434;
const CETITAN_PAL_55: CardDefId = 435;
const VELUZA_PAL_56: CardDefId = 436;
const BAXCALIBUR_PAL_60: CardDefId = 440;
const CHIEN_PAO_EX_PAL_61: CardDefId = 441;
const PIKACHU_PAL_62: CardDefId = 442;
const PIKACHU_EX_PAL_63: CardDefId = 443;
const RAICHU_PAL_64: CardDefId = 444;
const MAGNEMITE_PAL_65: CardDefId = 445;
const SHINX_PAL_68: CardDefId = 448;
const LUXRAY_PAL_71: CardDefId = 451;
const PINCURCHIN_PAL_72: CardDefId = 452;
const PINCURCHIN_PAL_73: CardDefId = 453;
const BELLIBOLT_EX_PAL_79: CardDefId = 459;
const WATTREL_PAL_80: CardDefId = 460;
const WATTREL_PAL_81: CardDefId = 461;
const WIGGLYTUFF_PAL_84: CardDefId = 464;
const SLOWPOKE_PAL_85: CardDefId = 465;
const SLOWKING_EX_PAL_86: CardDefId = 466;
const MISMAGIUS_PAL_88: CardDefId = 468;
const SPIRITOMB_PAL_89: CardDefId = 469;
const GOTHITELLE_PAL_92: CardDefId = 472;
const DEDENNE_EX_PAL_93: CardDefId = 473;
const ORANGURU_PAL_94: CardDefId = 474;
const PALOSSAND_PAL_96: CardDefId = 476;
const MIMIKYU_PAL_97: CardDefId = 477;
const CERULEDGE_PAL_98: CardDefId = 478;
const RABSCA_PAL_99: CardDefId = 479;
const TINKATINK_PAL_101: CardDefId = 481;
const TINKATUFF_PAL_104: CardDefId = 484;
const TINKATON_PAL_105: CardDefId = 485;
const SUDOWOODO_PAL_109: CardDefId = 489;
const HARIYAMA_PAL_113: CardDefId = 493;
const LYCANROC_EX_PAL_117: CardDefId = 497;
const PASSIMIAN_PAL_118: CardDefId = 498;
const FALINKS_PAL_119: CardDefId = 499;
const NACLI_PAL_121: CardDefId = 501;
const GARGANACL_PAL_123: CardDefId = 503;
const GLIMMET_PAL_124: CardDefId = 504;
const GLIMMORA_PAL_126: CardDefId = 506;
const TING_LU_EX_PAL_127: CardDefId = 507;
const PALDEAN_WOOPER_PAL_128: CardDefId = 508;
const PALDEAN_CLODSIRE_EX_PAL_130: CardDefId = 510;
const MURKROW_PAL_131: CardDefId = 511;
const HONCHKROW_PAL_132: CardDefId = 512;
const WEAVILE_PAL_134: CardDefId = 514;
const TYRANITAR_PAL_135: CardDefId = 515;
const SABLEYE_PAL_136: CardDefId = 516;
const SEVIPER_PAL_137: CardDefId = 517;
const ZWEILOUS_PAL_139: CardDefId = 519;
const HYDREIGON_PAL_140: CardDefId = 520;
const MABOSSTIFF_PAL_143: CardDefId = 523;
const SHROODLE_PAL_144: CardDefId = 524;
const GRAFAIAI_PAL_146: CardDefId = 526;
const BOMBIRDIER_PAL_147: CardDefId = 527;
const CORVIKNIGHT_PAL_148: CardDefId = 528;
const COPPERAJAH_EX_PAL_150: CardDefId = 530;
const ORTHWORM_PAL_151: CardDefId = 531;
const NOIVERN_EX_PAL_153: CardDefId = 533;
const FARIGIRAF_PAL_155: CardDefId = 535;
const DUNSPARCE_PAL_156: CardDefId = 536;
const DUDUNSPARCE_PAL_157: CardDefId = 537;
const PELIPPER_PAL_159: CardDefId = 539;
const SLAKING_PAL_162: CardDefId = 542;
const ROOKIDEE_PAL_164: CardDefId = 544;
const MAUSHOLD_PAL_168: CardDefId = 548;
const SQUAWKABILLY_EX_PAL_169: CardDefId = 549;
const FLAMIGO_PAL_170: CardDefId = 550;
const TINKATON_EX_PAL_240: CardDefId = 574;
const ANNIHILAPE_EX_PAL_242: CardDefId = 575;
const GLOOM_OBF_2: CardDefId = 577;
const BELLOSSOM_OBF_3: CardDefId = 578;
const SCYTHER_OBF_4: CardDefId = 579;
const SHUCKLE_OBF_5: CardDefId = 580;
const MASQUERAIN_OBF_7: CardDefId = 582;
const COMBEE_OBF_8: CardDefId = 583;
const FOONGUS_OBF_9: CardDefId = 584;
const AMOONGUSS_OBF_10: CardDefId = 585;
const TREVENANT_OBF_12: CardDefId = 587;
const DECIDUEYE_EX_OBF_15: CardDefId = 590;
const STEENEE_OBF_17: CardDefId = 592;
const TSAREENA_OBF_18: CardDefId = 593;
const ARBOLIVA_OBF_21: CardDefId = 596;
const TOEDSCRUEL_EX_OBF_22: CardDefId = 597;
const SCOVILLAIN_OBF_25: CardDefId = 600;
const NINETALES_OBF_29: CardDefId = 604;
const ENTEI_OBF_30: CardDefId = 605;
const CAMERUPT_OBF_32: CardDefId = 607;
const VICTINI_EX_OBF_33: CardDefId = 608;
const DARMANITAN_OBF_35: CardDefId = 610;
const LAMPENT_OBF_37: CardDefId = 612;
const CHANDELURE_OBF_38: CardDefId = 613;
const HEATMOR_OBF_39: CardDefId = 614;
const VOLCARONA_OBF_41: CardDefId = 616;
const EISCUE_EX_OBF_42: CardDefId = 617;
const ARMAROUGE_OBF_44: CardDefId = 619;
const LAPRAS_OBF_45: CardDefId = 620;
const SHARPEDO_OBF_47: CardDefId = 622;
const FLOATZEL_OBF_49: CardDefId = 624;
const TYMPOLE_OBF_50: CardDefId = 625;
const SEISMITOAD_OBF_52: CardDefId = 627;
const BEARTIC_OBF_54: CardDefId = 629;
const CRYOGONAL_OBF_55: CardDefId = 630;
const FROGADIER_OBF_57: CardDefId = 632;
const FINIZEN_OBF_60: CardDefId = 635;
const PALAFIN_OBF_62: CardDefId = 637;
const MAGNEZONE_OBF_65: CardDefId = 640;
const TYRANITAR_EX_OBF_66: CardDefId = 641;
const EELEKTROSS_OBF_69: CardDefId = 644;
const THUNDURUS_OBF_70: CardDefId = 645;
const TOXTRICITY_OBF_72: CardDefId = 647;
const PAWMOT_EX_OBF_73: CardDefId = 648;
const TADBULB_OBF_74: CardDefId = 649;
const BELLIBOLT_OBF_78: CardDefId = 653;
const MIRAIDON_EX_OBF_79: CardDefId = 654;
const CLEFFA_OBF_80: CardDefId = 655;
const CLEFABLE_EX_OBF_82: CardDefId = 657;
const TOGEPI_OBF_83: CardDefId = 658;
const TOGETIC_OBF_84: CardDefId = 659;
const TOGEKISS_OBF_85: CardDefId = 660;
const MAWILE_OBF_89: CardDefId = 664;
const GRUMPIG_OBF_91: CardDefId = 666;
const LUNATONE_OBF_92: CardDefId = 667;
const SOLROCK_OBF_93: CardDefId = 668;
const BALTOY_OBF_94: CardDefId = 669;
const CLAYDOL_OBF_95: CardDefId = 670;
const VESPIQUEN_EX_OBF_96: CardDefId = 671;
const POLTEAGEIST_OBF_98: CardDefId = 673;
const HOUNDSTONE_OBF_101: CardDefId = 676;
const HOUNDSTONE_EX_OBF_102: CardDefId = 677;
const DIGLETT_OBF_103: CardDefId = 678;
const DUGTRIO_OBF_104: CardDefId = 679;
const PUPITAR_OBF_106: CardDefId = 681;
const NOSEPASS_OBF_107: CardDefId = 682;
const BARBOACH_OBF_108: CardDefId = 683;
const WHISCASH_OBF_109: CardDefId = 684;
const STUNFISK_OBF_112: CardDefId = 687;
const LYCANROC_OBF_117: CardDefId = 692;
const KLAWF_EX_OBF_120: CardDefId = 695;
const GLIMMET_OBF_121: CardDefId = 696;
const GLIMMORA_EX_OBF_123: CardDefId = 698;
const KORAIDON_EX_OBF_124: CardDefId = 699;
const CHARIZARD_EX_OBF_125: CardDefId = 700;
const PALDEAN_CLODSIRE_OBF_128: CardDefId = 703;
const PALDEAN_CLODSIRE_OBF_129: CardDefId = 704;
const UMBREON_OBF_130: CardDefId = 705;
const HOUNDOUR_OBF_131: CardDefId = 706;
const HOUNDOOM_OBF_133: CardDefId = 708;
const HOUNDOOM_EX_OBF_134: CardDefId = 709;
const ABSOL_EX_OBF_135: CardDefId = 710;
const DARKRAI_OBF_136: CardDefId = 711;
const MALAMAR_OBF_138: CardDefId = 713;
const SCIZOR_OBF_141: CardDefId = 716;
const MAWILE_OBF_143: CardDefId = 718;
const BRONZOR_OBF_144: CardDefId = 719;
const BRONZONG_OBF_145: CardDefId = 720;
const BISHARP_OBF_149: CardDefId = 724;
const KINGAMBIT_OBF_150: CardDefId = 725;
const TOGEDEMARU_OBF_151: CardDefId = 726;
const MELMETAL_EX_OBF_153: CardDefId = 728;
const REVAVROOM_EX_OBF_156: CardDefId = 731;
const DRAGONITE_EX_OBF_159: CardDefId = 734;
const ALTARIA_OBF_160: CardDefId = 735;
const PIDGEOT_EX_OBF_164: CardDefId = 739;
const EEVEE_OBF_166: CardDefId = 741;
const STOUTLAND_OBF_172: CardDefId = 747;
const AUDINO_OBF_173: CardDefId = 748;
const BOUFFALANT_OBF_174: CardDefId = 749;
const GUMSHOOS_OBF_177: CardDefId = 752;
const GREEDENT_EX_OBF_179: CardDefId = 754;
const OINKOLOGNE_OBF_183: CardDefId = 758;
const OINKOLOGNE_OBF_184: CardDefId = 759;
const FLAMIGO_OBF_185: CardDefId = 760;
const MASQUERAIN_PAR_2: CardDefId = 772;
const FROSLASS_EX_PAR_3: CardDefId = 773;
const PANSAGE_PAR_4: CardDefId = 774;
const SIMISAGE_PAR_5: CardDefId = 775;
const DOTTLER_PAR_11: CardDefId = 781;
const ORBEETLE_PAR_12: CardDefId = 782;
const TOEDSCOOL_PAR_15: CardDefId = 785;
const TOEDSCRUEL_PAR_17: CardDefId = 787;
const WO_CHIEN_PAR_18: CardDefId = 788;
const MAGBY_PAR_19: CardDefId = 789;
const PANSEAR_PAR_20: CardDefId = 790;
const SIMISEAR_PAR_21: CardDefId = 791;
const VOLCANION_PAR_22: CardDefId = 792;
const CROCALOR_PAR_24: CardDefId = 794;
const CHARCADET_PAR_25: CardDefId = 795;
const CHARCADET_PAR_26: CardDefId = 796;
const ARMAROUGE_EX_PAR_27: CardDefId = 797;
const IRON_MOTH_PAR_28: CardDefId = 798;
const CHI_YU_PAR_29: CardDefId = 799;
const KINGDRA_PAR_32: CardDefId = 802;
const OCTILLERY_PAR_34: CardDefId = 804;
const FEEBAS_PAR_35: CardDefId = 805;
const MILOTIC_PAR_36: CardDefId = 806;
const SNORUNT_PAR_37: CardDefId = 807;
const GARCHOMP_EX_PAR_38: CardDefId = 808;
const MANTYKE_PAR_39: CardDefId = 809;
const PALKIA_PAR_40: CardDefId = 810;
const PANPOUR_PAR_41: CardDefId = 811;
const SIMIPOUR_PAR_42: CardDefId = 812;
const VANILLUXE_PAR_45: CardDefId = 815;
const TSAREENA_EX_PAR_46: CardDefId = 816;
const WIMPOD_PAR_47: CardDefId = 817;
const WIMPOD_PAR_48: CardDefId = 818;
const GOLISOPOD_PAR_49: CardDefId = 819;
const GOLISOPOD_EX_PAR_50: CardDefId = 820;
const WUGTRIO_PAR_53: CardDefId = 823;
const VELUZA_PAR_54: CardDefId = 824;
// ---------------------------------------------------------------------------
// Board / zone queries (all O(MAX_SLOTS), no allocation, no string lookups)
// ---------------------------------------------------------------------------

#[inline]
fn slot_def(state: &GameState, owner: PlayerId, slot: SlotRef) -> Option<&'static CardDef> {
    match get_slot(state, owner, slot).top_card() {
        Some(c) => Some(card_def(state.cards[c as usize].def_id)),
        None => None,
    }
}

#[inline]
fn active_def(state: &GameState, owner: PlayerId) -> Option<&'static CardDef> {
    slot_def(state, owner, SlotRef::Active)
}

#[inline]
fn opp_active_def(state: &GameState, player: PlayerId) -> Option<&'static CardDef> {
    active_def(state, opponent(player))
}

#[inline]
fn bench_first_occupied(state: &GameState, owner: PlayerId) -> Option<u8> {
    let bench = &state.players[owner as usize].bench;
    let mut i = 0usize;
    while i < MAX_BENCH {
        if !bench[i].is_empty() {
            return Some(i as u8);
        }
        i += 1;
    }
    None
}

fn has_def_in_play(state: &GameState, owner: PlayerId, id: CardDefId) -> bool {
    let mut s = 0usize;
    while s < MAX_SLOTS {
        if let Some(d) = slot_def(state, owner, SlotRef::from_index(s).unwrap()) {
            if d.id == id {
                return true;
            }
        }
        s += 1;
    }
    false
}

#[inline]
fn hand_matches(state: &GameState, player: PlayerId, filter: CardFilter) -> bool {
    let hand = state.players[player as usize].hand.as_slice();
    let mut i = 0usize;
    while i < hand.len() {
        if matches_card_filter(state.cards[hand[i] as usize].def_id, filter) {
            return true;
        }
        i += 1;
    }
    false
}

fn discard_count(state: &GameState, player: PlayerId, filter: CardFilter) -> u16 {
    let mut n = 0u16;
    for &c in state.players[player as usize].discard.as_slice() {
        if matches_card_filter(state.cards[c as usize].def_id, filter) {
            n += 1;
        }
    }
    n
}

/// Number of Pokémon of a given type in `player`'s discard pile.
fn discard_pokemon_of_type(state: &GameState, player: PlayerId, et: EnergyType) -> u16 {
    let mut n = 0u16;
    for &c in state.players[player as usize].discard.as_slice() {
        let d = card_def(state.cards[c as usize].def_id);
        if d.kind == ct_core::types::CardKind::Pokemon && d.energy_type == et {
            n += 1;
        }
    }
    n
}

/// Number of Pokémon in `player`'s discard pile whose def carries `flag`.
#[inline]
fn energy_len(state: &GameState, owner: PlayerId, slot: SlotRef) -> u16 {
    get_slot(state, owner, slot).energies.len() as u16
}

fn energy_type_len(state: &GameState, owner: PlayerId, slot: SlotRef, et: EnergyType) -> u16 {
    let mut n = 0u16;
    for &e in get_slot(state, owner, slot).energies.as_slice() {
        if card_def(state.cards[e as usize].def_id).energy_type == et {
            n += 1;
        }
    }
    n
}

#[inline]
fn has_special_energy(state: &GameState, owner: PlayerId, slot: SlotRef) -> bool {
    let energies = get_slot(state, owner, slot).energies.as_slice();
    let mut i = 0usize;
    while i < energies.len() {
        if !card_def(state.cards[energies[i] as usize].def_id)
            .flags
            .contains(CardFlags::IS_BASIC_ENERGY)
        {
            return true;
        }
        i += 1;
    }
    false
}

fn total_energy_in_play(state: &GameState, owner: PlayerId) -> u16 {
    let mut n = 0u16;
    let mut s = 0usize;
    while s < MAX_SLOTS {
        n += energy_len(state, owner, SlotRef::from_index(s).unwrap());
        s += 1;
    }
    n
}

fn total_energy_of_type_in_play(state: &GameState, owner: PlayerId, et: EnergyType) -> u16 {
    let mut n = 0u16;
    let mut s = 0usize;
    while s < MAX_SLOTS {
        n += energy_type_len(state, owner, SlotRef::from_index(s).unwrap(), et);
        s += 1;
    }
    n
}

/// Distinct Pokémon types on a player's Bench, in a fixed bitmask.
fn bench_type_mask(state: &GameState, owner: PlayerId) -> u16 {
    let mut mask = 0u16;
    let mut i = 0usize;
    while i < MAX_BENCH {
        if let Some(top) = state.players[owner as usize].bench[i].top_card() {
            let d = card_def(state.cards[top as usize].def_id);
            mask |= 1u16 << (d.energy_type as u8);
        }
        i += 1;
    }
    mask
}

#[inline]
fn bench_type_count(state: &GameState, owner: PlayerId) -> u16 {
    let mut n = 0u16;
    let mut mask = bench_type_mask(state, owner);
    while mask != 0 {
        n += (mask & 1) as u16;
        mask >>= 1;
    }
    n
}

// ---------------------------------------------------------------------------
// Damage / healing primitives (direct, deterministic where PTCG asks a player)
// ---------------------------------------------------------------------------

#[inline]
fn add_damage(state: &mut GameState, owner: PlayerId, slot: SlotRef, dmg: u16) {
    let s = get_slot_mut(state, owner, slot);
    s.damage = s.damage.saturating_add(dmg);
}

#[inline]
fn heal_slot(state: &mut GameState, owner: PlayerId, slot: SlotRef, amount: u16) -> u16 {
    ct_core::effect::heal_slot(state, owner, slot, amount)
}

fn heal_all_in_play(state: &mut GameState, owner: PlayerId, amount: u16) {
    let mut s = 0usize;
    while s < MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        if !get_slot(state, owner, sref).is_empty() {
            heal_slot(state, owner, sref, amount);
        }
        s += 1;
    }
}

/// Active-vs-Active damage that ignores Weakness, Resistance and every shield.
#[inline]
fn deal_raw_to_defender(state: &mut GameState, attacker: PlayerId, dmg: u16) {
    if dmg > 0 {
        add_damage(state, opponent(attacker), SlotRef::Active, dmg);
    }
}

/// Active-vs-Active damage with Weakness applied but Resistance ignored.
fn deal_ignoring_resistance(state: &mut GameState, attacker: PlayerId, dmg: u16) {
    let defender = opponent(attacker);
    let mut out = dmg;
    if dmg > 0 {
        if let (Some(a), Some(d)) = (active_def(state, attacker), active_def(state, defender)) {
            if d.weakness == Some(a.energy_type) {
                out = out.saturating_mul(2);
            }
        }
    }
    deal_raw_to_defender(state, attacker, out);
}

/// `dmg` to every occupied Bench slot of `target` (Tera / shield aware).
fn damage_to_bench_all(state: &mut GameState, chooser: PlayerId, target: PlayerId, dmg: u16) {
    let mut staged = [0u16; MAX_BENCH];
    let mut i = 0usize;
    while i < MAX_BENCH {
        let sref = SlotRef::Bench(i as u8);
        if !get_slot(state, target, sref).is_empty() {
            if let Some(f) = resolve_put_damage_hooks(state, chooser, target, sref, dmg, true) {
                staged[i] = f;
            }
        }
        i += 1;
    }
    let mut i = 0usize;
    while i < MAX_BENCH {
        if staged[i] > 0 {
            state.players[target as usize].bench[i].damage =
                state.players[target as usize].bench[i].damage.saturating_add(staged[i]);
        }
        i += 1;
    }
}

fn damage_to_own_bench_all(state: &mut GameState, owner: PlayerId, dmg: u16) {
    let mut i = 0usize;
    while i < MAX_BENCH {
        if !state.players[owner as usize].bench[i].is_empty() {
            state.players[owner as usize].bench[i].damage =
                state.players[owner as usize].bench[i].damage.saturating_add(dmg);
        }
        i += 1;
    }
}

#[inline]
fn counters_on(state: &GameState, owner: PlayerId, slot: SlotRef) -> u16 {
    get_slot(state, owner, slot).damage / 10
}

/// Knock out a slot outright by pushing its damage to max HP (SBA awards Prizes).
fn ko_slot(state: &mut GameState, owner: PlayerId, slot: SlotRef) {
    let hp = core_query_max_hp(state, owner, slot);
    get_slot_mut(state, owner, slot).damage = hp;
}

// ---------------------------------------------------------------------------
// Zone manipulation
// ---------------------------------------------------------------------------

/// Remove and return one attached Energy to the owner's discard pile.
fn discard_energy_from(state: &mut GameState, owner: PlayerId, slot: SlotRef) -> bool {
    if let Some(e) = get_slot_mut(state, owner, slot).energies.pop() {
        state.players[owner as usize].discard.push(e);
        true
    } else {
        false
    }
}

fn discard_n_energy_from(state: &mut GameState, owner: PlayerId, slot: SlotRef, n: u8) -> u8 {
    let mut taken = 0u8;
    while taken < n {
        if !discard_energy_from(state, owner, slot) {
            break;
        }
        taken += 1;
    }
    taken
}

/// Move all attached Energy of `slot` into `owner`'s discard pile.
fn discard_all_energy_from(state: &mut GameState, owner: PlayerId, slot: SlotRef) {
    while discard_energy_from(state, owner, slot) {}
}

/// Detach an Energy from `slot` and put it into the owner's hand.
fn bounce_energy_to_hand(state: &mut GameState, owner: PlayerId, slot: SlotRef) -> bool {
    if let Some(e) = get_slot_mut(state, owner, slot).energies.pop() {
        state.players[owner as usize].hand.push(e);
        true
    } else {
        false
    }
}

/// Move one Energy from the opponent's Active to the first occupied Bench slot.
fn move_opp_active_energy_to_bench(state: &mut GameState, defender: PlayerId) -> bool {
    let Some(bench) = bench_first_occupied(state, defender) else {
        return false;
    };
    if let Some(e) = get_slot_mut(state, defender, SlotRef::Active).energies.pop() {
        let target = get_slot_mut(state, defender, SlotRef::Bench(bench));
        if !target.energies.push(e) {
            state.players[defender as usize].discard.push(e);
        }
        true
    } else {
        false
    }
}

/// Shuffle one Energy attached to the opponent's Active into their deck.
fn shuffle_opp_active_energy_away(state: &mut GameState, defender: PlayerId) -> bool {
    if let Some(e) = get_slot_mut(state, defender, SlotRef::Active).energies.pop() {
        state.players[defender as usize].deck.push(e);
        let pl = &mut state.players[defender as usize];
        let n = pl.deck.len();
        state.rng.shuffle(&mut pl.deck.as_mut_slice()[..n]);
        true
    } else {
        false
    }
}

/// Put a slot (Pokémon stack + Energy + Tools) into its owner's hand.
fn return_slot_to_hand(state: &mut GameState, owner: PlayerId, slot: SlotRef) {
    let mut s = *get_slot(state, owner, slot);
    get_slot_mut(state, owner, slot).reset_empty();
    let hand = &mut state.players[owner as usize].hand;
    while let Some(c) = s.tools.pop() {
        let _ = hand.push(c);
    }
    while let Some(c) = s.energies.pop() {
        let _ = hand.push(c);
    }
    while let Some(c) = s.pokemon_stack.pop() {
        let _ = hand.push(c);
    }
}

/// Shuffle a slot (Pokémon stack + Energy + Tools) into its owner's deck.
fn shuffle_slot_into_deck(state: &mut GameState, owner: PlayerId, slot: SlotRef) {
    let mut s = *get_slot(state, owner, slot);
    get_slot_mut(state, owner, slot).reset_empty();
    let pl = &mut state.players[owner as usize];
    while let Some(c) = s.tools.pop() {
        let _ = pl.deck.push(c);
    }
    while let Some(c) = s.energies.pop() {
        let _ = pl.deck.push(c);
    }
    while let Some(c) = s.pokemon_stack.pop() {
        let _ = pl.deck.push(c);
    }
    let n = pl.deck.len();
    state.rng.shuffle(&mut pl.deck.as_mut_slice()[..n]);
}

fn discard_top_of_deck(state: &mut GameState, player: PlayerId, n: u8) -> u8 {
    if ct_core::cards::script_hooks()
        .map(|h| (h.query_prevent_deck_discard)(state, player))
        .unwrap_or(false)
    {
        return 0;
    }
    let mut i = 0u8;
    while i < n {
        if let Some(c) = state.players[player as usize].deck.pop() {
            state.players[player as usize].discard.push(c);
            i += 1;
        } else {
            break;
        }
    }
    i
}

/// Discard up to `n` random cards from `player`'s hand (opponent-chosen cost).
fn discard_random_from_hand(state: &mut GameState, player: PlayerId, n: u8) -> u8 {
    let mut taken = 0u8;
    while taken < n {
        let len = state.players[player as usize].hand.len();
        if len == 0 {
            break;
        }
        let idx = state.rng.gen_range(len);
        if let Some(c) = state.players[player as usize].hand.remove_at(idx) {
            state.players[player as usize].discard.push(c);
            taken += 1;
        } else {
            break;
        }
    }
    taken
}

/// Shuffle one random card of `player`'s hand into their deck.
fn shuffle_random_from_hand(state: &mut GameState, player: PlayerId) -> bool {
    let len = state.players[player as usize].hand.len();
    if len == 0 {
        return false;
    }
    let idx = state.rng.gen_range(len);
    if let Some(c) = state.players[player as usize].hand.remove_at(idx) {
        state.players[player as usize].deck.push(c);
        let pl = &mut state.players[player as usize];
        let n = pl.deck.len();
        state.rng.shuffle(&mut pl.deck.as_mut_slice()[..n]);
        true
    } else {
        false
    }
}

/// Attach up to `count` cards matching `filter` from `player`'s discard to `slot`.
fn attach_from_discard_to_slot(
    state: &mut GameState,
    player: PlayerId,
    filter: CardFilter,
    slot: SlotRef,
    count: u8,
) -> u8 {
    let mut moved = 0u8;
    while moved < count {
        let mut found: Option<usize> = None;
        for (i, &c) in state.players[player as usize].discard.as_slice().iter().enumerate() {
            if matches_card_filter(state.cards[c as usize].def_id, filter) {
                found = Some(i);
                break;
            }
        }
        let Some(i) = found else { break };
        let Some(card) = state.players[player as usize].discard.remove_at(i) else {
            break;
        };
        if !get_slot_mut(state, player, slot).energies.push(card) {
            state.players[player as usize].discard.push(card);
            break;
        }
        moved += 1;
    }
    moved
}

/// Attach up to `count` cards matching `filter` from `player`'s deck to `slot`
/// (deterministic; used where the real card lets the player pick freely).
fn attach_from_deck_to_slot(
    state: &mut GameState,
    player: PlayerId,
    filter: CardFilter,
    slot: SlotRef,
    count: u8,
) -> u8 {
    let mut moved = 0u8;
    while moved < count {
        let mut found: Option<usize> = None;
        for (i, &c) in state.players[player as usize].deck.as_slice().iter().enumerate() {
            if matches_card_filter(state.cards[c as usize].def_id, filter) {
                found = Some(i);
                break;
            }
        }
        let Some(i) = found else { break };
        let Some(card) = state.players[player as usize].deck.remove_at(i) else {
            break;
        };
        if !get_slot_mut(state, player, slot).energies.push(card) {
            state.players[player as usize].deck.push(card);
            break;
        }
        moved += 1;
    }
    if moved > 0 {
        let pl = &mut state.players[player as usize];
        let len = pl.deck.len();
        state.rng.shuffle(&mut pl.deck.as_mut_slice()[..len]);
    }
    moved
}

/// Attach up to `count` cards matching `filter` from `player`'s hand to `slot`.
fn attach_from_hand_to_slot(
    state: &mut GameState,
    player: PlayerId,
    filter: CardFilter,
    slot: SlotRef,
    count: u8,
) -> u8 {
    let mut moved = 0u8;
    while moved < count {
        let mut found: Option<usize> = None;
        for (i, &c) in state.players[player as usize].hand.as_slice().iter().enumerate() {
            if matches_card_filter(state.cards[c as usize].def_id, filter) {
                found = Some(i);
                break;
            }
        }
        let Some(i) = found else { break };
        let Some(card) = state.players[player as usize].hand.remove_at(i) else {
            break;
        };
        if !get_slot_mut(state, player, slot).energies.push(card) {
            state.players[player as usize].hand.push(card);
            break;
        }
        moved += 1;
    }
    moved
}

/// Attach a matching card from hand to the Active Spot, or the Bench if the
/// Active Spot is empty (covers "attach ... to 1 of your Pokémon").
fn attach_from_hand_to_best(state: &mut GameState, player: PlayerId, filter: CardFilter) -> bool {
    let slot = if !state.players[player as usize].active.is_empty() {
        SlotRef::Active
    } else {
        match bench_first_occupied(state, player) {
            Some(b) => SlotRef::Bench(b),
            None => return false,
        }
    };
    attach_from_hand_to_slot(state, player, filter, slot, 1) > 0
}

/// Put the first Basic Pokémon in `player`'s discard onto their Bench.
fn revive_basic_from_discard(state: &mut GameState, player: PlayerId) -> bool {
    if state.players[player as usize].first_empty_bench().is_none() {
        return false;
    }
    let mut found: Option<usize> = None;
    for (i, &c) in state.players[player as usize].discard.as_slice().iter().enumerate() {
        let d = card_def(state.cards[c as usize].def_id);
        if d.kind == ct_core::types::CardKind::Pokemon && d.stage == Stage::Basic {
            found = Some(i);
            break;
        }
    }
    let Some(i) = found else { return false };
    let Some(card) = state.players[player as usize].discard.remove_at(i) else {
        return false;
    };
    let Some(bench) = state.players[player as usize].first_empty_bench() else {
        state.players[player as usize].discard.push(card);
        return false;
    };
    state.players[player as usize].bench[bench].reset_empty();
    let _ = state.players[player as usize].bench[bench].pokemon_stack.push(card);
    true
}

/// Put the first card matching `filter` from `owner`'s discard into `taker`'s hand.
fn move_discard_card_to_hand(
    state: &mut GameState,
    owner: PlayerId,
    taker: PlayerId,
    filter: CardFilter,
) -> bool {
    let mut found: Option<usize> = None;
    for (i, &c) in state.players[owner as usize].discard.as_slice().iter().enumerate() {
        if matches_card_filter(state.cards[c as usize].def_id, filter) {
            found = Some(i);
            break;
        }
    }
    let Some(i) = found else { return false };
    let Some(card) = state.players[owner as usize].discard.remove_at(i) else {
        return false;
    };
    state.players[taker as usize].hand.push(card);
    true
}

// ---------------------------------------------------------------------------
// Timed modifiers (next-turn effects)
// ---------------------------------------------------------------------------

fn prevent_damage_to_self_next(state: &mut GameState, attacker: PlayerId, source: CardDefId) {
    state.players[attacker as usize]
        .active
        .modifiers
        .push(TimedModifier {
            kind: ModifierKind::PreventAttackDamageNextTurn,
            expiry: Expiry::UntilLeaveActiveOrEvolve {
                player: opponent(attacker),
                turns_remaining: 1,
            },
            source_card: source,
        });
}

fn reduce_incoming_damage_next(
    state: &mut GameState,
    owner: PlayerId,
    slot: SlotRef,
    amount: u16,
    source: CardDefId,
) {
    get_slot_mut(state, owner, slot).modifiers.push(TimedModifier {
        kind: ModifierKind::DamageReductionNextTurn(amount),
        expiry: Expiry::UntilLeaveActiveOrEvolve {
            player: opponent(owner),
            turns_remaining: 1,
        },
        source_card: source,
    });
}

/// "Defending Pokémon's attacks do `amount` less damage next turn."
fn reduce_defender_output_next(
    state: &mut GameState,
    attacker: PlayerId,
    amount: u16,
    source: CardDefId,
) {
    let defender = opponent(attacker);
    state.players[defender as usize]
        .active
        .modifiers
        .push(TimedModifier {
            kind: ModifierKind::AttackDamageBonus(-(amount as i16)),
            expiry: Expiry::UntilLeaveActiveOrEvolve {
                player: defender,
                turns_remaining: 1,
            },
            source_card: source,
        });
}

fn cannot_retreat_defender_next(state: &mut GameState, attacker: PlayerId, source: CardDefId) {
    let defender = opponent(attacker);
    state.players[defender as usize]
        .active
        .modifiers
        .push(TimedModifier {
            kind: ModifierKind::CannotRetreat,
            expiry: Expiry::UntilLeaveActiveOrEvolve {
                player: defender,
                turns_remaining: 1,
            },
            source_card: source,
        });
}

fn cannot_attack_defender_next(state: &mut GameState, attacker: PlayerId, source: CardDefId) {
    let defender = opponent(attacker);
    state.players[defender as usize]
        .active
        .modifiers
        .push(TimedModifier {
            kind: ModifierKind::CannotAttack,
            expiry: Expiry::UntilLeaveActiveOrEvolve {
                player: defender,
                turns_remaining: 1,
            },
            source_card: source,
        });
}

fn cannot_attack_self_next(state: &mut GameState, attacker: PlayerId, source: CardDefId) {
    state.players[attacker as usize]
        .active
        .modifiers
        .push(TimedModifier {
            kind: ModifierKind::CannotAttack,
            expiry: Expiry::UntilLeaveActiveOrEvolve {
                player: attacker,
                turns_remaining: 2,
            },
            source_card: source,
        });
}

// ---------------------------------------------------------------------------
// Ability dispatch (activatable Pokémon Abilities)
// ---------------------------------------------------------------------------

#[inline]
fn deck_has(state: &GameState, player: PlayerId, filter: CardFilter) -> bool {
    let deck = state.players[player as usize].deck.as_slice();
    let mut i = 0usize;
    while i < deck.len() {
        if matches_card_filter(state.cards[deck[i] as usize].def_id, filter) {
            return true;
        }
        i += 1;
    }
    false
}

fn any_slot_damaged(state: &GameState, player: PlayerId, skip: Option<SlotRef>) -> bool {
    let mut s = 0usize;
    while s < MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        if Some(sref) != skip && !get_slot(state, player, sref).is_empty()
            && get_slot(state, player, sref).damage > 0
        {
            return true;
        }
        s += 1;
    }
    false
}

fn any_bench_has_energy(state: &GameState, player: PlayerId, et: EnergyType) -> bool {
    let mut b = 0usize;
    while b < MAX_BENCH {
        if energy_type_len(state, player, SlotRef::Bench(b as u8), et) > 0 {
            return true;
        }
        b += 1;
    }
    false
}

fn has_basic_of_type_in_play(state: &GameState, player: PlayerId, et: EnergyType) -> bool {
    let mut s = 0usize;
    while s < MAX_SLOTS {
        if let Some(d) = slot_def(state, player, SlotRef::from_index(s).unwrap()) {
            if d.stage == Stage::Basic && d.energy_type == et {
                return true;
            }
        }
        s += 1;
    }
    false
}

pub fn can_use_ability(
    state: &GameState,
    player: PlayerId,
    slot: SlotRef,
    def_id: CardDefId,
) -> bool {
    let pl = &state.players[player as usize];
    let p_slot = get_slot(state, player, slot);
    let turn = state.turn;
    let any_in_play = pl.has_any_pokemon_in_play();
    match def_id {
        VENUSAUR_EX_MEW_3 => {
            slot == SlotRef::Active
                && p_slot.ability_used_turn != turn
                && any_slot_damaged(state, player, None)
        }
        DODRIO_MEW_85 => {
            p_slot.ability_used_turn != turn
                && !pl.deck.is_empty()
                && p_slot.damage + 10 < core_query_max_hp(state, player, slot)
        }
        STARMIE_MEW_121 => {
            p_slot.ability_used_turn != turn
                && state.players[opponent(player) as usize].has_any_pokemon_in_play()
        }
        ARMAROUGE_SVI_41 => {
            slot == SlotRef::Active
                && any_bench_has_energy(state, player, EnergyType::Fire)
                && !p_slot.is_empty()
        }
        SLOWBRO_SVI_43 => any_slot_damaged(state, player, Some(slot)),
        QUAQUAVAL_SVI_54 => {
            p_slot.ability_used_turn != turn
                && hand_matches(state, player, CardFilter::BasicEnergy)
                && any_in_play
        }
        PAWMOT_SVI_76 => {
            p_slot.ability_used_turn != turn
                && deck_has(
                    state,
                    player,
                    CardFilter::BasicEnergyOfType(EnergyType::Lightning),
                )
        }
        MIRAIDON_EX_SVI_81 => {
            p_slot.ability_used_turn != turn
                && pl.first_empty_bench().is_some()
                && deck_has(state, player, CardFilter::BasicEnergyOfType(EnergyType::Lightning))
        }
        KORAIDON_EX_SVI_125 => {
            p_slot.ability_used_turn != turn
                && discard_count(
                    state,
                    player,
                    CardFilter::BasicEnergyOfType(EnergyType::Fighting),
                ) > 0
                && has_basic_of_type_in_play(state, player, EnergyType::Fighting)
        }
        MABOSSTIFF_SVI_137 | SHINX_PAL_68 => {
            p_slot.ability_used_turn != turn
                && state.players[opponent(player) as usize].bench_count() > 0
        }
        REVAVROOM_SVI_142 => {
            p_slot.ability_used_turn != turn
                && pl.hand.len() < 6
                && hand_matches(state, player, CardFilter::BasicEnergy)
                && !pl.deck.is_empty()
        }
        BLISSEY_SVI_145 => {
            p_slot.ability_used_turn != turn
                && !pl.active.is_empty()
                && !pl.active.conditions.is_empty()
        }
        SKWOVET_SVI_151 => {
            p_slot.ability_used_turn != turn && !pl.hand.is_empty() && !pl.deck.is_empty()
        }
        FORRETRESS_EX_PAL_5 => {
            p_slot.ability_used_turn != turn
                && deck_has(state, player, CardFilter::BasicEnergyOfType(EnergyType::Grass))
        }
        MEOWSCARADA_EX_PAL_15 => {
            p_slot.ability_used_turn != turn
                && hand_matches(
                    state,
                    player,
                    CardFilter::BasicEnergyOfType(EnergyType::Grass),
                )
                && state.players[opponent(player) as usize].bench_count() > 0
        }
        ORICORIO_PAL_33 => {
            p_slot.ability_used_turn != turn
                && match active_def(state, player) {
                    Some(d) => d.stage != Stage::Basic && pl.active.damage > 0,
                    None => false,
                }
        }
        BAXCALIBUR_PAL_60 => {
            hand_matches(
                state,
                player,
                CardFilter::BasicEnergyOfType(EnergyType::Water),
            ) && any_in_play
        }
        CHIEN_PAO_EX_PAL_61 => {
            slot == SlotRef::Active
                && p_slot.ability_used_turn != turn
                && deck_has(
                    state,
                    player,
                    CardFilter::BasicEnergyOfType(EnergyType::Water),
                )
        }
        GOTHITELLE_PAL_92 => {
            p_slot.ability_used_turn != turn
                && state.players[opponent(player) as usize].deck.len() > 0
        }
        TINKATON_PAL_105 => {
            p_slot.ability_used_turn != turn && !pl.hand.is_empty() && !pl.deck.is_empty()
        }
        PALDEAN_CLODSIRE_EX_PAL_130 => {
            p_slot.ability_used_turn != turn
                && state.stadium.is_some()
                && !state.players[opponent(player) as usize].active.is_empty()
                && !state.players[opponent(player) as usize]
                    .active
                    .conditions
                    .has(SC::POISONED)
        }
        HYDREIGON_PAL_140 => p_slot.ability_used_turn != turn && !pl.deck.is_empty(),
        DECIDUEYE_EX_OBF_15 => {
            p_slot.ability_used_turn != turn && pl.bench_count() > 0
        }
        TOGEKISS_OBF_85 => {
            p_slot.ability_used_turn != turn && pl.hand.len() < 8 && !pl.deck.is_empty()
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
    if !can_use_ability(state, player, slot, def_id) {
        return false;
    }
    let turn = state.turn;
    match def_id {
        VENUSAUR_EX_MEW_3 => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            primitives::heal_choice(state, player, SlotFilter::HasDamage, 60);
        }
        DODRIO_MEW_85 => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            add_damage(state, player, slot, 10);
            primitives::draw_cards(state, player, 1);
            state.pending.push(PendingStep::RunCheckState);
        }
        STARMIE_MEW_121 => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            primitives::place_damage_counters(state, player, opponent(player), 2, false);
            state.discard_pokemon_slot(player, slot);
            state.pending.push(PendingStep::RunCheckState);
        }
        ARMAROUGE_SVI_41 => {
            // Move one Fire Energy from a Benched Pokémon to the Active Spot.
            let mut src: Option<u8> = None;
            for b in 0..MAX_BENCH {
                if energy_type_len(state, player, SlotRef::Bench(b as u8), EnergyType::Fire) > 0 {
                    src = Some(b as u8);
                    break;
                }
            }
            if let Some(b) = src {
                if let Some(e) = get_slot_mut(state, player, SlotRef::Bench(b)).energies.pop() {
                    let active = get_slot_mut(state, player, SlotRef::Active);
                    if !active.energies.push(e) {
                        state.players[player as usize].discard.push(e);
                    }
                }
            }
        }
        SLOWBRO_SVI_43 => {
            // Move 1 damage counter from one of your other Pokémon onto this one.
            let mut src: Option<SlotRef> = None;
            for s in 0..MAX_SLOTS {
                let sref = SlotRef::from_index(s).unwrap();
                if sref != slot && get_slot(state, player, sref).damage > 0 {
                    src = Some(sref);
                    break;
                }
            }
            if let Some(sref) = src {
                heal_slot(state, player, sref, 10);
                add_damage(state, player, slot, 10);
                state.pending.push(PendingStep::RunCheckState);
            }
        }
        QUAQUAVAL_SVI_54 => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            attach_from_hand_to_best(state, player, CardFilter::BasicEnergy);
        }
        PAWMOT_SVI_76 => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            attach_from_deck_to_slot(
                state,
                player,
                CardFilter::BasicEnergyOfType(EnergyType::Lightning),
                slot,
                1,
            );
        }
        MIRAIDON_EX_SVI_81 => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            primitives::search_deck_to_bench(
                state,
                player,
                CardFilter::BasicPokemon,
                2,
                true,
            );
        }
        KORAIDON_EX_SVI_125 => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            // Attach up to 2 Basic {F} Energy from discard to a Basic {F} Pokémon.
            let mut target: Option<SlotRef> = None;
            for s in 0..MAX_SLOTS {
                let sref = SlotRef::from_index(s).unwrap();
                if let Some(d) = slot_def(state, player, sref) {
                    if d.stage == Stage::Basic && d.energy_type == EnergyType::Fighting {
                        target = Some(sref);
                        break;
                    }
                }
            }
            if let Some(t) = target {
                attach_from_discard_to_slot(
                    state,
                    player,
                    CardFilter::BasicEnergyOfType(EnergyType::Fighting),
                    t,
                    2,
                );
            }
        }
        MABOSSTIFF_SVI_137 | SHINX_PAL_68 => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            primitives::gust_switch_opponent(state, player);
        }
        REVAVROOM_SVI_142 => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            // Discard an Energy card from hand, then draw until 6.
            let mut idx: Option<usize> = None;
            for (i, &c) in state.players[player as usize].hand.as_slice().iter().enumerate() {
                let d = card_def(state.cards[c as usize].def_id);
                if d.kind == ct_core::types::CardKind::Energy {
                    idx = Some(i);
                    break;
                }
            }
            if let Some(i) = idx {
                if let Some(c) = state.players[player as usize].hand.remove_at(i) {
                    state.players[player as usize].discard.push(c);
                }
            }
            primitives::draw_up_to(state, player, 6);
        }
        BLISSEY_SVI_145 => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            state.players[player as usize].active.conditions.clear();
        }
        SKWOVET_SVI_151 => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            // Shuffle hand onto the bottom of the deck, then draw 1.
            let mut buf = [0u8; 60];
            let mut n = 0usize;
            while let Some(c) = state.players[player as usize].hand.pop() {
                buf[n] = c;
                n += 1;
            }
            if n > 1 {
                state.rng.shuffle(&mut buf[..n]);
            }
            state.push_to_deck_bottom(player, &buf[..n]);
            primitives::draw_cards(state, player, 1);
        }
        FORRETRESS_EX_PAL_5 => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            // Search up to 5 Basic {G} Energy and attach them, then this Pokémon is KO'd.
            let mut moved = 0u8;
            while moved < 5 {
                let mut found: Option<usize> = None;
                for (i, &c) in state.players[player as usize].deck.as_slice().iter().enumerate() {
                    if matches_card_filter(
                        state.cards[c as usize].def_id,
                        CardFilter::BasicEnergyOfType(EnergyType::Grass),
                    ) {
                        found = Some(i);
                        break;
                    }
                }
                let Some(i) = found else { break };
                let Some(card) = state.players[player as usize].deck.remove_at(i) else {
                    break;
                };
                let target = if !state.players[player as usize].active.is_empty() {
                    SlotRef::Active
                } else {
                    match bench_first_occupied(state, player) {
                        Some(b) => SlotRef::Bench(b),
                        None => SlotRef::Active,
                    }
                };
                if !get_slot_mut(state, player, target).energies.push(card) {
                    state.players[player as usize].discard.push(card);
                    break;
                }
                moved += 1;
            }
            let pl = &mut state.players[player as usize];
            let len = pl.deck.len();
            state.rng.shuffle(&mut pl.deck.as_mut_slice()[..len]);
            ko_slot(state, player, slot);
            state.pending.push(PendingStep::RunCheckState);
        }
        MEOWSCARADA_EX_PAL_15 => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            // Discard one Basic {G} Energy from hand (player choice), then
            // place 3 damage counters on 1 of the opponent's Benched Pokémon.
            primitives::place_damage_counters(state, player, opponent(player), 3, true);
            state.pending.push(PendingStep::DiscardHandFiltered {
                player,
                filter: CardFilter::BasicEnergyOfType(EnergyType::Grass),
                remaining: 1,
                allow_done: false,
            });
        }
        ORICORIO_PAL_33 => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            if !state.players[player as usize].active.is_empty() {
                heal_slot(state, player, SlotRef::Active, 20);
            }
        }
        BAXCALIBUR_PAL_60 => {
            attach_from_hand_to_best(
                state,
                player,
                CardFilter::BasicEnergyOfType(EnergyType::Water),
            );
        }
        CHIEN_PAO_EX_PAL_61 => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            primitives::search_deck_to_hand(
                state,
                player,
                CardFilter::BasicEnergyOfType(EnergyType::Water),
                2,
                true,
            );
        }
        GOTHITELLE_PAL_92 => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            // Look at the top 2 of the opponent's deck: put 1 on top, 1 on the bottom.
            let opp = opponent(player);
            let top = state.players[opp as usize].deck.pop();
            let second = state.players[opp as usize].deck.pop();
            if let Some(a) = top {
                if let Some(b) = second {
                    let _ = state.players[opp as usize].deck.push(b);
                    state.push_to_deck_bottom(opp, &[a]);
                } else {
                    let _ = state.players[opp as usize].deck.push(a);
                }
            }
        }
        TINKATON_PAL_105 => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            // Discard a card from hand (player choice), then draw 3.
            primitives::draw_cards(state, player, 3);
            state.pending.push(PendingStep::DiscardHand {
                player,
                remaining: 1,
            });
        }
        PALDEAN_CLODSIRE_EX_PAL_130 => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            state.players[opponent(player) as usize]
                .active
                .conditions
                .apply(SC::POISONED);
        }
        HYDREIGON_PAL_140 => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            let mut buf = [0u8; 3];
            let mut n = 0usize;
            while n < 3 {
                match state.players[player as usize].deck.pop() {
                    Some(c) => {
                        buf[n] = c;
                        n += 1;
                    }
                    None => break,
                }
            }
            let mut leftovers = [0u8; 3];
            let mut k = 0usize;
            for &c in &buf[..n] {
                let d = card_def(state.cards[c as usize].def_id);
                if d.kind == ct_core::types::CardKind::Energy {
                    if !attach_energy_card_to_best(state, player, c) {
                        leftovers[k] = c;
                        k += 1;
                    }
                } else {
                    leftovers[k] = c;
                    k += 1;
                }
            }
            for &c in &leftovers[..k] {
                state.players[player as usize].discard.push(c);
            }
        }
        DECIDUEYE_EX_OBF_15 => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            primitives::switch_self(state, player);
        }
        TOGEKISS_OBF_85 => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            primitives::draw_up_to(state, player, 8);
        }
        _ => return false,
    }
    true
}

/// Attach a specific Energy card from hand/deck limbo to the best own slot.
fn attach_energy_card_to_best(state: &mut GameState, player: PlayerId, card: u8) -> bool {
    let target = if !state.players[player as usize].active.is_empty() {
        SlotRef::Active
    } else {
        match bench_first_occupied(state, player) {
            Some(b) => SlotRef::Bench(b),
            None => return false,
        }
    };
    if get_slot_mut(state, player, target).energies.push(card) {
        true
    } else {
        state.players[player as usize].discard.push(card);
        true
    }
}

/// Attach up to `count` Basic Energy cards found among the top `look` cards of
/// the deck, then shuffle the rest back (Gloom / Vileplume / Tri Howl).
fn attach_energy_from_top_deck(state: &mut GameState, player: PlayerId, look: u8) {
    let mut buf = [0u8; 8];
    let mut n = 0usize;
    while n < look as usize {
        match state.players[player as usize].deck.pop() {
            Some(c) => {
                buf[n] = c;
                n += 1;
            }
            None => break,
        }
    }
    let mut leftover = [0u8; 8];
    let mut k = 0usize;
    for &c in &buf[..n] {
        let d = card_def(state.cards[c as usize].def_id);
        if d.kind == ct_core::types::CardKind::Energy
            && d.flags.contains(CardFlags::IS_BASIC_ENERGY)
            && attach_energy_card_to_best(state, player, c)
        {
            continue;
        }
        leftover[k] = c;
        k += 1;
    }
    // Shuffle the remainder back into the deck.
    for &c in &leftover[..k] {
        state.players[player as usize].deck.push(c);
    }
    let pl = &mut state.players[player as usize];
    let len = pl.deck.len();
    state.rng.shuffle(&mut pl.deck.as_mut_slice()[..len]);
}

pub fn on_evolve(state: &mut GameState, player: PlayerId, _slot: SlotRef, def_id: CardDefId) -> bool {
    match def_id {
        GLOOM_MEW_44 => {
            attach_energy_from_top_deck(state, player, 3);
            true
        }
        VILEPLUME_MEW_45 => {
            attach_energy_from_top_deck(state, player, 8);
            true
        }
        HYPNO_MEW_97 => {
            if !state.players[opponent(player) as usize].active.is_empty() {
                state.players[opponent(player) as usize]
                    .active
                    .conditions
                    .apply(SC::ASLEEP);
            }
            true
        }
        GYARADOS_MEW_130 => {
            discard_top_of_deck(state, player, 5);
            true
        }
        HAUNTER_MEW_93 => {
            move_discard_card_to_hand(state, opponent(player), opponent(player), CardFilter::Supporter)
        }
        ARBOLIVA_SVI_23 => {
            // Heal all damage from 1 of your Pokémon (most damaged).
            let mut best: Option<usize> = None;
            let mut best_dmg = 0u16;
            for s in 0..MAX_SLOTS {
                let sl = get_slot(state, player, SlotRef::from_index(s).unwrap());
                if !sl.is_empty() && sl.damage > best_dmg {
                    best_dmg = sl.damage;
                    best = Some(s);
                }
            }
            if let Some(s) = best {
                let sref = SlotRef::from_index(s).unwrap();
                get_slot_mut(state, player, sref).damage = 0;
                true
            } else {
                false
            }
        }
        MISMAGIUS_PAL_88 => move_opp_active_energy_to_bench(state, opponent(player)),
        PELIPPER_PAL_159 => {
            primitives::search_deck_to_hand(state, player, CardFilter::Supporter, 1, true);
            true
        }
        OCTILLERY_PAR_34 => {
            primitives::draw_cards(state, player, 3);
            true
        }
        MILOTIC_PAR_36 => {
            revive_basic_from_discard(state, opponent(player));
            revive_basic_from_discard(state, player);
            true
        }
        WUGTRIO_PAR_53 => {
            primitives::search_deck_to_hand(state, player, CardFilter::Tool, 3, true);
            true
        }
        _ => false,
    }
}

pub fn on_bench(state: &mut GameState, player: PlayerId, slot: SlotRef, def_id: CardDefId) -> bool {
    let _ = slot;
    match def_id {
        MAWILE_OBF_143 => {
            // Discard a Special Energy from the opponent's Active Pokémon.
            let defender = opponent(player);
            let mut found: Option<usize> = None;
            let energies = &get_slot(state, defender, SlotRef::Active).energies;
            for (i, &e) in energies.as_slice().iter().enumerate() {
                if !card_def(state.cards[e as usize].def_id)
                    .flags
                    .contains(CardFlags::IS_BASIC_ENERGY)
                {
                    found = Some(i);
                    break;
                }
            }
            let Some(i) = found else { return false };
            let card = get_slot_mut(state, defender, SlotRef::Active)
                .energies
                .remove_at(i);
            if let Some(c) = card {
                state.players[defender as usize].discard.push(c);
                return true;
            }
            false
        }
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// Attack dispatch
// ---------------------------------------------------------------------------

#[inline]
fn bench_has_id(state: &GameState, owner: PlayerId, id: CardDefId) -> bool {
    let mut i = 0usize;
    while i < MAX_BENCH {
        if let Some(top) = state.players[owner as usize].bench[i].top_card() {
            if card_def(state.cards[top as usize].def_id).id == id {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn bench_slot_with_id(state: &GameState, owner: PlayerId, id: CardDefId) -> Option<u8> {
    let mut i = 0usize;
    while i < MAX_BENCH {
        if let Some(top) = state.players[owner as usize].bench[i].top_card() {
            if card_def(state.cards[top as usize].def_id).id == id {
                return Some(i as u8);
            }
        }
        i += 1;
    }
    None
}

fn discard_count_any_id(state: &GameState, player: PlayerId, ids: &[CardDefId]) -> u16 {
    let mut n = 0u16;
    for &c in state.players[player as usize].discard.as_slice() {
        let id = card_def(state.cards[c as usize].def_id).id;
        if ids.contains(&id) {
            n += 1;
        }
    }
    n
}

fn in_play_count_any_id(state: &GameState, owner: PlayerId, ids: &[CardDefId]) -> u16 {
    let mut n = 0u16;
    let mut s = 0usize;
    while s < MAX_SLOTS {
        if let Some(d) = slot_def(state, owner, SlotRef::from_index(s).unwrap()) {
            if ids.contains(&d.id) {
                n += 1;
            }
        }
        s += 1;
    }
    n
}

fn in_play_count_with_ability(state: &GameState, owner: PlayerId) -> u16 {
    let mut n = 0u16;
    let mut s = 0usize;
    while s < MAX_SLOTS {
        if let Some(d) = slot_def(state, owner, SlotRef::from_index(s).unwrap()) {
            if d.flags.contains(CardFlags::HAS_ABILITY) {
                n += 1;
            }
        }
        s += 1;
    }
    n
}

fn bench_most_damaged_slot(state: &GameState, owner: PlayerId) -> Option<SlotRef> {
    let mut best: Option<u8> = None;
    let mut best_dmg = 0u16;
    let mut i = 0usize;
    while i < MAX_BENCH {
        let slot = &state.players[owner as usize].bench[i];
        if !slot.is_empty() && slot.damage > best_dmg {
            best_dmg = slot.damage;
            best = Some(i as u8);
        }
        i += 1;
    }
    match best {
        Some(b) => Some(SlotRef::Bench(b)),
        None => None,
    }
}

/// Move all Energy attached to the Active Spot onto the first occupied Bench slot.
fn move_all_active_energy_to_bench(state: &mut GameState, owner: PlayerId) -> bool {
    let Some(bench) = bench_first_occupied(state, owner) else {
        return false;
    };
    let mut moved = false;
    loop {
        let Some(e) = get_slot_mut(state, owner, SlotRef::Active).energies.pop() else {
            break;
        };
        if !get_slot_mut(state, owner, SlotRef::Bench(bench)).energies.push(e) {
            state.players[owner as usize].hand.push(e);
        }
        moved = true;
    }
    moved
}

/// Put `counters` damage counters on each of the opponent's Pokémon.
fn counters_each_opponent_pokemon(state: &mut GameState, attacker: PlayerId, counters: u16) {
    let defender = opponent(attacker);
    let dmg = counters.saturating_mul(10);
    if dmg > 0 {
        if !state.players[defender as usize].active.is_empty() {
            add_damage(state, defender, SlotRef::Active, dmg);
        }
        damage_to_bench_all(state, attacker, defender, dmg);
    }
}

fn discard_all_own_tools(state: &mut GameState, owner: PlayerId) -> u16 {
    let mut n = 0u16;
    let mut s = 0usize;
    while s < MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        loop {
            let tool = get_slot_mut(state, owner, sref).tools.pop();
            match tool {
                Some(t) => {
                    state.players[owner as usize].discard.push(t);
                    n += 1;
                }
                None => break,
            }
        }
        s += 1;
    }
    n
}

fn self_output_bonus_next(state: &mut GameState, attacker: PlayerId, amount: i16, source: CardDefId) {
    state.players[attacker as usize]
        .active
        .modifiers
        .push(TimedModifier {
            kind: ModifierKind::AttackDamageBonus(amount),
            expiry: Expiry::UntilLeaveActiveOrEvolve {
                player: attacker,
                turns_remaining: 3,
            },
            source_card: source,
        });
}

// CardDefIds referenced across shards (Abilities / attacks that name a card).
const ID_DARTRIX_SFA_4: CardDefId = 1327;
const ID_MAUSHOLD_PAR_155_EX: CardDefId = 925;
const ID_MAUSHOLD_SSP_158: CardDefId = 1683;
const ID_TATSUGIRI_PAR_141: CardDefId = 911;
const ID_TATSUGIRI_TWM_131: CardDefId = 1287;
const ID_TATSUGIRI_EX_SSP_142: CardDefId = 1667;
const ID_MAROWAK_SCR_73: CardDefId = 1456;
const ID_ALOLAN_MAROWAK_JTG_57: CardDefId = 1828;
const ID_LEFTOVERS_MEW_163: CardDefId = 181;

const UNITED_WINGS_IDS: [CardDefId; 4] = [
    WATTREL_PAL_80,
    MURKROW_PAL_131,
    FLAMIGO_PAL_170,
    ID_DARTRIX_SFA_4,
];
const MAUSHOLD_IDS: [CardDefId; 4] = [
    MAUSHOLD_SVI_161,
    MAUSHOLD_PAL_168,
    ID_MAUSHOLD_PAR_155_EX,
    ID_MAUSHOLD_SSP_158,
];
const TATSUGIRI_IDS: [CardDefId; 4] = [
    TATSUGIRI_SVI_62,
    ID_TATSUGIRI_PAR_141,
    ID_TATSUGIRI_TWM_131,
    ID_TATSUGIRI_EX_SSP_142,
];

pub fn execute_attack(
    state: &mut GameState,
    attacker: PlayerId,
    def_id: CardDefId,
    attack_idx: usize,
) -> bool {
    let defender = opponent(attacker);
    let base = card_def(def_id).attacks[attack_idx].damage;
    match (def_id, attack_idx) {
        (GLIMMET_PAL_124, 0) => {
            primitives::search_deck_evolve(state, attacker, SlotRef::Active);
            true
        }
        (PIDGEY_MEW_16, 0) => {
            primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 2, true);
            true
        }
        (MEW_EX_MEW_151, 0) => {
            if let Some(top) = get_slot(state, defender, SlotRef::Active).top_card() {
                let source = state.cards[top as usize].def_id;
                state.pending.push(PendingStep::ChooseAttack {
                    player: attacker,
                    source_def: source,
                });
            }
            true
        }
        (FROSLASS_EX_PAR_3, 0) => {
            state.deal_active_damage(attacker, base);
            primitives::snipe_bench_target(state, attacker, 20);
            true
        }
        (ORTHWORM_PAL_151, 0) => {
            state.deal_active_damage(attacker, base);
            primitives::snipe_bench_target(state, attacker, 30);
            true
        }
        (DECIDUEYE_EX_OBF_15, 0) => {
            state.deal_active_damage(attacker, base);
            primitives::snipe_bench_target(state, attacker, 30);
            true
        }
        (PALAFIN_OBF_62, 0) => {
            state.deal_active_damage(attacker, base);
            primitives::snipe_bench_target(state, attacker, 30);
            true
        }
        // Justice Kick: does nothing unless this Pokémon moved from the Bench
        // to the Active Spot this turn.
        (PALAFIN_OBF_62, 1) => {
            if state.players[attacker as usize]
                .active
                .moved_to_active_turn
                == state.turn
            {
                state.deal_active_damage(attacker, base);
            }
            true
        }
        (1104, 0) => {
            state.deal_active_damage(attacker, base);
            primitives::snipe_bench_target(state, attacker, 30);
            true
        }
        // Attack-lock text: choose one of the Defending Pokémon's attacks.
        (MEDICHAM_SVI_111, 0) | (ORANGURU_PAL_94, 0) => {
            state.deal_active_damage(attacker, base);
            if let Some(top) = get_slot(state, defender, SlotRef::Active).top_card() {
                let source = state.cards[top as usize].def_id;
                state.pending.push(PendingStep::ChooseAttackLock {
                    player: attacker,
                    source_def: source,
                });
            }
            true
        }
        // ------------------------------------------------------------------
        // MEW (151)
        // ------------------------------------------------------------------
        (VENUSAUR_EX_MEW_3, 0) => {
            state.deal_active_damage(attacker, base);
            let a = &mut state.players[defender as usize].active.conditions;
            a.apply(SC::CONFUSED);
            a.apply(SC::POISONED);
            true
        }
        (CHARMANDER_MEW_4, 0) => {
            // Discard a Stadium in play.
            if let Some((_, inst)) = state.stadium.take() {
                let owner = state.cards[inst as usize].owner;
                state.players[owner as usize].discard.push(inst);
            }
            true
        }
        (CHARIZARD_EX_MEW_6, 0) => {
            let bonus = if state.players[attacker as usize].active.damage > 0 {
                100
            } else {
                0
            };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (SQUIRTLE_MEW_7, 0) => {
            if state.rng.flip_coin() {
                prevent_damage_to_self_next(state, attacker, def_id);
            }
            true
        }
        (WARTORTLE_MEW_8, 0) => {
            primitives::recover_from_discard_to_hand(
                state,
                attacker,
                CardFilter::BasicEnergyOfType(EnergyType::Water),
                3,
                true,
            );
            true
        }
        (BLASTOISE_EX_MEW_9, 0) => {
            state.pending.push(PendingStep::DiscardHandForDamage {
                player: attacker,
                filter: CardFilter::BasicEnergyOfType(EnergyType::Water),
                remaining: 2,
                allow_done: true,
                base: 0,
                per_count: 140,
                draw_per: 0,
                discarded: 0,
            });
            true
        }
        (CATERPIE_MEW_10, 0) => {
            let mut bonus = 0;
            if let Some(d) = opp_active_def(state, attacker) {
                if d.energy_type == EnergyType::Grass {
                    bonus = 30;
                }
            }
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (METAPOD_MEW_11, 1) => {
            if state.rng.flip_coin() {
                prevent_damage_to_self_next(state, attacker, def_id);
            }
            true
        }
        (BUTTERFREE_MEW_12, 0) => {
            state.deal_active_damage(attacker, base);
            primitives::gust_switch_opponent(state, attacker);
            true
        }
        (BUTTERFREE_MEW_12, 1) => {
            if state.players[defender as usize].bench_count() == 0 {
                return true;
            }
            if let Some(b) = bench_first_occupied(state, defender) {
                shuffle_slot_into_deck(state, defender, SlotRef::Bench(b));
                shuffle_slot_into_deck(state, attacker, SlotRef::Active);
                state.pending.push(PendingStep::RunCheckState);
            }
            true
        }
        (BEEDRILL_MEW_15, 0) => {
            let empty_hand = state.players[attacker as usize].hand.is_empty();
            let mut dmg = base;
            if empty_hand {
                dmg += 120;
            }
            state.deal_active_damage(attacker, dmg);
            if empty_hand {
                let a = &mut state.players[defender as usize].active.conditions;
                a.apply(SC::PARALYZED);
                a.apply(SC::POISONED);
            }
            true
        }
        (PIDGEOT_MEW_18, 1) => {
            if state.rng.flip_coin() {
                state.deal_active_damage(attacker, base);
                prevent_damage_to_self_next(state, attacker, def_id);
            }
            true
        }
        (FEAROW_MEW_22, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::Any, 3, true);
            true
        }
        (EKANS_MEW_23, 0) => {
            state.deal_active_damage(attacker, base);
            if state.rng.flip_coin() {
                discard_energy_from(state, defender, SlotRef::Active);
            }
            true
        }
        (ARBOK_EX_MEW_24, 1) => {
            state.deal_active_damage(attacker, base);
            state
                .pending
                .push(PendingStep::DiscardHand { player: defender, remaining: 2 });
            true
        }
        (PIKACHU_MEW_25, 0) => {
            primitives::search_deck_and_attach(
                state,
                attacker,
                CardFilter::BasicEnergyOfType(EnergyType::Lightning),
                SlotFilter::Any,
                1,
                true,
            );
            true
        }
        (RAICHU_MEW_26, 0) => {
            primitives::search_deck_and_attach(
                state,
                attacker,
                CardFilter::BasicEnergyOfType(EnergyType::Lightning),
                SlotFilter::Any,
                2,
                true,
            );
            true
        }
        (RAICHU_MEW_26, 1) => {
            state.deal_active_damage(attacker, base);
            discard_all_energy_from(state, attacker, SlotRef::Active);
            true
        }
        (SANDSLASH_MEW_28, 1) => {
            let bonus = if state.players[defender as usize].active.damage > 0 {
                100
            } else {
                0
            };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (NIDORINA_MEW_30, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::AnyPokemon, 3, true);
            true
        }
        (CLEFABLE_MEW_36, 0) => {
            primitives::gust_switch_opponent(state, attacker);
            true
        }
        (NINETALES_EX_MEW_38, 1) => {
            let bonus = if state.players[attacker as usize].hand.len()
                == state.players[defender as usize].hand.len()
            {
                140
            } else {
                0
            };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (JIGGLYPUFF_MEW_39, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::Supporter, 1, true);
            true
        }
        (WIGGLYTUFF_EX_MEW_40, 0) => {
            let bonus = if state.players[attacker as usize].supporter_played_turn == state.turn {
                90
            } else {
                0
            };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (GOLBAT_MEW_42, 0) => {
            primitives::snipe_any_target(state, attacker, 40);
            true
        }
        (PARASECT_MEW_47, 0) => {
            let mut heads = 0u8;
            for _ in 0..2 {
                if state.rng.flip_coin() {
                    heads += 1;
                }
            }
            primitives::search_deck_to_bench(
                state,
                attacker,
                CardFilter::BasicPokemon,
                heads,
                true,
            );
            true
        }
        (VENOMOTH_MEW_49, 0) => {
            state.deal_active_damage(attacker, base);
            state.players[defender as usize].active.conditions.apply(SC::CONFUSED);
            primitives::apply_item_lock_next_turn(state, attacker, def_id);
            true
        }
        (MEOWTH_MEW_52, 0) => {
            if state.rng.flip_coin() {
                primitives::gust_switch_opponent(state, attacker);
            }
            true
        }
        (GOLDUCK_MEW_55, 0) => {
            primitives::recover_from_discard_to_hand(
                state,
                attacker,
                CardFilter::AnyPokemon,
                4,
                true,
            );
            true
        }
        (MANKEY_MEW_56, 0) => {
            if state.rng.flip_coin() {
                state.deal_active_damage(attacker, base + 20);
            } else {
                state.deal_active_damage(attacker, base);
                add_damage(state, attacker, SlotRef::Active, 20);
            }
            true
        }
        (PRIMEAPE_MEW_57, 0) => {
            state.deal_active_damage(attacker, base);
            state.players[attacker as usize].active.conditions.apply(SC::CONFUSED);
            true
        }
        (PRIMEAPE_MEW_57, 1) => {
            if state.players[attacker as usize].active.conditions.has(SC::CONFUSED) {
                state.deal_active_damage(attacker, base);
            }
            true
        }
        (GROWLITHE_MEW_58, 0) => {
            state.deal_active_damage(attacker, base);
            // Discard a Water Energy from the opponent's Active.
            let mut found: Option<usize> = None;
            let energies = &get_slot(state, defender, SlotRef::Active).energies;
            for (i, &e) in energies.as_slice().iter().enumerate() {
                if card_def(state.cards[e as usize].def_id).energy_type == EnergyType::Water {
                    found = Some(i);
                    break;
                }
            }
            if let Some(i) = found {
                if let Some(c) = get_slot_mut(state, defender, SlotRef::Active)
                    .energies
                    .remove_at(i)
                {
                    state.players[defender as usize].discard.push(c);
                }
            }
            true
        }
        (ARCANINE_MEW_59, 0) => {
            state.deal_active_damage(attacker, base);
            attach_from_discard_to_slot(
                state,
                attacker,
                CardFilter::BasicEnergyOfType(EnergyType::Fire),
                SlotRef::Active,
                2,
            );
            true
        }
        (ARCANINE_MEW_59, 1) => {
            state.deal_active_damage(attacker, base);
            discard_n_energy_from(state, attacker, SlotRef::Active, 2);
            true
        }
        (ALAKAZAM_EX_MEW_65, 1) => {
            state.deal_active_damage(attacker, base);
            true
        }
        (TENTACRUEL_MEW_73, 1) => {
            let mut heads = 0u16;
            let mut first_tails = false;
            let mut first = true;
            loop {
                let heads_flip = state.rng.flip_coin();
                if heads_flip {
                    heads += 1;
                } else {
                    if first {
                        first_tails = true;
                    }
                    break;
                }
                first = false;
                if heads >= 20 {
                    break;
                }
            }
            state.deal_active_damage(attacker, base * heads);
            if first_tails {
                state.players[defender as usize].active.conditions.apply(SC::CONFUSED);
            }
            true
        }
        (GOLEM_EX_MEW_76, 0) => {
            state.deal_active_damage(attacker, base);
            self_output_bonus_next(state, attacker, 120, def_id);
            true
        }
        (GOLEM_EX_MEW_76, 1) => {
            deal_ignoring_resistance(state, attacker, base);
            true
        }
        (SLOWPOKE_MEW_79, 0) => {
            heal_slot(state, attacker, SlotRef::Active, 30);
            state.players[attacker as usize].active.conditions.clear();
            true
        }
        (SLOWBRO_MEW_80, 0) => {
            state.players[attacker as usize].active.conditions.apply(SC::ASLEEP);
            state.players[defender as usize].active.conditions.apply(SC::ASLEEP);
            true
        }
        (SLOWBRO_MEW_80, 1) => {
            let played = state.players[attacker as usize].active.played_turn;
            if played != state.turn {
                state.deal_active_damage(attacker, base);
            }
            true
        }
        (MAGNETON_MEW_82, 0) => {
            primitives::recover_from_discard_to_hand(state, attacker, CardFilter::Item, 2, true);
            true
        }
        (DEWGONG_MEW_87, 0) => {
            primitives::snipe_any_target(state, attacker, 50);
            primitives::snipe_any_target(state, attacker, 50);
            true
        }
        (GENGAR_MEW_94, 0) => {
            let hand = state.players[defender as usize].hand.as_slice();
            let mut n = 0u16;
            let mut i = 0usize;
            while i < hand.len() {
                if card_def(state.cards[hand[i] as usize].def_id).kind
                    == ct_core::types::CardKind::Trainer
                {
                    n += 1;
                }
                i += 1;
            }
            state.deal_active_damage(attacker, base * n);
            true
        }
        (GENGAR_MEW_94, 1) => {
            state.deal_active_damage(attacker, base);
            primitives::place_damage_counters(state, attacker, defender, 3, true);
            true
        }
        (ONIX_MEW_95, 0) => {
            let mut count = 0u16;
            for _ in 0..5 {
                let Some(c) = state.players[attacker as usize].deck.pop() else {
                    break;
                };
                let d = card_def(state.cards[c as usize].def_id);
                if d.kind == ct_core::types::CardKind::Pokemon && d.retreat_cost == 4 {
                    count += 1;
                }
                state.players[attacker as usize].discard.push(c);
            }
            state.deal_active_damage(attacker, base * count);
            true
        }
        (KRABBY_MEW_98, 0) => {
            if state.rng.flip_coin() {
                primitives::search_deck_and_attach(
                    state,
                    attacker,
                    CardFilter::BasicEnergyOfType(EnergyType::Water),
                    SlotFilter::Any,
                    2,
                    true,
                );
            }
            true
        }
        (ELECTRODE_MEW_101, 0) => {
            let n = discard_all_own_tools(state, attacker);
            state.deal_active_damage(attacker, base + 40 * n);
            true
        }
        (EXEGGUTOR_MEW_103, 0) => {
            let n = energy_len(state, defender, SlotRef::Active);
            state.deal_active_damage(attacker, base + 30 * n);
            true
        }
        (HITMONLEE_MEW_106, 0) => {
            deal_raw_to_defender(state, attacker, 10);
            damage_to_bench_all(state, attacker, defender, 10);
            primitives::switch_self(state, attacker);
            true
        }
        (HITMONCHAN_MEW_107, 0) => {
            state.deal_active_damage(attacker, base);
            self_output_bonus_next(state, attacker, 60, def_id);
            true
        }
        (LICKITUNG_MEW_108, 0) => {
            state.deal_active_damage(attacker, base);
            cannot_attack_defender_next(state, attacker, def_id);
            true
        }
        (WEEZING_MEW_110, 0) => {
            state.deal_active_damage(attacker, base);
            damage_to_bench_all(state, attacker, defender, 10);
            true
        }
        (RHYHORN_MEW_111, 0) => {
            state.deal_active_damage(attacker, base);
            primitives::gust_switch_opponent(state, attacker);
            true
        }
        (SEAKING_MEW_119, 0) => {
            state.deal_active_damage(attacker, base);
            if state.rng.flip_coin() {
                prevent_damage_to_self_next(state, attacker, def_id);
            }
            true
        }
        (SEAKING_MEW_119, 1) => {
            let n = energy_type_len(state, attacker, SlotRef::Active, EnergyType::Water);
            state.deal_active_damage(attacker, base + 30 * n);
            true
        }
        (STARYU_MEW_120, 0) => {
            deal_raw_to_defender(state, attacker, base);
            true
        }
        (MR_MIME_MEW_122, 0) => {
            primitives::place_damage_counters(state, attacker, defender, 3, false);
            true
        }
        (SCYTHER_MEW_123, 0) => {
            state.deal_active_damage(attacker, base);
            if let Some(b) = bench_first_occupied(state, attacker) {
                attach_from_discard_to_slot(
                    state,
                    attacker,
                    CardFilter::BasicEnergyOfType(EnergyType::Grass),
                    SlotRef::Bench(b),
                    1,
                );
            }
            true
        }
        (JYNX_EX_MEW_124, 0) => {
            if state.players[defender as usize].active.conditions.has(SC::ASLEEP) {
                ko_slot(state, defender, SlotRef::Active);
            }
            true
        }
        (ELECTABUZZ_MEW_125, 0) => {
            let bonus = if bench_has_id(state, attacker, MAGMAR_MEW_126) {
                40
            } else {
                0
            };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (MAGMAR_MEW_126, 1) => {
            let bonus = if bench_has_id(state, attacker, ELECTABUZZ_MEW_125) {
                80
            } else {
                0
            };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (PINSIR_MEW_127, 1) => {
            let bonus = if state.players[attacker as usize].prizes_left()
                > state.players[defender as usize].prizes_left()
            {
                90
            } else {
                0
            };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (TAUROS_MEW_128, 0) => {
            primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 1, true);
            true
        }
        (MAGIKARP_MEW_129, 0) => {
            let mut heads = 0u8;
            while heads < 20 && state.rng.flip_coin() {
                heads += 1;
            }
            if heads > 0 {
                primitives::draw_cards(state, attacker, heads);
            }
            true
        }
        (GYARADOS_MEW_130, 0) => {
            state.deal_active_damage(attacker, base);
            discard_energy_from(state, defender, SlotRef::Active);
            true
        }
        (LAPRAS_MEW_131, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::AnyPokemon, 2, true);
            true
        }
        (EEVEE_MEW_133, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::AnyPokemon, 3, true);
            true
        }
        (VAPOREON_MEW_134, 1) => {
            let bonus = match opp_active_def(state, attacker) {
                Some(d) if d.flags.contains(CardFlags::IS_EX) => 90,
                _ => 0,
            };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (JOLTEON_MEW_135, 0) => {
            primitives::snipe_any_target(state, attacker, 30);
            true
        }
        (JOLTEON_MEW_135, 1) => {
            let bonus = match opp_active_def(state, attacker) {
                Some(d) if d.flags.contains(CardFlags::IS_EX) => 90,
                _ => 0,
            };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (FLAREON_MEW_136, 0) => {
            state.deal_active_damage(attacker, base);
            if state.rng.flip_coin() {
                discard_energy_from(state, defender, SlotRef::Active);
            }
            true
        }
        (FLAREON_MEW_136, 1) => {
            let bonus = match opp_active_def(state, attacker) {
                Some(d) if d.flags.contains(CardFlags::IS_EX) => 90,
                _ => 0,
            };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (OMANYTE_MEW_138, 0) => {
            state.deal_active_damage(attacker, base);
            bounce_energy_to_hand(state, defender, SlotRef::Active);
            true
        }
        (OMASTAR_MEW_139, 0) => {
            state.deal_active_damage(attacker, base);
            // 30 damage to 2 of the opponent's Benched Pokémon.
            let mut hits = 0u8;
            let mut b = 0usize;
            while b < MAX_BENCH && hits < 2 {
                let sref = SlotRef::Bench(b as u8);
                if !get_slot(state, defender, sref).is_empty() {
                    if let Some(f) =
                        resolve_put_damage_hooks(state, attacker, defender, sref, 30, true)
                    {
                        add_damage(state, defender, sref, f);
                    }
                    hits += 1;
                }
                b += 1;
            }
            true
        }
        (ARTICUNO_MEW_144, 0) => {
            state.deal_active_damage(attacker, base);
            damage_to_bench_all(state, attacker, defender, 10);
            true
        }
        (MOLTRES_MEW_146, 0) => {
            discard_n_energy_from(state, attacker, SlotRef::Active, 2);
            primitives::place_damage_counters(state, attacker, defender, 12, true);
            true
        }
        (DRAGONITE_MEW_149, 0) => {
            state.deal_active_damage(attacker, base);
            discard_top_of_deck(state, attacker, 2);
            true
        }
        // ------------------------------------------------------------------
        // SVI
        // ------------------------------------------------------------------
        (HERACROSS_SVI_2, 0) => {
            let n = core_query_retreat_cost(state, defender) as u16;
            state.deal_active_damage(attacker, base + 30 * n);
            true
        }
        (TROPIUS_SVI_7, 0) => {
            primitives::heal_choice(state, attacker, SlotFilter::BenchHasDamage, 60);
            true
        }
        (VIVILLON_SVI_10, 0) => {
            state.deal_active_damage(attacker, base);
            if state.rng.flip_coin() {
                state.players[defender as usize].active.conditions.apply(SC::ASLEEP);
            }
            true
        }
        (MEOWSCARADA_SVI_15, 0) => {
            state.deal_active_damage(attacker, base);
            primitives::choose_attached_card(
                state,
                attacker,
                defender,
                SlotRef::Active,
                false,
                true,
                true,
                None,
                true,
                AttachedCardDest::Hand,
            );
            true
        }
        (TAROUNTULA_SVI_16, 0) => {
            if state.rng.flip_coin() {
                primitives::gust_switch_opponent(state, attacker);
            }
            true
        }
        (SPIDOPS_EX_SVI_19, 0) => {
            let n = core_query_retreat_cost(state, defender) as u16;
            state.deal_active_damage(attacker, base + 30 * n);
            true
        }
        (SMOLIV_SVI_21, 0) => {
            primitives::heal_choice(state, attacker, SlotFilter::HasDamage, 30);
            true
        }
        (TOEDSCRUEL_SVI_26, 0) => {
            state.deal_active_damage(attacker, base);
            primitives::move_opponent_energy_choice(
                state,
                attacker,
                defender,
                Some(SlotRef::Active),
                None,
                1,
                true,
            );
            true
        }
        (CAPSAKID_SVI_28, 0) => {
            primitives::search_deck_and_attach_slot(
                state,
                attacker,
                CardFilter::BasicEnergyOfType(EnergyType::Fire),
                SlotRef::Active,
                1,
                true,
            );
            true
        }
        (SCOVILLAIN_SVI_29, 1) => {
            let bonus =
                if energy_type_len(state, attacker, SlotRef::Active, EnergyType::Fire) > 0 {
                    90
                } else {
                    0
                };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (GROWLITHE_SVI_31, 0) => {
            primitives::search_deck_and_attach_slot(
                state,
                attacker,
                CardFilter::BasicEnergyOfType(EnergyType::Fire),
                SlotRef::Active,
                2,
                true,
            );
            true
        }
        (ARCANINE_EX_SVI_32, 1) => {
            state.deal_active_damage(attacker, base);
            discard_n_energy_from(state, attacker, SlotRef::Active, 2);
            true
        }
        (TORKOAL_SVI_35, 1) => {
            let n = energy_type_len(state, attacker, SlotRef::Active, EnergyType::Fire);
            let mut heads = 0u16;
            let mut i = 0u16;
            while i < n {
                if state.rng.flip_coin() {
                    heads += 1;
                }
                i += 1;
            }
            state.deal_active_damage(attacker, base * heads);
            true
        }
        (SKELEDIRGE_SVI_38, 0) => {
            state.deal_active_damage(attacker, base);
            primitives::accelerate_energy_from_discard(
                state,
                attacker,
                CardFilter::BasicEnergy,
                SlotFilter::Any,
                2,
                0,
                0,
                true,
            );
            true
        }
        (SLOWPOKE_SVI_42, 0) => {
            state.players[attacker as usize].active.conditions.apply(SC::ASLEEP);
            heal_slot(state, attacker, SlotRef::Active, 30);
            true
        }
        (MAGIKARP_SVI_44, 0) => {
            if state.rng.flip_coin() {
                primitives::snipe_any_target(state, attacker, 10);
            }
            true
        }
        (GYARADOS_EX_SVI_45, 1) => {
            let bonus = if state.players[defender as usize].active.damage > 0 {
                180
            } else {
                0
            };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (FLOATZEL_SVI_47, 0) => {
            let n = energy_type_len(state, attacker, SlotRef::Active, EnergyType::Water);
            state.deal_active_damage(attacker, base + 20 * n);
            true
        }
        (BRUXISH_SVI_51, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::BasicEnergy, 3, true);
            true
        }
        (WIGLETT_SVI_55, 0) => {
            state.deal_active_damage(attacker, base);
            if state.rng.flip_coin() {
                prevent_damage_to_self_next(state, attacker, def_id);
            }
            true
        }
        (WIGLETT_SVI_56, 0) => {
            if state.rng.flip_coin() {
                discard_top_of_deck(state, defender, 1);
            }
            true
        }
        (WUGTRIO_SVI_57, 1) => {
            let mut heads = 0u8;
            for _ in 0..3 {
                if state.rng.flip_coin() {
                    heads += 1;
                }
            }
            if heads > 0 {
                discard_top_of_deck(state, defender, heads.saturating_mul(3));
            }
            true
        }
        (CETITAN_SVI_60, 1) => {
            let counters = counters_on(state, attacker, SlotRef::Active);
            state.deal_active_damage(attacker, base.saturating_sub(20 * counters));
            true
        }
        (DONDOZO_SVI_61, 0) => {
            let n = discard_count_any_id(state, attacker, &TATSUGIRI_IDS);
            state.deal_active_damage(attacker, base * n);
            true
        }
        (TATSUGIRI_SVI_62, 0) => {
            // Attach up to 2 Basic {W} Energy from deck to 1 of your Basic Pokémon.
            let mut target: Option<SlotRef> = None;
            for s in 0..MAX_SLOTS {
                let sref = SlotRef::from_index(s).unwrap();
                if let Some(d) = slot_def(state, attacker, sref) {
                    if d.stage == Stage::Basic {
                        target = Some(sref);
                        break;
                    }
                }
            }
            if let Some(t) = target {
                attach_from_deck_to_slot(
                    state,
                    attacker,
                    CardFilter::BasicEnergyOfType(EnergyType::Water),
                    t,
                    2,
                );
            }
            true
        }
        (TATSUGIRI_SVI_62, 1) => {
            state.deal_active_damage(attacker, base);
            return_slot_to_hand(state, attacker, SlotRef::Active);
            state.pending.push(PendingStep::RunCheckState);
            true
        }
        (MAGNEZONE_EX_SVI_65, 0) => {
            let n = total_energy_in_play(state, defender);
            state.deal_active_damage(attacker, base * n);
            true
        }
        (PACHIRISU_SVI_68, 0) => {
            let mut n = 0u16;
            for b in 0..MAX_BENCH {
                if let Some(top) = state.players[attacker as usize].bench[b].top_card() {
                    if card_def(state.cards[top as usize].def_id).energy_type
                        == EnergyType::Lightning
                    {
                        n += 1;
                    }
                }
            }
            deal_raw_to_defender(state, attacker, base + 20 * n);
            true
        }
        (ROTOM_SVI_69, 0) => {
            primitives::snipe_any_target(state, attacker, 20);
            true
        }
        (ROTOM_SVI_70, 0) => {
            primitives::recover_from_discard_to_hand(state, attacker, CardFilter::Item, 1, true);
            true
        }
        (TOXTRICITY_SVI_72, 0) => {
            // Choose 2 random cards from the opponent's hand, shuffle them into their deck.
            let mut i = 0u8;
            while i < 2 {
                if !shuffle_random_from_hand(state, defender) {
                    break;
                }
                i += 1;
            }
            true
        }
        (PAWMOT_SVI_76, 0) => {
            state.deal_active_damage(attacker, base);
            discard_all_energy_from(state, attacker, SlotRef::Active);
            true
        }
        (KILOWATTREL_SVI_79, 0) => {
            primitives::snipe_any_target(state, attacker, 50);
            true
        }
        (KILOWATTREL_SVI_79, 1) => {
            state.deal_active_damage(attacker, base);
            // Discard a Lightning Energy from this Pokémon.
            let mut found: Option<usize> = None;
            let energies = &get_slot(state, attacker, SlotRef::Active).energies;
            for (i, &e) in energies.as_slice().iter().enumerate() {
                if card_def(state.cards[e as usize].def_id).energy_type == EnergyType::Lightning {
                    found = Some(i);
                    break;
                }
            }
            if let Some(i) = found {
                if let Some(c) = get_slot_mut(state, attacker, SlotRef::Active)
                    .energies
                    .remove_at(i)
                {
                    state.players[attacker as usize].discard.push(c);
                }
            }
            true
        }
        (DROWZEE_SVI_82, 0) => {
            primitives::gust_switch_opponent(state, attacker);
            state.players[defender as usize].active.conditions.apply(SC::ASLEEP);
            true
        }
        (KIRLIA_SVI_85, 1) => {
            let n = energy_len(state, defender, SlotRef::Active);
            state.deal_active_damage(attacker, base + 20 * n);
            true
        }
        (SHUPPET_SVI_87, 0) => {
            state.deal_active_damage(attacker, base);
            if state.rng.flip_coin() {
                primitives::apply_item_lock_next_turn(state, attacker, def_id);
            }
            true
        }
        (BANETTE_EX_SVI_88, 0) => {
            state.deal_active_damage(attacker, base);
            primitives::apply_item_lock_next_turn(state, attacker, def_id);
            true
        }
        (BANETTE_EX_SVI_88, 1) => {
            let hand = state.players[defender as usize].hand.as_slice();
            let mut n = 0u16;
            let mut i = 0usize;
            while i < hand.len() {
                if card_def(state.cards[hand[i] as usize].def_id).kind
                    == ct_core::types::CardKind::Trainer
                {
                    n += 1;
                }
                i += 1;
            }
            state.deal_active_damage(attacker, base * n);
            true
        }
        (DRIFBLIM_SVI_90, 1) => {
            primitives::place_damage_counters(state, attacker, defender, 8, false);
            true
        }
        (FLOETTE_SVI_92, 0) => {
            if state.rng.flip_coin() {
                state.deal_active_damage(attacker, base + 30);
                heal_slot(state, attacker, SlotRef::Active, 30);
            } else {
                state.deal_active_damage(attacker, base);
            }
            true
        }
        (FLORGES_SVI_93, 0) => {
            state.deal_active_damage(attacker, base);
            reduce_defender_output_next(state, attacker, 30, def_id);
            true
        }
        (DEDENNE_SVI_94, 0) => {
            state.deal_active_damage(attacker, base);
            if state.rng.flip_coin() {
                discard_energy_from(state, defender, SlotRef::Active);
            }
            true
        }
        (ESPATHRA_SVI_103, 1) => {
            let n = energy_len(state, defender, SlotRef::Active);
            state.deal_active_damage(attacker, base + 50 * n);
            true
        }
        (GREAVARD_SVI_104, 0) => {
            let n = discard_pokemon_of_type(state, attacker, EnergyType::Psychic);
            state.deal_active_damage(attacker, base * n);
            true
        }
        (GREAVARD_SVI_105, 0) => {
            // Reveal opponent's hand; put a Supporter from it on the bottom of their deck.
            let mut found: Option<usize> = None;
            for (i, &c) in state.players[defender as usize].hand.as_slice().iter().enumerate() {
                let d = card_def(state.cards[c as usize].def_id);
                if d.kind == ct_core::types::CardKind::Trainer
                    && d.trainer_kind == Some(ct_core::types::TrainerKind::Supporter)
                {
                    found = Some(i);
                    break;
                }
            }
            if let Some(i) = found {
                if let Some(c) = state.players[defender as usize].hand.remove_at(i) {
                    state.push_to_deck_bottom(defender, &[c]);
                }
            }
            true
        }
        (HOUNDSTONE_SVI_106, 0) => {
            let n = discard_pokemon_of_type(state, attacker, EnergyType::Psychic);
            state.deal_active_damage(attacker, base + 10 * n);
            true
        }
        (ANNIHILAPE_SVI_109, 0) => {
            let taken = (6usize).saturating_sub(state.players[defender as usize].prizes_left());
            state.deal_active_damage(attacker, base * (taken as u16));
            true
        }
        (MEDITITE_SVI_110, 0) => {
            deal_ignoring_resistance(state, attacker, base);
            true
        }
        (KROKOROK_SVI_116, 0) => {
            let bonus = if state.players[defender as usize].prizes_left() == 1 {
                90
            } else {
                0
            };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (KROOKODILE_SVI_117, 0) => {
            let mut heads = 0u8;
            while heads < 20 && state.rng.flip_coin() {
                heads += 1;
            }
            let mut i = 0u8;
            while i < heads {
                if !discard_energy_from(state, defender, SlotRef::Active) {
                    break;
                }
                i += 1;
            }
            true
        }
        (KROOKODILE_SVI_117, 1) => {
            state.deal_active_damage(attacker, base);
            damage_to_own_bench_all(state, attacker, 30);
            true
        }
        (SANDACONDA_SVI_120, 1) => {
            let n = discard_n_energy_from(state, attacker, SlotRef::Active, 2);
            if n > 0 {
                shuffle_slot_into_deck(state, defender, SlotRef::Active);
                state.pending.push(PendingStep::RunCheckState);
            }
            true
        }
        (KLAWF_SVI_122, 1) => {
            state.deal_active_damage(attacker, base);
            state.players[attacker as usize].active.conditions.apply(SC::CONFUSED);
            true
        }
        (GREAT_TUSK_EX_SVI_123, 0) => {
            state.deal_active_damage(attacker, base);
            if let Some((_, inst)) = state.stadium.take() {
                let owner = state.cards[inst as usize].owner;
                state.players[owner as usize].discard.push(inst);
            }
            true
        }
        (SEVIPER_SVI_128, 1) => {
            let bonus =
                if state.players[defender as usize].active.conditions.has(SC::POISONED) {
                    120
                } else {
                    0
                };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (SPIRITOMB_SVI_129, 0) => {
            primitives::gust_switch_opponent(state, attacker);
            true
        }
        (SPIRITOMB_SVI_129, 1) => {
            let mut heads = 0u8;
            for _ in 0..2 {
                if state.rng.flip_coin() {
                    heads += 1;
                }
            }
            if heads == 2 {
                ko_slot(state, defender, SlotRef::Active);
            }
            true
        }
        (TOXICROAK_EX_SVI_131, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::Any, 2, true);
            true
        }
        (TOXICROAK_EX_SVI_131, 1) => {
            state.deal_active_damage(attacker, base);
            let a = &mut state.players[defender as usize].active;
            a.conditions.apply(SC::POISONED);
            a.poison_damage = 60;
            true
        }
        (MASCHIFF_SVI_136, 0) => {
            state.deal_active_damage(attacker, base);
            if state.rng.flip_coin() {
                discard_energy_from(state, defender, SlotRef::Active);
            }
            true
        }
        (BOMBIRDIER_SVI_138, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::Tool, 3, true);
            true
        }
        (IRON_TREADS_EX_SVI_143, 0) => {
            // 30 damage to 3 of the opponent's Pokémon.
            let mut hits = 0u8;
            let mut s = 0usize;
            while s < MAX_SLOTS && hits < 3 {
                let sref = SlotRef::from_index(s).unwrap();
                if get_slot(state, defender, sref).is_empty() {
                    s += 1;
                    continue;
                }
                if sref == SlotRef::Active {
                    deal_raw_to_defender(state, attacker, 30);
                } else if let Some(f) =
                    resolve_put_damage_hooks(state, attacker, defender, sref, 30, true)
                {
                    add_damage(state, defender, sref, f);
                }
                hits += 1;
                s += 1;
            }
            true
        }
        (BLISSEY_SVI_145, 0) => {
            state.deal_active_damage(attacker, base);
            let n = get_slot(state, attacker, SlotRef::Active).energies.len() as u8;
            primitives::move_energy_choice(
                state,
                attacker,
                Some(SlotRef::Active),
                None,
                n,
                false,
                None,
            );
            true
        }
        (ZANGOOSE_SVI_147, 0) => {
            deal_raw_to_defender(state, attacker, 30);
            primitives::gust_switch_opponent(state, attacker);
            true
        }
        (GREEDENT_SVI_152, 1) => {
            let bonus = if get_slot(state, attacker, SlotRef::Active).tools.is_empty() {
                0
            } else {
                80
            };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (LECHONK_SVI_154, 0) => {
            primitives::gust_switch_opponent(state, attacker);
            true
        }
        (OINKOLOGNE_SVI_157, 1) => {
            state.deal_active_damage(attacker, base);
            if !state.rng.flip_coin() {
                cannot_attack_self_next(state, attacker, def_id);
            }
            true
        }
        (OINKOLOGNE_EX_SVI_158, 1) => {
            state.deal_active_damage(attacker, base);
            if !state.rng.flip_coin() {
                cannot_attack_self_next(state, attacker, def_id);
            }
            true
        }
        (MAUSHOLD_SVI_161, 1) => {
            let n = in_play_count_any_id(state, attacker, &MAUSHOLD_IDS);
            state.deal_active_damage(attacker, base * n);
            true
        }
        (SQUAWKABILLY_SVI_162, 0) => {
            primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 2, true);
            true
        }
        (SQUAWKABILLY_SVI_162, 1) => {
            if state.rng.flip_coin() {
                state.deal_active_damage(attacker, base);
                prevent_damage_to_self_next(state, attacker, def_id);
            }
            true
        }
        // ------------------------------------------------------------------
        // PAL
        // ------------------------------------------------------------------
        (HOPPIP_PAL_1, 0) => {
            state.deal_active_damage(attacker, base);
            if state.rng.flip_coin() {
                prevent_damage_to_self_next(state, attacker, def_id);
            }
            true
        }
        (HERACROSS_PAL_6, 1) => {
            deal_ignoring_resistance(state, attacker, base);
            true
        }
        (TROPIUS_PAL_7, 1) => {
            state.deal_active_damage(attacker, base);
            let n = get_slot(state, attacker, SlotRef::Active).energies.len() as u8;
            primitives::move_energy_choice(
                state,
                attacker,
                Some(SlotRef::Active),
                None,
                n,
                false,
                None,
            );
            true
        }
        (VESPIQUEN_PAL_9, 1) => {
            // Choose 1 of your Benched Combee and shuffle it into your deck.
            match bench_slot_with_id(state, attacker, COMBEE_OBF_8) {
                Some(b) => {
                    state.deal_active_damage(attacker, base);
                    shuffle_slot_into_deck(state, attacker, SlotRef::Bench(b));
                }
                None => {}
            }
            true
        }
        (SPRIGATITO_PAL_12, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::BasicEnergy, 2, true);
            true
        }
        (FLORAGATO_PAL_14, 1) => {
            state.deal_active_damage(attacker, base);
            primitives::gust_switch_opponent(state, attacker);
            true
        }
        (MEOWSCARADA_EX_PAL_15, 0) => {
            let bonus = if state.players[defender as usize].active.damage > 0 {
                120
            } else {
                0
            };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (SPIDOPS_PAL_18, 0) => {
            shuffle_slot_into_deck(state, attacker, SlotRef::Active);
            shuffle_slot_into_deck(state, defender, SlotRef::Active);
            state.pending.push(PendingStep::RunCheckState);
            true
        }
        (NYMBLE_PAL_19, 0) => {
            if state.rng.flip_coin() {
                prevent_damage_to_self_next(state, attacker, def_id);
            }
            true
        }
        (BRAMBLIN_PAL_22, 0) => {
            state.deal_active_damage(attacker, base);
            if state.rng.flip_coin() {
                primitives::switch_self(state, attacker);
            }
            true
        }
        (WO_CHIEN_EX_PAL_27, 0) => {
            let taken = (6usize).saturating_sub(state.players[defender as usize].prizes_left());
            if (0..MAX_BENCH)
                .any(|b| !state.players[defender as usize].bench[b].is_empty())
            {
                primitives::snipe_bench_target(state, attacker, (60 * taken) as u16);
            }
            true
        }
        (TALONFLAME_PAL_30, 1) => {
            let bonus = if state.players[attacker as usize].active.damage > 0 {
                90
            } else {
                0
            };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (LITLEO_PAL_31, 0) => {
            if let Some((_, inst)) = state.stadium.take() {
                let owner = state.cards[inst as usize].owner;
                state.players[owner as usize].discard.push(inst);
            }
            true
        }
        (FUECOCO_PAL_35, 0) => {
            if state.rng.flip_coin() {
                heal_slot(state, attacker, SlotRef::Active, 30);
            }
            true
        }
        (SKELEDIRGE_EX_PAL_37, 0) => {
            state.deal_active_damage(attacker, base);
            heal_all_in_play(state, attacker, 30);
            true
        }
        (SKELEDIRGE_EX_PAL_37, 1) => {
            let counters = counters_on(state, attacker, SlotRef::Active);
            state.deal_active_damage(attacker, base.saturating_sub(10 * counters));
            true
        }
        (CHI_YU_EX_PAL_40, 1) => {
            state.deal_active_damage(attacker, base);
            state.pending.push(PendingStep::SearchDeck {
                player: attacker,
                filter: CardFilter::BasicEnergyOfType(EnergyType::Fire),
                remaining: 3,
                dest: SearchDest::AttachToOwnPokemon {
                    slot_filter: SlotFilter::BenchOnly,
                },
                allow_fail_to_find: true,
                shuffle_after: true,
            });
            true
        }
        (PALDEAN_TAUROS_PAL_41, 1) => {
            primitives::snipe_any_target(state, attacker, 60);
            true
        }
        (MAGIKARP_PAL_42, 0) => {
            let h1 = state.rng.flip_coin();
            let h2 = state.rng.flip_coin();
            let bonus = if h1 && h2 { 20 } else { 0 };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (GYARADOS_PAL_43, 0) => {
            let bonus = if state.players[attacker as usize].prizes_left()
                > state.players[defender as usize].prizes_left()
            {
                100
            } else {
                0
            };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (LUVDISC_PAL_47, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::Supporter, 2, true);
            true
        }
        (EISCUE_PAL_48, 1) => {
            state.deal_active_damage(attacker, base);
            discard_all_energy_from(state, attacker, SlotRef::Active);
            reduce_incoming_damage_next(state, attacker, SlotRef::Active, 100, def_id);
            true
        }
        (QUAQUAVAL_EX_PAL_52, 0) => {
            state.deal_active_damage(attacker, base);
            primitives::gust_switch_opponent(state, attacker);
            primitives::switch_self(state, attacker);
            true
        }
        (QUAQUAVAL_EX_PAL_52, 1) => {
            state.deal_active_damage(attacker, base);
            bounce_energy_to_hand(state, attacker, SlotRef::Active);
            bounce_energy_to_hand(state, attacker, SlotRef::Active);
            true
        }
        (CETODDLE_PAL_53, 0) => {
            state.deal_active_damage(attacker, base);
            damage_to_bench_all(state, attacker, defender, 10);
            true
        }
        (CETODDLE_PAL_54, 0) => {
            state.players[attacker as usize].active.conditions.apply(SC::ASLEEP);
            heal_slot(state, attacker, SlotRef::Active, 60);
            true
        }
        (CETITAN_PAL_55, 1) => {
            let bonus = if has_special_energy(state, attacker, SlotRef::Active) {
                140
            } else {
                0
            };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (CHIEN_PAO_EX_PAL_61, 0) => {
            primitives::discard_energy_for_damage(
                state,
                attacker,
                CardFilter::BasicEnergyOfType(EnergyType::Water),
                None,
                60,
                true,
                0,
                60,
            );
            true
        }
        (PIKACHU_PAL_62, 0) => {
            reduce_defender_output_next(state, attacker, 20, def_id);
            true
        }
        (PIKACHU_EX_PAL_63, 1) => {
            state.deal_active_damage(attacker, base);
            if !state.rng.flip_coin() {
                discard_all_energy_from(state, attacker, SlotRef::Active);
            }
            true
        }
        (RAICHU_PAL_64, 0) => {
            attach_from_deck_to_slot(
                state,
                attacker,
                CardFilter::BasicEnergyOfType(EnergyType::Lightning),
                SlotRef::Active,
                2,
            );
            true
        }
        (RAICHU_PAL_64, 1) => {
            state.deal_active_damage(attacker, base);
            discard_all_energy_from(state, attacker, SlotRef::Active);
            true
        }
        (MAGNEMITE_PAL_65, 0) => {
            if let Some(b) = bench_first_occupied(state, attacker) {
                attach_from_discard_to_slot(
                    state,
                    attacker,
                    CardFilter::BasicEnergyOfType(EnergyType::Lightning),
                    SlotRef::Bench(b),
                    2,
                );
            }
            true
        }
        (PINCURCHIN_PAL_72, 0) => {
            state.deal_active_damage(attacker, base);
            discard_energy_from(state, defender, SlotRef::Active);
            true
        }
        (BELLIBOLT_EX_PAL_79, 0) => {
            primitives::snipe_any_target(state, attacker, 50);
            true
        }
        (BELLIBOLT_EX_PAL_79, 1) => {
            state.deal_active_damage(attacker, base);
            primitives::discard_energy_for_effect(
                state,
                attacker,
                CardFilter::BasicEnergyOfType(EnergyType::Lightning),
                Some(SlotRef::Active),
                2,
                true,
                2,
                0,
            );
            true
        }
        (WATTREL_PAL_80, 1) => {
            let n = discard_count_any_id(state, attacker, &UNITED_WINGS_IDS);
            state.deal_active_damage(attacker, base * n);
            true
        }
        (WATTREL_PAL_81, 0) => {
            primitives::shuffle_hand_and_draw(state, defender, 4);
            true
        }
        (SLOWPOKE_PAL_85, 0) => {
            if state.rng.flip_coin() {
                primitives::search_deck_to_hand(state, attacker, CardFilter::Any, 1, true);
            } else if !state.players[attacker as usize].hand.is_empty() {
                let c = state.players[attacker as usize].hand.pop().unwrap();
                state.players[attacker as usize].discard.push(c);
            }
            true
        }
        (SLOWKING_EX_PAL_86, 1) => {
            state.deal_active_damage(attacker, base);
            primitives::search_deck_to_hand(state, attacker, CardFilter::Any, 2, true);
            true
        }
        (SPIRITOMB_PAL_89, 0) => {
            state.deal_active_damage(attacker, base);
            return_slot_to_hand(state, attacker, SlotRef::Active);
            state.pending.push(PendingStep::RunCheckState);
            true
        }
        (GOTHITELLE_PAL_92, 0) => {
            state.deal_active_damage(attacker, base);
            if !state.players[defender as usize].hand.is_empty() {
                state.pending.push(PendingStep::ChooseOpponentHandCard {
                    player: attacker,
                    filter: CardFilter::Any,
                    remaining: 1,
                    dest: OpponentHandDest::Discard,
                    allow_done: false,
                });
            }
            true
        }
        (DEDENNE_EX_PAL_93, 0) => {
            // Move all damage counters from 1 of your Benched Pokémon to the opponent's Active.
            let has_damaged_bench = (1..MAX_SLOTS).any(|s| {
                get_slot(
                    state,
                    attacker,
                    SlotRef::from_index(s).unwrap(),
                )
                .damage
                    >= 10
            });
            if has_damaged_bench {
                state.pending.push(PendingStep::MoveCountersToActive {
                    player: attacker,
                    source_owner: attacker,
                    move_all: true,
                });
            }
            true
        }
        (PALOSSAND_PAL_96, 1) => {
            let bonus = if state.stadium.is_some() { 80 } else { 0 };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (MIMIKYU_PAL_97, 0) => {
            primitives::place_damage_counters(state, attacker, defender, 7, false);
            true
        }
        (CERULEDGE_PAL_98, 1) => {
            let bonus = match opp_active_def(state, attacker) {
                Some(d) if d.flags.contains(CardFlags::IS_EX) => 100,
                _ => 0,
            };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (RABSCA_PAL_99, 0) => {
            revive_basic_from_discard(state, attacker);
            true
        }
        (TINKATINK_PAL_101, 0) => {
            primitives::recover_from_discard_to_hand(state, attacker, CardFilter::Item, 1, true);
            true
        }
        (TINKATUFF_PAL_104, 1) => {
            deal_raw_to_defender(state, attacker, base);
            true
        }
        (TINKATON_PAL_105, 0) => {
            let bonus = if has_special_energy(state, attacker, SlotRef::Active) {
                90
            } else {
                0
            };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (SUDOWOODO_PAL_109, 0) => {
            state.deal_active_damage(attacker, base);
            if state.rng.flip_coin() {
                prevent_damage_to_self_next(state, attacker, def_id);
            }
            true
        }
        (PASSIMIAN_PAL_118, 0) => {
            state.deal_active_damage(attacker, base);
            if let Some(b) = bench_first_occupied(state, attacker) {
                if let Some(e) = get_slot_mut(state, attacker, SlotRef::Active).energies.pop() {
                    if !get_slot_mut(state, attacker, SlotRef::Bench(b)).energies.push(e) {
                        state.players[attacker as usize].discard.push(e);
                    }
                }
            }
            true
        }
        (FALINKS_PAL_119, 1) => {
            let bonus = if bench_has_id(state, attacker, FALINKS_PAL_119) {
                90
            } else {
                0
            };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (NACLI_PAL_121, 0) => {
            primitives::heal_choice(state, attacker, SlotFilter::HasDamage, 20);
            true
        }
        (GLIMMORA_PAL_126, 0) => {
            let a = &mut state.players[defender as usize].active;
            a.conditions.apply(SC::POISONED);
            a.poison_damage = 60;
            true
        }
        (TING_LU_EX_PAL_127, 0) => {
            state.deal_active_damage(attacker, base);
            primitives::place_damage_counters(state, attacker, defender, 2, true);
            true
        }
        (PALDEAN_WOOPER_PAL_128, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::Stadium, 1, true);
            true
        }
        (PALDEAN_CLODSIRE_EX_PAL_130, 0) => {
            state.deal_active_damage(attacker, base);
            if !state.rng.flip_coin() {
                cannot_attack_self_next(state, attacker, def_id);
            }
            true
        }
        (MURKROW_PAL_131, 1) => {
            let n = discard_count_any_id(state, attacker, &UNITED_WINGS_IDS);
            state.deal_active_damage(attacker, base * n);
            true
        }
        (HONCHKROW_PAL_132, 1) => {
            if state.players[attacker as usize].hand.is_empty() {
                return true;
            }
            let c = state.players[attacker as usize].hand.pop().unwrap();
            state.players[attacker as usize].discard.push(c);
            state.deal_active_damage(attacker, base);
            true
        }
        (TYRANITAR_PAL_135, 1) => {
            state.deal_active_damage(attacker, base);
            discard_top_of_deck(state, attacker, 4);
            true
        }
        (SABLEYE_PAL_136, 1) => {
            let bonus = if !state.players[defender as usize]
                .active
                .conditions
                .is_empty()
            {
                70
            } else {
                0
            };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (SEVIPER_PAL_137, 1) => {
            let bonus = match opp_active_def(state, attacker) {
                Some(d) if d.stage != Stage::Basic => 50,
                _ => 0,
            };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (ZWEILOUS_PAL_139, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::AnyPokemon, 2, true);
            true
        }
        (MABOSSTIFF_PAL_143, 0) => {
            state.deal_active_damage(attacker, base);
            true
        }
        (SHROODLE_PAL_144, 0) => {
            primitives::recover_from_discard_to_hand(
                state,
                attacker,
                CardFilter::BasicEnergy,
                1,
                true,
            );
            true
        }
        (GRAFAIAI_PAL_146, 1) => {
            // Discard any number of Basic Energy from hand; 40 per distinct type.
            let mut types = 0u16;
            let mut hand_idx = 0usize;
            while hand_idx < state.players[attacker as usize].hand.len() {
                let c = state.players[attacker as usize].hand.as_slice()[hand_idx];
                let d = card_def(state.cards[c as usize].def_id);
                if d.kind == ct_core::types::CardKind::Energy
                    && d.flags.contains(CardFlags::IS_BASIC_ENERGY)
                {
                    types |= 1u16 << (d.energy_type as u8);
                    if let Some(card) = state.players[attacker as usize].hand.remove_at(hand_idx) {
                        state.players[attacker as usize].discard.push(card);
                    }
                } else {
                    hand_idx += 1;
                }
            }
            let mut n = 0u16;
            let mut mask = types;
            while mask != 0 {
                n += (mask & 1) as u16;
                mask >>= 1;
            }
            state.deal_active_damage(attacker, base * n);
            true
        }
        (BOMBIRDIER_PAL_147, 0) => {
            primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 1, true);
            true
        }
        (COPPERAJAH_EX_PAL_150, 0) => {
            state.deal_active_damage(attacker, base);
            damage_to_own_bench_all(state, attacker, 30);
            true
        }
        (FARIGIRAF_PAL_155, 0) => {
            primitives::shuffle_hand_and_draw(state, defender, 4);
            true
        }
        (DUNSPARCE_PAL_156, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::AnyPokemon, 1, true);
            true
        }
        (DUDUNSPARCE_PAL_157, 1) => {
            state.deal_active_damage(attacker, base);
            state.players[defender as usize]
                .active
                .conditions
                .apply(SC::PARALYZED);
            shuffle_slot_into_deck(state, attacker, SlotRef::Active);
            state.pending.push(PendingStep::RunCheckState);
            true
        }
        (SLAKING_PAL_162, 0) => {
            state.deal_active_damage(attacker, base);
            state.players[attacker as usize].active.conditions.apply(SC::ASLEEP);
            true
        }
        (ROOKIDEE_PAL_164, 0) => {
            state.deal_active_damage(attacker, base);
            primitives::gust_switch_opponent(state, attacker);
            true
        }
        (MAUSHOLD_PAL_168, 1) => {
            let n = in_play_count_any_id(state, attacker, &MAUSHOLD_IDS);
            if n > 0 {
                counters_each_opponent_pokemon(state, attacker, n);
            }
            true
        }
        (SQUAWKABILLY_EX_PAL_169, 0) => {
            state.deal_active_damage(attacker, base);
            let has_bench = (0..MAX_BENCH)
                .any(|b| !state.players[attacker as usize].bench[b].is_empty());
            let has_discard_energy = state.players[attacker as usize]
                .discard
                .as_slice()
                .iter()
                .any(|&c| {
                    matches_card_filter(
                        state.cards[c as usize].def_id,
                        CardFilter::BasicEnergy,
                    )
                });
            if has_bench && has_discard_energy {
                state.pending.push(PendingStep::ChooseOwnSlot {
                    player: attacker,
                    filter: SlotFilter::BenchOnly,
                    purpose: SlotPurpose::AttachDiscardEnergyToSlot {
                        filter: CardFilter::BasicEnergy,
                        remaining: 2,
                    },
                });
            }
            true
        }
        (FLAMIGO_PAL_170, 0) => {
            let n = discard_count_any_id(state, attacker, &UNITED_WINGS_IDS);
            state.deal_active_damage(attacker, base * n);
            true
        }
        (TINKATON_EX_PAL_240, 0) => {
            let n = state.players[attacker as usize].hand.len() as u16;
            state.deal_active_damage(attacker, base * n);
            true
        }
        (TINKATON_EX_PAL_240, 1) => {
            deal_raw_to_defender(state, attacker, base);
            true
        }
        (ANNIHILAPE_EX_PAL_242, 0) => {
            // Put up to 12 damage counters on this Pokémon (never self-KO), then 20 each.
            let hp = core_query_max_hp(state, attacker, SlotRef::Active);
            let self_dmg = state.players[attacker as usize].active.damage;
            let room = hp.saturating_sub(self_dmg + 10) / 10;
            let placed = room.min(12);
            add_damage(state, attacker, SlotRef::Active, placed * 10);
            state.deal_active_damage(attacker, base * placed);
            true
        }
        // ------------------------------------------------------------------
        // OBF
        // ------------------------------------------------------------------
        (GLOOM_OBF_2, 0) => {
            primitives::gust_switch_opponent(state, attacker);
            true
        }
        (BELLOSSOM_OBF_3, 1) => {
            let n = energy_len(state, attacker, SlotRef::Active);
            let mut heads = 0u16;
            let mut i = 0u16;
            while i < n {
                if state.rng.flip_coin() {
                    heads += 1;
                }
                i += 1;
            }
            state.deal_active_damage(attacker, base * heads);
            true
        }
        (SCYTHER_OBF_4, 0) => {
            state.deal_active_damage(attacker, base);
            if state.rng.flip_coin() {
                prevent_damage_to_self_next(state, attacker, def_id);
            }
            true
        }
        (SHUCKLE_OBF_5, 0) => {
            primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 1, true);
            true
        }
        (MASQUERAIN_OBF_7, 0) => {
            let mut heads = 0u8;
            while heads < 20 && state.rng.flip_coin() {
                heads += 1;
            }
            let mut i = 0u8;
            while i < heads {
                if !shuffle_opp_active_energy_away(state, defender) {
                    break;
                }
                i += 1;
            }
            true
        }
        (COMBEE_OBF_8, 0) => {
            primitives::heal_choice(state, attacker, SlotFilter::BenchHasDamage, 20);
            true
        }
        (FOONGUS_OBF_9, 0) => {
            primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 1, true);
            true
        }
        (AMOONGUSS_OBF_10, 0) => {
            state.deal_active_damage(attacker, base);
            if state.rng.flip_coin() {
                let a = &mut state.players[defender as usize].active.conditions;
                a.apply(SC::PARALYZED);
                a.apply(SC::POISONED);
            }
            true
        }
        (STEENEE_OBF_17, 0) => {
            heal_all_in_play(state, attacker, 30);
            true
        }
        (TSAREENA_OBF_18, 0) => {
            state.deal_active_damage(attacker, base);
            true
        }
        (ARBOLIVA_OBF_21, 0) => {
            if let Some(sref) = bench_most_damaged_slot(state, attacker) {
                get_slot_mut(state, attacker, sref).damage = 0;
            }
            true
        }
        (TOEDSCRUEL_EX_OBF_22, 0) => {
            let mut n = 0u16;
            for b in 0..MAX_BENCH {
                let sref = SlotRef::Bench(b as u8);
                if energy_type_len(state, attacker, sref, EnergyType::Grass) > 0 {
                    n += 1;
                }
            }
            state.deal_active_damage(attacker, base + 40 * n);
            true
        }
        (SCOVILLAIN_OBF_25, 0) => {
            deal_ignoring_resistance(state, attacker, base);
            true
        }
        (NINETALES_OBF_29, 1) => {
            primitives::place_damage_counters(state, attacker, defender, 9, false);
            cannot_attack_self_next(state, attacker, def_id);
            true
        }
        (ENTEI_OBF_30, 0) => {
            let n = energy_type_len(state, attacker, SlotRef::Active, EnergyType::Fire);
            state.deal_active_damage(attacker, base + 20 * n);
            true
        }
        (CAMERUPT_OBF_32, 0) => {
            let mut energies = 0u16;
            let mut i = 0u8;
            while i < 2 {
                let player = if i == 0 { attacker } else { defender };
                if let Some(c) = state.players[player as usize].deck.pop() {
                    if card_def(state.cards[c as usize].def_id).kind
                        == ct_core::types::CardKind::Energy
                    {
                        energies += 1;
                    }
                    state.players[player as usize].discard.push(c);
                }
                i += 1;
            }
            state.deal_active_damage(attacker, base + 100 * energies);
            true
        }
        (VICTINI_EX_OBF_33, 0) => {
            state.deal_active_damage(attacker, base);
            primitives::switch_self(state, attacker);
            true
        }
        (DARMANITAN_OBF_35, 0) => {
            let bonus = if state.players[attacker as usize].active.damage > 0 {
                60
            } else {
                0
            };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (LAMPENT_OBF_37, 1) => {
            deal_raw_to_defender(state, attacker, 30);
            primitives::gust_switch_opponent(state, attacker);
            true
        }
        (CHANDELURE_OBF_38, 0) => {
            let n = energy_len(state, defender, SlotRef::Active);
            state.deal_active_damage(attacker, base + 50 * n);
            true
        }
        (HEATMOR_OBF_39, 0) => {
            let n = energy_len(state, defender, SlotRef::Active);
            state.deal_active_damage(attacker, base + 30 * n);
            true
        }
        (VOLCARONA_OBF_41, 0) => {
            state.deal_active_damage(attacker, base);
            attach_from_discard_to_slot(
                state,
                attacker,
                CardFilter::BasicEnergyOfType(EnergyType::Fire),
                SlotRef::Active,
                1,
            );
            true
        }
        (EISCUE_EX_OBF_42, 0) => {
            state.deal_active_damage(attacker, base);
            primitives::choose_attached_card(
                state,
                attacker,
                attacker,
                SlotRef::Active,
                false,
                true,
                true,
                None,
                false,
                AttachedCardDest::Discard,
            );
            cannot_attack_defender_next(state, attacker, def_id);
            true
        }
        (LAPRAS_OBF_45, 0) => {
            deal_raw_to_defender(state, attacker, 10);
            damage_to_bench_all(state, attacker, defender, 10);
            true
        }
        (SHARPEDO_OBF_47, 0) => {
            let n = core_query_retreat_cost(state, defender) as u16;
            state.deal_active_damage(attacker, base + 30 * n);
            true
        }
        (FLOATZEL_OBF_49, 0) => {
            if state.rng.flip_coin() {
                return_slot_to_hand(state, defender, SlotRef::Active);
                state.pending.push(PendingStep::RunCheckState);
            }
            true
        }
        (TYMPOLE_OBF_50, 0) => {
            state.deal_active_damage(attacker, base);
            if state.rng.flip_coin() {
                discard_energy_from(state, defender, SlotRef::Active);
            }
            true
        }
        (SEISMITOAD_OBF_52, 0) => {
            state.deal_active_damage(attacker, base);
            self_output_bonus_next(state, attacker, 100, def_id);
            true
        }
        (BEARTIC_OBF_54, 1) => {
            state.deal_active_damage(attacker, base);
            if !state.rng.flip_coin() {
                discard_all_energy_from(state, attacker, SlotRef::Active);
            }
            true
        }
        (CRYOGONAL_OBF_55, 0) => {
            state.deal_active_damage(attacker, base);
            if state.turn == 2 && attacker != state.first_player {
                state.players[defender as usize]
                    .active
                    .conditions
                    .apply(SC::PARALYZED);
            }
            true
        }
        (FROGADIER_OBF_57, 0) => {
            state.deal_active_damage(attacker, base);
            primitives::switch_self(state, attacker);
            true
        }
        (MAGNEZONE_OBF_65, 0) => {
            state.deal_active_damage(attacker, base);
            primitives::gust_switch_opponent(state, attacker);
            true
        }
        (TYRANITAR_EX_OBF_66, 0) => {
            state.deal_active_damage(attacker, base);
            discard_top_of_deck(state, attacker, 2);
            true
        }
        (TYRANITAR_EX_OBF_66, 1) => {
            let mut bench_damaged = false;
            for b in 0..MAX_BENCH {
                if state.players[attacker as usize].bench[b].damage > 0 {
                    bench_damaged = true;
                    break;
                }
            }
            let bonus = if bench_damaged { 100 } else { 0 };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (EELEKTROSS_OBF_69, 0) => {
            deal_raw_to_defender(state, attacker, 60);
            primitives::gust_switch_opponent(state, attacker);
            true
        }
        (TOXTRICITY_OBF_72, 1) => {
            let n = bench_type_count(state, attacker);
            state.deal_active_damage(attacker, base + 30 * n);
            true
        }
        (PAWMOT_EX_OBF_73, 1) => {
            discard_n_energy_from(state, attacker, SlotRef::Active, 2);
            primitives::snipe_any_target(state, attacker, 220);
            true
        }
        (TADBULB_OBF_74, 0) => {
            attach_from_discard_to_slot(
                state,
                attacker,
                CardFilter::BasicEnergyOfType(EnergyType::Lightning),
                SlotRef::Active,
                1,
            );
            true
        }
        (BELLIBOLT_OBF_78, 0) => {
            deal_raw_to_defender(state, attacker, base);
            true
        }
        (MIRAIDON_EX_OBF_79, 1) => {
            state.deal_active_damage(attacker, base);
            if let Some(b) = bench_first_occupied(state, attacker) {
                attach_from_discard_to_slot(
                    state,
                    attacker,
                    CardFilter::BasicEnergyOfType(EnergyType::Lightning),
                    SlotRef::Bench(b),
                    1,
                );
            }
            true
        }
        (CLEFABLE_EX_OBF_82, 0) => {
            state.deal_active_damage(attacker, base);
            let mut b = 0usize;
            while b < MAX_BENCH {
                let sref = SlotRef::Bench(b as u8);
                loop {
                    if energy_type_len(state, attacker, sref, EnergyType::Psychic) == 0 {
                        break;
                    }
                    let mut moved = false;
                    let energies = get_slot(state, attacker, sref).energies.as_slice();
                    let mut idx: Option<usize> = None;
                    for (i, &e) in energies.iter().enumerate() {
                        if card_def(state.cards[e as usize].def_id).energy_type
                            == EnergyType::Psychic
                        {
                            idx = Some(i);
                            break;
                        }
                    }
                    if let Some(i) = idx {
                        if let Some(e) =
                            get_slot_mut(state, attacker, sref).energies.remove_at(i)
                        {
                            let active = get_slot_mut(state, attacker, SlotRef::Active);
                            if active.energies.push(e) {
                                moved = true;
                            } else {
                                state.players[attacker as usize].hand.push(e);
                            }
                        }
                    }
                    if !moved {
                        break;
                    }
                }
                b += 1;
            }
            true
        }
        (TOGEPI_OBF_83, 0) => {
            if !state.players[defender as usize].hand.is_empty() {
                state.pending.push(PendingStep::ChooseOpponentHandCard {
                    player: attacker,
                    filter: CardFilter::Any,
                    remaining: 1,
                    dest: OpponentHandDest::ShuffleIntoDeck,
                    allow_done: false,
                });
            }
            true
        }
        (TOGETIC_OBF_84, 0) => {
            primitives::draw_cards(state, attacker, 3);
            primitives::draw_cards(state, defender, 3);
            true
        }
        (TOGEKISS_OBF_85, 0) => {
            state.deal_active_damage(attacker, base);
            primitives::move_energy_choice(
                state,
                attacker,
                Some(SlotRef::Active),
                None,
                1,
                false,
                None,
            );
            true
        }
        (MAWILE_OBF_89, 0) => {
            let n = energy_type_len(state, attacker, SlotRef::Active, EnergyType::Psychic);
            state.deal_active_damage(attacker, base * n);
            true
        }
        (GRUMPIG_OBF_91, 0) => {
            primitives::accelerate_energy_from_discard(
                state,
                attacker,
                CardFilter::BasicEnergy,
                SlotFilter::Any,
                2,
                0,
                0,
                true,
            );
            true
        }
        (SOLROCK_OBF_93, 0) => {
            primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 2, true);
            true
        }
        (BALTOY_OBF_94, 0) => {
            state.deal_active_damage(attacker, base);
            primitives::switch_self(state, attacker);
            primitives::gust_switch_opponent(state, attacker);
            true
        }
        (CLAYDOL_OBF_95, 0) => {
            let hp = core_query_max_hp(state, defender, SlotRef::Active);
            let dmg = state.players[defender as usize].active.damage;
            let remaining = hp.saturating_sub(dmg);
            if remaining > 10 {
                let counters = ((remaining - 10) / 10) as u16;
                if counters > 0 {
                    add_damage(state, defender, SlotRef::Active, counters * 10);
                    add_damage(state, attacker, SlotRef::Active, 120);
                }
            }
            true
        }
        (VESPIQUEN_EX_OBF_96, 0) => {
            primitives::heal_choice(state, attacker, SlotFilter::HasDamage, 60);
            true
        }
        (VESPIQUEN_EX_OBF_96, 1) => {
            state.deal_active_damage(attacker, base);
            let mut b = 0usize;
            while b < MAX_BENCH {
                let slot = &state.players[defender as usize].bench[b];
                if !slot.is_empty() && slot.damage > 0 {
                    state.players[defender as usize].bench[b].damage =
                        state.players[defender as usize].bench[b].damage.saturating_add(30);
                }
                b += 1;
            }
            true
        }
        (POLTEAGEIST_OBF_98, 0) => {
            let mut moved = 0u8;
            while moved < 2 {
                let mut found: Option<usize> = None;
                for (i, &c) in state.players[attacker as usize].discard.as_slice().iter().enumerate()
                {
                    let d = card_def(state.cards[c as usize].def_id);
                    if d.kind == ct_core::types::CardKind::Trainer
                        && (d.trainer_kind == Some(ct_core::types::TrainerKind::Item)
                            || d.trainer_kind == Some(ct_core::types::TrainerKind::Tool))
                    {
                        found = Some(i);
                        break;
                    }
                }
                let Some(i) = found else { break };
                let Some(c) = state.players[attacker as usize].discard.remove_at(i) else {
                    break;
                };
                state.players[attacker as usize].hand.push(c);
                moved += 1;
            }
            true
        }
        (POLTEAGEIST_OBF_98, 1) => {
            primitives::place_damage_counters(state, attacker, defender, 5, false);
            true
        }
        (HOUNDSTONE_OBF_101, 1) => {
            let prizes = state.players[defender as usize].prizes_left();
            let bonus = if prizes == 2 || prizes == 4 { 120 } else { 0 };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (HOUNDSTONE_EX_OBF_102, 1) => {
            let n = discard_pokemon_of_type(state, attacker, EnergyType::Psychic);
            state.deal_active_damage(attacker, base + 10 * n);
            true
        }
        (DIGLETT_OBF_103, 0) => {
            state.deal_active_damage(attacker, base);
            discard_top_of_deck(state, attacker, 1);
            true
        }
        (DUGTRIO_OBF_104, 0) => {
            state.deal_active_damage(attacker, base);
            if state.rng.flip_coin() {
                prevent_damage_to_self_next(state, attacker, def_id);
            }
            true
        }
        (PUPITAR_OBF_106, 1) => {
            state.deal_active_damage(attacker, base);
            if bench_first_occupied(state, attacker).is_some() {
                state.pending.push(PendingStep::ChooseOwnSlot {
                    player: attacker,
                    filter: SlotFilter::BenchOnly,
                    purpose: SlotPurpose::DamageOwnBench { amount: 20 },
                });
            }
            true
        }
        (NOSEPASS_OBF_107, 0) => {
            primitives::recover_from_discard_to_hand(
                state,
                attacker,
                CardFilter::BasicEnergyOfType(EnergyType::Metal),
                2,
                true,
            );
            true
        }
        (BARBOACH_OBF_108, 0) => {
            if state.rng.flip_coin() {
                prevent_damage_to_self_next(state, attacker, def_id);
            }
            true
        }
        (WHISCASH_OBF_109, 0) => {
            let n = energy_type_len(state, attacker, SlotRef::Active, EnergyType::Fighting);
            if n > 0 {
                discard_top_of_deck(state, defender, n as u8);
            }
            true
        }
        (LYCANROC_OBF_117, 0) => {
            if state.players[defender as usize].active.damage > 0 {
                state.deal_active_damage(attacker, base);
            }
            true
        }
        (GLIMMET_OBF_121, 0) => {
            if state.rng.flip_coin() {
                prevent_damage_to_self_next(state, attacker, def_id);
            }
            true
        }
        (KORAIDON_EX_OBF_124, 0) => {
            state.deal_active_damage(attacker, base);
            let mut dealt = 0u8;
            let mut s = 1usize;
            while s < MAX_SLOTS && dealt < 2 {
                let sref = SlotRef::from_index(s).unwrap();
                if !get_slot(state, defender, sref).is_empty() {
                    if let Some(f) =
                        resolve_put_damage_hooks(state, attacker, defender, sref, 20, true)
                    {
                        add_damage(state, defender, sref, f);
                    }
                    dealt += 1;
                }
                s += 1;
            }
            true
        }
        (PALDEAN_CLODSIRE_OBF_128, 0) => {
            state.deal_active_damage(attacker, base);
            let a = &mut state.players[defender as usize].active;
            a.conditions.apply(SC::POISONED);
            cannot_retreat_defender_next(state, attacker, def_id);
            true
        }
        (PALDEAN_CLODSIRE_OBF_129, 0) => {
            state.players[attacker as usize].active.conditions.apply(SC::POISONED);
            state.players[defender as usize].active.conditions.apply(SC::POISONED);
            true
        }
        (PALDEAN_CLODSIRE_OBF_129, 1) => {
            let bonus =
                if state.players[defender as usize].active.conditions.has(SC::POISONED) {
                    120
                } else {
                    0
                };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (UMBREON_OBF_130, 0) => {
            primitives::place_damage_counters(state, attacker, defender, 5, false);
            true
        }
        (HOUNDOUR_OBF_131, 0) => {
            let mut b = 0usize;
            while b < MAX_BENCH {
                if !state.players[attacker as usize].bench[b].is_empty() {
                    if let Some(top) = state.players[attacker as usize].bench[b].top_card() {
                        if card_def(state.cards[top as usize].def_id).id == HOUNDOUR_OBF_131 {
                            attach_from_deck_to_slot(
                                state,
                                attacker,
                                CardFilter::BasicEnergyOfType(EnergyType::Darkness),
                                SlotRef::Bench(b as u8),
                                1,
                            );
                        }
                    }
                }
                b += 1;
            }
            true
        }
        (HOUNDOOM_OBF_133, 0) => {
            let bonus = match opp_active_def(state, attacker) {
                Some(d) if d.stage != Stage::Basic => 70,
                _ => 0,
            };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (HOUNDOOM_EX_OBF_134, 0) => {
            state.deal_active_damage(attacker, base);
            let basic = match opp_active_def(state, attacker) {
                Some(d) => d.stage == Stage::Basic,
                None => false,
            };
            if basic {
                cannot_attack_defender_next(state, attacker, def_id);
            }
            true
        }
        (ABSOL_EX_OBF_135, 0) => {
            state.pending.push(PendingStep::ChooseOption {
                player: attacker,
                purpose: OptionPurpose::AbsolFutureSight,
                count: 2,
            });
            true
        }
        (ABSOL_EX_OBF_135, 1) => {
            let bonus = if state.players[defender as usize].hand.len() <= 3 {
                120
            } else {
                0
            };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (DARKRAI_OBF_136, 1) => {
            state.deal_active_damage(attacker, base);
            move_all_active_energy_to_bench(state, attacker);
            true
        }
        (SCIZOR_OBF_141, 0) => {
            let n = in_play_count_with_ability(state, defender);
            state.deal_active_damage(attacker, base + 50 * n);
            true
        }
        (BRONZOR_OBF_144, 0) => {
            let target = state.players[defender as usize].hand.len() as u8;
            primitives::draw_up_to(state, attacker, target);
            true
        }
        (BRONZONG_OBF_145, 0) => {
            state.deal_active_damage(attacker, base);
            true
        }
        (BRONZONG_OBF_145, 1) => {
            let bonus = if state.players[attacker as usize].hand.len()
                == state.players[defender as usize].hand.len()
            {
                90
            } else {
                0
            };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (BISHARP_OBF_149, 1) => {
            let mut heads = 0u8;
            for _ in 0..3 {
                if state.rng.flip_coin() {
                    heads += 1;
                }
            }
            let bonus = match heads {
                1 => 20,
                2 => 60,
                3 => 120,
                _ => 0,
            };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (KINGAMBIT_OBF_150, 0) => {
            if counters_on(state, defender, SlotRef::Active) >= 4 {
                ko_slot(state, defender, SlotRef::Active);
            }
            true
        }
        (MELMETAL_EX_OBF_153, 0) => {
            attach_from_deck_to_slot(
                state,
                attacker,
                CardFilter::BasicEnergyOfType(EnergyType::Metal),
                SlotRef::Active,
                2,
            );
            true
        }
        (MELMETAL_EX_OBF_153, 1) => {
            let n = energy_type_len(state, attacker, SlotRef::Active, EnergyType::Metal);
            state.deal_active_damage(attacker, base + 30 * n);
            true
        }
        (DRAGONITE_EX_OBF_159, 1) => {
            if state.rng.flip_coin() {
                state.deal_active_damage(attacker, base + 140);
            } else {
                state.deal_active_damage(attacker, base);
                cannot_attack_self_next(state, attacker, def_id);
            }
            true
        }
        (ALTARIA_OBF_160, 1) => {
            state.deal_active_damage(attacker, base);
            state.players[defender as usize].active.conditions.apply(SC::ASLEEP);
            true
        }
        (PIDGEOT_EX_OBF_164, 0) => {
            state.deal_active_damage(attacker, base);
            if let Some((_, inst)) = state.stadium.take() {
                let owner = state.cards[inst as usize].owner;
                state.players[owner as usize].discard.push(inst);
            }
            true
        }
        (EEVEE_OBF_166, 0) => {
            attach_from_hand_to_best(state, attacker, CardFilter::BasicEnergy);
            true
        }
        (STOUTLAND_OBF_172, 0) => {
            let n = core_query_retreat_cost(state, defender) as u16;
            state.deal_active_damage(attacker, base * n);
            true
        }
        (AUDINO_OBF_173, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::AnyPokemon, 1, true);
            true
        }
        (BOUFFALANT_OBF_174, 0) => {
            let mut heads = 0u16;
            while heads < 20 && state.rng.flip_coin() {
                heads += 1;
            }
            state.deal_active_damage(attacker, base + 30 * heads);
            true
        }
        (GUMSHOOS_OBF_177, 1) => {
            state.deal_active_damage(attacker, base);
            discard_energy_from(state, defender, SlotRef::Active);
            true
        }
        (GREEDENT_EX_OBF_179, 0) => {
            primitives::draw_cards(state, attacker, 3);
            true
        }
        (OINKOLOGNE_OBF_183, 1) => {
            state.deal_active_damage(attacker, base);
            if !state.rng.flip_coin() {
                add_damage(state, attacker, SlotRef::Active, 60);
            }
            true
        }
        (OINKOLOGNE_OBF_184, 0) => {
            let mut heads = 0u8;
            for _ in 0..3 {
                if state.rng.flip_coin() {
                    heads += 1;
                }
            }
            primitives::recover_from_discard_to_hand(state, attacker, CardFilter::Any, heads, true);
            true
        }
        (FLAMIGO_OBF_185, 1) => {
            state.deal_active_damage(attacker, base);
            if bench_has_id(state, attacker, FLAMIGO_OBF_185) {
                let mut s = 1usize;
                while s < MAX_SLOTS {
                    let sref = SlotRef::from_index(s).unwrap();
                    if !get_slot(state, defender, sref).is_empty() {
                        if let Some(f) =
                            resolve_put_damage_hooks(state, attacker, defender, sref, 60, true)
                        {
                            add_damage(state, defender, sref, f);
                        }
                        break;
                    }
                    s += 1;
                }
            }
            true
        }
        // ------------------------------------------------------------------
        // PAR
        // ------------------------------------------------------------------
        (MASQUERAIN_PAR_2, 0) => {
            let mut heads = 0u8;
            while heads < 20 && state.rng.flip_coin() {
                heads += 1;
            }
            let mut i = 0u8;
            while i < heads {
                if !shuffle_opp_active_energy_away(state, defender) {
                    break;
                }
                i += 1;
            }
            true
        }
        (PANSAGE_PAR_4, 0) => {
            primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 1, true);
            true
        }
        (DOTTLER_PAR_11, 0) => {
            if state.rng.flip_coin() {
                prevent_damage_to_self_next(state, attacker, def_id);
            }
            true
        }
        (ORBEETLE_PAR_12, 0) => {
            let mut n = 0u16;
            for &c in state.players[defender as usize].discard.as_slice() {
                if card_def(state.cards[c as usize].def_id).kind
                    == ct_core::types::CardKind::Energy
                {
                    n += 1;
                }
            }
            state.deal_active_damage(attacker, base * n);
            true
        }
        (TOEDSCOOL_PAR_15, 0) => {
            if let Some(b) = bench_first_occupied(state, attacker) {
                attach_from_hand_to_slot(
                    state,
                    attacker,
                    CardFilter::BasicEnergyOfType(EnergyType::Grass),
                    SlotRef::Bench(b),
                    1,
                );
            }
            true
        }
        (WO_CHIEN_PAR_18, 0) => {
            primitives::accelerate_energy_from_discard(
                state,
                attacker,
                CardFilter::BasicEnergyOfType(EnergyType::Grass),
                SlotFilter::Any,
                2,
                0,
                0,
                true,
            );
            true
        }
        (PANSEAR_PAR_20, 0) => {
            primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 1, true);
            true
        }
        (VOLCANION_PAR_22, 0) => {
            state.deal_active_damage(attacker, base);
            let mut attached = 0u8;
            for b in 0..MAX_BENCH {
                if attached >= 2 {
                    break;
                }
                if state.players[attacker as usize].bench[b].is_empty() {
                    continue;
                }
                if attach_from_discard_to_slot(
                    state,
                    attacker,
                    CardFilter::BasicEnergyOfType(EnergyType::Fire),
                    SlotRef::Bench(b as u8),
                    1,
                ) > 0
                {
                    attached += 1;
                }
            }
            true
        }
        (CROCALOR_PAR_24, 0) => {
            state.deal_active_damage(attacker, base);
            primitives::choose_attached_card(
                state,
                attacker,
                attacker,
                SlotRef::Active,
                false,
                true,
                true,
                None,
                false,
                AttachedCardDest::Hand,
            );
            true
        }
        (CHARCADET_PAR_25, 0) => {
            if state.rng.flip_coin() {
                prevent_damage_to_self_next(state, attacker, def_id);
            }
            true
        }
        (CHARCADET_PAR_26, 0) => {
            attach_from_deck_to_slot(
                state,
                attacker,
                CardFilter::BasicEnergyOfType(EnergyType::Fire),
                SlotRef::Active,
                1,
            );
            true
        }
        (ARMAROUGE_EX_PAR_27, 0) => {
            let n = energy_type_len(state, attacker, SlotRef::Active, EnergyType::Fire);
            state.deal_active_damage(attacker, base + 40 * n);
            true
        }
        (CHI_YU_PAR_29, 0) => {
            primitives::accelerate_energy_from_discard(
                state,
                attacker,
                CardFilter::BasicEnergyOfType(EnergyType::Fire),
                SlotFilter::Any,
                2,
                0,
                0,
                true,
            );
            true
        }
        (CHI_YU_PAR_29, 1) => {
            let bonus = if state.players[attacker as usize].last_ko_turn + 1 == state.turn {
                90
            } else {
                0
            };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (KINGDRA_PAR_32, 0) => {
            let mut energies = 0u16;
            let mut buf = [0u8; 6];
            let mut n = 0usize;
            while n < 6 {
                match state.players[attacker as usize].deck.pop() {
                    Some(c) => {
                        buf[n] = c;
                        n += 1;
                    }
                    None => break,
                }
            }
            for &c in &buf[..n] {
                if card_def(state.cards[c as usize].def_id).kind
                    == ct_core::types::CardKind::Energy
                {
                    energies += 1;
                    state.players[attacker as usize].discard.push(c);
                } else {
                    state.players[attacker as usize].deck.push(c);
                }
            }
            let pl = &mut state.players[attacker as usize];
            let len = pl.deck.len();
            state.rng.shuffle(&mut pl.deck.as_mut_slice()[..len]);
            if energies > 0 {
                primitives::snipe_any_target(state, attacker, 60 * energies);
            }
            true
        }
        (FEEBAS_PAR_35, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::BasicEnergy, 1, true);
            true
        }
        (SNORUNT_PAR_37, 0) => {
            let bonus = match opp_active_def(state, attacker) {
                Some(d) if d.energy_type == EnergyType::Fighting => 30,
                _ => 0,
            };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (GARCHOMP_EX_PAR_38, 0) => {
            state.deal_active_damage(attacker, base);
            state.pending.push(PendingStep::SearchDiscard {
                player: attacker,
                filter: CardFilter::BasicEnergyOfType(EnergyType::Fighting),
                remaining: 3,
                dest: DiscardDest::AttachToOwnPokemon {
                    slot_filter: SlotFilter::BenchOnly,
                    damage_counters_after: 0,
                },
                allow_done: true,
                shuffle_after: false,
            });
            true
        }
        (GARCHOMP_EX_PAR_38, 1) => {
            discard_n_energy_from(state, attacker, SlotRef::Active, 2);
            primitives::snipe_any_target(state, attacker, 120);
            true
        }
        (MANTYKE_PAR_39, 0) => {
            primitives::heal_choice(state, attacker, SlotFilter::BenchHasDamage, 120);
            true
        }
        (PALKIA_PAR_40, 0) => {
            state.deal_active_damage(attacker, base);
            primitives::switch_self(state, attacker);
            true
        }
        (PALKIA_PAR_40, 1) => {
            let bonus = if state.players[attacker as usize].prizes_left()
                > state.players[defender as usize].prizes_left()
            {
                80
            } else {
                0
            };
            state.deal_active_damage(attacker, base + bonus);
            true
        }
        (PANPOUR_PAR_41, 0) => {
            primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 1, true);
            true
        }
        (SIMIPOUR_PAR_42, 0) => {
            state.deal_active_damage(attacker, base);
            damage_to_bench_all(state, attacker, defender, 30);
            true
        }
        (TSAREENA_EX_PAR_46, 0) => {
            state.pending.push(PendingStep::PutCountersUntilRemainingHp {
                attacker,
                target_player: defender,
                remaining_hp: 30,
            });
            true
        }
        (TSAREENA_EX_PAR_46, 1) => {
            state.deal_active_damage(attacker, base);
            heal_slot(state, attacker, SlotRef::Active, 30);
            state.players[attacker as usize].active.conditions.clear();
            true
        }
        (WIMPOD_PAR_47, 0) => {
            if state.rng.flip_coin() {
                prevent_damage_to_self_next(state, attacker, def_id);
            }
            true
        }
        (WIMPOD_PAR_48, 0) => {
            if state.rng.flip_coin() {
                discard_random_from_hand(state, defender, 1);
            }
            true
        }
        (GOLISOPOD_PAR_49, 0) => {
            let n = state.players[defender as usize].hand.len() as u16;
            state.deal_active_damage(attacker, base * n);
            true
        }
        (GOLISOPOD_EX_PAR_50, 1) => {
            state.deal_active_damage(attacker, base);
            if discard_energy_from(state, attacker, SlotRef::Active) {
                primitives::switch_self(state, attacker);
            }
            true
        }
        (VELUZA_PAR_54, 0) => {
            let n = energy_type_len(state, attacker, SlotRef::Active, EnergyType::Water);
            state.deal_active_damage(attacker, base + 20 * n);
            true
        }
        (FINIZEN_OBF_60, 0) => {
            if (0..MAX_BENCH)
                .any(|b| !state.players[attacker as usize].bench[b].is_empty())
            {
                state.pending.push(PendingStep::ChooseOwnSlot {
                    player: attacker,
                    filter: SlotFilter::BenchOnly,
                    purpose: SlotPurpose::SwitchSelfThenEvolve,
                });
            }
            true
        }
        _ => false,
    }
}
// Every Pokémon in this shard: script dispatch is enabled for all of them.
const SHARD_A_IDS: [CardDefId; 434] = [
    21, 22, 24, 25, 26, 27, 28, 29, 30, 32, 33, 34, 36, 39, 40, 41, 42, 43, 44, 45, 46, 48, 49, 52,
    53, 54, 56, 57, 58, 59, 60, 62, 63, 65, 67, 70, 71, 72, 73, 74, 75, 76, 77, 83, 86, 89, 91, 94,
    97, 98, 100, 103, 105, 106, 107, 111, 112, 113, 115, 116, 119, 121, 122, 124, 125, 126, 128,
    129, 130, 131, 132, 135, 137, 138, 139, 140, 141, 142, 143, 144, 145, 146, 147, 148, 149, 150,
    151, 152, 153, 154, 155, 156, 157, 159, 160, 161, 162, 163, 164, 167, 168, 169, 186, 189, 190,
    191, 192, 193, 194, 199, 200, 203, 205, 206, 207, 210, 212, 213, 215, 216, 219, 222, 225, 226,
    227, 228, 229, 231, 235, 238, 239, 240, 241, 244, 245, 246, 249, 252, 253, 254, 256, 260, 263,
    265, 266, 267, 269, 270, 271, 272, 274, 276, 277, 278, 280, 283, 287, 288, 289, 290, 293, 294,
    295, 298, 300, 301, 302, 304, 305, 306, 307, 309, 311, 312, 313, 315, 318, 320, 321, 322, 326,
    327, 329, 331, 334, 335, 336, 337, 338, 341, 342, 345, 346, 381, 382, 383, 385, 386, 387, 389,
    391, 392, 394, 395, 398, 399, 401, 402, 404, 407, 410, 411, 413, 415, 417, 420, 421, 422, 423,
    427, 428, 429, 432, 433, 434, 435, 436, 440, 441, 442, 443, 444, 445, 448, 451, 452, 453, 459,
    460, 461, 464, 465, 466, 468, 469, 472, 473, 474, 476, 477, 478, 479, 481, 484, 485, 489, 493,
    497, 498, 499, 501, 503, 504, 506, 507, 508, 510, 511, 512, 514, 515, 516, 517, 519, 520, 523,
    524, 526, 527, 528, 530, 531, 533, 535, 536, 537, 539, 542, 544, 548, 549, 550, 574, 575, 577,
    578, 579, 580, 582, 583, 584, 585, 587, 590, 592, 593, 596, 597, 600, 604, 605, 607, 608, 610,
    612, 613, 614, 616, 617, 619, 620, 622, 624, 625, 627, 629, 630, 632, 635, 637, 640, 641, 644,
    645, 647, 648, 649, 653, 654, 655, 657, 658, 659, 660, 664, 666, 667, 668, 669, 670, 671, 673,
    676, 677, 678, 679, 681, 682, 683, 684, 687, 692, 695, 696, 698, 699, 700, 703, 704, 705, 706,
    708, 709, 710, 711, 713, 716, 718, 719, 720, 724, 725, 726, 728, 731, 734, 735, 739, 741, 747,
    748, 749, 752, 754, 758, 759, 760, 772, 773, 774, 775, 781, 782, 785, 787, 788, 789, 790, 791,
    792, 794, 795, 796, 797, 798, 799, 802, 804, 805, 806, 807, 808, 809, 810, 811, 812, 815, 816,
    817, 818, 819, 820, 823, 824,
];

// Activatable Pokémon Abilities implemented by this shard ("Once during your turn").
const ACTIVE_ABILITY_IDS: [CardDefId; 25] = [
    VENUSAUR_EX_MEW_3,
    DODRIO_MEW_85,
    STARMIE_MEW_121,
    ARMAROUGE_SVI_41,
    SLOWBRO_SVI_43,
    QUAQUAVAL_SVI_54,
    PAWMOT_SVI_76,
    MIRAIDON_EX_SVI_81,
    KORAIDON_EX_SVI_125,
    MABOSSTIFF_SVI_137,
    REVAVROOM_SVI_142,
    BLISSEY_SVI_145,
    SKWOVET_SVI_151,
    FORRETRESS_EX_PAL_5,
    MEOWSCARADA_EX_PAL_15,
    ORICORIO_PAL_33,
    BAXCALIBUR_PAL_60,
    CHIEN_PAO_EX_PAL_61,
    SHINX_PAL_68,
    GOTHITELLE_PAL_92,
    TINKATON_PAL_105,
    PALDEAN_CLODSIRE_EX_PAL_130,
    HYDREIGON_PAL_140,
    DECIDUEYE_EX_OBF_15,
    TOGEKISS_OBF_85,
];

// Abilities that trigger when the Pokémon evolves into play.
const EVOLVE_ABILITY_IDS: [CardDefId; 11] = [
    GLOOM_MEW_44,
    VILEPLUME_MEW_45,
    HAUNTER_MEW_93,
    HYPNO_MEW_97,
    GYARADOS_MEW_130,
    ARBOLIVA_SVI_23,
    MISMAGIUS_PAL_88,
    PELIPPER_PAL_159,
    OCTILLERY_PAR_34,
    MILOTIC_PAR_36,
    WUGTRIO_PAR_53,
];

// Abilities that trigger when the Pokémon is played onto the Bench.
const BENCH_ABILITY_IDS: [CardDefId; 1] = [MAWILE_OBF_143];

pub const fn patch(cards: &mut [CardDef; NUM_STANDARD_CARDS]) {
    let mut i = 0;
    while i < SHARD_A_IDS.len() {
        let id = SHARD_A_IDS[i];
        cards[id as usize].script = id;
        i += 1;
    }
    let mut i = 0;
    while i < ACTIVE_ABILITY_IDS.len() {
        let id = ACTIVE_ABILITY_IDS[i];
        cards[id as usize].flags = cards[id as usize]
            .flags
            .union(CardFlags::HAS_ACTIVE_ABILITY);
        i += 1;
    }
    let mut i = 0;
    while i < EVOLVE_ABILITY_IDS.len() {
        let id = EVOLVE_ABILITY_IDS[i];
        cards[id as usize].flags = cards[id as usize]
            .flags
            .union(CardFlags::HAS_ON_EVOLVE_ABILITY);
        i += 1;
    }
    let mut i = 0;
    while i < BENCH_ABILITY_IDS.len() {
        let id = BENCH_ABILITY_IDS[i];
        cards[id as usize].flags = cards[id as usize]
            .flags
            .union(CardFlags::HAS_ON_BENCH_ABILITY);
        i += 1;
    }
}

// ---------------------------------------------------------------------------
// Passive modifiers exposed through ct-core query hooks
// ---------------------------------------------------------------------------

pub fn query_max_hp(state: &GameState, owner: PlayerId, slot: SlotRef, mut hp: u16) -> u16 {
    if let Some(d) = slot_def(state, owner, slot) {
        // Expanding Body: +100 HP with any Special Energy attached.
        if d.id == WIGGLYTUFF_EX_MEW_40 && has_special_energy(state, owner, slot) {
            hp = hp.saturating_add(100);
        }
        // Nutritional Iron: +100 HP with 3 or more {M} Energy attached.
        if d.id == ORTHWORM_PAL_151
            && energy_type_len(state, owner, slot, EnergyType::Metal) >= 3
        {
            hp = hp.saturating_add(100);
        }
    }
    hp
}

pub fn query_retreat_cost(state: &GameState, player: PlayerId, mut cost: u8) -> u8 {
    let Some(active) = active_def(state, player) else {
        return cost;
    };
    // Jet Cruise: all of your Pokémon in play have no Retreat Cost.
    if has_def_in_play(state, player, DRAGONITE_MEW_149) {
        return 0;
    }
    // Float Abilities: no Retreat Cost with a matching Energy attached.
    if (active.id == ARTICUNO_MEW_144
        && energy_type_len(state, player, SlotRef::Active, EnergyType::Water) > 0)
        || (active.id == ZAPDOS_EX_MEW_145
            && energy_type_len(state, player, SlotRef::Active, EnergyType::Lightning) > 0)
        || (active.id == MOLTRES_MEW_146
            && energy_type_len(state, player, SlotRef::Active, EnergyType::Fire) > 0)
    {
        return 0;
    }
    // Lunar Zone: your Pokémon with {P} Energy attached have no Retreat Cost.
    if has_def_in_play(state, player, CLEFABLE_EX_OBF_82)
        && energy_type_len(state, player, SlotRef::Active, EnergyType::Psychic) > 0
    {
        return 0;
    }
    // Trap Territory: the opponent's Active Pokémon's Retreat Cost is {C} more.
    if let Some(od) = opp_active_def(state, player) {
        if od.id == SPIDOPS_EX_SVI_19 {
            cost = cost.saturating_add(1);
        }
    }
    cost
}

pub fn query_outgoing_damage_bonus(state: &GameState, attacker: PlayerId, mut bonus: i16) -> i16 {
    // Pressure: attacks used by the opponent's Active Pokémon do 20 less damage.
    if let Some(d) = opp_active_def(state, attacker) {
        if d.id == ENTEI_OBF_30 {
            bonus = bonus.saturating_sub(20);
        }
    }
    // Leadership: your Basic Pokémon's attacks do 30 more damage.
    if let Some(atk) = active_def(state, attacker) {
        if atk.stage == Stage::Basic && has_def_in_play(state, attacker, KINGAMBIT_SVI_134) {
            bonus = bonus.saturating_add(30);
        }
    }
    // Cheering Bone: attacks used by your Marowak do 30 more damage.
    if let Some(atk) = active_def(state, attacker) {
        if (atk.id == ID_MAROWAK_SCR_73 || atk.id == ID_ALOLAN_MAROWAK_JTG_57)
            && bench_has_id(state, attacker, CUBONE_MEW_104)
        {
            bonus = bonus.saturating_add(30);
        }
    }
    bonus
}

// ---------------------------------------------------------------------------
// TODO(engine): mechanics that need new `ct-core` hooks and are therefore not
// scripted here (attack damage falls back to the auto-compiled path):
//   * Incoming-damage reduction passives (Bronze Body, Bouffer, Crimson Armor,
//     Exoskeleton, Arm Thrust Practice, Drifting Dodge coin flip, Safe Guard /
//     Insulator type shields) — needs a `query_incoming_damage` hook.
//   * Counter-damage riders ("if damaged by an attack, put N counters on the
//     attacker") — needs a post-damage trigger event.
//   * Attack-cost modifiers (Monkey Trio, Enthusiastic King, Quaking Zone,
//     Binding Greed, Sticky Jail) — needs a per-slot attack cost hook.
//   * Ability lockers beyond Klefki / Iron Thorns (Ting-Lu Cursed Land,
//     Spiritomb Fettered in Misfortune) — `query_ability_locked` is not
//     delegated to script shards.
//   * Bench-limit modifiers (Glimmora ex Dust Field) — no shard hook.
//   * Name-restricted deck searches (Flamigo Insta-Flock, Clefairy, Giovanni's
//     Charisma, Leftovers) — `CardFilter` has no by-id / by-name filter.
//   * Evolution-attack riders that depend on "evolved this turn" or "moved from
//     Bench this turn" (Lokix, Palafin, Slowbro) — no per-turn movement flag.
//   * Attack-locking effects ("that Pokémon can't use that attack") and
//     "prevent all effects of attacks" — effect layer is model-free.
//   * Prize-count / KO-prevention abilities (Froslass ex, Glimmora, Machamp
//     Guts, Chansey) — no prize-modification hook.
//   * Koraidon ex "Dino Cry" should end the turn after attaching; the attach is
//     scripted but the immediate turn end is not (needs a turn-end step that is
//     safe from the ability action).
//   * "Choose a Benched Combee / Tatsugiri / Maushold" searches and the
//     "new Active is now Asleep" riders after a gust resolve the deterministic
//     target because the interactive choice and the follow-up cannot be chained.
//   * Togekiss "Precious Gift" is an end-of-turn Ability, exposed here as a
//     once-per-turn activatable Ability instead of an end-step trigger.
// ---------------------------------------------------------------------------
