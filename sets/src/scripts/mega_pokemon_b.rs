//! Mega Evolution (I/J) Pokémon shard B (`tools/gen_carddb/shards/mega_pokemon_b.json`).
//!
//! Covers the CHR / PBL / DLR / 30TH / MEP Pokémon that need hand-written effects:
//! 239 attack scripts, 22 activatable Abilities, 1 evolution-triggered Ability,
//! 1 bench-triggered Ability, and 6 passive stat/query Abilities.
//!
//! Design rules (enforced by the shard tests at the bottom):
//! * only integer `CardDefId` matching — no string lookups, no name comparisons;
//! * zero heap allocation and zero closures on the hot path (`match` on ids,
//!   fixed-size loops over `CardStack`/`ModList`, pure-data `PendingStep` pushes);
//! * every effect is state-guarded, so an empty deck / hand / bench / discard pile
//!   never pushes a dead `PendingStep`;
//! * attacks not listed here fall through to the pure-data `AttackExtra` path in
//!   `ct-core` (the callback returns `false`).

use ct_core::cards::{CardDef, card_def, script_hooks};
use ct_core::effect::{
    get_slot, get_slot_mut, has_outgoing_attack_bonus, matches_card_filter,
    query_max_hp as core_max_hp, resolve_put_damage_hooks,
};
use ct_core::pending::{CardFilter, PendingStep, SearchDest, SlotFilter};
use ct_core::state::{Expiry, GameState, ModifierKind, TimedModifier};
use ct_core::types::{
    CardDefId, CardFlags, CardKind, EnergyType, MAX_BENCH, MAX_SLOTS, PRIZE_COUNT,
    PlayerId, SlotRef, SpecialConditions as SC, Stage, opponent,
};

use crate::generated_cards::NUM_STANDARD_CARDS;
use crate::primitives;

// ---------------------------------------------------------------------------
// Card IDs owned by this shard
// ---------------------------------------------------------------------------

const QUILLADIN_CHR_6: CardDefId = 2802;
const CHESNAUGHT_CHR_7: CardDefId = 2803;
const NINETALES_CHR_9: CardDefId = 2805;
const HO_OH_CHR_10: CardDefId = 2806;
const FENNEKIN_CHR_11: CardDefId = 2807;
const DELPHOX_CHR_13: CardDefId = 2809;
const MEGA_PYROAR_EX_CHR_15: CardDefId = 2811;
const OCTILLERY_CHR_17: CardDefId = 2813;
const DELIBIRD_CHR_18: CardDefId = 2814;
const KELDEO_CHR_19: CardDefId = 2815;
const FROGADIER_CHR_21: CardDefId = 2817;
const MEGA_GRENINJA_EX_CHR_22: CardDefId = 2818;
const AVALUGG_CHR_24: CardDefId = 2820;
const GOLISOPOD_CHR_26: CardDefId = 2822;
const FLAAFFY_CHR_28: CardDefId = 2824;
const AMPHAROS_CHR_29: CardDefId = 2825;
const EMOLGA_CHR_30: CardDefId = 2826;
const DEOXYS_CHR_31: CardDefId = 2827;
const DEOXYS_CHR_32: CardDefId = 2828;
const DEOXYS_CHR_33: CardDefId = 2829;
const DEOXYS_CHR_34: CardDefId = 2830;
const MEGA_FLOETTE_EX_CHR_35: CardDefId = 2831;
const ESPURR_CHR_36: CardDefId = 2832;
const MEOWSTIC_CHR_37: CardDefId = 2833;
const PHANTUMP_CHR_38: CardDefId = 2834;
const TREVENANT_CHR_39: CardDefId = 2835;
const GOURGEIST_EX_CHR_41: CardDefId = 2837;
const XERNEAS_CHR_42: CardDefId = 2838;
const SUDOWOODO_CHR_43: CardDefId = 2839;
const DONPHAN_CHR_45: CardDefId = 2841;
const CLAYDOL_CHR_47: CardDefId = 2843;
const MEGA_GALLADE_EX_CHR_48: CardDefId = 2844;
const GOLBAT_CHR_50: CardDefId = 2846;
const CROBAT_CHR_51: CardDefId = 2847;
const QWILFISH_CHR_52: CardDefId = 2848;
const KROOKODILE_EX_CHR_55: CardDefId = 2851;
const TRUBBISH_CHR_56: CardDefId = 2852;
const GARBODOR_CHR_57: CardDefId = 2853;
const METAGROSS_CHR_61: CardDefId = 2857;
const FERROTHORN_CHR_63: CardDefId = 2859;
const COBALION_EX_CHR_64: CardDefId = 2860;
const MEGA_DRAGALGE_EX_CHR_65: CardDefId = 2861;
const GOODRA_CHR_68: CardDefId = 2864;
const TAUROS_CHR_69: CardDefId = 2865;
const PATRAT_CHR_70: CardDefId = 2866;
const WATCHOG_CHR_71: CardDefId = 2867;
const CINCCINO_EX_CHR_73: CardDefId = 2869;
const TROPIUS_PBL_1: CardDefId = 2883;
const LURANTIS_EX_PBL_4: CardDefId = 2886;
const POLTCHAGEIST_PBL_5: CardDefId = 2887;
const SINISTCHA_PBL_6: CardDefId = 2888;
const HEATRAN_PBL_7: CardDefId = 2889;
const MEGA_DELPHOX_EX_PBL_8: CardDefId = 2890;
const SIZZLIPEDE_PBL_9: CardDefId = 2891;
const ARMAROUGE_PBL_12: CardDefId = 2894;
const SEAKING_PBL_14: CardDefId = 2896;
const WAILORD_EX_PBL_16: CardDefId = 2898;
const RELICANTH_PBL_17: CardDefId = 2899;
const PRIMARINA_PBL_20: CardDefId = 2902;
const PALAFIN_PBL_22: CardDefId = 2904;
const MANECTRIC_PBL_24: CardDefId = 2906;
const VIKAVOLT_PBL_26: CardDefId = 2908;
const MEGA_ZERAORA_EX_PBL_27: CardDefId = 2909;
const MIRAIDON_PBL_28: CardDefId = 2910;
const SLOWPOKE_PBL_29: CardDefId = 2911;
const SLOWBRO_PBL_30: CardDefId = 2912;
const MEGA_SLOWBRO_EX_PBL_31: CardDefId = 2913;
const JYNX_PBL_32: CardDefId = 2914;
const SHUPPET_PBL_33: CardDefId = 2915;
const BANETTE_PBL_34: CardDefId = 2916;
const SPIRITOMB_PBL_35: CardDefId = 2917;
const LAMPENT_PBL_37: CardDefId = 2919;
const MEGA_CHANDELURE_EX_PBL_38: CardDefId = 2920;
const DHELMISE_PBL_39: CardDefId = 2921;
const MARSHADOW_PBL_40: CardDefId = 2922;
const ANNIHILAPE_PBL_41: CardDefId = 2923;
const CRANIDOS_PBL_44: CardDefId = 2926;
const RAMPARDOS_EX_PBL_45: CardDefId = 2927;
const DRILBUR_PBL_46: CardDefId = 2928;
const KORAIDON_PBL_47: CardDefId = 2929;
const MEGA_DARKRAI_EX_PBL_48: CardDefId = 2930;
const MANDIBUZZ_PBL_50: CardDefId = 2932;
const INKAY_PBL_51: CardDefId = 2933;
const MALAMAR_PBL_52: CardDefId = 2934;
const THIEVUL_PBL_54: CardDefId = 2936;
const MORPEKO_EX_PBL_55: CardDefId = 2937;
const ZARUDE_PBL_56: CardDefId = 2938;
const MABOSSTIFF_PBL_58: CardDefId = 2940;
const CHI_YU_PBL_59: CardDefId = 2941;
const SKARMORY_PBL_60: CardDefId = 2942;
const SHIELDON_PBL_61: CardDefId = 2943;
const BASTIODON_PBL_62: CardDefId = 2944;
const BRONZOR_PBL_63: CardDefId = 2945;
const MEGA_EXCADRILL_EX_PBL_65: CardDefId = 2947;
const TRUMBEAK_PBL_67: CardDefId = 2949;
const TOUCANNON_PBL_68: CardDefId = 2950;
const SILVALLY_PBL_70: CardDefId = 2952;
const BOMBIRDIER_PBL_71: CardDefId = 2953;
const SURSKIT_DLR_2: CardDefId = 2968;
const MASQUERAIN_DLR_3: CardDefId = 2969;
const CACTURNE_DLR_5: CardDefId = 2971;
const COMBEE_DLR_6: CardDefId = 2972;
const VESPIQUEN_DLR_7: CardDefId = 2973;
const WIMPOD_DLR_10: CardDefId = 2976;
const MEGA_GOLISOPOD_EX_DLR_11: CardDefId = 2977;
const ARBOLIVA_DLR_17: CardDefId = 2983;
const GROWLITHE_DLR_18: CardDefId = 2984;
const ARCANINE_DLR_19: CardDefId = 2985;
const MAGMAR_DLR_20: CardDefId = 2986;
const MAGMORTAR_DLR_21: CardDefId = 2987;
const HEAT_ROTOM_EX_DLR_23: CardDefId = 2989;
const HEATMOR_DLR_24: CardDefId = 2990;
const MANTINE_DLR_25: CardDefId = 2991;
const KYOGRE_DLR_26: CardDefId = 2992;
const JELLICENT_DLR_28: CardDefId = 2994;
const WISHIWASHI_EX_DLR_29: CardDefId = 2995;
const ELECTABUZZ_DLR_30: CardDefId = 2996;
const ELECTIVIRE_DLR_31: CardDefId = 2997;
const JOLTEON_DLR_32: CardDefId = 2998;
const RAIKOU_EX_DLR_33: CardDefId = 2999;
const THUNDURUS_DLR_35: CardDefId = 3001;
const PINCURCHIN_DLR_36: CardDefId = 3002;
const PAWMOT_DLR_39: CardDefId = 3005;
const WATTREL_DLR_40: CardDefId = 3006;
const KILOWATTREL_DLR_41: CardDefId = 3007;
const HYPNO_DLR_44: CardDefId = 3010;
const GIRATINA_DLR_45: CardDefId = 3011;
const MEGA_GOLURK_EX_DLR_47: CardDefId = 3013;
const ENAMORUS_DLR_48: CardDefId = 3014;
const SANDSHREW_DLR_49: CardDefId = 3015;
const SANDSLASH_DLR_50: CardDefId = 3016;
const STEELIX_DLR_52: CardDefId = 3018;
const GROUDON_DLR_53: CardDefId = 3019;
const LANDORUS_DLR_54: CardDefId = 3020;
const NIDORAN_F_DLR_55: CardDefId = 3021;
const NIDOQUEEN_DLR_57: CardDefId = 3023;
const SPINARAK_DLR_58: CardDefId = 3024;
const ARIADOS_DLR_59: CardDefId = 3025;
const SABLEYE_DLR_60: CardDefId = 3026;
const SHARPEDO_DLR_62: CardDefId = 3028;
const DARKRAI_DLR_63: CardDefId = 3029;
const ZOROARK_EX_DLR_67: CardDefId = 3033;
const INKAY_DLR_68: CardDefId = 3034;
const MORPEKO_DLR_70: CardDefId = 3036;
const ZARUDE_DLR_71: CardDefId = 3037;
const DRUDDIGON_DLR_72: CardDefId = 3038;
const KOMMO_O_DLR_75: CardDefId = 3041;
const DELIBIRD_DLR_79: CardDefId = 3045;
const AZURILL_DLR_80: CardDefId = 3046;
const ALTARIA_DLR_82: CardDefId = 3048;
const KECLEON_DLR_83: CardDefId = 3049;
const MEGA_RAYQUAZA_EX_DLR_84: CardDefId = 3050;
const TORNADUS_DLR_85: CardDefId = 3051;
const TALONFLAME_EX_DLR_88: CardDefId = 3054;
const ALOLAN_EXEGGUTOR_30TH_2: CardDefId = 3067;
const VOLBEAT_30TH_3: CardDefId = 3068;
const ILLUMISE_30TH_4: CardDefId = 3069;
const TROPIUS_30TH_5: CardDefId = 3070;
const CHERUBI_30TH_6: CardDefId = 3071;
const CHERRIM_30TH_7: CardDefId = 3072;
const VIVILLON_30TH_8: CardDefId = 3073;
const MOLTRES_30TH_11: CardDefId = 3076;
const HO_OH_30TH_12: CardDefId = 3077;
const VICTINI_30TH_13: CardDefId = 3078;
const RESHIRAM_30TH_14: CardDefId = 3079;
const FUECOCO_EX_30TH_15: CardDefId = 3080;
const SLOWPOKE_30TH_16: CardDefId = 3081;
const LAPRAS_30TH_17: CardDefId = 3082;
const ARTICUNO_30TH_18: CardDefId = 3083;
const KYOGRE_30TH_19: CardDefId = 3084;
const PALKIA_30TH_20: CardDefId = 3085;
const GRENINJA_EX_30TH_21: CardDefId = 3086;
const WISHIWASHI_30TH_22: CardDefId = 3087;
const PIKACHU_30TH_26: CardDefId = 3091;
const PIKACHU_30TH_28: CardDefId = 3093;
const PIKACHU_30TH_29: CardDefId = 3094;
const PIKACHU_30TH_33: CardDefId = 3098;
const PIKACHU_30TH_34: CardDefId = 3099;
const PIKACHU_30TH_37: CardDefId = 3102;
const PIKACHU_30TH_38: CardDefId = 3103;
const PIKACHU_30TH_40: CardDefId = 3105;
const PIKACHU_30TH_42: CardDefId = 3107;
const PIKACHU_30TH_43: CardDefId = 3108;
const PIKACHU_30TH_44: CardDefId = 3109;
const PIKACHU_30TH_46: CardDefId = 3111;
const PIKACHU_30TH_48: CardDefId = 3113;
const PIKACHU_30TH_49: CardDefId = 3114;
const PIKACHU_30TH_51: CardDefId = 3116;
const PIKACHU_EX_30TH_53: CardDefId = 3118;
const PIKACHU_EX_30TH_54: CardDefId = 3119;
const ZAPDOS_30TH_55: CardDefId = 3120;
const ZEKROM_30TH_56: CardDefId = 3121;
const MORPEKO_30TH_61: CardDefId = 3126;
const MIRAIDON_30TH_62: CardDefId = 3127;
const MEWTWO_30TH_63: CardDefId = 3128;
const MEWTWO_EX_30TH_64: CardDefId = 3129;
const MEW_30TH_65: CardDefId = 3130;
const MEW_EX_30TH_66: CardDefId = 3131;
const ESPEON_30TH_69: CardDefId = 3134;
const ESPEON_EX_30TH_70: CardDefId = 3135;
const SYLVEON_EX_30TH_71: CardDefId = 3136;
const UNOWN_30TH_72: CardDefId = 3137;
const DRIFLOON_30TH_73: CardDefId = 3138;
const CHANDELURE_30TH_75: CardDefId = 3140;
const XERNEAS_30TH_76: CardDefId = 3141;
const COMFEY_30TH_77: CardDefId = 3142;
const LUNALA_30TH_80: CardDefId = 3145;
const GIMMIGHOUL_30TH_81: CardDefId = 3146;
const GROUDON_30TH_82: CardDefId = 3147;
const SEISMITOAD_30TH_84: CardDefId = 3149;
const LYCANROC_30TH_85: CardDefId = 3150;
const KORAIDON_30TH_86: CardDefId = 3151;
const NIDORAN_F_30TH_87: CardDefId = 3152;
const NIDORINA_30TH_88: CardDefId = 3153;
const GENGAR_EX_30TH_90: CardDefId = 3155;
const UMBREON_30TH_91: CardDefId = 3156;
const UMBREON_EX_30TH_92: CardDefId = 3157;
const MURKROW_30TH_93: CardDefId = 3158;
const SCRAGGY_30TH_94: CardDefId = 3159;
const ZOROARK_30TH_96: CardDefId = 3161;
const HYDREIGON_30TH_99: CardDefId = 3164;
const YVELTAL_30TH_100: CardDefId = 3165;
const GALARIAN_MEOWTH_30TH_101: CardDefId = 3166;
const JIRACHI_EX_30TH_102: CardDefId = 3167;
const DIALGA_30TH_103: CardDefId = 3168;
const FERROTHORN_30TH_104: CardDefId = 3169;
const SOLGALEO_30TH_105: CardDefId = 3170;
const ZACIAN_30TH_106: CardDefId = 3171;
const ZAMAZENTA_30TH_107: CardDefId = 3172;
const GHOLDENGO_30TH_108: CardDefId = 3173;
const SALAMENCE_EX_30TH_109: CardDefId = 3174;
const JANGMO_O_30TH_110: CardDefId = 3175;
const DITTO_30TH_115: CardDefId = 3180;
const EEVEE_30TH_116: CardDefId = 3181;
const SNORLAX_30TH_119: CardDefId = 3183;
const IGGLYBUFF_30TH_120: CardDefId = 3184;
const LUGIA_30TH_121: CardDefId = 3185;
const HISUIAN_ZOROARK_30TH_123: CardDefId = 3187;
const MINIOR_30TH_124: CardDefId = 3188;
const MAUSHOLD_30TH_125: CardDefId = 3189;
const DRIFLOON_MEP_5: CardDefId = 3190;
const DRIFBLIM_MEP_6: CardDefId = 3191;
const PSYDUCK_MEP_7: CardDefId = 3192;
const WHIMSICOTT_MEP_19: CardDefId = 3194;
const WEAVILE_MEP_21: CardDefId = 3196;
const SLOWPOKE_MEP_86: CardDefId = 3224;
const GRENINJA_EX_MEP_99: CardDefId = 3225;
const SYLVEON_EX_MEP_100: CardDefId = 3226;
const ESPEON_EX_MEP_108: CardDefId = 3227;
const UMBREON_EX_MEP_110: CardDefId = 3228;

// ---------------------------------------------------------------------------
// Script table: every implemented Pokémon gets `script = id` (+ ability flags)
// ---------------------------------------------------------------------------

const SCRIPTS: [(CardDefId, CardFlags); 250] = [
    (QUILLADIN_CHR_6, CardFlags::NONE),
    (CHESNAUGHT_CHR_7, CardFlags::NONE),
    (NINETALES_CHR_9, CardFlags::NONE),
    (HO_OH_CHR_10, CardFlags::NONE),
    (FENNEKIN_CHR_11, CardFlags::NONE),
    (DELPHOX_CHR_13, CardFlags::HAS_ACTIVE_ABILITY),
    (MEGA_PYROAR_EX_CHR_15, CardFlags::NONE),
    (OCTILLERY_CHR_17, CardFlags::NONE),
    (DELIBIRD_CHR_18, CardFlags::NONE),
    (KELDEO_CHR_19, CardFlags::NONE),
    (FROGADIER_CHR_21, CardFlags::NONE),
    (MEGA_GRENINJA_EX_CHR_22, CardFlags::HAS_ACTIVE_ABILITY),
    (AVALUGG_CHR_24, CardFlags::NONE),
    (GOLISOPOD_CHR_26, CardFlags::NONE),
    (FLAAFFY_CHR_28, CardFlags::NONE),
    (AMPHAROS_CHR_29, CardFlags::NONE),
    (EMOLGA_CHR_30, CardFlags::NONE),
    (DEOXYS_CHR_31, CardFlags::NONE),
    (DEOXYS_CHR_32, CardFlags::NONE),
    (DEOXYS_CHR_33, CardFlags::NONE),
    (DEOXYS_CHR_34, CardFlags::NONE),
    (MEGA_FLOETTE_EX_CHR_35, CardFlags::NONE),
    (ESPURR_CHR_36, CardFlags::NONE),
    (MEOWSTIC_CHR_37, CardFlags::NONE),
    (PHANTUMP_CHR_38, CardFlags::HAS_ACTIVE_ABILITY),
    (TREVENANT_CHR_39, CardFlags::NONE),
    (GOURGEIST_EX_CHR_41, CardFlags::NONE),
    (XERNEAS_CHR_42, CardFlags::NONE),
    (SUDOWOODO_CHR_43, CardFlags::NONE),
    (DONPHAN_CHR_45, CardFlags::NONE),
    (CLAYDOL_CHR_47, CardFlags::NONE),
    (MEGA_GALLADE_EX_CHR_48, CardFlags::NONE),
    (GOLBAT_CHR_50, CardFlags::NONE),
    (CROBAT_CHR_51, CardFlags::HAS_ACTIVE_ABILITY),
    (QWILFISH_CHR_52, CardFlags::NONE),
    (KROOKODILE_EX_CHR_55, CardFlags::NONE),
    (TRUBBISH_CHR_56, CardFlags::NONE),
    (GARBODOR_CHR_57, CardFlags::NONE),
    (METAGROSS_CHR_61, CardFlags::NONE),
    (FERROTHORN_CHR_63, CardFlags::NONE),
    (COBALION_EX_CHR_64, CardFlags::NONE),
    (MEGA_DRAGALGE_EX_CHR_65, CardFlags::NONE),
    (GOODRA_CHR_68, CardFlags::NONE),
    (TAUROS_CHR_69, CardFlags::NONE),
    (PATRAT_CHR_70, CardFlags::NONE),
    (WATCHOG_CHR_71, CardFlags::NONE),
    (CINCCINO_EX_CHR_73, CardFlags::NONE),
    (TROPIUS_PBL_1, CardFlags::NONE),
    (LURANTIS_EX_PBL_4, CardFlags::NONE),
    (POLTCHAGEIST_PBL_5, CardFlags::NONE),
    (SINISTCHA_PBL_6, CardFlags::NONE),
    (HEATRAN_PBL_7, CardFlags::NONE),
    (MEGA_DELPHOX_EX_PBL_8, CardFlags::NONE),
    (SIZZLIPEDE_PBL_9, CardFlags::NONE),
    (ARMAROUGE_PBL_12, CardFlags::NONE),
    (SEAKING_PBL_14, CardFlags::NONE),
    (WAILORD_EX_PBL_16, CardFlags::NONE),
    (RELICANTH_PBL_17, CardFlags::NONE),
    (PRIMARINA_PBL_20, CardFlags::HAS_ON_EVOLVE_ABILITY),
    (PALAFIN_PBL_22, CardFlags::NONE),
    (MANECTRIC_PBL_24, CardFlags::NONE),
    (VIKAVOLT_PBL_26, CardFlags::NONE),
    (MEGA_ZERAORA_EX_PBL_27, CardFlags::NONE),
    (MIRAIDON_PBL_28, CardFlags::NONE),
    (SLOWPOKE_PBL_29, CardFlags::NONE),
    (SLOWBRO_PBL_30, CardFlags::NONE),
    (MEGA_SLOWBRO_EX_PBL_31, CardFlags::NONE),
    (JYNX_PBL_32, CardFlags::NONE),
    (SHUPPET_PBL_33, CardFlags::NONE),
    (BANETTE_PBL_34, CardFlags::NONE),
    (SPIRITOMB_PBL_35, CardFlags::NONE),
    (LAMPENT_PBL_37, CardFlags::NONE),
    (MEGA_CHANDELURE_EX_PBL_38, CardFlags::NONE),
    (DHELMISE_PBL_39, CardFlags::NONE),
    (MARSHADOW_PBL_40, CardFlags::NONE),
    (ANNIHILAPE_PBL_41, CardFlags::NONE),
    (CRANIDOS_PBL_44, CardFlags::NONE),
    (RAMPARDOS_EX_PBL_45, CardFlags::HAS_ACTIVE_ABILITY),
    (DRILBUR_PBL_46, CardFlags::NONE),
    (KORAIDON_PBL_47, CardFlags::NONE),
    (MEGA_DARKRAI_EX_PBL_48, CardFlags::NONE),
    (MANDIBUZZ_PBL_50, CardFlags::NONE),
    (INKAY_PBL_51, CardFlags::NONE),
    (MALAMAR_PBL_52, CardFlags::NONE),
    (THIEVUL_PBL_54, CardFlags::NONE),
    (MORPEKO_EX_PBL_55, CardFlags::NONE),
    (ZARUDE_PBL_56, CardFlags::NONE),
    (MABOSSTIFF_PBL_58, CardFlags::NONE),
    (CHI_YU_PBL_59, CardFlags::NONE),
    (SKARMORY_PBL_60, CardFlags::NONE),
    (SHIELDON_PBL_61, CardFlags::NONE),
    (BASTIODON_PBL_62, CardFlags::NONE),
    (BRONZOR_PBL_63, CardFlags::NONE),
    (MEGA_EXCADRILL_EX_PBL_65, CardFlags::NONE),
    (TRUMBEAK_PBL_67, CardFlags::NONE),
    (TOUCANNON_PBL_68, CardFlags::HAS_ACTIVE_ABILITY),
    (SILVALLY_PBL_70, CardFlags::HAS_ACTIVE_ABILITY),
    (BOMBIRDIER_PBL_71, CardFlags::NONE),
    (SURSKIT_DLR_2, CardFlags::NONE),
    (MASQUERAIN_DLR_3, CardFlags::NONE),
    (CACTURNE_DLR_5, CardFlags::NONE),
    (COMBEE_DLR_6, CardFlags::NONE),
    (VESPIQUEN_DLR_7, CardFlags::NONE),
    (WIMPOD_DLR_10, CardFlags::NONE),
    (MEGA_GOLISOPOD_EX_DLR_11, CardFlags::NONE),
    (ARBOLIVA_DLR_17, CardFlags::HAS_ACTIVE_ABILITY),
    (GROWLITHE_DLR_18, CardFlags::NONE),
    (ARCANINE_DLR_19, CardFlags::NONE),
    (MAGMAR_DLR_20, CardFlags::NONE),
    (MAGMORTAR_DLR_21, CardFlags::HAS_ACTIVE_ABILITY),
    (HEAT_ROTOM_EX_DLR_23, CardFlags::NONE),
    (HEATMOR_DLR_24, CardFlags::NONE),
    (MANTINE_DLR_25, CardFlags::NONE),
    (KYOGRE_DLR_26, CardFlags::NONE),
    (JELLICENT_DLR_28, CardFlags::HAS_ACTIVE_ABILITY),
    (WISHIWASHI_EX_DLR_29, CardFlags::HAS_ACTIVE_ABILITY),
    (ELECTABUZZ_DLR_30, CardFlags::NONE),
    (ELECTIVIRE_DLR_31, CardFlags::NONE),
    (JOLTEON_DLR_32, CardFlags::NONE),
    (RAIKOU_EX_DLR_33, CardFlags::NONE),
    (THUNDURUS_DLR_35, CardFlags::NONE),
    (PINCURCHIN_DLR_36, CardFlags::NONE),
    (PAWMOT_DLR_39, CardFlags::HAS_ACTIVE_ABILITY),
    (WATTREL_DLR_40, CardFlags::NONE),
    (KILOWATTREL_DLR_41, CardFlags::NONE),
    (HYPNO_DLR_44, CardFlags::NONE),
    (GIRATINA_DLR_45, CardFlags::NONE),
    (MEGA_GOLURK_EX_DLR_47, CardFlags::NONE),
    (ENAMORUS_DLR_48, CardFlags::NONE),
    (SANDSHREW_DLR_49, CardFlags::NONE),
    (SANDSLASH_DLR_50, CardFlags::NONE),
    (STEELIX_DLR_52, CardFlags::NONE),
    (GROUDON_DLR_53, CardFlags::NONE),
    (LANDORUS_DLR_54, CardFlags::NONE),
    (NIDORAN_F_DLR_55, CardFlags::NONE),
    (NIDOQUEEN_DLR_57, CardFlags::HAS_ACTIVE_ABILITY),
    (SPINARAK_DLR_58, CardFlags::NONE),
    (ARIADOS_DLR_59, CardFlags::NONE),
    (SABLEYE_DLR_60, CardFlags::NONE),
    (SHARPEDO_DLR_62, CardFlags::NONE),
    (DARKRAI_DLR_63, CardFlags::NONE),
    (ZOROARK_EX_DLR_67, CardFlags::NONE),
    (INKAY_DLR_68, CardFlags::NONE),
    (MORPEKO_DLR_70, CardFlags::NONE),
    (ZARUDE_DLR_71, CardFlags::NONE),
    (DRUDDIGON_DLR_72, CardFlags::NONE),
    (KOMMO_O_DLR_75, CardFlags::HAS_ACTIVE_ABILITY),
    (DELIBIRD_DLR_79, CardFlags::HAS_ACTIVE_ABILITY),
    (AZURILL_DLR_80, CardFlags::HAS_ACTIVE_ABILITY),
    (ALTARIA_DLR_82, CardFlags::NONE),
    (KECLEON_DLR_83, CardFlags::NONE),
    (MEGA_RAYQUAZA_EX_DLR_84, CardFlags::HAS_ON_BENCH_ABILITY),
    (TORNADUS_DLR_85, CardFlags::NONE),
    (TALONFLAME_EX_DLR_88, CardFlags::NONE),
    (ALOLAN_EXEGGUTOR_30TH_2, CardFlags::NONE),
    (VOLBEAT_30TH_3, CardFlags::NONE),
    (ILLUMISE_30TH_4, CardFlags::NONE),
    (TROPIUS_30TH_5, CardFlags::NONE),
    (CHERUBI_30TH_6, CardFlags::NONE),
    (CHERRIM_30TH_7, CardFlags::NONE),
    (VIVILLON_30TH_8, CardFlags::HAS_ACTIVE_ABILITY),
    (MOLTRES_30TH_11, CardFlags::HAS_ACTIVE_ABILITY),
    (HO_OH_30TH_12, CardFlags::NONE),
    (VICTINI_30TH_13, CardFlags::NONE),
    (RESHIRAM_30TH_14, CardFlags::NONE),
    (FUECOCO_EX_30TH_15, CardFlags::NONE),
    (SLOWPOKE_30TH_16, CardFlags::NONE),
    (LAPRAS_30TH_17, CardFlags::NONE),
    (ARTICUNO_30TH_18, CardFlags::HAS_ACTIVE_ABILITY),
    (KYOGRE_30TH_19, CardFlags::NONE),
    (PALKIA_30TH_20, CardFlags::NONE),
    (GRENINJA_EX_30TH_21, CardFlags::NONE),
    (WISHIWASHI_30TH_22, CardFlags::NONE),
    (PIKACHU_30TH_26, CardFlags::NONE),
    (PIKACHU_30TH_28, CardFlags::NONE),
    (PIKACHU_30TH_29, CardFlags::NONE),
    (PIKACHU_30TH_33, CardFlags::NONE),
    (PIKACHU_30TH_34, CardFlags::NONE),
    (PIKACHU_30TH_37, CardFlags::NONE),
    (PIKACHU_30TH_38, CardFlags::NONE),
    (PIKACHU_30TH_40, CardFlags::NONE),
    (PIKACHU_30TH_42, CardFlags::NONE),
    (PIKACHU_30TH_43, CardFlags::NONE),
    (PIKACHU_30TH_44, CardFlags::NONE),
    (PIKACHU_30TH_46, CardFlags::NONE),
    (PIKACHU_30TH_48, CardFlags::NONE),
    (PIKACHU_30TH_49, CardFlags::NONE),
    (PIKACHU_30TH_51, CardFlags::NONE),
    (PIKACHU_EX_30TH_53, CardFlags::NONE),
    (PIKACHU_EX_30TH_54, CardFlags::NONE),
    (ZAPDOS_30TH_55, CardFlags::HAS_ACTIVE_ABILITY),
    (ZEKROM_30TH_56, CardFlags::NONE),
    (MORPEKO_30TH_61, CardFlags::NONE),
    (MIRAIDON_30TH_62, CardFlags::NONE),
    (MEWTWO_30TH_63, CardFlags::NONE),
    (MEWTWO_EX_30TH_64, CardFlags::NONE),
    (MEW_30TH_65, CardFlags::NONE),
    (MEW_EX_30TH_66, CardFlags::NONE),
    (ESPEON_30TH_69, CardFlags::NONE),
    (ESPEON_EX_30TH_70, CardFlags::NONE),
    (SYLVEON_EX_30TH_71, CardFlags::NONE),
    (UNOWN_30TH_72, CardFlags::NONE),
    (DRIFLOON_30TH_73, CardFlags::NONE),
    (CHANDELURE_30TH_75, CardFlags::NONE),
    (XERNEAS_30TH_76, CardFlags::NONE),
    (COMFEY_30TH_77, CardFlags::NONE),
    (LUNALA_30TH_80, CardFlags::NONE),
    (GIMMIGHOUL_30TH_81, CardFlags::NONE),
    (GROUDON_30TH_82, CardFlags::NONE),
    (SEISMITOAD_30TH_84, CardFlags::NONE),
    (LYCANROC_30TH_85, CardFlags::NONE),
    (KORAIDON_30TH_86, CardFlags::NONE),
    (NIDORAN_F_30TH_87, CardFlags::NONE),
    (NIDORINA_30TH_88, CardFlags::HAS_ACTIVE_ABILITY),
    (GENGAR_EX_30TH_90, CardFlags::NONE),
    (UMBREON_30TH_91, CardFlags::NONE),
    (UMBREON_EX_30TH_92, CardFlags::NONE),
    (MURKROW_30TH_93, CardFlags::NONE),
    (SCRAGGY_30TH_94, CardFlags::NONE),
    (ZOROARK_30TH_96, CardFlags::NONE),
    (HYDREIGON_30TH_99, CardFlags::NONE),
    (YVELTAL_30TH_100, CardFlags::NONE),
    (GALARIAN_MEOWTH_30TH_101, CardFlags::NONE),
    (JIRACHI_EX_30TH_102, CardFlags::NONE),
    (DIALGA_30TH_103, CardFlags::NONE),
    (FERROTHORN_30TH_104, CardFlags::NONE),
    (SOLGALEO_30TH_105, CardFlags::HAS_ACTIVE_ABILITY),
    (ZACIAN_30TH_106, CardFlags::NONE),
    (ZAMAZENTA_30TH_107, CardFlags::NONE),
    (GHOLDENGO_30TH_108, CardFlags::NONE),
    (SALAMENCE_EX_30TH_109, CardFlags::NONE),
    (JANGMO_O_30TH_110, CardFlags::NONE),
    (DITTO_30TH_115, CardFlags::NONE),
    (EEVEE_30TH_116, CardFlags::NONE),
    (SNORLAX_30TH_119, CardFlags::NONE),
    (IGGLYBUFF_30TH_120, CardFlags::NONE),
    (LUGIA_30TH_121, CardFlags::NONE),
    (HISUIAN_ZOROARK_30TH_123, CardFlags::NONE),
    (MINIOR_30TH_124, CardFlags::NONE),
    (MAUSHOLD_30TH_125, CardFlags::NONE),
    (DRIFLOON_MEP_5, CardFlags::NONE),
    (DRIFBLIM_MEP_6, CardFlags::NONE),
    (PSYDUCK_MEP_7, CardFlags::NONE),
    (WHIMSICOTT_MEP_19, CardFlags::NONE),
    (WEAVILE_MEP_21, CardFlags::NONE),
    (SLOWPOKE_MEP_86, CardFlags::NONE),
    (GRENINJA_EX_MEP_99, CardFlags::NONE),
    (SYLVEON_EX_MEP_100, CardFlags::NONE),
    (ESPEON_EX_MEP_108, CardFlags::NONE),
    (UMBREON_EX_MEP_110, CardFlags::NONE),
];

/// Every attack arm implemented below, used by the shard totality tests.
#[cfg(test)]
const ATTACK_ARMS: [(CardDefId, usize); 239] = [
    (QUILLADIN_CHR_6, 0),
    (NINETALES_CHR_9, 0),
    (HO_OH_CHR_10, 0),
    (HO_OH_CHR_10, 1),
    (FENNEKIN_CHR_11, 0),
    (DELPHOX_CHR_13, 0),
    (MEGA_PYROAR_EX_CHR_15, 0),
    (MEGA_PYROAR_EX_CHR_15, 1),
    (OCTILLERY_CHR_17, 0),
    (OCTILLERY_CHR_17, 1),
    (DELIBIRD_CHR_18, 0),
    (KELDEO_CHR_19, 1),
    (FROGADIER_CHR_21, 0),
    (MEGA_GRENINJA_EX_CHR_22, 0),
    (AVALUGG_CHR_24, 0),
    (GOLISOPOD_CHR_26, 0),
    (FLAAFFY_CHR_28, 0),
    (EMOLGA_CHR_30, 0),
    (EMOLGA_CHR_30, 1),
    (DEOXYS_CHR_31, 0),
    (DEOXYS_CHR_31, 1),
    (DEOXYS_CHR_32, 0),
    (DEOXYS_CHR_33, 0),
    (DEOXYS_CHR_34, 0),
    (MEGA_FLOETTE_EX_CHR_35, 0),
    (MEGA_FLOETTE_EX_CHR_35, 1),
    (ESPURR_CHR_36, 0),
    (MEOWSTIC_CHR_37, 0),
    (TREVENANT_CHR_39, 0),
    (TREVENANT_CHR_39, 1),
    (GOURGEIST_EX_CHR_41, 0),
    (GOURGEIST_EX_CHR_41, 1),
    (XERNEAS_CHR_42, 0),
    (SUDOWOODO_CHR_43, 0),
    (SUDOWOODO_CHR_43, 1),
    (DONPHAN_CHR_45, 0),
    (CLAYDOL_CHR_47, 0),
    (MEGA_GALLADE_EX_CHR_48, 0),
    (GOLBAT_CHR_50, 0),
    (CROBAT_CHR_51, 0),
    (QWILFISH_CHR_52, 0),
    (KROOKODILE_EX_CHR_55, 1),
    (TRUBBISH_CHR_56, 0),
    (METAGROSS_CHR_61, 0),
    (METAGROSS_CHR_61, 1),
    (FERROTHORN_CHR_63, 0),
    (MEGA_DRAGALGE_EX_CHR_65, 0),
    (MEGA_DRAGALGE_EX_CHR_65, 1),
    (GOODRA_CHR_68, 0),
    (TAUROS_CHR_69, 0),
    (WATCHOG_CHR_71, 0),
    (TROPIUS_PBL_1, 0),
    (LURANTIS_EX_PBL_4, 0),
    (POLTCHAGEIST_PBL_5, 0),
    (SINISTCHA_PBL_6, 0),
    (HEATRAN_PBL_7, 1),
    (MEGA_DELPHOX_EX_PBL_8, 0),
    (MEGA_DELPHOX_EX_PBL_8, 1),
    (SIZZLIPEDE_PBL_9, 1),
    (ARMAROUGE_PBL_12, 0),
    (SEAKING_PBL_14, 0),
    (WAILORD_EX_PBL_16, 1),
    (RELICANTH_PBL_17, 0),
    (PRIMARINA_PBL_20, 0),
    (PALAFIN_PBL_22, 0),
    (MANECTRIC_PBL_24, 0),
    (MANECTRIC_PBL_24, 1),
    (VIKAVOLT_PBL_26, 0),
    (VIKAVOLT_PBL_26, 1),
    (MEGA_ZERAORA_EX_PBL_27, 0),
    (SLOWPOKE_PBL_29, 0),
    (SLOWBRO_PBL_30, 0),
    (MEGA_SLOWBRO_EX_PBL_31, 0),
    (JYNX_PBL_32, 0),
    (BANETTE_PBL_34, 0),
    (SPIRITOMB_PBL_35, 0),
    (LAMPENT_PBL_37, 0),
    (MEGA_CHANDELURE_EX_PBL_38, 0),
    (DHELMISE_PBL_39, 0),
    (MARSHADOW_PBL_40, 0),
    (ANNIHILAPE_PBL_41, 0),
    (CRANIDOS_PBL_44, 0),
    (RAMPARDOS_EX_PBL_45, 0),
    (DRILBUR_PBL_46, 0),
    (KORAIDON_PBL_47, 0),
    (KORAIDON_PBL_47, 1),
    (MEGA_DARKRAI_EX_PBL_48, 0),
    (MEGA_DARKRAI_EX_PBL_48, 1),
    (MANDIBUZZ_PBL_50, 0),
    (INKAY_PBL_51, 0),
    (MALAMAR_PBL_52, 1),
    (THIEVUL_PBL_54, 0),
    (MORPEKO_EX_PBL_55, 0),
    (ZARUDE_PBL_56, 0),
    (ZARUDE_PBL_56, 1),
    (MABOSSTIFF_PBL_58, 1),
    (CHI_YU_PBL_59, 0),
    (SKARMORY_PBL_60, 0),
    (SHIELDON_PBL_61, 0),
    (BRONZOR_PBL_63, 0),
    (MEGA_EXCADRILL_EX_PBL_65, 1),
    (TRUMBEAK_PBL_67, 0),
    (TOUCANNON_PBL_68, 0),
    (BOMBIRDIER_PBL_71, 0),
    (SURSKIT_DLR_2, 0),
    (MASQUERAIN_DLR_3, 0),
    (MASQUERAIN_DLR_3, 1),
    (CACTURNE_DLR_5, 0),
    (CACTURNE_DLR_5, 1),
    (COMBEE_DLR_6, 0),
    (COMBEE_DLR_6, 1),
    (VESPIQUEN_DLR_7, 1),
    (MEGA_GOLISOPOD_EX_DLR_11, 0),
    (GROWLITHE_DLR_18, 0),
    (ARCANINE_DLR_19, 0),
    (MAGMAR_DLR_20, 0),
    (HEAT_ROTOM_EX_DLR_23, 0),
    (HEATMOR_DLR_24, 0),
    (MANTINE_DLR_25, 0),
    (KYOGRE_DLR_26, 1),
    (ELECTABUZZ_DLR_30, 0),
    (ELECTIVIRE_DLR_31, 1),
    (JOLTEON_DLR_32, 1),
    (RAIKOU_EX_DLR_33, 0),
    (RAIKOU_EX_DLR_33, 1),
    (THUNDURUS_DLR_35, 0),
    (PINCURCHIN_DLR_36, 0),
    (WATTREL_DLR_40, 0),
    (KILOWATTREL_DLR_41, 0),
    (HYPNO_DLR_44, 0),
    (GIRATINA_DLR_45, 0),
    (ENAMORUS_DLR_48, 0),
    (SANDSHREW_DLR_49, 0),
    (STEELIX_DLR_52, 0),
    (GROUDON_DLR_53, 1),
    (LANDORUS_DLR_54, 0),
    (NIDORAN_F_DLR_55, 0),
    (SPINARAK_DLR_58, 1),
    (ARIADOS_DLR_59, 0),
    (ARIADOS_DLR_59, 1),
    (SABLEYE_DLR_60, 0),
    (SABLEYE_DLR_60, 1),
    (SHARPEDO_DLR_62, 0),
    (DARKRAI_DLR_63, 0),
    (ZOROARK_EX_DLR_67, 0),
    (INKAY_DLR_68, 0),
    (MORPEKO_DLR_70, 0),
    (ZARUDE_DLR_71, 1),
    (DRUDDIGON_DLR_72, 0),
    (KECLEON_DLR_83, 0),
    (MEGA_RAYQUAZA_EX_DLR_84, 0),
    (TORNADUS_DLR_85, 0),
    (TALONFLAME_EX_DLR_88, 0),
    (VOLBEAT_30TH_3, 0),
    (TROPIUS_30TH_5, 0),
    (CHERUBI_30TH_6, 0),
    (CHERRIM_30TH_7, 0),
    (HO_OH_30TH_12, 0),
    (VICTINI_30TH_13, 0),
    (RESHIRAM_30TH_14, 1),
    (FUECOCO_EX_30TH_15, 1),
    (SLOWPOKE_30TH_16, 0),
    (LAPRAS_30TH_17, 0),
    (ARTICUNO_30TH_18, 0),
    (KYOGRE_30TH_19, 0),
    (PALKIA_30TH_20, 0),
    (GRENINJA_EX_30TH_21, 0),
    (PIKACHU_30TH_26, 0),
    (PIKACHU_30TH_29, 0),
    (PIKACHU_30TH_34, 0),
    (PIKACHU_30TH_37, 0),
    (PIKACHU_30TH_38, 0),
    (PIKACHU_30TH_40, 0),
    (PIKACHU_30TH_42, 0),
    (PIKACHU_30TH_43, 0),
    (PIKACHU_30TH_44, 0),
    (PIKACHU_30TH_46, 0),
    (PIKACHU_30TH_48, 0),
    (PIKACHU_30TH_49, 0),
    (PIKACHU_30TH_51, 0),
    (PIKACHU_EX_30TH_53, 0),
    (PIKACHU_EX_30TH_53, 1),
    (PIKACHU_EX_30TH_54, 0),
    (ZEKROM_30TH_56, 1),
    (MORPEKO_30TH_61, 0),
    (MIRAIDON_30TH_62, 1),
    (MEWTWO_30TH_63, 0),
    (MEWTWO_EX_30TH_64, 0),
    (MEW_30TH_65, 0),
    (MEW_EX_30TH_66, 0),
    (ESPEON_30TH_69, 0),
    (ESPEON_EX_30TH_70, 0),
    (SYLVEON_EX_30TH_71, 0),
    (UNOWN_30TH_72, 0),
    (DRIFLOON_30TH_73, 0),
    (CHANDELURE_30TH_75, 0),
    (XERNEAS_30TH_76, 0),
    (COMFEY_30TH_77, 0),
    (LUNALA_30TH_80, 0),
    (GIMMIGHOUL_30TH_81, 0),
    (GROUDON_30TH_82, 0),
    (SEISMITOAD_30TH_84, 0),
    (LYCANROC_30TH_85, 0),
    (KORAIDON_30TH_86, 1),
    (NIDORAN_F_30TH_87, 0),
    (GENGAR_EX_30TH_90, 0),
    (UMBREON_30TH_91, 0),
    (UMBREON_EX_30TH_92, 0),
    (MURKROW_30TH_93, 0),
    (SCRAGGY_30TH_94, 0),
    (HYDREIGON_30TH_99, 0),
    (GALARIAN_MEOWTH_30TH_101, 1),
    (JIRACHI_EX_30TH_102, 0),
    (JIRACHI_EX_30TH_102, 1),
    (DIALGA_30TH_103, 0),
    (FERROTHORN_30TH_104, 1),
    (SOLGALEO_30TH_105, 0),
    (ZACIAN_30TH_106, 0),
    (ZAMAZENTA_30TH_107, 0),
    (GHOLDENGO_30TH_108, 0),
    (SALAMENCE_EX_30TH_109, 0),
    (SALAMENCE_EX_30TH_109, 1),
    (JANGMO_O_30TH_110, 0),
    (DITTO_30TH_115, 0),
    (EEVEE_30TH_116, 0),
    (SNORLAX_30TH_119, 0),
    (IGGLYBUFF_30TH_120, 0),
    (LUGIA_30TH_121, 0),
    (HISUIAN_ZOROARK_30TH_123, 1),
    (MINIOR_30TH_124, 0),
    (MAUSHOLD_30TH_125, 0),
    (DRIFLOON_MEP_5, 0),
    (DRIFBLIM_MEP_6, 1),
    (WHIMSICOTT_MEP_19, 0),
    (WEAVILE_MEP_21, 0),
    (GRENINJA_EX_MEP_99, 0),
    (SYLVEON_EX_MEP_100, 0),
    (ESPEON_EX_MEP_108, 0),
    (UMBREON_EX_MEP_110, 0),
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

const TRANSFORMATION_TOME: CardDefId = 2879;

/// Every Pokémon print that has the Bug Out attack (used by that attack's
/// bottom-7-deck count). Matching on integer ids avoids any string lookup.
const BUG_OUT_IDS: [CardDefId; 4] = [2891, 2969, 2972, 3024];

/// Every Pokémon with the Hide 'n' Sneak Ability (used by the discard counts).
const HIDE_N_SNEAK_IDS: [CardDefId; 4] = [2887, 2888, 2915, 2916];

/// Stadium prints whose name contains "Legendary" (Brutal Whirlpool / Brutal Lands).
const LEGENDARY_STADIUMS: [CardDefId; 3] = [3059, 3060, 3061];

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
fn is_ex(id: CardDefId) -> bool {
    card_def(id).flags.contains(CardFlags::IS_EX)
}

#[inline]
fn opp_active_is_ex(state: &GameState, attacker: PlayerId) -> bool {
    is_ex(active_id(state, opponent(attacker)))
}

#[inline]
fn active_stage(state: &GameState, p: PlayerId) -> Stage {
    card_def(active_id(state, p)).stage
}

#[inline]
fn active_type(state: &GameState, p: PlayerId) -> EnergyType {
    card_def(active_id(state, p)).energy_type
}

#[inline]
fn n_energy(state: &GameState, p: PlayerId, slot: SlotRef) -> u16 {
    get_slot(state, p, slot).energies.len() as u16
}

fn n_energy_typed(state: &GameState, p: PlayerId, slot: SlotRef, et: EnergyType) -> u16 {
    let energies = get_slot(state, p, slot).energies.as_slice();
    let mut i = 0usize;
    let mut n = 0u16;
    while i < energies.len() {
        if card_def(state.cards[energies[i] as usize].def_id).energy_type == et {
            n += 1;
        }
        i += 1;
    }
    n
}


fn n_special_energy(state: &GameState, p: PlayerId, slot: SlotRef) -> u16 {
    let energies = get_slot(state, p, slot).energies.as_slice();
    let mut i = 0usize;
    let mut n = 0u16;
    while i < energies.len() {
        if !card_def(state.cards[energies[i] as usize].def_id)
            .flags
            .contains(CardFlags::IS_BASIC_ENERGY)
        {
            n += 1;
        }
        i += 1;
    }
    n
}

fn own_energy_total_typed(state: &GameState, p: PlayerId, et: EnergyType) -> u16 {
    let mut n = n_energy_typed(state, p, SlotRef::Active, et);
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        n += n_energy_typed(state, p, SlotRef::Bench(b), et);
        b += 1;
    }
    n
}

fn opp_energy_total(state: &GameState, of: PlayerId) -> u16 {
    let mut n = n_energy(state, of, SlotRef::Active);
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        n += n_energy(state, of, SlotRef::Bench(b));
        b += 1;
    }
    n
}

fn in_play_count(state: &GameState, p: PlayerId) -> u16 {
    let mut n = 0u16;
    let mut s = 0usize;
    while s < MAX_SLOTS {
        if !get_slot(state, p, SlotRef::from_index(s).unwrap()).is_empty() {
            n += 1;
        }
        s += 1;
    }
    n
}

fn in_play_by_def(state: &GameState, p: PlayerId, id: CardDefId) -> bool {
    let mut s = 0usize;
    while s < MAX_SLOTS {
        if let Some(top) = get_slot(state, p, SlotRef::from_index(s).unwrap()).top_card() {
            if state.cards[top as usize].def_id == id {
                return true;
            }
        }
        s += 1;
    }
    false
}

fn bench_by_def(state: &GameState, p: PlayerId, id: CardDefId) -> bool {
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        if let Some(top) = get_slot(state, p, SlotRef::Bench(b)).top_card() {
            if state.cards[top as usize].def_id == id {
                return true;
            }
        }
        b += 1;
    }
    false
}


fn count_name_in_play(state: &GameState, p: PlayerId, name_id: u16) -> u16 {
    let mut n = 0u16;
    let mut s = 0usize;
    while s < MAX_SLOTS {
        if let Some(top) = get_slot(state, p, SlotRef::from_index(s).unwrap()).top_card() {
            if card_def(state.cards[top as usize].def_id).name_id == name_id {
                n += 1;
            }
        }
        s += 1;
    }
    n
}

fn opp_has_ex(state: &GameState, p: PlayerId) -> bool {
    let opp = opponent(p);
    let mut s = 0usize;
    while s < MAX_SLOTS {
        if let Some(top) = get_slot(state, opp, SlotRef::from_index(s).unwrap()).top_card() {
            if card_def(state.cards[top as usize].def_id)
                .flags
                .contains(CardFlags::IS_EX)
            {
                return true;
            }
        }
        s += 1;
    }
    false
}

fn opp_ability_count(state: &GameState, p: PlayerId) -> u16 {
    let opp = opponent(p);
    let mut n = 0u16;
    let mut s = 0usize;
    while s < MAX_SLOTS {
        if let Some(top) = get_slot(state, opp, SlotRef::from_index(s).unwrap()).top_card() {
            if card_def(state.cards[top as usize].def_id)
                .flags
                .contains(CardFlags::HAS_ABILITY)
            {
                n += 1;
            }
        }
        s += 1;
    }
    n
}

fn opp_damage_counters(state: &GameState, p: PlayerId) -> u16 {
    let opp = opponent(p);
    let mut n = get_slot(state, opp, SlotRef::Active).damage / 10;
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        n += get_slot(state, opp, SlotRef::Bench(b)).damage / 10;
        b += 1;
    }
    n
}

fn bench_damaged_n(state: &GameState, p: PlayerId) -> u16 {
    let mut n = 0u16;
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        let slot = get_slot(state, p, SlotRef::Bench(b));
        if !slot.is_empty() && slot.damage > 0 {
            n += 1;
        }
        b += 1;
    }
    n
}

fn bench_hp30_n(state: &GameState, p: PlayerId) -> u16 {
    let mut n = 0u16;
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        if let Some(top) = get_slot(state, p, SlotRef::Bench(b)).top_card() {
            if card_def(state.cards[top as usize].def_id).hp == 30 {
                n += 1;
            }
        }
        b += 1;
    }
    n
}

fn slot_has_tool(state: &GameState, p: PlayerId, slot: SlotRef) -> bool {
    !get_slot(state, p, slot).tools.is_empty()
}

/// Types of Basic Energy attached to all of a player's Pokémon (bitmask + popcount).
fn distinct_basic_energy_types(state: &GameState, p: PlayerId) -> u16 {
    let mut mask = 0u16;
    let mut s = 0usize;
    while s < MAX_SLOTS {
        let energies = get_slot(state, p, SlotRef::from_index(s).unwrap())
            .energies
            .as_slice();
        let mut i = 0usize;
        while i < energies.len() {
            let d = card_def(state.cards[energies[i] as usize].def_id);
            if d.flags.contains(CardFlags::IS_BASIC_ENERGY) {
                mask |= 1u16 << (d.energy_type as u8);
            }
            i += 1;
        }
        s += 1;
    }
    mask.count_ones() as u16
}

fn distinct_pokemon_types_in_hand(state: &GameState, p: PlayerId) -> u16 {
    let hand = state.players[p as usize].hand.as_slice();
    let mut mask = 0u16;
    let mut i = 0usize;
    while i < hand.len() {
        let d = card_def(state.cards[hand[i] as usize].def_id);
        if d.kind == CardKind::Pokemon {
            mask |= 1u16 << (d.energy_type as u8);
        }
        i += 1;
    }
    mask.count_ones() as u16
}

fn energy_in_discard(state: &GameState, p: PlayerId) -> u16 {
    let discard = state.players[p as usize].discard.as_slice();
    let mut i = 0usize;
    let mut n = 0u16;
    while i < discard.len() {
        if card_def(state.cards[discard[i] as usize].def_id).kind == CardKind::Energy {
            n += 1;
        }
        i += 1;
    }
    n
}

fn basic_energy_in_discard_typed(state: &GameState, p: PlayerId, et: EnergyType) -> u16 {
    let discard = state.players[p as usize].discard.as_slice();
    let mut i = 0usize;
    let mut n = 0u16;
    while i < discard.len() {
        let d = card_def(state.cards[discard[i] as usize].def_id);
        if d.flags.contains(CardFlags::IS_BASIC_ENERGY) && d.energy_type == et {
            n += 1;
        }
        i += 1;
    }
    n
}

fn discard_hide_n_sneak_n(state: &GameState, p: PlayerId) -> u16 {
    let discard = state.players[p as usize].discard.as_slice();
    let mut i = 0usize;
    let mut n = 0u16;
    while i < discard.len() {
        let did = state.cards[discard[i] as usize].def_id;
        let mut k = 0usize;
        while k < HIDE_N_SNEAK_IDS.len() {
            if HIDE_N_SNEAK_IDS[k] == did {
                n += 1;
                break;
            }
            k += 1;
        }
        i += 1;
    }
    n
}

/// True when this slot's previous evolution stage is `id` and it evolved this turn.
fn evolved_from_this_turn(state: &GameState, p: PlayerId, slot: SlotRef, id: CardDefId) -> bool {
    let s = get_slot(state, p, slot);
    let l = s.pokemon_stack.len();
    if l < 2 || s.played_turn != state.turn {
        return false;
    }
    let prev = s.pokemon_stack.get(l - 2).unwrap();
    state.cards[prev as usize].def_id == id
}

fn legendary_stadium_in_play(state: &GameState) -> bool {
    let Some((_, inst)) = state.stadium else {
        return false;
    };
    let did = state.cards[inst as usize].def_id;
    let mut i = 0usize;
    while i < LEGENDARY_STADIUMS.len() {
        if LEGENDARY_STADIUMS[i] == did {
            return true;
        }
        i += 1;
    }
    false
}

// ---------------------------------------------------------------------------
// Damage primitives
//
// `active_hit` is the single funnel for Active-vs-Active base damage. It mirrors
// the core three-layer pipeline but allows attacks that ignore Resistance, ignore
// Weakness, or ignore all effects on the Defending Pokémon.
// ---------------------------------------------------------------------------

fn active_hit(
    state: &mut GameState,
    attacker: PlayerId,
    base: u16,
    use_weakness: bool,
    use_resistance: bool,
    shields: bool,
) {
    if base == 0 {
        return;
    }
    let defender = opponent(attacker);
    if state.players[defender as usize].active.is_empty() {
        return;
    }
    let bonus = has_outgoing_attack_bonus(state, attacker);
    let mut dmg = ((base as i32) + (bonus as i32)).max(0) as u16;
    let atk_type = active_type(state, attacker);
    let target = card_def(active_id(state, defender));
    if use_weakness && target.weakness == Some(atk_type) {
        dmg = dmg.saturating_mul(2);
    }
    if use_resistance {
        if let Some((rt, rv)) = target.resistance {
            if rt == atk_type {
                dmg = dmg.saturating_sub(rv);
            }
        }
    }
    if shields {
        if let Some(final_dmg) =
            resolve_put_damage_hooks(state, attacker, defender, SlotRef::Active, dmg, true)
        {
            state.players[defender as usize].active.damage = state.players[defender as usize]
                .active
                .damage
                .saturating_add(final_dmg);
            if final_dmg > 0 {
                if let Some(hooks) = script_hooks() {
                    (hooks.on_after_damage)(state, attacker, defender, SlotRef::Active, final_dmg);
                }
            }
        }
    } else {
        state.players[defender as usize].active.damage = state.players[defender as usize]
            .active
            .damage
            .saturating_add(dmg);
    }
}

#[inline]
fn hit(state: &mut GameState, attacker: PlayerId, dmg: u16) {
    active_hit(state, attacker, dmg, true, true, true);
}

#[inline]
fn hit_no_resistance(state: &mut GameState, attacker: PlayerId, dmg: u16) {
    active_hit(state, attacker, dmg, true, false, true);
}

#[inline]
fn hit_no_weakness(state: &mut GameState, attacker: PlayerId, dmg: u16) {
    active_hit(state, attacker, dmg, false, true, true);
}

#[inline]
fn hit_no_effects(state: &mut GameState, attacker: PlayerId, dmg: u16) {
    active_hit(state, attacker, dmg, true, true, false);
}

#[inline]
fn hit_pure(state: &mut GameState, attacker: PlayerId, dmg: u16) {
    active_hit(state, attacker, dmg, false, false, false);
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

fn counters_bench_slot(state: &mut GameState, attacker: PlayerId, b: u8, n: u16) {
    let opp = opponent(attacker);
    let s = get_slot_mut(state, opp, SlotRef::Bench(b));
    if !s.is_empty() {
        s.damage = s.damage.saturating_add(n.saturating_mul(10));
    }
}

fn counters_all_opp(state: &mut GameState, attacker: PlayerId, n: u16) {
    let opp = opponent(attacker);
    add_damage(state, opp, SlotRef::Active, n.saturating_mul(10));
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        counters_bench_slot(state, attacker, b, n);
        b += 1;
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

/// 30-damage-per-counter snipe of the opponent Pokémon holding the most counters.
fn snipe_most_counters(state: &mut GameState, attacker: PlayerId, per_counter: u16) {
    let opp = opponent(attacker);
    let mut best = SlotRef::Active;
    let mut best_dmg = 0u16;
    let mut s = 0usize;
    while s < MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        let d = get_slot(state, opp, sref).damage;
        if d > best_dmg {
            best_dmg = d;
            best = sref;
        }
        s += 1;
    }
    if best_dmg > 0 {
        add_damage(state, opp, best, per_counter * (best_dmg / 10));
    }
}

/// 70 damage to the first opponent Pokémon that has a Special Energy attached.
fn snipe_special_energy_holder(state: &mut GameState, attacker: PlayerId, dmg: u16) {
    let opp = opponent(attacker);
    let mut s = 0usize;
    while s < MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        if !get_slot(state, opp, sref).is_empty() && n_special_energy(state, opp, sref) > 0 {
            add_damage(state, opp, sref, dmg);
            return;
        }
        s += 1;
    }
}

/// Quadruple the damage counters on up to two opponent Pokémon that already have any.
fn quadruple_two_opp_counters(state: &mut GameState, attacker: PlayerId) {
    let opp = opponent(attacker);
    let mut done = 0u8;
    let mut s = 0usize;
    while s < MAX_SLOTS && done < 2 {
        let sref = SlotRef::from_index(s).unwrap();
        let slot = get_slot_mut(state, opp, sref);
        if !slot.is_empty() && slot.damage > 0 {
            slot.damage = slot.damage.saturating_mul(4);
            done += 1;
        }
        s += 1;
    }
}

/// Place counters on the opponent's Active until its remaining HP is `leave_hp`.
fn counters_active_to_remaining(state: &mut GameState, attacker: PlayerId, leave_hp: u16) {
    let opp = opponent(attacker);
    let hp = core_max_hp(state, opp, SlotRef::Active);
    if hp > leave_hp {
        let want = hp - leave_hp;
        if get_slot(state, opp, SlotRef::Active).damage < want {
            add_damage(state, opp, SlotRef::Active, want - get_slot(state, opp, SlotRef::Active).damage);
        }
    }
}

fn damage_own_bench_first(state: &mut GameState, p: PlayerId, dmg: u16) {
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        let s = get_slot_mut(state, p, SlotRef::Bench(b));
        if !s.is_empty() {
            s.damage = s.damage.saturating_add(dmg);
            return;
        }
        b += 1;
    }
}

fn damage_own_bench_all(state: &mut GameState, p: PlayerId, dmg: u16) {
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        let s = get_slot_mut(state, p, SlotRef::Bench(b));
        if !s.is_empty() {
            s.damage = s.damage.saturating_add(dmg);
        }
        b += 1;
    }
}

fn damage_ex_all(state: &mut GameState, attacker: PlayerId, dmg: u16) {
    let opp = opponent(attacker);
    let mut s = 0usize;
    while s < MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        if let Some(top) = get_slot(state, opp, sref).top_card() {
            if card_def(state.cards[top as usize].def_id)
                .flags
                .contains(CardFlags::IS_EX)
            {
                if let Some(d) = resolve_put_damage_hooks(state, attacker, opp, sref, dmg, true) {
                    add_damage(state, opp, sref, d);
                }
            }
        }
        s += 1;
    }
}

/// Discard the top `n` cards of `owner`'s deck, counting Basic Energy of `et`.
fn mill_count_basic_typed(state: &mut GameState, owner: PlayerId, n: u8, et: EnergyType) -> u16 {
    let mut k = 0u8;
    let mut e = 0u16;
    while k < n {
        let Some(c) = state.players[owner as usize].deck.pop() else {
            break;
        };
        let d = card_def(state.cards[c as usize].def_id);
        if d.flags.contains(CardFlags::IS_BASIC_ENERGY) && d.energy_type == et {
            e += 1;
        }
        state.players[owner as usize].discard.push(c);
        k += 1;
    }
    e
}

/// Reveal the bottom seven cards of `p`'s deck and count the Bug Out Pokémon among
/// them; those return to the deck (then shuffle), everything else is discarded.
fn bug_out_bottom_seven(state: &mut GameState, p: PlayerId) -> u16 {
    let take = state.players[p as usize].deck.len().min(7);
    let mut found = 0u16;
    let mut k = 0usize;
    while k < take {
        let Some(c) = state.players[p as usize].deck.remove_at(0) else {
            break;
        };
        let did = state.cards[c as usize].def_id;
        let is_pokemon = card_def(did).kind == CardKind::Pokemon;
        let mut j = 0usize;
        let mut bug = false;
        while j < BUG_OUT_IDS.len() {
            if BUG_OUT_IDS[j] == did {
                bug = true;
                break;
            }
            j += 1;
        }
        if is_pokemon && bug {
            state.players[p as usize].deck.push(c);
            found += 1;
        } else {
            state.players[p as usize].discard.push(c);
        }
        k += 1;
    }
    if found > 0 {
        state
            .rng
            .shuffle(state.players[p as usize].deck.as_mut_slice());
    }
    found
}

// ---------------------------------------------------------------------------
// Healing / status / modifiers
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

fn heal_all_both(state: &mut GameState, amt: u16) {
    heal_all_own(state, 0, amt);
    heal_all_own(state, 1, amt);
}

/// Heal the most damaged own Pokémon by `amt` (deterministic choice for "1 of your Pokémon").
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
    let sref = SlotRef::from_index(best).unwrap();
    heal_slot(state, p, sref, amt);
    true
}

/// Heal the most damaged own Benched Pokémon to full HP.
fn heal_bench_most_full(state: &mut GameState, p: PlayerId) -> bool {
    let mut best = usize::MAX;
    let mut best_dmg = 0u16;
    let mut b = 0usize;
    while b < MAX_BENCH {
        let slot = get_slot(state, p, SlotRef::Bench(b as u8));
        if !slot.is_empty() && slot.damage > best_dmg {
            best_dmg = slot.damage;
            best = b;
        }
        b += 1;
    }
    if best == usize::MAX {
        return false;
    }
    get_slot_mut(state, p, SlotRef::Bench(best as u8)).damage = 0;
    true
}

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
fn clear_conditions(state: &mut GameState, p: PlayerId) {
    state.players[p as usize].active.conditions.clear();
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

fn cannot_attack_self_next_turn(state: &mut GameState, p: PlayerId, source: CardDefId) {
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

// ---------------------------------------------------------------------------
// Energy / card movement
// ---------------------------------------------------------------------------


fn discard_all_energy(state: &mut GameState, owner: PlayerId, slot: SlotRef) {
    loop {
        let e = get_slot_mut(state, owner, slot).energies.pop();
        let Some(card) = e else { break };
        state.players[owner as usize].discard.push(card);
    }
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
        {
            let energies = get_slot(state, owner, slot).energies.as_slice();
            let mut i = 0usize;
            while i < energies.len() {
                if card_def(state.cards[energies[i] as usize].def_id).energy_type == et {
                    idx = Some(i);
                    break;
                }
                i += 1;
            }
        }
        let Some(i) = idx else { break };
        let e = get_slot_mut(state, owner, slot).energies.remove_at(i).unwrap();
        state.players[owner as usize].discard.push(e);
        k += 1;
    }
    k
}


fn energy_typed_to_hand_self(
    state: &mut GameState,
    owner: PlayerId,
    slot: SlotRef,
    et: EnergyType,
) -> bool {
    let mut idx = None;
    {
        let energies = get_slot(state, owner, slot).energies.as_slice();
        let mut i = 0usize;
        while i < energies.len() {
            if card_def(state.cards[energies[i] as usize].def_id).energy_type == et {
                idx = Some(i);
                break;
            }
            i += 1;
        }
    }
    let Some(i) = idx else { return false };
    let e = get_slot_mut(state, owner, slot).energies.remove_at(i).unwrap();
    let ok = state.players[owner as usize].hand.push(e);
    if !ok {
        state.players[owner as usize].discard.push(e);
    }
    true
}

fn discard_opp_energy(state: &mut GameState, chooser: PlayerId) -> bool {
    let opp = opponent(chooser);
    let e = get_slot_mut(state, opp, SlotRef::Active).energies.pop();
    let Some(card) = e else { return false };
    state.players[opp as usize].discard.push(card);
    true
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

fn move_energy_active_to_bench(state: &mut GameState, p: PlayerId) -> bool {
    let e = get_slot_mut(state, p, SlotRef::Active).energies.pop();
    let Some(card) = e else { return false };
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        if !get_slot(state, p, SlotRef::Bench(b)).is_empty() {
            get_slot_mut(state, p, SlotRef::Bench(b)).energies.push(card);
            return true;
        }
        b += 1;
    }
    get_slot_mut(state, p, SlotRef::Active).energies.push(card);
    false
}

fn move_opp_energy_to_bench(state: &mut GameState, chooser: PlayerId) -> bool {
    let opp = opponent(chooser);
    let e = get_slot_mut(state, opp, SlotRef::Active).energies.pop();
    let Some(card) = e else { return false };
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        if !get_slot(state, opp, SlotRef::Bench(b)).is_empty() {
            get_slot_mut(state, opp, SlotRef::Bench(b)).energies.push(card);
            return true;
        }
        b += 1;
    }
    get_slot_mut(state, opp, SlotRef::Active).energies.push(card);
    false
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
        {
            let hand = state.players[p as usize].hand.as_slice();
            let mut i = 0usize;
            while i < hand.len() {
                let d = card_def(state.cards[hand[i] as usize].def_id);
                if d.flags.contains(CardFlags::IS_BASIC_ENERGY)
                    && (et.is_none() || Some(d.energy_type) == et)
                {
                    idx = Some(i);
                    break;
                }
                i += 1;
            }
        }
        let Some(i) = idx else { break };
        let card = state.players[p as usize].hand.remove_at(i).unwrap();
        get_slot_mut(state, p, slot).energies.push(card);
        k += 1;
    }
    k
}

fn attach_all_basic_from_hand(state: &mut GameState, p: PlayerId, slot: SlotRef) -> u8 {
    let mut k = 0u8;
    loop {
        let mut idx = None;
        {
            let hand = state.players[p as usize].hand.as_slice();
            let mut i = 0usize;
            while i < hand.len() {
                if card_def(state.cards[hand[i] as usize].def_id)
                    .flags
                    .contains(CardFlags::IS_BASIC_ENERGY)
                {
                    idx = Some(i);
                    break;
                }
                i += 1;
            }
        }
        let Some(i) = idx else { break };
        let card = state.players[p as usize].hand.remove_at(i).unwrap();
        get_slot_mut(state, p, slot).energies.push(card);
        if k == 200 {
            break;
        }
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
        {
            let deck = state.players[p as usize].deck.as_slice();
            let mut i = 0usize;
            while i < deck.len() {
                let d = card_def(state.cards[deck[i] as usize].def_id);
                if d.flags.contains(CardFlags::IS_BASIC_ENERGY)
                    && (et.is_none() || Some(d.energy_type) == et)
                {
                    idx = Some(i);
                    break;
                }
                i += 1;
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

fn discard_hand_basic_energy(
    state: &mut GameState,
    p: PlayerId,
    et: Option<EnergyType>,
    n: u8,
) -> u8 {
    let mut k = 0u8;
    while k < n {
        let mut idx = None;
        {
            let hand = state.players[p as usize].hand.as_slice();
            let mut i = 0usize;
            while i < hand.len() {
                let d = card_def(state.cards[hand[i] as usize].def_id);
                if d.flags.contains(CardFlags::IS_BASIC_ENERGY)
                    && (et.is_none() || Some(d.energy_type) == et)
                {
                    idx = Some(i);
                    break;
                }
                i += 1;
            }
        }
        let Some(i) = idx else { break };
        let card = state.players[p as usize].hand.remove_at(i).unwrap();
        state.players[p as usize].discard.push(card);
        k += 1;
    }
    k
}

fn discard_basic_energy_n(state: &mut GameState, owner: PlayerId, slot: SlotRef, max: u8) -> u8 {
    let mut k = 0u8;
    while k < max {
        let mut idx = None;
        {
            let energies = get_slot(state, owner, slot).energies.as_slice();
            let mut i = 0usize;
            while i < energies.len() {
                if card_def(state.cards[energies[i] as usize].def_id)
                    .flags
                    .contains(CardFlags::IS_BASIC_ENERGY)
                {
                    idx = Some(i);
                    break;
                }
                i += 1;
            }
        }
        let Some(i) = idx else { break };
        let e = get_slot_mut(state, owner, slot).energies.remove_at(i).unwrap();
        state.players[owner as usize].discard.push(e);
        k += 1;
    }
    k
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

fn shuffle_random_opp_hand_to_deck(state: &mut GameState, chooser: PlayerId) -> bool {
    let opp = opponent(chooser);
    let len = state.players[opp as usize].hand.len();
    if len == 0 {
        return false;
    }
    let idx = state.rng.gen_range(len);
    let card = state.players[opp as usize].hand.remove_at(idx).unwrap();
    state.players[opp as usize].deck.push(card);
    state
        .rng
        .shuffle(state.players[opp as usize].deck.as_mut_slice());
    true
}


/// Put the first Item card found in the opponent's hand on the bottom of their deck.
fn opp_hand_item_to_bottom(state: &mut GameState, chooser: PlayerId) -> bool {
    let opp = opponent(chooser);
    let mut idx = None;
    {
        let hand = state.players[opp as usize].hand.as_slice();
        let mut i = 0usize;
        while i < hand.len() {
            let d = card_def(state.cards[hand[i] as usize].def_id);
            if d.kind == CardKind::Trainer && d.trainer_kind == Some(ct_core::types::TrainerKind::Item)
            {
                idx = Some(i);
                break;
            }
            i += 1;
        }
    }
    let Some(i) = idx else { return false };
    let card = state.players[opp as usize].hand.remove_at(i).unwrap();
    state.push_to_deck_bottom(opp, &[card]);
    true
}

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

fn take_prizes(state: &mut GameState, p: PlayerId, n: u8) {
    let mut left = n;
    let mut i = 0usize;
    while i < PRIZE_COUNT && left > 0 {
        if let Some(c) = state.players[p as usize].prizes[i].card.take() {
            let ok = state.players[p as usize].hand.push(c);
            if !ok {
                state.players[p as usize].discard.push(c);
            }
            left -= 1;
        }
        i += 1;
    }
}

fn discard_stadium(state: &mut GameState) -> bool {
    if let Some((owner, inst)) = state.stadium.take() {
        state.players[owner as usize].discard.push(inst);
        return true;
    }
    false
}

fn discard_tools_opp_active(state: &mut GameState, attacker: PlayerId) -> bool {
    let opp = opponent(attacker);
    let mut any = false;
    loop {
        let t = get_slot_mut(state, opp, SlotRef::Active).tools.pop();
        let Some(card) = t else { break };
        state.players[opp as usize].discard.push(card);
        any = true;
    }
    any
}

/// Discard all Pokémon Tools and Special Energy from every opponent Pokémon.
fn discard_tools_special_all_opp(state: &mut GameState, attacker: PlayerId) {
    let opp = opponent(attacker);
    let mut s = 0usize;
    while s < MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        loop {
            let t = get_slot_mut(state, opp, sref).tools.pop();
            let Some(card) = t else { break };
            state.players[opp as usize].discard.push(card);
        }
        let mut i = 0usize;
        loop {
            let len = get_slot(state, opp, sref).energies.len();
            if i >= len {
                break;
            }
            let e = get_slot(state, opp, sref).energies.get(i).unwrap();
            if card_def(state.cards[e as usize].def_id)
                .flags
                .contains(CardFlags::IS_BASIC_ENERGY)
            {
                i += 1;
            } else {
                let card = get_slot_mut(state, opp, sref).energies.remove_at(i).unwrap();
                state.players[opp as usize].discard.push(card);
            }
        }
        s += 1;
    }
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
    loop {
        let c = s.tools.pop();
        let Some(card) = c else { break };
        let ok = state.players[p as usize].hand.push(card);
        if !ok {
            state.players[p as usize].discard.push(card);
        }
    }
    loop {
        let c = s.energies.pop();
        let Some(card) = c else { break };
        let ok = state.players[p as usize].hand.push(card);
        if !ok {
            state.players[p as usize].discard.push(card);
        }
    }
    loop {
        let c = s.pokemon_stack.pop();
        let Some(card) = c else { break };
        let ok = state.players[p as usize].hand.push(card);
        if !ok {
            state.players[p as usize].discard.push(card);
        }
    }
}

fn shuffle_self_into_deck(state: &mut GameState, p: PlayerId, slot: SlotRef) {
    let mut s = *get_slot(state, p, slot);
    get_slot_mut(state, p, slot).reset_empty();
    loop {
        let c = s.tools.pop();
        let Some(card) = c else { break };
        state.players[p as usize].deck.push(card);
    }
    loop {
        let c = s.energies.pop();
        let Some(card) = c else { break };
        state.players[p as usize].deck.push(card);
    }
    loop {
        let c = s.pokemon_stack.pop();
        let Some(card) = c else { break };
        state.players[p as usize].deck.push(card);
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

/// Switch the opponent's Active Pokémon with their first Benched Pokémon (deterministic).
fn switch_opp_active_direct(state: &mut GameState, attacker: PlayerId) -> bool {
    let opp = opponent(attacker);
    let mut b = 0u8;
    let mut found = None;
    while b < MAX_BENCH as u8 {
        if !get_slot(state, opp, SlotRef::Bench(b)).is_empty() {
            found = Some(b);
            break;
        }
        b += 1;
    }
    let Some(b) = found else { return false };
    let pl = &mut state.players[opp as usize];
    let mut old = pl.active;
    old.clear_on_leave_active_or_evolve();
    let new = pl.bench[b as usize];
    pl.active = new;
    pl.bench[b as usize] = old;
    state.pending.push(PendingStep::RunCheckState);
    true
}

/// Devolve the opponent's Active by putting its highest Stage into the opponent's hand.
fn devolve_active_to_hand(state: &mut GameState, attacker: PlayerId) -> bool {
    let opp = opponent(attacker);
    if get_slot(state, opp, SlotRef::Active).pokemon_stack.len() < 2 {
        return false;
    }
    let card = get_slot_mut(state, opp, SlotRef::Active)
        .pokemon_stack
        .pop()
        .unwrap();
    let ok = state.players[opp as usize].hand.push(card);
    if !ok {
        state.players[opp as usize].discard.push(card);
    }
    get_slot_mut(state, opp, SlotRef::Active).clear_on_leave_active_or_evolve();
    true
}

fn devolve_all_opp_to_hand(state: &mut GameState, attacker: PlayerId) -> u8 {
    let opp = opponent(attacker);
    let mut k = 0u8;
    let mut s = 0usize;
    while s < MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        if get_slot(state, opp, sref).pokemon_stack.len() >= 2 {
            let card = get_slot_mut(state, opp, sref).pokemon_stack.pop().unwrap();
            let ok = state.players[opp as usize].hand.push(card);
            if !ok {
                state.players[opp as usize].discard.push(card);
            }
            k += 1;
            get_slot_mut(state, opp, sref).clear_on_leave_active_or_evolve();
        }
        s += 1;
    }
    k
}

/// Put up to `n` Basic Pokémon from the discard pile onto the Bench.
fn bench_basic_from_discard_n(state: &mut GameState, p: PlayerId, n: u8) -> u8 {
    let mut placed = 0u8;
    while placed < n {
        let mut idx = None;
        {
            let discard = state.players[p as usize].discard.as_slice();
            let mut i = 0usize;
            while i < discard.len() {
                if matches_card_filter(
                    state.cards[discard[i] as usize].def_id,
                    CardFilter::BasicPokemon,
                ) {
                    idx = Some(i);
                    break;
                }
                i += 1;
            }
        }
        let Some(i) = idx else { break };
        let Some(b) = state.players[p as usize].first_empty_bench() else {
            break;
        };
        let card = state.players[p as usize].discard.remove_at(i).unwrap();
        let slot = &mut state.players[p as usize].bench[b];
        slot.pokemon_stack.push(card);
        slot.played_turn = state.turn;
        placed += 1;
    }
    placed
}

/// Put up to `n` Dragon Pokémon from the discard pile onto the Bench.
fn bench_dragon_from_discard_n(state: &mut GameState, p: PlayerId, n: u8) -> u8 {
    let mut placed = 0u8;
    while placed < n {
        let mut idx = None;
        {
            let discard = state.players[p as usize].discard.as_slice();
            let mut i = 0usize;
            while i < discard.len() {
                let d = card_def(state.cards[discard[i] as usize].def_id);
                if d.kind == CardKind::Pokemon && d.energy_type == EnergyType::Dragon {
                    idx = Some(i);
                    break;
                }
                i += 1;
            }
        }
        let Some(i) = idx else { break };
        let Some(b) = state.players[p as usize].first_empty_bench() else {
            break;
        };
        let card = state.players[p as usize].discard.remove_at(i).unwrap();
        let slot = &mut state.players[p as usize].bench[b];
        slot.pokemon_stack.push(card);
        slot.played_turn = state.turn;
        placed += 1;
    }
    placed
}

/// Move all damage counters from the most damaged own Benched Pokémon to the
/// opponent's Active Pokémon.
fn move_bench_damage_to_opp_active(state: &mut GameState, p: PlayerId) -> bool {
    let mut best = usize::MAX;
    let mut best_dmg = 0u16;
    let mut b = 0usize;
    while b < MAX_BENCH {
        let slot = get_slot(state, p, SlotRef::Bench(b as u8));
        if !slot.is_empty() && slot.damage > best_dmg {
            best_dmg = slot.damage;
            best = b;
        }
        b += 1;
    }
    if best == usize::MAX || best_dmg == 0 {
        return false;
    }
    let src = SlotRef::Bench(best as u8);
    let moved = get_slot_mut(state, p, src).damage;
    get_slot_mut(state, p, src).damage = 0;
    let opp = opponent(p);
    if !state.players[opp as usize].active.is_empty() {
        state.players[opp as usize].active.damage = state.players[opp as usize]
            .active
            .damage
            .saturating_add(moved);
    }
    true
}

// ---------------------------------------------------------------------------
// Deck / discard search helpers (deterministic picks where the rules allow a
// free choice — documented in the TODO block at the bottom)
// ---------------------------------------------------------------------------


fn bench_from_deck_by_name(state: &mut GameState, p: PlayerId, name_id: u16, n: u8) -> u8 {
    let mut placed = 0u8;
    while placed < n {
        let mut idx = None;
        {
            let deck = state.players[p as usize].deck.as_slice();
            let mut i = 0usize;
            while i < deck.len() {
                if card_def(state.cards[deck[i] as usize].def_id).name_id == name_id {
                    idx = Some(i);
                    break;
                }
                i += 1;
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

fn take_deck_by_def(state: &mut GameState, p: PlayerId, id: CardDefId, n: u8) -> u8 {
    let mut taken = 0u8;
    while taken < n {
        let mut idx = None;
        {
            let deck = state.players[p as usize].deck.as_slice();
            let mut i = 0usize;
            while i < deck.len() {
                if state.cards[deck[i] as usize].def_id == id {
                    idx = Some(i);
                    break;
                }
                i += 1;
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

/// Heal the most damaged own Benched Pokémon by `amt`.
fn heal_bench_most_amt(state: &mut GameState, p: PlayerId, amt: u16) -> bool {
    let mut best = usize::MAX;
    let mut best_dmg = 0u16;
    let mut b = 0usize;
    while b < MAX_BENCH {
        let slot = get_slot(state, p, SlotRef::Bench(b as u8));
        if !slot.is_empty() && slot.damage > best_dmg {
            best_dmg = slot.damage;
            best = b;
        }
        b += 1;
    }
    if best == usize::MAX {
        return false;
    }
    heal_slot(state, p, SlotRef::Bench(best as u8), amt);
    true
}

/// Discard the top three cards of the deck, then put one of them into hand.
fn mill_three_keep_one(state: &mut GameState, p: PlayerId) -> bool {
    let mut kept = None;
    let mut others = [0u8; 3];
    let mut k = 0usize;
    let mut i = 0usize;
    while i < 3 {
        let Some(c) = state.players[p as usize].deck.pop() else {
            break;
        };
        if kept.is_none() {
            kept = Some(c);
        } else {
            others[k] = c;
            k += 1;
        }
        i += 1;
    }
    let Some(card) = kept else { return false };
    let ok = state.players[p as usize].hand.push(card);
    if !ok {
        state.players[p as usize].discard.push(card);
    }
    let mut j = 0usize;
    while j < k {
        state.players[p as usize].discard.push(others[j]);
        j += 1;
    }
    true
}

/// Move every Basic Energy of `et` from `p`'s discard pile back into the deck.
fn reshuffle_basic_typed_from_discard(state: &mut GameState, p: PlayerId, et: EnergyType) {
    let mut i = 0usize;
    loop {
        let len = state.players[p as usize].discard.len();
        if i >= len {
            break;
        }
        let c = state.players[p as usize].discard.get(i).unwrap();
        let d = card_def(state.cards[c as usize].def_id);
        if d.flags.contains(CardFlags::IS_BASIC_ENERGY) && d.energy_type == et {
            let card = state.players[p as usize].discard.remove_at(i).unwrap();
            state.players[p as usize].deck.push(card);
        } else {
            i += 1;
        }
    }
    state
        .rng
        .shuffle(state.players[p as usize].deck.as_mut_slice());
}

/// Search the deck for a card that evolves from the Active Pokémon and evolve it.
fn evolve_active_from_deck(state: &mut GameState, p: PlayerId) -> bool {
    let Some(top) = get_slot(state, p, SlotRef::Active).top_card() else {
        return false;
    };
    let cur_name = card_def(state.cards[top as usize].def_id).name_id;
    let mut idx = None;
    {
        let deck = state.players[p as usize].deck.as_slice();
        let mut i = 0usize;
        while i < deck.len() {
            if card_def(state.cards[deck[i] as usize].def_id).evolves_from == Some(cur_name) {
                idx = Some(i);
                break;
            }
            i += 1;
        }
    }
    let Some(i) = idx else { return false };
    let card = state.players[p as usize].deck.remove_at(i).unwrap();
    state
        .rng
        .shuffle(state.players[p as usize].deck.as_mut_slice());
    let cur_turn = state.turn;
    let s = get_slot_mut(state, p, SlotRef::Active);
    s.pokemon_stack.push(card);
    s.played_turn = cur_turn;
    s.clear_on_leave_active_or_evolve();
    state.pending.push(PendingStep::RunCheckState);
    true
}

/// Reveal the top `look` cards of the opponent's deck and Bench any Basic Pokémon
/// found there; the rest are shuffled back in.
fn opp_top_to_bench(state: &mut GameState, attacker: PlayerId, look: u8) {
    let opp = opponent(attacker);
    let take = state.players[opp as usize].deck.len().min(look as usize);
    let mut buf = [0u8; 8];
    let mut k = 0usize;
    let mut i = 0usize;
    while i < take {
        let Some(c) = state.players[opp as usize].deck.pop() else {
            break;
        };
        let is_basic = matches_card_filter(state.cards[c as usize].def_id, CardFilter::BasicPokemon);
        let Some(b) = state.players[opp as usize].first_empty_bench() else {
            buf[k] = c;
            k += 1;
            i += 1;
            continue;
        };
        if is_basic {
            let slot = &mut state.players[opp as usize].bench[b];
            slot.pokemon_stack.push(c);
            slot.played_turn = state.turn;
        } else {
            buf[k] = c;
            k += 1;
        }
        i += 1;
    }
    // Non-benched revealed cards go back into the deck, then shuffle.
    let mut j = 0usize;
    while j < k {
        state.players[opp as usize].deck.push(buf[j]);
        j += 1;
    }
    state
        .rng
        .shuffle(state.players[opp as usize].deck.as_mut_slice());
}

// ---------------------------------------------------------------------------
// Ability helpers
// ---------------------------------------------------------------------------

/// Attach one Basic Energy of `et` from hand to an in-play Pokémon named `name_id`,
/// preferring the Active Spot, then Bench slots.
fn attach_basic_to_named(
    state: &mut GameState,
    p: PlayerId,
    name_id: u16,
    et: EnergyType,
) -> bool {
    let mut target = None;
    let mut s = 0usize;
    while s < MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        if let Some(top) = get_slot(state, p, sref).top_card() {
            if card_def(state.cards[top as usize].def_id).name_id == name_id {
                target = Some(sref);
                break;
            }
        }
        s += 1;
    }
    let Some(sref) = target else { return false };
    attach_basic_from_hand(state, p, sref, Some(et), 1) > 0
}

fn hand_has_evolving(state: &GameState, p: PlayerId, from_name: u16) -> bool {
    let hand = state.players[p as usize].hand.as_slice();
    let mut i = 0usize;
    while i < hand.len() {
        if card_def(state.cards[hand[i] as usize].def_id).evolves_from == Some(from_name) {
            return true;
        }
        i += 1;
    }
    false
}

fn hand_basic_energy_n_typed(state: &GameState, p: PlayerId, et: EnergyType) -> u16 {
    let hand = state.players[p as usize].hand.as_slice();
    let mut i = 0usize;
    let mut n = 0u16;
    while i < hand.len() {
        let d = card_def(state.cards[hand[i] as usize].def_id);
        if d.flags.contains(CardFlags::IS_BASIC_ENERGY) && d.energy_type == et {
            n += 1;
        }
        i += 1;
    }
    n
}

fn discard_n_basic_energy_typed(state: &GameState, p: PlayerId, et: EnergyType) -> u16 {
    let discard = state.players[p as usize].discard.as_slice();
    let mut i = 0usize;
    let mut n = 0u16;
    while i < discard.len() {
        let d = card_def(state.cards[discard[i] as usize].def_id);
        if d.flags.contains(CardFlags::IS_BASIC_ENERGY) && d.energy_type == et {
            n += 1;
        }
        i += 1;
    }
    n
}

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

fn deck_has_basic_energy_typed(state: &GameState, p: PlayerId, et: EnergyType) -> bool {
    let deck = state.players[p as usize].deck.as_slice();
    let mut i = 0usize;
    while i < deck.len() {
        let d = card_def(state.cards[deck[i] as usize].def_id);
        if d.flags.contains(CardFlags::IS_BASIC_ENERGY) && d.energy_type == et {
            return true;
        }
        i += 1;
    }
    false
}

fn deck_has_supporter(state: &GameState, p: PlayerId) -> bool {
    let deck = state.players[p as usize].deck.as_slice();
    let mut i = 0usize;
    while i < deck.len() {
        if matches_card_filter(state.cards[deck[i] as usize].def_id, CardFilter::Supporter) {
            return true;
        }
        i += 1;
    }
    false
}

fn any_own_slot_damaged(state: &GameState, p: PlayerId) -> bool {
    let mut s = 0usize;
    while s < MAX_SLOTS {
        if get_slot(state, p, SlotRef::from_index(s).unwrap()).damage > 0 {
            return true;
        }
        s += 1;
    }
    false
}

/// Ruler's Roar style: attach the first Basic Energy in the top `look` cards to
/// `slot`, put the rest on the bottom of the deck.
fn attach_top_energy_to_slot(state: &mut GameState, p: PlayerId, slot: SlotRef, look: u8) {
    let take = state.players[p as usize].deck.len().min(look as usize);
    let mut bottom = [0u8; 8];
    let mut k = 0usize;
    let mut attached = false;
    let mut i = 0usize;
    while i < take {
        let Some(c) = state.players[p as usize].deck.pop() else {
            break;
        };
        let is_basic = card_def(state.cards[c as usize].def_id)
            .flags
            .contains(CardFlags::IS_BASIC_ENERGY);
        if is_basic && !attached {
            get_slot_mut(state, p, slot).energies.push(c);
            attached = true;
        } else {
            bottom[k] = c;
            k += 1;
        }
        i += 1;
    }
    if k > 0 {
        state.push_to_deck_bottom(p, &bottom[..k]);
    }
}

// ---------------------------------------------------------------------------
// Activatable Abilities
// ---------------------------------------------------------------------------

pub fn can_use_ability(
    state: &GameState,
    player: PlayerId,
    slot: SlotRef,
    def_id: CardDefId,
) -> bool {
    let used = get_slot(state, player, slot).ability_used_turn != state.turn;
    match def_id {
        DELPHOX_CHR_13 => used && hand_basic_energy_n_typed(state, player, EnergyType::Fire) > 0,
        MEGA_GRENINJA_EX_CHR_22 => {
            matches!(slot, SlotRef::Active)
                && used
                && hand_basic_energy_n_typed(state, player, EnergyType::Water) > 0
        }
        PHANTUMP_CHR_38 => {
            if !used || state.turn <= 2 {
                return false;
            }
            match get_slot(state, player, slot).top_card() {
                Some(top) => {
                    hand_has_evolving(state, player, card_def(state.cards[top as usize].def_id).name_id)
                }
                None => false,
            }
        }
        CROBAT_CHR_51 => matches!(slot, SlotRef::Active) && used && !state.players[player as usize].deck.is_empty(),
        RAMPARDOS_EX_PBL_45 => {
            matches!(slot, SlotRef::Active)
                && used
                && n_energy(state, opponent(player), SlotRef::Active) > 0
        }
        TOUCANNON_PBL_68 => used && !state.players[player as usize].deck.is_empty(),
        SILVALLY_PBL_70 => {
            used
                && state.players[player as usize].hand.is_empty()
                && deck_has_supporter(state, player)
        }
        ARBOLIVA_DLR_17 => used && bench_n(state, opponent(player)) > 0,
        MAGMORTAR_DLR_21 => {
            used
                && (hand_basic_energy_n_typed(state, player, EnergyType::Fire) > 0
                    || hand_basic_energy_n_typed(state, player, EnergyType::Lightning) > 0)
                && (count_name_in_play(
                    state,
                    player,
                    card_def(ELECTIVIRE_DLR_31).name_id,
                ) > 0
                    || count_name_in_play(state, player, card_def(MAGMORTAR_DLR_21).name_id) > 0)
        }
        JELLICENT_DLR_28 => used && !state.players[player as usize].deck.is_empty(),
        WISHIWASHI_EX_DLR_29 => {
            matches!(slot, SlotRef::Active)
                && used
                && get_slot(state, player, slot).damage > 0
        }
        PAWMOT_DLR_39 => {
            used
                && discard_n_basic_energy_typed(state, player, EnergyType::Lightning) > 0
        }
        NIDOQUEEN_DLR_57 => used && bench_n(state, opponent(player)) > 0,
        KOMMO_O_DLR_75 => used && !state.players[player as usize].deck.is_empty(),
        DELIBIRD_DLR_79 => {
            matches!(slot, SlotRef::Active)
                && used
                && !state.players[player as usize].deck.is_empty()
        }
        AZURILL_DLR_80 => {
            used
                && !state.players[player as usize].deck.is_empty()
                && first_bench_idx(state, player).is_some()
        }
        VIVILLON_30TH_8 => used && !state.players[player as usize].deck.is_empty(),
        MOLTRES_30TH_11 => {
            used
                && hand_basic_energy_n_typed(state, player, EnergyType::Fire) > 0
                && count_name_in_play(state, player, card_def(ARTICUNO_30TH_18).name_id) > 0
                && count_name_in_play(state, player, card_def(ZAPDOS_30TH_55).name_id) > 0
        }
        ARTICUNO_30TH_18 => {
            used
                && hand_basic_energy_n_typed(state, player, EnergyType::Water) > 0
                && count_name_in_play(state, player, card_def(MOLTRES_30TH_11).name_id) > 0
                && count_name_in_play(state, player, card_def(ZAPDOS_30TH_55).name_id) > 0
        }
        ZAPDOS_30TH_55 => {
            used
                && hand_basic_energy_n_typed(state, player, EnergyType::Lightning) > 0
                && count_name_in_play(state, player, card_def(MOLTRES_30TH_11).name_id) > 0
                && count_name_in_play(state, player, card_def(ARTICUNO_30TH_18).name_id) > 0
        }
        NIDORINA_30TH_88 => used && any_own_slot_damaged(state, player),
        SOLGALEO_30TH_105 => {
            matches!(slot, SlotRef::Bench(_))
                && used
                && deck_has_basic_energy_typed(state, player, EnergyType::Metal)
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
    let turn = state.turn;
    match def_id {
        DELPHOX_CHR_13 => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            // Discard a Basic {R} Energy (player choice), then draw until 7.
            primitives::draw_up_to(state, player, 7);
            state.pending.push(PendingStep::DiscardHandFiltered {
                player,
                filter: CardFilter::BasicEnergyOfType(EnergyType::Fire),
                remaining: 1,
                allow_done: false,
            });
            true
        }
        MEGA_GRENINJA_EX_CHR_22 => {
            if !matches!(slot, SlotRef::Active) {
                return false;
            }
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            // Discard a Basic {W} Energy (player choice), then 6 counters anywhere.
            primitives::place_damage_counters(state, player, opponent(player), 6, false);
            state.pending.push(PendingStep::DiscardHandFiltered {
                player,
                filter: CardFilter::BasicEnergyOfType(EnergyType::Water),
                remaining: 1,
                allow_done: false,
            });
            true
        }
        PHANTUMP_CHR_38 => {
            if state.turn <= 2 {
                return false;
            }
            let Some(top) = get_slot(state, player, slot).top_card() else {
                return false;
            };
            let from_name = card_def(state.cards[top as usize].def_id).name_id;
            let mut idx = None;
            {
                let hand = state.players[player as usize].hand.as_slice();
                let mut i = 0usize;
                while i < hand.len() {
                    if card_def(state.cards[hand[i] as usize].def_id).evolves_from == Some(from_name)
                    {
                        idx = Some(i);
                        break;
                    }
                    i += 1;
                }
            }
            let Some(i) = idx else { return false };
            let card = state.players[player as usize].hand.remove_at(i).unwrap();
            let new_id = state.cards[card as usize].def_id;
            let s = get_slot_mut(state, player, slot);
            s.pokemon_stack.push(card);
            s.played_turn = turn;
            s.clear_on_leave_active_or_evolve();
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            add_damage(state, player, slot, 20);
            crate::scripts::on_evolve(state, player, slot, new_id);
            true
        }
        CROBAT_CHR_51 => {
            if !matches!(slot, SlotRef::Active) {
                return false;
            }
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            // Closest legal approximation: search any card into hand (no "put on top" step).
            primitives::search_deck_to_hand(state, player, CardFilter::Any, 1, true);
            true
        }
        RAMPARDOS_EX_PBL_45 => {
            if !matches!(slot, SlotRef::Active) {
                return false;
            }
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            if state.rng.flip_coin() {
                discard_opp_energy(state, player);
            }
            true
        }
        TOUCANNON_PBL_68 => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            primitives::draw_cards(state, player, 1);
            true
        }
        SILVALLY_PBL_70 => {
            if !state.players[player as usize].hand.is_empty() {
                return false;
            }
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            primitives::search_deck_to_hand(state, player, CardFilter::Supporter, 1, true);
            true
        }
        ARBOLIVA_DLR_17 => {
            if !switch_opp_active_direct(state, player) {
                return false;
            }
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            true
        }
        MAGMORTAR_DLR_21 => {
            let electivire = card_def(ELECTIVIRE_DLR_31).name_id;
            let magmortar = card_def(MAGMORTAR_DLR_21).name_id;
            let mut ok = false;
            if attach_basic_to_named(state, player, magmortar, EnergyType::Fire)
                || attach_basic_to_named(state, player, electivire, EnergyType::Fire)
            {
                ok = true;
            }
            if attach_basic_to_named(state, player, magmortar, EnergyType::Lightning)
                || attach_basic_to_named(state, player, electivire, EnergyType::Lightning)
            {
                ok = true;
            }
            if ok {
                get_slot_mut(state, player, slot).ability_used_turn = turn;
            }
            ok
        }
        JELLICENT_DLR_28 => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            primitives::draw_cards(state, player, 1);
            true
        }
        WISHIWASHI_EX_DLR_29 => {
            if !matches!(slot, SlotRef::Active) {
                return false;
            }
            heal_slot(state, player, slot, 50);
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            true
        }
        PAWMOT_DLR_39 => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            primitives::accelerate_energy_from_discard(
                state,
                player,
                CardFilter::BasicEnergyOfType(EnergyType::Lightning),
                SlotFilter::Any,
                1,
                0,
                0,
                false,
            );
            true
        }
        NIDOQUEEN_DLR_57 => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            if state.rng.flip_coin() {
                switch_opp_active_direct(state, player);
            }
            true
        }
        KOMMO_O_DLR_75 => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            state.pending.push(PendingStep::SearchTopDeck {
                player,
                look_count: 6,
                filter: CardFilter::BasicEnergy,
                remaining: 6,
                dest: SearchDest::AttachToOwnPokemon {
                    slot_filter: SlotFilter::IsType(EnergyType::Dragon),
                },
                shuffle_remainder: true,
            discard_remainder: false,
            then_filter: None,
            });
            true
        }
        DELIBIRD_DLR_79 => {
            if !matches!(slot, SlotRef::Active) {
                return false;
            }
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            state.pending.push(PendingStep::SearchTopDeck {
                player,
                look_count: 6,
                filter: CardFilter::BasicEnergy,
                remaining: 1,
                dest: SearchDest::Hand,
                shuffle_remainder: false,
            discard_remainder: false,
            then_filter: None,
            });
            true
        }
        AZURILL_DLR_80 => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            primitives::search_deck_and_attach(
                state,
                player,
                CardFilter::BasicEnergy,
                SlotFilter::BenchOnly,
                1,
                true,
            );
            true
        }
        VIVILLON_30TH_8 => {
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            if state.rng.flip_coin() {
                primitives::search_deck_to_hand(state, player, CardFilter::AnyPokemon, 1, true);
            }
            true
        }
        MOLTRES_30TH_11 => {
            let ok = attach_basic_from_hand(state, player, slot, Some(EnergyType::Fire), 1) > 0;
            if ok {
                get_slot_mut(state, player, slot).ability_used_turn = turn;
            }
            ok
        }
        ARTICUNO_30TH_18 => {
            let ok = attach_basic_from_hand(state, player, slot, Some(EnergyType::Water), 1) > 0;
            if ok {
                get_slot_mut(state, player, slot).ability_used_turn = turn;
            }
            ok
        }
        ZAPDOS_30TH_55 => {
            let ok = attach_basic_from_hand(state, player, slot, Some(EnergyType::Lightning), 1) > 0;
            if ok {
                get_slot_mut(state, player, slot).ability_used_turn = turn;
            }
            ok
        }
        NIDORINA_30TH_88 => {
            let ok = heal_most_damaged(state, player, 30);
            if ok {
                get_slot_mut(state, player, slot).ability_used_turn = turn;
            }
            ok
        }
        SOLGALEO_30TH_105 => {
            if !matches!(slot, SlotRef::Bench(_)) {
                return false;
            }
            let ok = attach_basic_from_deck(state, player, slot, Some(EnergyType::Metal), 2) > 0;
            if ok {
                get_slot_mut(state, player, slot).ability_used_turn = turn;
            }
            ok
        }
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// Triggered Abilities
// ---------------------------------------------------------------------------

pub fn on_evolve(
    state: &mut GameState,
    player: PlayerId,
    slot: SlotRef,
    def_id: CardDefId,
) -> bool {
    let _ = slot;
    match def_id {
        // Enriching Melody: heal all damage from 1 of your Pokémon.
        PRIMARINA_PBL_20 => {
            let mut best = usize::MAX;
            let mut best_dmg = 0u16;
            let mut s = 0usize;
            while s < MAX_SLOTS {
                let pslot = get_slot(state, player, SlotRef::from_index(s).unwrap());
                if !pslot.is_empty() && pslot.damage > best_dmg {
                    best_dmg = pslot.damage;
                    best = s;
                }
                s += 1;
            }
            if best == usize::MAX {
                return false;
            }
            get_slot_mut(state, player, SlotRef::from_index(best).unwrap()).damage = 0;
            true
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
    match def_id {
        // Ruler's Roar: look at the top 4, attach a Basic Energy to this Pokémon,
        // put the rest on the bottom.
        MEGA_RAYQUAZA_EX_DLR_84 => {
            attach_top_energy_to_slot(state, player, slot, 4);
            true
        }
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// Attack scripts
//
// Every arm is responsible for the full attack: base damage + effects. Attacks
// not listed return `false` and fall through to the pure-data `AttackExtra` path.
// ---------------------------------------------------------------------------

pub fn execute_attack(
    state: &mut GameState,
    attacker: PlayerId,
    def_id: CardDefId,
    attack_idx: usize,
) -> bool {
    let defender = opponent(attacker);
    match (def_id, attack_idx) {
        (QUILLADIN_CHR_6, 0) => {
            hit(state, attacker, 20);
            attach_basic_from_deck(state, attacker, SlotRef::Active, Some(EnergyType::Grass), 1);
            true
        }
        (NINETALES_CHR_9, 0) => {
            move_bench_damage_to_opp_active(state, attacker);
            true
        }
        (HO_OH_CHR_10, 0) => {
            bench_basic_from_discard_n(state, attacker, 3);
            true
        }
        (HO_OH_CHR_10, 1) => {
            hit(state, attacker, 130);
            discard_typed_energy_n(state, attacker, SlotRef::Active, EnergyType::Fire, 1);
            true
        }
        (FENNEKIN_CHR_11, 0) => {
            primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 2, true);
            true
        }
        (DELPHOX_CHR_13, 0) => {
            let d = 30u16.saturating_mul(opp_energy_total(state, attacker) + opp_energy_total(state, defender));
            hit(state, attacker, d);
            true
        }
        (MEGA_PYROAR_EX_CHR_15, 0) => {
            hit(state, attacker, 80);
            weaken_opp_active(state, attacker, 50, def_id);
            true
        }
        (MEGA_PYROAR_EX_CHR_15, 1) => {
            let d = 290u16.saturating_sub(10 * (get_slot(state, attacker, SlotRef::Active).damage / 10));
            hit(state, attacker, d);
            true
        }
        (OCTILLERY_CHR_17, 0) => {
            hit(state, attacker, 30);
            true
        }
        (OCTILLERY_CHR_17, 1) => {
            hit(state, attacker, 120);
            self_status(state, attacker, SC::CONFUSED);
            true
        }
        (DELIBIRD_CHR_18, 0) => {
            attach_basic_from_hand(state, attacker, SlotRef::Active, None, 3);
            true
        }
        (KELDEO_CHR_19, 1) => {
            hit(state, attacker, 70);
            move_energy_active_to_bench(state, attacker);
            true
        }
        (FROGADIER_CHR_21, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::AnyPokemon, 3, true);
            true
        }
        (MEGA_GRENINJA_EX_CHR_22, 0) => {
            let mut d = 120u16;
            if n_energy_typed(state, attacker, SlotRef::Active, EnergyType::Water) > 0
                && energy_typed_to_hand_self(state, attacker, SlotRef::Active, EnergyType::Water)
            {
                d += 80;
            }
            hit(state, attacker, d);
            true
        }
        (AVALUGG_CHR_24, 0) => {
            let n = mill_count_basic_typed(state, attacker, 6, EnergyType::Water);
            hit(state, attacker, 60 * n);
            true
        }
        (GOLISOPOD_CHR_26, 0) => {
            hit(state, attacker, 30);
            let opp = defender;
            let hp = core_max_hp(state, opp, SlotRef::Active);
            if !get_slot(state, opp, SlotRef::Active).is_empty()
                && get_slot(state, opp, SlotRef::Active).damage >= hp
            {
                protect_self(state, attacker, def_id);
            }
            true
        }
        (FLAAFFY_CHR_28, 0) => {
            hit(state, attacker, 40);
            primitives::apply_item_lock_next_turn(state, attacker, def_id);
            true
        }
        (EMOLGA_CHR_30, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::BasicEnergy, 2, true);
            true
        }
        (EMOLGA_CHR_30, 1) => {
            hit(state, attacker, 30);
            return_self_to_hand(state, attacker, SlotRef::Active);
            true
        }
        (DEOXYS_CHR_31, 0) => {
            attach_basic_from_deck(state, attacker, SlotRef::Active, Some(EnergyType::Psychic), 2);
            true
        }
        (DEOXYS_CHR_31, 1) => {
            let d = 80u16.saturating_add(20 * n_energy(state, defender, SlotRef::Active));
            hit(state, attacker, d);
            true
        }
        (DEOXYS_CHR_32, 0) => {
            hit(state, attacker, 120);
            if n_energy(state, attacker, SlotRef::Active) >= 5 {
                damage_first_bench(state, attacker, 120);
            }
            true
        }
        (DEOXYS_CHR_33, 0) => {
            hit(state, attacker, 80);
            protect_self(state, attacker, def_id);
            true
        }
        (DEOXYS_CHR_34, 0) => {
            hit(state, attacker, 30);
            primitives::draw_up_to(state, attacker, 5);
            true
        }
        (MEGA_FLOETTE_EX_CHR_35, 0) => {
            heal_all_both(state, 30);
            true
        }
        (MEGA_FLOETTE_EX_CHR_35, 1) => {
            hit(state, attacker, 200);
            primitives::search_deck_and_attach(
                state,
                attacker,
                CardFilter::BasicEnergyOfType(EnergyType::Psychic),
                SlotFilter::BenchOnly,
                4,
                true,
            );
            true
        }
        (ESPURR_CHR_36, 0) => {
            hit(state, attacker, 10);
            true
        }
        (MEOWSTIC_CHR_37, 0) => {
            hit(state, attacker, 80);
            move_opp_energy_to_bench(state, attacker);
            true
        }
        (TREVENANT_CHR_39, 0) => {
            hit(state, attacker, 30);
            true
        }
        (TREVENANT_CHR_39, 1) => {
            let d = 60u16.saturating_add(10 * opp_damage_counters(state, attacker));
            hit(state, attacker, d);
            true
        }
        (GOURGEIST_EX_CHR_41, 0) => {
            let d = 30u16.saturating_add(50 * bench_damaged_n(state, attacker));
            hit(state, attacker, d);
            true
        }
        (GOURGEIST_EX_CHR_41, 1) => {
            hit(state, attacker, 140);
            discard_random_opp(state, attacker);
            true
        }
        (XERNEAS_CHR_42, 0) => {
            let d = 30u16.saturating_mul(own_energy_total_typed(state, attacker, EnergyType::Psychic));
            hit(state, attacker, d);
            true
        }
        (SUDOWOODO_CHR_43, 0) => {
            take_deck_by_def(state, attacker, TRANSFORMATION_TOME, 2);
            true
        }
        (SUDOWOODO_CHR_43, 1) => {
            hit_no_resistance(state, attacker, 30);
            true
        }
        (DONPHAN_CHR_45, 0) => {
            hit(state, attacker, 20);
            bonus_next_turn(state, attacker, 120, def_id);
            true
        }
        (CLAYDOL_CHR_47, 0) => {
            hit(state, attacker, 50);
            devolve_active_to_hand(state, attacker);
            true
        }
        (MEGA_GALLADE_EX_CHR_48, 0) => {
            let d = if get_slot(state, attacker, SlotRef::Active).damage == 0 {
                200
            } else {
                50
            };
            hit(state, attacker, d);
            true
        }
        (GOLBAT_CHR_50, 0) => {
            hit(state, attacker, 30);
            protect_self(state, attacker, def_id);
            true
        }
        (CROBAT_CHR_51, 0) => {
            hit(state, attacker, 80);
            status(state, defender, SC::CONFUSED);
            status(state, defender, SC::POISONED);
            true
        }
        (QWILFISH_CHR_52, 0) => {
            let d = if state.players[defender as usize].active.conditions.has(SC::POISONED) {
                80
            } else {
                30
            };
            hit(state, attacker, d);
            true
        }
        (KROOKODILE_EX_CHR_55, 1) => {
            let d = if slot_has_tool(state, attacker, SlotRef::Active) {
                280
            } else {
                140
            };
            hit(state, attacker, d);
            true
        }
        (TRUBBISH_CHR_56, 0) => {
            hit(state, attacker, 10);
            if state.rng.flip_coin() {
                discard_opp_energy(state, attacker);
            }
            true
        }
        (METAGROSS_CHR_61, 0) => {
            hit(state, attacker, 60);
            switch_opp_active_direct(state, attacker);
            true
        }
        (METAGROSS_CHR_61, 1) => {
            let mut d = 150u16;
            if discard_typed_energy_n(state, attacker, SlotRef::Active, EnergyType::Metal, 3) == 3 {
                d += 150;
            }
            hit(state, attacker, d);
            true
        }
        (FERROTHORN_CHR_63, 0) => {
            let d = if n_special_energy(state, attacker, SlotRef::Active) > 0 {
                140
            } else {
                70
            };
            hit(state, attacker, d);
            true
        }
        (MEGA_DRAGALGE_EX_CHR_65, 0) => {
            discard_tools_special_all_opp(state, attacker);
            true
        }
        (MEGA_DRAGALGE_EX_CHR_65, 1) => {
            status(state, defender, SC::POISONED);
            state.players[defender as usize].active.poison_damage = 160;
            true
        }
        (GOODRA_CHR_68, 0) => {
            hit(state, attacker, 160);
            mill(state, attacker, 1);
            true
        }
        (TAUROS_CHR_69, 0) => {
            let name = card_def(TAUROS_CHR_69).name_id;
            let n = count_name_in_play(state, attacker, name);
            let mut heads = 0u16;
            let mut i = 0u16;
            while i < n {
                if state.rng.flip_coin() {
                    heads += 1;
                }
                i += 1;
            }
            if heads > 0 {
                primitives::snipe_any_target(state, attacker, 50 * heads);
            }
            true
        }
        (WATCHOG_CHR_71, 0) => {
            let mut heads = 0u8;
            let mut i = 0usize;
            while i < 3 {
                if state.rng.flip_coin() {
                    heads += 1;
                }
                i += 1;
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
        (TROPIUS_PBL_1, 0) => {
            state.pending.push(PendingStep::SearchTopDeck {
                player: attacker,
                look_count: 6,
                filter: CardFilter::AnyPokemon,
                remaining: 6,
                dest: SearchDest::Hand,
                shuffle_remainder: true,
            discard_remainder: false,
            then_filter: None,
            });
            true
        }
        (LURANTIS_EX_PBL_4, 0) => {
            hit(state, attacker, 60);
            true
        }
        (POLTCHAGEIST_PBL_5, 0) => {
            add_damage(state, defender, SlotRef::Active, 10);
            true
        }
        (SINISTCHA_PBL_6, 0) => {
            if discard_hide_n_sneak_n(state, attacker) >= 6 {
                counters_all_opp(state, attacker, 4);
            }
            true
        }
        (HEATRAN_PBL_7, 1) => {
            hit(state, attacker, 120);
            protect_self(state, attacker, def_id);
            true
        }
        (MEGA_DELPHOX_EX_PBL_8, 0) => {
            state.pending.push(PendingStep::SearchTopDeck {
                player: attacker,
                look_count: 9,
                filter: CardFilter::BasicPokemon,
                remaining: 5,
                dest: SearchDest::Bench,
                shuffle_remainder: true,
            discard_remainder: false,
            then_filter: None,
            });
            true
        }
        (MEGA_DELPHOX_EX_PBL_8, 1) => {
            hit(state, attacker, 200);
            status(state, defender, SC::BURNED);
            status(state, defender, SC::CONFUSED);
            true
        }
        (SIZZLIPEDE_PBL_9, 1) => {
            let n = bug_out_bottom_seven(state, attacker);
            hit(state, attacker, 50 * n);
            true
        }
        (ARMAROUGE_PBL_12, 0) => {
            let mut n = 0u16;
            let mut b = 0u8;
            while b < MAX_BENCH as u8 {
                if n_energy_typed(state, attacker, SlotRef::Bench(b), EnergyType::Fire) > 0 {
                    n += 1;
                }
                b += 1;
            }
            hit(state, attacker, 40 + 40 * n);
            true
        }
        (SEAKING_PBL_14, 0) => {
            let d = 30u16.saturating_mul(n_energy_typed(state, attacker, SlotRef::Active, EnergyType::Water));
            if d > 0 {
                primitives::snipe_any_target(state, attacker, d);
            }
            true
        }
        (WAILORD_EX_PBL_16, 1) => {
            hit(state, attacker, 270);
            self_status(state, attacker, SC::ASLEEP);
            true
        }
        (RELICANTH_PBL_17, 0) => {
            hit(state, attacker, 10);
            true
        }
        (PRIMARINA_PBL_20, 0) => {
            hit(state, attacker, 120);
            shuffle_self_into_deck(state, attacker, SlotRef::Active);
            true
        }
        (PALAFIN_PBL_22, 0) => {
            let d = if state.players[defender as usize].prizes_left() == 1 {
                280
            } else {
                80
            };
            hit(state, attacker, d);
            true
        }
        (MANECTRIC_PBL_24, 0) => {
            hit(state, attacker, 50);
            protect_self(state, attacker, def_id);
            true
        }
        (MANECTRIC_PBL_24, 1) => {
            hit_no_effects(state, attacker, 110);
            true
        }
        (VIKAVOLT_PBL_26, 0) => {
            primitives::snipe_any_target(state, attacker, 50);
            true
        }
        (VIKAVOLT_PBL_26, 1) => {
            // No Voltaic Lightning Energy exists in the pool, so this always does nothing.
            true
        }
        (MEGA_ZERAORA_EX_PBL_27, 0) => {
            let d = 60u16.saturating_mul(n_energy_typed(state, attacker, SlotRef::Active, EnergyType::Lightning));
            hit(state, attacker, d);
            true
        }
        (SLOWPOKE_PBL_29, 0) => {
            // "Discard any number" — choosing zero is always legal.
            true
        }
        (SLOWBRO_PBL_30, 0) => {
            let d = if state.players[attacker as usize].hand.is_empty() {
                210
            } else {
                50
            };
            hit(state, attacker, d);
            true
        }
        (MEGA_SLOWBRO_EX_PBL_31, 0) => {
            hit(state, attacker, 180);
            true
        }
        (JYNX_PBL_32, 0) => {
            true
        }
        (BANETTE_PBL_34, 0) => {
            hit(state, attacker, 80);
            primitives::search_deck_to_hand(state, attacker, CardFilter::Any, 1, true);
            true
        }
        (SPIRITOMB_PBL_35, 0) => {
            if discard_hide_n_sneak_n(state, attacker) >= 13 {
                quadruple_two_opp_counters(state, attacker);
            }
            true
        }
        (LAMPENT_PBL_37, 0) => {
            let name = card_def(LAMPENT_PBL_37).name_id;
            bench_from_deck_by_name(state, attacker, name, 3);
            true
        }
        (MEGA_CHANDELURE_EX_PBL_38, 0) => {
            let base = card_def(active_id(state, defender)).retreat_cost;
            let cost = crate::scripts::query_retreat_cost(state, defender, base) as u16;
            hit(state, attacker, 130 + 50 * cost);
            true
        }
        (DHELMISE_PBL_39, 0) => {
            let d = if discard_hide_n_sneak_n(state, attacker) >= 4 {
                170
            } else {
                30
            };
            hit(state, attacker, d);
            true
        }
        (MARSHADOW_PBL_40, 0) => {
            let base = card_def(active_id(state, defender)).retreat_cost;
            let cost = crate::scripts::query_retreat_cost(state, defender, base) as u16;
            hit(state, attacker, 30 * cost);
            true
        }
        (ANNIHILAPE_PBL_41, 0) => {
            hit(state, attacker, 100);
            primitives::place_damage_counters(state, attacker, defender, 5, true);
            true
        }
        (CRANIDOS_PBL_44, 0) => {
            hit(state, attacker, 70);
            switch_opp_active_direct(state, attacker);
            true
        }
        (RAMPARDOS_EX_PBL_45, 0) => {
            hit(state, attacker, 150);
            bonus_next_turn(state, attacker, 150, def_id);
            true
        }
        (DRILBUR_PBL_46, 0) => {
            primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 2, true);
            true
        }
        (KORAIDON_PBL_47, 0) => {
            let d = if active_stage(state, defender) != Stage::Basic {
                60
            } else {
                30
            };
            hit(state, attacker, d);
            true
        }
        (KORAIDON_PBL_47, 1) => {
            hit(state, attacker, 190);
            discard_all_energy(state, attacker, SlotRef::Active);
            true
        }
        (MEGA_DARKRAI_EX_PBL_48, 0) => {
            let d = if bench_damaged_n(state, attacker) > 0 { 220 } else { 110 };
            hit(state, attacker, d);
            true
        }
        (MEGA_DARKRAI_EX_PBL_48, 1) => {
            if !state.players[defender as usize].active.is_empty()
                && !state.players[defender as usize].active.conditions.is_empty()
            {
                ko_slot(state, defender, SlotRef::Active);
            }
            true
        }
        (MANDIBUZZ_PBL_50, 0) => {
            snipe_special_energy_holder(state, attacker, 70);
            true
        }
        (INKAY_PBL_51, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::Item, 1, true);
            true
        }
        (MALAMAR_PBL_52, 1) => {
            if state.players[defender as usize].active.conditions.has(SC::CONFUSED) {
                hit(state, attacker, 130);
            }
            true
        }
        (THIEVUL_PBL_54, 0) => {
            true
        }
        (MORPEKO_EX_PBL_55, 0) => {
            primitives::shuffle_hand_and_draw(state, attacker, 6);
            true
        }
        (ZARUDE_PBL_56, 0) => {
            hit(state, attacker, 30);
            damage_own_bench_first(state, attacker, 30);
            true
        }
        (ZARUDE_PBL_56, 1) => {
            hit(state, attacker, 100);
            true
        }
        (MABOSSTIFF_PBL_58, 1) => {
            hit(state, attacker, 210);
            true
        }
        (CHI_YU_PBL_59, 0) => {
            let d = if get_slot(state, attacker, SlotRef::Active).damage >= 20 {
                110
            } else {
                20
            };
            hit_no_weakness(state, attacker, d);
            true
        }
        (SKARMORY_PBL_60, 0) => {
            let k = discard_hand_basic_energy(state, attacker, Some(EnergyType::Metal), 2);
            hit(state, attacker, 40 * k as u16);
            true
        }
        (SHIELDON_PBL_61, 0) => {
            hit(state, attacker, 50);
            discard_opp_energy(state, attacker);
            true
        }
        (BRONZOR_PBL_63, 0) => {
            let d = if active_type(state, defender) == EnergyType::Metal {
                40
            } else {
                10
            };
            hit(state, attacker, d);
            true
        }
        (MEGA_EXCADRILL_EX_PBL_65, 1) => {
            let d = if n_energy(state, attacker, SlotRef::Active) >= 5 {
                330
            } else {
                200
            };
            hit(state, attacker, d);
            true
        }
        (TRUMBEAK_PBL_67, 0) => {
            if state.rng.flip_coin() {
                hit(state, attacker, 30);
                protect_self(state, attacker, def_id);
            }
            true
        }
        (TOUCANNON_PBL_68, 0) => {
            let d = 60u16
                .saturating_add(20 * bench_n(state, attacker))
                .saturating_add(20 * bench_n(state, defender));
            hit(state, attacker, d);
            true
        }
        (BOMBIRDIER_PBL_71, 0) => {
            if state.rng.flip_coin() && state.rng.flip_coin() {
                primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 1, true);
            }
            true
        }
        (SURSKIT_DLR_2, 0) => {
            let name = card_def(SURSKIT_DLR_2).name_id;
            bench_from_deck_by_name(state, attacker, name, 2);
            true
        }
        (MASQUERAIN_DLR_3, 0) => {
            hit(state, attacker, 30);
            cannot_attack_opp(state, attacker, def_id);
            true
        }
        (MASQUERAIN_DLR_3, 1) => {
            let n = bug_out_bottom_seven(state, attacker);
            hit(state, attacker, 50 * n);
            true
        }
        (CACTURNE_DLR_5, 0) => {
            primitives::snipe_any_target(state, attacker, 30);
            true
        }
        (CACTURNE_DLR_5, 1) => {
            let d = 10u16.saturating_add(50 * opp_ability_count(state, attacker));
            hit(state, attacker, d);
            true
        }
        (COMBEE_DLR_6, 0) => {
            hit(state, attacker, 10);
            return_self_to_hand(state, attacker, SlotRef::Active);
            true
        }
        (COMBEE_DLR_6, 1) => {
            let n = bug_out_bottom_seven(state, attacker);
            hit(state, attacker, 50 * n);
            true
        }
        (VESPIQUEN_DLR_7, 1) => {
            let d = if active_stage(state, defender) != Stage::Basic {
                160
            } else {
                80
            };
            hit(state, attacker, d);
            true
        }
        (MEGA_GOLISOPOD_EX_DLR_11, 0) => {
            let d = if get_slot(state, defender, SlotRef::Active).damage > 0 {
                220
            } else {
                60
            };
            hit(state, attacker, d);
            true
        }
        (GROWLITHE_DLR_18, 0) => {
            switch_opp_active_direct(state, attacker);
            true
        }
        (ARCANINE_DLR_19, 0) => {
            let d = if state.players[defender as usize].prizes_left() <= 4 {
                180
            } else {
                90
            };
            hit(state, attacker, d);
            true
        }
        (MAGMAR_DLR_20, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::BasicEnergy, 2, true);
            true
        }
        (HEAT_ROTOM_EX_DLR_23, 0) => {
            let n = basic_energy_in_discard_typed(state, attacker, EnergyType::Fire);
            hit(state, attacker, 30 * n);
            reshuffle_basic_typed_from_discard(state, attacker, EnergyType::Fire);
            true
        }
        (HEATMOR_DLR_24, 0) => {
            hit(state, attacker, 30);
            if state.rng.flip_coin() {
                discard_opp_energy(state, attacker);
            }
            true
        }
        (MANTINE_DLR_25, 0) => {
            primitives::both_shuffle_hand_and_draw(state, attacker, 4);
            true
        }
        (KYOGRE_DLR_26, 1) => {
            hit(state, attacker, 100);
            if legendary_stadium_in_play(state) {
                damage_bench_all(state, attacker, 50);
            }
            true
        }
        (ELECTABUZZ_DLR_30, 0) => {
            primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 2, true);
            true
        }
        (ELECTIVIRE_DLR_31, 1) => {
            let k = discard_basic_energy_n(state, attacker, SlotRef::Active, 8);
            hit(state, attacker, 60 * k as u16);
            true
        }
        (JOLTEON_DLR_32, 1) => {
            hit(state, attacker, 220);
            discard_all_energy(state, attacker, SlotRef::Active);
            true
        }
        (RAIKOU_EX_DLR_33, 0) => {
            attach_basic_from_deck(state, attacker, SlotRef::Active, None, 1);
            true
        }
        (RAIKOU_EX_DLR_33, 1) => {
            hit(state, attacker, 200);
            if !state.rng.flip_coin() {
                cannot_attack_self_next_turn(state, attacker, def_id);
            }
            true
        }
        (THUNDURUS_DLR_35, 0) => {
            hit_no_effects(state, attacker, 90);
            true
        }
        (PINCURCHIN_DLR_36, 0) => {
            let d = 20u16.saturating_mul(opp_energy_total(state, defender));
            hit(state, attacker, d);
            true
        }
        (WATTREL_DLR_40, 0) => {
            hit(state, attacker, 10);
            if state.rng.flip_coin() {
                protect_self(state, attacker, def_id);
            }
            true
        }
        (KILOWATTREL_DLR_41, 0) => {
            let d = if evolved_from_this_turn(state, attacker, SlotRef::Active, WATTREL_DLR_40) {
                120
            } else {
                30
            };
            hit(state, attacker, d);
            true
        }
        (HYPNO_DLR_44, 0) => {
            let d = 20u16.saturating_mul(hand_len(state, defender));
            hit(state, attacker, d);
            true
        }
        (GIRATINA_DLR_45, 0) => {
            hit(state, attacker, 120);
            protect_self(state, attacker, def_id);
            true
        }
        (ENAMORUS_DLR_48, 0) => {
            let d = if opp_active_is_ex(state, attacker) { 200 } else { 100 };
            hit(state, attacker, d);
            true
        }
        (SANDSHREW_DLR_49, 0) => {
            evolve_active_from_deck(state, attacker);
            true
        }
        (STEELIX_DLR_52, 0) => {
            hit_no_resistance(state, attacker, 150);
            true
        }
        (GROUDON_DLR_53, 1) => {
            let d = if legendary_stadium_in_play(state) { 270 } else { 100 };
            hit(state, attacker, d);
            true
        }
        (LANDORUS_DLR_54, 0) => {
            hit(state, attacker, 110);
            discard_stadium(state);
            true
        }
        (NIDORAN_F_DLR_55, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::AnyPokemon, 1, true);
            true
        }
        (SPINARAK_DLR_58, 1) => {
            let n = bug_out_bottom_seven(state, attacker);
            hit(state, attacker, 50 * n);
            true
        }
        (ARIADOS_DLR_59, 0) => {
            status(state, defender, SC::POISONED);
            state.players[defender as usize].active.poison_damage = 40;
            true
        }
        (ARIADOS_DLR_59, 1) => {
            hit(state, attacker, 80);
            protect_self(state, attacker, def_id);
            true
        }
        (SABLEYE_DLR_60, 0) => {
            opp_top_to_bench(state, attacker, 5);
            true
        }
        (SABLEYE_DLR_60, 1) => {
            primitives::place_damage_counters(state, attacker, defender, 5, false);
            true
        }
        (SHARPEDO_DLR_62, 0) => {
            hit(state, attacker, 60);
            if state.rng.flip_coin() {
                discard_opp_energy(state, attacker);
            }
            true
        }
        (DARKRAI_DLR_63, 0) => {
            attach_basic_from_deck(state, attacker, SlotRef::Active, Some(EnergyType::Darkness), 2);
            true
        }
        (ZOROARK_EX_DLR_67, 0) => {
            let d = 20u16.saturating_mul(in_play_count(state, attacker));
            hit(state, attacker, d);
            true
        }
        (INKAY_DLR_68, 0) => {
            hit(state, attacker, 10);
            discard_random_opp(state, attacker);
            true
        }
        (MORPEKO_DLR_70, 0) => {
            primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 2, true);
            true
        }
        (ZARUDE_DLR_71, 1) => {
            let d = if state.rng.flip_coin() && state.rng.flip_coin() {
                200
            } else {
                50
            };
            hit(state, attacker, d);
            true
        }
        (DRUDDIGON_DLR_72, 0) => {
            if switch_opp_active_direct(state, attacker) {
                add_damage(state, defender, SlotRef::Active, 40);
            }
            true
        }
        (KECLEON_DLR_83, 0) => {
            let d = 30u16.saturating_mul(distinct_pokemon_types_in_hand(state, attacker));
            hit(state, attacker, d);
            true
        }
        (MEGA_RAYQUAZA_EX_DLR_84, 0) => {
            let n = own_energy_total_typed(state, attacker, EnergyType::Fire)
                + own_energy_total_typed(state, attacker, EnergyType::Lightning);
            hit(state, attacker, 50 * n);
            true
        }
        (TORNADUS_DLR_85, 0) => {
            hit(state, attacker, 70);
            primitives::draw_up_to(state, attacker, 6);
            true
        }
        (TALONFLAME_EX_DLR_88, 0) => {
            hit(state, attacker, 150);
            primitives::search_deck_to_hand(state, attacker, CardFilter::Any, 2, true);
            true
        }
        (VOLBEAT_30TH_3, 0) => {
            switch_opp_active_direct(state, attacker);
            true
        }
        (TROPIUS_30TH_5, 0) => {
            let ko_last = state.players[attacker as usize].last_ko_turn > 0
                && state.players[attacker as usize].last_ko_turn + 1 == state.turn;
            let d = if ko_last { 120 } else { 30 };
            hit(state, attacker, d);
            true
        }
        (CHERUBI_30TH_6, 0) => {
            if state.rng.flip_coin() {
                protect_self(state, attacker, def_id);
            }
            true
        }
        (CHERRIM_30TH_7, 0) => {
            primitives::search_deck_and_attach(
                state,
                attacker,
                CardFilter::BasicEnergy,
                SlotFilter::Any,
                2,
                true,
            );
            true
        }
        (HO_OH_30TH_12, 0) => {
            discard_all_energy(state, attacker, SlotRef::Active);
            heal_bench_most_full(state, attacker);
            true
        }
        (VICTINI_30TH_13, 0) => {
            primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 2, true);
            true
        }
        (RESHIRAM_30TH_14, 1) => {
            let d = if n_energy_typed(state, attacker, SlotRef::Active, EnergyType::Lightning) > 0 {
                160
            } else {
                80
            };
            hit(state, attacker, d);
            true
        }
        (FUECOCO_EX_30TH_15, 1) => {
            let d = 70u16.saturating_mul(prizes_taken(state, attacker));
            hit(state, attacker, d);
            true
        }
        (SLOWPOKE_30TH_16, 0) => {
            if state.rng.flip_coin() {
                protect_self(state, attacker, def_id);
            }
            true
        }
        (LAPRAS_30TH_17, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::Supporter, 1, true);
            true
        }
        (ARTICUNO_30TH_18, 0) => {
            hit(state, attacker, 30);
            damage_bench_all(state, attacker, 30);
            true
        }
        (KYOGRE_30TH_19, 0) => {
            let d = 60u16.saturating_add(30 * n_energy_typed(state, attacker, SlotRef::Active, EnergyType::Water));
            hit(state, attacker, d);
            true
        }
        (PALKIA_30TH_20, 0) => {
            hit(state, attacker, 100);
            if let Some(b) = first_bench_idx(state, attacker) {
                swap_with_active(state, attacker, SlotRef::Bench(b));
                switch_opp_active_direct(state, attacker);
            }
            true
        }
        (GRENINJA_EX_30TH_21, 0) => {
            snipe_most_counters(state, attacker, 30);
            true
        }
        (PIKACHU_30TH_26, 0) => true,
        (PIKACHU_30TH_29, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::AnyPokemon, 1, true);
            true
        }
        (PIKACHU_30TH_34, 0) => {
            let own = count_name_in_play(state, attacker, card_def(PIKACHU_30TH_34).name_id);
            let ex = count_name_in_play(state, attacker, card_def(PIKACHU_EX_30TH_53).name_id);
            hit(state, attacker, 40 * (own + ex));
            true
        }
        (PIKACHU_30TH_37, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::BasicEnergy, 1, true);
            true
        }
        (PIKACHU_30TH_38, 0) => {
            primitives::snipe_any_target(state, attacker, 20);
            true
        }
        (PIKACHU_30TH_40, 0) => {
            hit(state, attacker, 10);
            true
        }
        (PIKACHU_30TH_42, 0) => {
            let mut heads = 0u8;
            loop {
                if !state.rng.flip_coin() {
                    break;
                }
                heads = heads.saturating_add(1);
                if heads >= 20 {
                    break;
                }
            }
            attach_basic_from_deck(state, attacker, SlotRef::Active, Some(EnergyType::Lightning), heads);
            true
        }
        (PIKACHU_30TH_43, 0) => {
            self_status(state, attacker, SC::ASLEEP);
            primitives::draw_up_to(state, attacker, 6);
            true
        }
        (PIKACHU_30TH_44, 0) => {
            hit(state, attacker, 10);
            if state.rng.flip_coin() {
                protect_self(state, attacker, def_id);
            }
            true
        }
        (PIKACHU_30TH_46, 0) => {
            clear_conditions(state, attacker);
            true
        }
        (PIKACHU_30TH_48, 0) => {
            primitives::recover_from_discard_to_hand(state, attacker, CardFilter::BasicEnergy, 2, true);
            true
        }
        (PIKACHU_30TH_49, 0) => {
            let d = if opp_active_is_ex(state, attacker) { 100 } else { 20 };
            hit(state, attacker, d);
            true
        }
        (PIKACHU_30TH_51, 0) => {
            discard_typed_energy_n(state, attacker, SlotRef::Active, EnergyType::Lightning, 60);
            primitives::snipe_any_target(state, attacker, 90);
            true
        }
        (PIKACHU_EX_30TH_53, 0) => {
            primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 8, true);
            true
        }
        (PIKACHU_EX_30TH_53, 1) => {
            hit(state, attacker, 200);
            discard_all_energy(state, attacker, SlotRef::Active);
            true
        }
        (PIKACHU_EX_30TH_54, 0) => {
            attach_all_basic_from_hand(state, attacker, SlotRef::Active);
            true
        }
        (ZEKROM_30TH_56, 1) => {
            let d = if n_energy_typed(state, attacker, SlotRef::Active, EnergyType::Fire) > 0 {
                160
            } else {
                80
            };
            hit(state, attacker, d);
            true
        }
        (MORPEKO_30TH_61, 0) => {
            mill_three_keep_one(state, attacker);
            true
        }
        (MIRAIDON_30TH_62, 1) => {
            hit(state, attacker, 140);
            discard_typed_energy_n(state, attacker, SlotRef::Active, EnergyType::Lightning, 2);
            true
        }
        (MEWTWO_30TH_63, 0) => {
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
        (MEWTWO_EX_30TH_64, 0) => {
            damage_ex_all(state, attacker, 50);
            true
        }
        (MEW_30TH_65, 0) => {
            let d = 10u16.saturating_add(40 * n_energy(state, defender, SlotRef::Active));
            hit(state, attacker, d);
            true
        }
        (MEW_EX_30TH_66, 0) => {
            hit(state, attacker, 30);
            if bench_n(state, attacker) > 0 {
                primitives::switch_self(state, attacker);
            }
            true
        }
        (ESPEON_30TH_69, 0) => {
            devolve_all_opp_to_hand(state, attacker);
            true
        }
        (ESPEON_EX_30TH_70, 0) => {
            let d = 30u16.saturating_mul(in_play_count(state, attacker));
            hit(state, attacker, d);
            true
        }
        (SYLVEON_EX_30TH_71, 0) => {
            let d = 50u16.saturating_mul(distinct_basic_energy_types(state, attacker));
            hit(state, attacker, d);
            true
        }
        (UNOWN_30TH_72, 0) => {
            hit(state, attacker, 40);
            if !get_slot(state, defender, SlotRef::Active).is_empty() {
                let hp = core_max_hp(state, defender, SlotRef::Active);
                if get_slot(state, defender, SlotRef::Active).damage >= hp {
                    take_prizes(state, attacker, 1);
                }
            }
            true
        }
        (DRIFLOON_30TH_73, 0) => {
            hit(state, attacker, 20);
            shuffle_self_into_deck(state, attacker, SlotRef::Active);
            true
        }
        (CHANDELURE_30TH_75, 0) => {
            hit(state, attacker, 130);
            status(state, defender, SC::BURNED);
            status(state, defender, SC::CONFUSED);
            true
        }
        (XERNEAS_30TH_76, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::Stadium, 2, true);
            true
        }
        (COMFEY_30TH_77, 0) => {
            heal_bench_most_amt(state, attacker, 80);
            true
        }
        (LUNALA_30TH_80, 0) => {
            let d = 20u16.saturating_add(20 * energy_in_discard(state, attacker));
            hit(state, attacker, d);
            true
        }
        (GIMMIGHOUL_30TH_81, 0) => {
            if state.rng.flip_coin() {
                primitives::search_deck_to_hand(state, attacker, CardFilter::Any, 1, true);
            }
            true
        }
        (GROUDON_30TH_82, 0) => {
            hit(state, attacker, 250);
            damage_own_bench_all(state, attacker, 20);
            true
        }
        (SEISMITOAD_30TH_84, 0) => {
            hit(state, attacker, 60);
            true
        }
        (LYCANROC_30TH_85, 0) => {
            let dmg = get_slot(state, attacker, SlotRef::Active).damage;
            hit(state, attacker, 10 + dmg);
            true
        }
        (KORAIDON_30TH_86, 1) => {
            hit(state, attacker, 140);
            discard_typed_energy_n(state, attacker, SlotRef::Active, EnergyType::Fighting, 2);
            true
        }
        (NIDORAN_F_30TH_87, 0) => {
            weaken_opp_active(state, attacker, 30, def_id);
            true
        }
        (GENGAR_EX_30TH_90, 0) => {
            primitives::place_damage_counters(state, attacker, defender, 13, false);
            true
        }
        (UMBREON_30TH_91, 0) => {
            let ko_last = state.players[attacker as usize].last_ko_turn > 0
                && state.players[attacker as usize].last_ko_turn + 1 == state.turn;
            let d = if ko_last { 130 } else { 30 };
            hit(state, attacker, d);
            true
        }
        (UMBREON_EX_30TH_92, 0) => {
            let d = if get_slot(state, defender, SlotRef::Active).damage > 0 {
                240
            } else {
                100
            };
            hit(state, attacker, d);
            true
        }
        (MURKROW_30TH_93, 0) => {
            hit(state, attacker, 20);
            if state.rng.flip_coin() {
                cannot_retreat_opp(state, attacker, def_id);
            }
            true
        }
        (SCRAGGY_30TH_94, 0) => {
            primitives::shuffle_hand_and_draw(state, defender, 4);
            true
        }
        (HYDREIGON_30TH_99, 0) => {
            let mut heads = 0u8;
            let mut i = 0usize;
            while i < 3 {
                if state.rng.flip_coin() {
                    heads += 1;
                }
                i += 1;
            }
            discard_opp_energy_n(state, attacker, heads);
            true
        }
        (GALARIAN_MEOWTH_30TH_101, 1) => {
            let d = 10u16.saturating_mul(hand_len(state, attacker));
            hit(state, attacker, d);
            true
        }
        (JIRACHI_EX_30TH_102, 0) => {
            primitives::draw_up_to(state, attacker, 7);
            true
        }
        (JIRACHI_EX_30TH_102, 1) => {
            hit_pure(state, attacker, 150);
            true
        }
        (DIALGA_30TH_103, 0) => {
            primitives::shuffle_from_discard_to_deck(
                state,
                attacker,
                CardFilter::PokemonOrBasicEnergy,
                3,
            );
            true
        }
        (FERROTHORN_30TH_104, 1) => {
            hit(state, attacker, 50);
            damage_bench_all(state, attacker, 50);
            recoil(state, attacker, 130);
            true
        }
        (SOLGALEO_30TH_105, 0) => {
            hit(state, attacker, 220);
            discard_all_energy(state, attacker, SlotRef::Active);
            true
        }
        (ZACIAN_30TH_106, 0) => {
            let d = if slot_has_tool(state, attacker, SlotRef::Active) {
                60
            } else {
                20
            };
            hit(state, attacker, d);
            true
        }
        (ZAMAZENTA_30TH_107, 0) => {
            discard_tools_opp_active(state, attacker);
            hit(state, attacker, 20);
            true
        }
        (GHOLDENGO_30TH_108, 0) => {
            if hand_len(state, attacker) == 30 {
                take_prizes(state, attacker, 2);
                state.pending.push(PendingStep::ShuffleHandAndDraw {
                    player: attacker,
                    count: 0,
                });
            }
            true
        }
        (SALAMENCE_EX_30TH_109, 0) => {
            bench_dragon_from_discard_n(state, attacker, 3);
            true
        }
        (SALAMENCE_EX_30TH_109, 1) => {
            hit(state, attacker, 240);
            mill(state, attacker, 2);
            true
        }
        (JANGMO_O_30TH_110, 0) => {
            true
        }
        (DITTO_30TH_115, 0) => {
            true
        }
        (EEVEE_30TH_116, 0) => {
            opp_hand_item_to_bottom(state, attacker);
            true
        }
        (SNORLAX_30TH_119, 0) => {
            hit(state, attacker, 130);
            self_status(state, attacker, SC::ASLEEP);
            true
        }
        (IGGLYBUFF_30TH_120, 0) => {
            let d = 30u16.saturating_mul(bench_hp30_n(state, attacker));
            hit(state, attacker, d);
            true
        }
        (LUGIA_30TH_121, 0) => {
            hit(state, attacker, 250);
            discard_typed_energy_n(state, attacker, SlotRef::Active, EnergyType::Fire, 1);
            discard_typed_energy_n(state, attacker, SlotRef::Active, EnergyType::Water, 1);
            discard_typed_energy_n(state, attacker, SlotRef::Active, EnergyType::Lightning, 1);
            true
        }
        (HISUIAN_ZOROARK_30TH_123, 1) => {
            counters_active_to_remaining(state, attacker, 50);
            true
        }
        (MINIOR_30TH_124, 0) => {
            discard_all_energy(state, attacker, SlotRef::Active);
            primitives::snipe_any_target(state, attacker, 120);
            true
        }
        (MAUSHOLD_30TH_125, 0) => {
            let n = count_name_in_play(state, attacker, card_def(MAUSHOLD_30TH_125).name_id);
            let mut i = 0u16;
            while i < n {
                if state.rng.flip_coin() {
                    mill(state, defender, 2);
                }
                i += 1;
            }
            true
        }
        (DRIFLOON_MEP_5, 0) => {
            if state.rng.flip_coin() {
                switch_opp_active_direct(state, attacker);
            }
            true
        }
        (DRIFBLIM_MEP_6, 1) => {
            hit(state, attacker, 110);
            return_self_to_hand(state, attacker, SlotRef::Active);
            true
        }
        (WHIMSICOTT_MEP_19, 0) => {
            heal_bench_most_full(state, attacker);
            true
        }
        (WEAVILE_MEP_21, 0) => {
            let hp = core_max_hp(state, attacker, SlotRef::Active);
            let remaining = hp.saturating_sub(get_slot(state, attacker, SlotRef::Active).damage);
            let d = if remaining <= 50 { 190 } else { 20 };
            hit(state, attacker, d);
            true
        }
        (GRENINJA_EX_MEP_99, 0) => {
            snipe_most_counters(state, attacker, 30);
            true
        }
        (SYLVEON_EX_MEP_100, 0) => {
            let d = 50u16.saturating_mul(distinct_basic_energy_types(state, attacker));
            hit(state, attacker, d);
            true
        }
        (ESPEON_EX_MEP_108, 0) => {
            let d = 30u16.saturating_mul(in_play_count(state, attacker));
            hit(state, attacker, d);
            true
        }
        (UMBREON_EX_MEP_110, 0) => {
            let d = if get_slot(state, defender, SlotRef::Active).damage > 0 {
                240
            } else {
                100
            };
            hit(state, attacker, d);
            true
        }
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// Dynamic stat queries (passive Abilities)
// ---------------------------------------------------------------------------

pub fn query_max_hp(state: &GameState, owner: PlayerId, slot: SlotRef, hp: u16) -> u16 {
    let mut hp = hp;
    let Some(top) = get_slot(state, owner, slot).top_card() else {
        return hp;
    };
    let def_id = state.cards[top as usize].def_id;
    match def_id {
        // Scale Up: +250 HP with 6 or more {G} Energy attached.
        ALOLAN_EXEGGUTOR_30TH_2 => {
            if n_energy_typed(state, owner, slot, EnergyType::Grass) >= 6 {
                hp = hp.saturating_add(250);
            }
        }
        _ => {}
    }
    hp
}

pub fn query_retreat_cost(state: &GameState, player: PlayerId, cost: u8) -> u8 {
    let Some(top) = state.players[player as usize].active.top_card() else {
        return cost;
    };
    let def_id = state.cards[top as usize].def_id;
    let def = card_def(def_id);

    // Punk Out: no Retreat Cost while the opponent has a Pokémon ex in play.
    if def_id == WIMPOD_DLR_10 && opp_has_ex(state, player) {
        return 0;
    }
    // Cottony Carrier: your Basic Pokémon in play have no Retreat Cost.
    if in_play_by_def(state, player, ALTARIA_DLR_82) && def.stage == Stage::Basic {
        return 0;
    }
    let mut cost = cost;
    // Nighttime Byway: Active's Retreat Cost is {C}{C} less while this is on the Bench.
    if bench_by_def(state, player, ZOROARK_30TH_96) {
        cost = cost.saturating_sub(2);
    }
    // Binding Flame: the opponent's Active Retreat Cost is {C} more.
    if in_play_by_def(state, opponent(player), MEGA_CHANDELURE_EX_PBL_38) {
        cost = cost.saturating_add(1);
    }
    cost
}

pub fn query_outgoing_damage_bonus(state: &GameState, attacker: PlayerId, bonus: i16) -> i16 {
    let mut bonus = bonus;
    // Synchro Pulse: +80 when both players hold the same number of cards.
    if active_id(state, attacker) == AMPHAROS_CHR_29
        && hand_len(state, attacker) == hand_len(state, opponent(attacker))
    {
        bonus = bonus.saturating_add(80);
    }
    bonus
}

// ---------------------------------------------------------------------------
// Tests: script totality over every implemented attack/ability + shard fuzz
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::standard::init_standard;
    use ct_core::action::Action;
    use ct_core::cards::CARD_PSYCHIC_ENERGY;
    use ct_core::invariants::check_invariants;
    use ct_core::rng::Rng;
    use ct_core::state::GamePhase;

    const DECK_BASICS: [CardDefId; 12] = [
        DEOXYS_CHR_31,
        EMOLGA_CHR_30,
        DELIBIRD_CHR_18,
        KELDEO_CHR_19,
        HO_OH_CHR_10,
        FENNEKIN_CHR_11,
        TAUROS_CHR_69,
        POLTCHAGEIST_PBL_5,
        SURSKIT_DLR_2,
        COMBEE_DLR_6,
        CHERUBI_30TH_6,
        DRIFLOON_MEP_5,
    ];

    fn shard_deck() -> [CardDefId; 60] {
        let mut d = [CARD_PSYCHIC_ENERGY; 60];
        let mut i = 0usize;
        while i < DECK_BASICS.len() {
            let mut k = 0;
            while k < 4 {
                d[i * 4 + k] = DECK_BASICS[i];
                k += 1;
            }
            i += 1;
        }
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

    /// Drive all pending steps with arbitrary legal choices until the stack drains.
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
        g.cards[card as usize].def_id = DEOXYS_CHR_31;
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

    fn all_types() -> [EnergyType; 10] {
        [
            EnergyType::Grass,
            EnergyType::Fire,
            EnergyType::Water,
            EnergyType::Lightning,
            EnergyType::Psychic,
            EnergyType::Fighting,
            EnergyType::Darkness,
            EnergyType::Metal,
            EnergyType::Dragon,
            EnergyType::Colorless,
        ]
    }

    fn stock_hand_energy(g: &mut GameState, p: PlayerId, n: u8) {
        let types = all_types();
        let mut t = 0usize;
        while t < types.len() {
            let Some(def) = energy_def_for(types[t]) else {
                t += 1;
                continue;
            };
            let mut k = 0u8;
            while k < n {
                let Some(card) = g.players[p as usize].deck.pop() else {
                    return;
                };
                g.cards[card as usize].def_id = def;
                let _ = g.players[p as usize].hand.push(card);
                k += 1;
            }
            t += 1;
        }
    }

    fn stock_discard_energy(g: &mut GameState, p: PlayerId, n: u8) {
        let types = all_types();
        let mut t = 0usize;
        while t < types.len() {
            let Some(def) = energy_def_for(types[t]) else {
                t += 1;
                continue;
            };
            let mut k = 0u8;
            while k < n {
                let Some(card) = g.players[p as usize].deck.pop() else {
                    return;
                };
                g.cards[card as usize].def_id = def;
                g.players[p as usize].discard.push(card);
                k += 1;
            }
            t += 1;
        }
    }

    fn attach_all_types(g: &mut GameState, p: PlayerId, slot: SlotRef, n: u8) -> u8 {
        let types = all_types();
        let mut total = 0u8;
        let mut t = 0usize;
        while t < types.len() {
            let Some(def) = energy_def_for(types[t]) else {
                t += 1;
                continue;
            };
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
            t += 1;
        }
        total
    }

    #[test]
    fn every_attack_script_executes_cleanly() {
        init_standard();
        assert_eq!(ATTACK_ARMS.len(), 239);
        let mut skipped = 0usize;
        let mut i = 0usize;
        while i < ATTACK_ARMS.len() {
            let (id, idx) = ATTACK_ARMS[i];
            let mut g = started_game(i as u64 + 11);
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
                i += 1;
                continue;
            }
            g.step(action)
                .unwrap_or_else(|e| panic!("attack {id}/{idx} failed to start: {e}"));
            drive(&mut g);
            check_invariants(&g).unwrap_or_else(|e| panic!("arm {id}/{idx}: {e}"));
            i += 1;
        }
        eprintln!("attack arms: {} skipped(unpayable): {skipped}", ATTACK_ARMS.len());
        assert!(skipped < 40, "too many unpayable attacks: {skipped}");
    }

    #[test]
    fn every_ability_script_executes_cleanly() {
        init_standard();
        let ids: [CardDefId; 22] = [
            DELPHOX_CHR_13,
            MEGA_GRENINJA_EX_CHR_22,
            PHANTUMP_CHR_38,
            CROBAT_CHR_51,
            RAMPARDOS_EX_PBL_45,
            TOUCANNON_PBL_68,
            SILVALLY_PBL_70,
            ARBOLIVA_DLR_17,
            MAGMORTAR_DLR_21,
            JELLICENT_DLR_28,
            WISHIWASHI_EX_DLR_29,
            PAWMOT_DLR_39,
            NIDOQUEEN_DLR_57,
            KOMMO_O_DLR_75,
            DELIBIRD_DLR_79,
            AZURILL_DLR_80,
            VIVILLON_30TH_8,
            MOLTRES_30TH_11,
            ARTICUNO_30TH_18,
            ZAPDOS_30TH_55,
            NIDORINA_30TH_88,
            SOLGALEO_30TH_105,
        ];
        let mut fired = 0usize;
        let mut i = 0usize;
        while i < ids.len() {
            let id = ids[i];
            let mut slot_idx = 0usize;
            while slot_idx < 2 {
                let mut g = started_game(i as u64 + 201 + slot_idx as u64);
                ensure_bench(&mut g, 1);
                ensure_bench(&mut g, 0);
                let slot = if slot_idx == 0 {
                    SlotRef::Active
                } else {
                    match first_bench(&g, 0) {
                        Some(b) => SlotRef::Bench(b),
                        None => {
                            slot_idx += 1;
                            continue;
                        }
                    }
                };
                let Some(inst) = get_slot(&g, 0, slot).top_card() else {
                    slot_idx += 1;
                    continue;
                };
                g.cards[inst as usize].def_id = id;
                attach_all_types(&mut g, 0, slot, 1);
                stock_hand_energy(&mut g, 0, 2);
                stock_discard_energy(&mut g, 0, 2);
                g.players[0usize].active.damage = 20;
                let action = Action::UseAbility(slot.to_index() as u8);
                if !g.legal_mask()[action.encode()] {
                    slot_idx += 1;
                    continue;
                }
                g.step(action)
                    .unwrap_or_else(|e| panic!("ability {id} failed to start: {e}"));
                drive(&mut g);
                check_invariants(&g).unwrap_or_else(|e| panic!("ability {id}: {e}"));
                fired += 1;
                slot_idx += 1;
            }
            i += 1;
        }
        eprintln!("ability scripts fired: {fired}");
        assert!(fired > 8, "only {fired} abilities exercised");
    }

    #[test]
    fn evolve_and_bench_scripts_execute_cleanly() {
        init_standard();
        let mut g = started_game(401);
        ensure_bench(&mut g, 1);
        let inst = g.players[0].active.top_card().unwrap();
        g.cards[inst as usize].def_id = PRIMARINA_PBL_20;
        g.players[0usize].active.damage = 50;
        on_evolve(&mut g, 0, SlotRef::Active, PRIMARINA_PBL_20);
        drive(&mut g);
        check_invariants(&g).expect("on_evolve Primarina");

        let mut g = started_game(501);
        ensure_bench(&mut g, 0);
        let b = first_bench(&g, 0).unwrap();
        let inst = get_slot(&g, 0, SlotRef::Bench(b)).top_card().unwrap();
        g.cards[inst as usize].def_id = MEGA_RAYQUAZA_EX_DLR_84;
        on_bench(&mut g, 0, SlotRef::Bench(b), MEGA_RAYQUAZA_EX_DLR_84);
        drive(&mut g);
        check_invariants(&g).expect("on_bench Mega Rayquaza");
    }

    #[test]
    fn shard_fuzz_keeps_invariants() {
        init_standard();
        let mut seed = 0u64;
        while seed < 24 {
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
                let mut i = 0usize;
                while i < mask.len() {
                    if mask[i] {
                        legal[count] = i;
                        count += 1;
                    }
                    i += 1;
                }
                assert!(count > 0, "deadlock seed={seed} step={steps}");
                let chosen = legal[act.gen_range(count)];
                g.step_index(chosen)
                    .unwrap_or_else(|e| panic!("legal action failed seed={seed}: {e}"));
                steps += 1;
                assert!(steps < 5000, "loop seed={seed}");
            }
            check_invariants(&g).expect("post-game invariants");
            seed += 1;
        }
    }
}

// ---------------------------------------------------------------------------
// TODO(engine): mechanics this shard cannot express with the current hook surface
// ---------------------------------------------------------------------------
//
// Passive damage modifiers (no routed incoming-damage hook for Pokémon shards —
// `query_incoming_damage` only fans out to `special_mechanics` / trainers):
//   * Chesnaught (CHR 7) Needly Armor, Qwilfish (CHR 52) Poison Point,
//     Sandslash (DLR 50) Counterattack Quills, Wishiwashi (30TH 22)
//     Counterattack Grouping: punish the attacker when this Pokémon is damaged.
//   * Garbodor (CHR 57) Gloomy Garbage, Steelix (DLR 52) High Density Armor,
//     Cinccino ex (CHR 73) Smooth Coat, Bastiodon (PBL 62) Ancient Bulwark,
//     Pikachu (30TH 28) Lonely Gaze: incoming damage reduction / prevention.
//   * Poltchageist / Sinistcha / Shuppet / Banette Hide 'n' Sneak, Pikachu
//     (30TH 33) Keep Hidden: prevent attack/Ability effects on this Pokémon.
//   * Annihilape (PBL 41) Durable Body, Gengar ex (30TH 90) Fainting Spell,
//     Miraidon (PBL 28) Photon Cord, Ferrothorn (CHR 63) Startling Drop:
//     knockout-triggered reactions (no KO-redirect / on-before-ko route here).
//   * Delphox (CHR 13) Flaring Magic, Mega Greninja ex (CHR 22) Mortal Shuriken
//     are implemented; Mega Chandelure ex Binding Flame and Zoroark Nighttime
//     Byway are implemented in `query_retreat_cost`.
//   * Patrat (CHR 70) Watchful Eye, Goodra (CHR 68) Slimy Sliding, Illumise
//     (30TH 4) Supereffective Pheromones (weakness ×3 override), Thundurus /
//     Tornadus / Landorus / Enamorus Incarnate Solidarity, Mega Golurk ex
//     Restricted Activation, Mew ex (30TH 66) Memory Helix (attack copying),
//     Yveltal Life-Locked, Psyduck Damp, Slowpoke Dopey Face, Snorlax (30TH 119)
//     Good Sleep, Alolan Exeggutor Scale Up (implemented in `query_max_hp`):
//     no hook / no attack-legality or cost-discount routing.
//   * Talonflame ex (DLR 88) Excited Dive (played from hand onto the Bench) and
//     Cobalion ex (CHR 64) Metal Road (Bench→Active move trigger): no hook.
//
// Delayed / turn-history effects with no `PendingStep` variant:
//   * Jynx (PBL 32) Intense Kiss ("at the end of your opponent's next turn"),
//     Unown (30TH 72) Mysterious Signal (implemented as an immediate extra prize
//     when this attack KOs), Giratina (DLR 45) Chaos Crawler's "can't be used
//     again next turn", Raikou ex Power Rush / Jangmo-o Screech / Mabosstiff
//     Plunging Headbutt damage-increase markers, Octillery Jet of Ink and
//     Seismitoad Quaking Fist coin-negation, Trevenant Cursed Roots attach lock,
//     Pikachu (30TH 40) Overwriting Bolt weakness override.
//
// Deterministic-choice approximations for free player choices:
//   * "1 of your Pokémon" picks the most damaged; "1 of your Benched Pokémon"
//     picks the most damaged Bench slot; opponent switches use the first
//     occupied Bench slot; "any number" searches are capped at the Bench limit;
//     Kecleon Colorful Whip counts distinct Pokémon types in hand instead of
//     revealed cards; Crobat Nighttime Maneuvers searches to hand (no
//     "put on top of deck" step); Lurantis ex Lively Cutter / Relicanth
//     Fossil Beatdown / Espurr Buddy Attack conditions are not tracked and
//     evaluate to their base damage; Chi-Yu / Lycanroc use the damage already
//     on this Pokémon as the "damage taken last turn" proxy.
//
// Cards referenced by name but absent from the pool evaluate to their base
// effect: Voltaic Energy (Vikavolt Giga Railgun does nothing), Shadowy Energy
// (Zarude Shadowy Whip never gets the bonus), "Antique" Pokémon (Relicanth),
// Transformation Tome is matched by its integer id, and "Legendary" Stadiums are
// matched by the ids of the three Legendary Stadium prints.
