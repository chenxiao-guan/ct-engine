//! Standard Pokémon scripts shard C (`tools/gen_carddb/shards/pokemon_c.json`).
//!
//! Covers SSP / PRE / JTG / DRI / BLK / WHT / PR-SV Pokémon that need hand-written
//! effects: 386 attack scripts, 29 activatable Abilities, 5 evolution-triggered
//! Abilities, 1 bench-triggered Ability, and 8 passive stat/query Abilities.
//!
//! Design rules (enforced by the fuzz + script-totality tests at the bottom):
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
use ct_core::pending::{
    AttachedCardDest, CardFilter, OpponentHandDest, PendingStep, SearchDest, SlotFilter,
};
use ct_core::state::{Expiry, GameOutcome, GameState, ModifierKind, PokemonSlot, TimedModifier};
use ct_core::types::{
    CardDefId, CardFlags, CardKind, EnergyType, PlayerId, SlotRef, SpecialConditions as SC, Stage,
    MAX_BENCH, MAX_SLOTS, PRIZE_COUNT, opponent,
};

use crate::generated_cards::NUM_STANDARD_CARDS;
use crate::primitives;

// ---------------------------------------------------------------------------
// Card IDs owned by this shard
// ---------------------------------------------------------------------------

const SMOOCHUM_SSP: CardDefId = 1600;
const LATIAS_EX_SSP: CardDefId = 1601;
const LATIOS_SSP: CardDefId = 1602;
const UXIE_SSP: CardDefId = 1603;
const MESPRIT_SSP: CardDefId = 1604;
const AZELF_SSP: CardDefId = 1605;
const COFAGRIGUS_SSP: CardDefId = 1608;
const MEOWSTIC_SSP: CardDefId = 1610;
const SYLVEON_EX_SSP: CardDefId = 1611;
const DEDENNE_SSP: CardDefId = 1612;
const ORICORIO_SSP: CardDefId = 1614;
const PALOSSAND_EX_SSP: CardDefId = 1616;
const TAPU_LELE_SSP: CardDefId = 1617;
const INDEEDEE_SSP: CardDefId = 1618;
const FLITTLE_SSP: CardDefId = 1619;
const ESPATHRA_SSP: CardDefId = 1620;
const FLUTTER_MANE_SSP: CardDefId = 1621;
const GIMMIGHOUL_SSP: CardDefId = 1622;
const PRIMEAPE_SSP: CardDefId = 1624;
const ANNIHILAPE_SSP: CardDefId = 1625;
const PALDEAN_TAUROS_SSP: CardDefId = 1626;
const DONPHAN_SSP: CardDefId = 1628;
const TRAPINCH_SSP: CardDefId = 1629;
const VIBRAVA_SSP: CardDefId = 1630;
const FLYGON_EX_SSP: CardDefId = 1631;
const EXCADRILL_SSP: CardDefId = 1634;
const LANDORUS_SSP: CardDefId = 1635;
const PASSIMIAN_SSP: CardDefId = 1636;
const GRAPPLOCT_SSP: CardDefId = 1638;
const GLIMMET_SSP: CardDefId = 1639;
const GLIMMORA_SSP: CardDefId = 1640;
const KORAIDON_SSP: CardDefId = 1641;
const HYDREIGON_EX_SSP: CardDefId = 1644;
const GRAFAIAI_SSP: CardDefId = 1646;
const ALOLAN_DUGTRIO_SSP: CardDefId = 1648;
const KLEFKI_SSP: CardDefId = 1653;
const ARCHALUDON_EX_SSP: CardDefId = 1655;
const GHOLDENGO_SSP: CardDefId = 1656;
const IRON_CROWN_SSP: CardDefId = 1657;
const ALOLAN_EXEGGUTOR_EX_SSP: CardDefId = 1658;
const ALTARIA_SSP: CardDefId = 1659;
const PALKIA_SSP: CardDefId = 1661;
const TURTONATOR_SSP: CardDefId = 1662;
const APPLIN_SSP: CardDefId = 1663;
const APPLETUN_SSP: CardDefId = 1665;
const ETERNATUS_SSP: CardDefId = 1666;
const TATSUGIRI_EX_SSP: CardDefId = 1667;
const SLAKOTH_SSP: CardDefId = 1670;
const ZANGOOSE_SSP: CardDefId = 1674;
const KECLEON_SSP: CardDefId = 1675;
const BOUFFALANT_SSP: CardDefId = 1676;
const BRAVIARY_SSP: CardDefId = 1678;
const HELIOLISK_SSP: CardDefId = 1680;
const MAUSHOLD_SSP: CardDefId = 1683;
const CYCLIZAR_EX_SSP: CardDefId = 1684;
const FLAMIGO_EX_SSP: CardDefId = 1685;
const TERAPAGOS_SSP: CardDefId = 1686;
const LEAFEON_EX_PRE: CardDefId = 1721;
const FLAREON_EX_PRE: CardDefId = 1722;
const SLOWKING_PRE: CardDefId = 1726;
const VAPOREON_EX_PRE: CardDefId = 1728;
const GLACEON_EX_PRE: CardDefId = 1730;
const JOLTEON_EX_PRE: CardDefId = 1732;
const ESPEON_EX_PRE: CardDefId = 1733;
const LUCARIO_EX_PRE: CardDefId = 1740;
const UMBREON_EX_PRE: CardDefId = 1743;
const HOUNDOOM_PRE: CardDefId = 1746;
const TYRANITAR_EX_PRE: CardDefId = 1747;
const LUGIA_EX_PRE: CardDefId = 1755;
const REGIGIGAS_PRE: CardDefId = 1758;
const SHAYMIN_PRE: CardDefId = 1759;
const HAWLUCHA_PRE: CardDefId = 1761;
const NOIVERN_EX_PRE: CardDefId = 1763;
const BUTTERFREE_JTG: CardDefId = 1774;
const PARAS_JTG: CardDefId = 1775;
const PARASECT_JTG: CardDefId = 1776;
const LILLIGANT_JTG: CardDefId = 1778;
const KARRABLAST_JTG: CardDefId = 1780;
const SHELMET_JTG: CardDefId = 1783;
const ACCELGOR_JTG: CardDefId = 1784;
const DURANT_JTG: CardDefId = 1785;
const FLORAGATO_JTG: CardDefId = 1788;
const MEOWSCARADA_JTG: CardDefId = 1789;
const BLAZIKEN_EX_JTG: CardDefId = 1795;
const NS_DARMANITAN_JTG: CardDefId = 1798;
const VOLCANION_EX_JTG: CardDefId = 1802;
const ARTICUNO_JTG: CardDefId = 1803;
const OCTILLERY_JTG: CardDefId = 1805;
const LUDICOLO_JTG: CardDefId = 1808;
const WAILORD_JTG: CardDefId = 1812;
const REGICE_JTG: CardDefId = 1813;
const VELUZA_EX_JTG: CardDefId = 1814;
const IONOS_VOLTORB_JTG: CardDefId = 1818;
const IONOS_ELECTRODE_JTG: CardDefId = 1819;
const NS_JOLTIK_JTG: CardDefId = 1820;
const TOGEDEMARU_JTG: CardDefId = 1821;
const IONOS_BELLIBOLT_EX_JTG: CardDefId = 1824;
const IONOS_KILOWATTREL_JTG: CardDefId = 1826;
const LILLIES_CLEFAIRY_EX_JTG: CardDefId = 1827;
const ALOLAN_MAROWAK_JTG: CardDefId = 1828;
const MR_MIME_JTG: CardDefId = 1829;
const BANETTE_JTG: CardDefId = 1831;
const METAGROSS_JTG: CardDefId = 1834;
const NS_SIGILYPH_JTG: CardDefId = 1835;
const ORICORIO_JTG: CardDefId = 1836;
const LILLIES_COMFEY_JTG: CardDefId = 1839;
const MIMIKYU_EX_JTG: CardDefId = 1840;
const GRIMMSNARL_JTG: CardDefId = 1844;
const ALCREMIE_EX_JTG: CardDefId = 1846;
const SWINUB_JTG: CardDefId = 1848;
const MAMOSWINE_EX_JTG: CardDefId = 1850;
const LARVITAR_JTG: CardDefId = 1851;
const REGIROCK_JTG: CardDefId = 1853;
const ROCKRUFF_JTG: CardDefId = 1855;
const HOPS_SILICOBRA_JTG: CardDefId = 1857;
const HOPS_SANDACONDA_JTG: CardDefId = 1858;
const TOEDSCRUEL_JTG: CardDefId = 1860;
const KLAWF_JTG: CardDefId = 1861;
const PALDEAN_CLODSIRE_EX_JTG: CardDefId = 1865;
const NS_PURRLOIN_JTG: CardDefId = 1867;
const NS_ZOROARK_EX_JTG: CardDefId = 1869;
const BOMBIRDIER_JTG: CardDefId = 1872;
const SALAMENCE_EX_JTG: CardDefId = 1885;
const DRUDDIGON_JTG: CardDefId = 1886;
const DUDUNSPARCE_EX_JTG: CardDefId = 1892;
const KECLEON_JTG: CardDefId = 1893;
const TROPIUS_JTG: CardDefId = 1894;
const AUDINO_JTG: CardDefId = 1895;
const KOMALA_JTG: CardDefId = 1900;
const HOPS_ROOKIDEE_JTG: CardDefId = 1904;
const HOPS_DUBWOOL_JTG: CardDefId = 1907;
const HOPS_CRAMORANT_JTG: CardDefId = 1909;
const OINKOLOGNE_JTG: CardDefId = 1911;
const ETHANS_PINSIR_DRI: CardDefId = 1927;
const YANMA_DRI: CardDefId = 1928;
const YANMEGA_EX_DRI: CardDefId = 1929;
const BRELOOM_DRI: CardDefId = 1932;
const MOW_ROTOM_DRI: CardDefId = 1935;
const DWEBBLE_DRI: CardDefId = 1937;
const CRUSTLE_DRI: CardDefId = 1938;
const LURANTIS_DRI: CardDefId = 1940;
const DIPPLIN_DRI: CardDefId = 1943;
const HYDRAPPLE_DRI: CardDefId = 1944;
const TEAM_ROCKETS_SPIDOPS_DRI: CardDefId = 1946;
const DOLLIV_DRI: CardDefId = 1948;
const ARBOLIVA_EX_DRI: CardDefId = 1949;
const RABSCA_EX_DRI: CardDefId = 1950;
const TEAL_MASK_OGERPON_DRI: CardDefId = 1951;
const ARCANINE_DRI: CardDefId = 1953;
const RAPIDASH_DRI: CardDefId = 1955;
const TEAM_ROCKETS_MOLTRES_EX_DRI: CardDefId = 1956;
const ETHANS_MAGCARGO_DRI: CardDefId = 1961;
const TEAM_ROCKETS_HOUNDOOM_DRI: CardDefId = 1963;
const ETHANS_HO_OH_EX_DRI: CardDefId = 1964;
const BLAZIKEN_DRI: CardDefId = 1967;
const HEAT_ROTOM_DRI: CardDefId = 1968;
const HEARTHFLAME_MASK_OGERPON_DRI: CardDefId = 1969;
const MISTYS_PSYDUCK_DRI: CardDefId = 1970;
const MISTYS_STARMIE_DRI: CardDefId = 1972;
const MISTYS_GYARADOS_DRI: CardDefId = 1974;
const MISTYS_LAPRAS_DRI: CardDefId = 1975;
const TEAM_ROCKETS_ARTICUNO_DRI: CardDefId = 1976;
const CYNTHIAS_FEEBAS_DRI: CardDefId = 1977;
const CYNTHIAS_MILOTIC_DRI: CardDefId = 1978;
const GOREBYSS_DRI: CardDefId = 1981;
const FLOATZEL_DRI: CardDefId = 1983;
const ABOMASNOW_DRI: CardDefId = 1985;
const WASH_ROTOM_DRI: CardDefId = 1986;
const BARRASKEWDA_DRI: CardDefId = 1988;
const CETITAN_EX_DRI: CardDefId = 1990;
const DONDOZO_EX_DRI: CardDefId = 1991;
const WELLSPRING_MASK_OGERPON_DRI: CardDefId = 1992;
const ELECTIVIRE_EX_DRI: CardDefId = 1994;
const TEAM_ROCKETS_ZAPDOS_DRI: CardDefId = 1995;
const TEAM_ROCKETS_MAREEP_DRI: CardDefId = 1997;
const MANECTRIC_DRI: CardDefId = 2001;
const ROTOM_DRI: CardDefId = 2002;
const ZERAORA_DRI: CardDefId = 2003;
const TEAM_ROCKETS_HYPNO_DRI: CardDefId = 2005;
const TEAM_ROCKETS_MEWTWO_EX_DRI: CardDefId = 2006;
const TEAM_ROCKETS_WOBBUFFET_DRI: CardDefId = 2007;
const STEVENS_BALTOY_DRI: CardDefId = 2008;
const STEVENS_CLAYDOL_DRI: CardDefId = 2009;
const TEAM_ROCKETS_CHINGLING_DRI: CardDefId = 2010;
const TEAM_ROCKETS_ORBEETLE_DRI: CardDefId = 2014;
const PRIMEAPE_DRI: CardDefId = 2016;
const ANNIHILAPE_DRI: CardDefId = 2017;
const TEAM_ROCKETS_PUPITAR_DRI: CardDefId = 2020;
const TEAM_ROCKETS_TYRANITAR_DRI: CardDefId = 2021;
const PROBOPASS_DRI: CardDefId = 2023;
const MEDICHAM_DRI: CardDefId = 2025;
const REGIROCK_EX_DRI: CardDefId = 2026;
const CYNTHIAS_GIBLE_DRI: CardDefId = 2027;
const CYNTHIAS_GABITE_DRI: CardDefId = 2028;
const CYNTHIAS_GARCHOMP_EX_DRI: CardDefId = 2029;
const HIPPOPOTAS_DRI: CardDefId = 2030;
const HIPPOWDON_DRI: CardDefId = 2031;
const ARVENS_TOEDSCRUEL_DRI: CardDefId = 2035;
const CORNERSTONE_MASK_OGERPON_DRI: CardDefId = 2036;
const TEAM_ROCKETS_ARBOK_DRI: CardDefId = 2038;
const TEAM_ROCKETS_NIDORINA_DRI: CardDefId = 2040;
const TEAM_ROCKETS_NIDOQUEEN_DRI: CardDefId = 2041;
const TEAM_ROCKETS_NIDORINO_DRI: CardDefId = 2043;
const TEAM_ROCKETS_NIDOKING_EX_DRI: CardDefId = 2044;
const TEAM_ROCKETS_GOLBAT_DRI: CardDefId = 2046;
const TEAM_ROCKETS_CROBAT_EX_DRI: CardDefId = 2047;
const TEAM_ROCKETS_MUK_DRI: CardDefId = 2049;
const TEAM_ROCKETS_WEEZING_DRI: CardDefId = 2051;
const TEAM_ROCKETS_MURKROW_DRI: CardDefId = 2052;
const TEAM_ROCKETS_SNEASEL_DRI: CardDefId = 2053;
const CYNTHIAS_SPIRITOMB_DRI: CardDefId = 2054;
const MARNIES_PURRLOIN_DRI: CardDefId = 2055;
const MARNIES_LIEPARD_DRI: CardDefId = 2056;
const MARNIES_SCRAGGY_DRI: CardDefId = 2057;
const MARNIES_GRIMMSNARL_EX_DRI: CardDefId = 2061;
const MARNIES_MORPEKO_DRI: CardDefId = 2062;
const ARVENS_MABOSSTIFF_EX_DRI: CardDefId = 2064;
const FORRETRESS_DRI: CardDefId = 2065;
const SKARMORY_DRI: CardDefId = 2066;
const STEVENS_SKARMORY_DRI: CardDefId = 2067;
const STEVENS_METAGROSS_EX_DRI: CardDefId = 2070;
const TEAM_ROCKETS_RATICATE_DRI: CardDefId = 2073;
const TEAM_ROCKETS_MEOWTH_DRI: CardDefId = 2074;
const TAUROS_DRI: CardDefId = 2077;
const TEAM_ROCKETS_PORYGON_DRI: CardDefId = 2078;
const TEAM_ROCKETS_PORYGON2_DRI: CardDefId = 2079;
const TEAM_ROCKETS_PORYGON_Z_DRI: CardDefId = 2080;
const ARVENS_SKWOVET_DRI: CardDefId = 2083;
const SQUAWKABILLY_DRI: CardDefId = 2085;
const SERPERIOR_EX_BLK: CardDefId = 2109;
const PETILIL_BLK: CardDefId = 2112;
const LILLIGANT_BLK: CardDefId = 2113;
const AMOONGUSS_BLK: CardDefId = 2117;
const VICTINI_BLK: CardDefId = 2118;
const LARVESTA_BLK: CardDefId = 2121;
const VOLCARONA_BLK: CardDefId = 2122;
const TYMPOLE_BLK: CardDefId = 2125;
const PALPITOAD_BLK: CardDefId = 2126;
const SEISMITOAD_BLK: CardDefId = 2127;
const TIRTOUGA_BLK: CardDefId = 2128;
const ALOMOMOLA_BLK: CardDefId = 2130;
const CUBCHOO_BLK: CardDefId = 2131;
const BEARTIC_BLK: CardDefId = 2132;
const CRYOGONAL_BLK: CardDefId = 2133;
const KYUREM_EX_BLK: CardDefId = 2134;
const EMOLGA_BLK: CardDefId = 2135;
const EELEKTRIK_BLK: CardDefId = 2137;
const THUNDURUS_BLK: CardDefId = 2139;
const ZEKROM_EX_BLK: CardDefId = 2140;
const MUNNA_BLK: CardDefId = 2141;
const MUSHARNA_BLK: CardDefId = 2142;
const DUOSION_BLK: CardDefId = 2144;
const REUNICLUS_BLK: CardDefId = 2145;
const ELGYEM_BLK: CardDefId = 2146;
const BEHEEYEM_BLK: CardDefId = 2147;
const MELOETTA_EX_BLK: CardDefId = 2150;
const EXCADRILL_EX_BLK: CardDefId = 2152;
const CONKELDURR_BLK: CardDefId = 2155;
const THROH_BLK: CardDefId = 2156;
const LANDORUS_BLK: CardDefId = 2159;
const WHIRLIPEDE_BLK: CardDefId = 2161;
const SCOLIPEDE_BLK: CardDefId = 2162;
const SANDILE_BLK: CardDefId = 2163;
const KROKOROK_BLK: CardDefId = 2164;
const KROOKODILE_BLK: CardDefId = 2165;
const BISHARP_BLK: CardDefId = 2171;
const COBALION_BLK: CardDefId = 2172;
const GENESECT_EX_BLK: CardDefId = 2173;
const AXEW_BLK: CardDefId = 2174;
const HAXORUS_BLK: CardDefId = 2176;
const TRANQUILL_BLK: CardDefId = 2178;
const UNFEZANT_BLK: CardDefId = 2179;
const AUDINO_BLK: CardDefId = 2180;
const SWADLOON_WHT: CardDefId = 2191;
const LEAVANNY_WHT: CardDefId = 2192;
const WHIMSICOTT_EX_WHT: CardDefId = 2194;
const SAWSBUCK_WHT: CardDefId = 2196;
const ACCELGOR_WHT: CardDefId = 2198;
const VIRIZION_WHT: CardDefId = 2199;
const EMBOAR_WHT: CardDefId = 2202;
const LITWICK_WHT: CardDefId = 2205;
const CHANDELURE_WHT: CardDefId = 2207;
const HEATMOR_WHT: CardDefId = 2208;
const RESHIRAM_EX_WHT: CardDefId = 2209;
const SAMUROTT_WHT: CardDefId = 2212;
const BASCULIN_WHT: CardDefId = 2213;
const DUCKLETT_WHT: CardDefId = 2214;
const VANILLUXE_WHT: CardDefId = 2218;
const KELDEO_EX_WHT: CardDefId = 2219;
const GALVANTULA_WHT: CardDefId = 2223;
const STUNFISK_WHT: CardDefId = 2224;
const SWOOBAT_WHT: CardDefId = 2226;
const SIGILYPH_WHT: CardDefId = 2227;
const COFAGRIGUS_WHT: CardDefId = 2229;
const GOTHITELLE_WHT: CardDefId = 2232;
const FRILLISH_WHT: CardDefId = 2233;
const JELLICENT_EX_WHT: CardDefId = 2234;
const BOLDORE_WHT: CardDefId = 2236;
const GIGALITH_WHT: CardDefId = 2237;
const SAWK_WHT: CardDefId = 2238;
const ARCHEN_WHT: CardDefId = 2239;
const ARCHEOPS_WHT: CardDefId = 2240;
const MIENSHAO_WHT: CardDefId = 2242;
const TERRAKION_WHT: CardDefId = 2243;
const PURRLOIN_WHT: CardDefId = 2244;
const LIEPARD_WHT: CardDefId = 2245;
const SCRAFTY_WHT: CardDefId = 2247;
const FERROTHORN_WHT: CardDefId = 2258;
const DURANT_WHT: CardDefId = 2259;
const DRUDDIGON_WHT: CardDefId = 2260;
const PATRAT_WHT: CardDefId = 2261;
const HERDIER_WHT: CardDefId = 2264;
const STOUTLAND_WHT: CardDefId = 2265;
const BOUFFALANT_EX_WHT: CardDefId = 2266;
const TORNADUS_WHT: CardDefId = 2267;
const MIMIKYU_EX_PRSV: CardDefId = 2278;
const ARCANINE_PRSV: CardDefId = 2281;
const DONDOZO_PRSV: CardDefId = 2282;
const AMPHAROS_EX_PRSV: CardDefId = 2284;
const CYCLIZAR_EX_PRSV: CardDefId = 2286;
const TINKATINK_PRSV: CardDefId = 2287;
const PAWMI_PRSV: CardDefId = 2289;
const PALDEAN_WOOPER_PRSV: CardDefId = 2290;
const HOUNDSTONE_PRSV: CardDefId = 2291;
const EEVEE_PRSV: CardDefId = 2292;
const GRENINJA_EX_PRSV: CardDefId = 2297;
const CETITAN_PRSV: CardDefId = 2298;
const PIKACHU_WITH_GREY_FELT_HAT_PRSV: CardDefId = 2299;
const MABOSSTIFF_EX_PRSV: CardDefId = 2300;
const BELLIBOLT_PRSV: CardDefId = 2302;
const CLEFFA_PRSV: CardDefId = 2303;
const CYCLIZAR_PRSV: CardDefId = 2304;
const GRAFAIAI_EX_PRSV: CardDefId = 2306;
const PIKACHU_PRSV: CardDefId = 2307;
const ODDISH_PRSV: CardDefId = 2308;
const ARMAROUGE_EX_PRSV: CardDefId = 2309;
const REVAVROOM_PRSV: CardDefId = 2319;
const PECHARUNT_PRSV: CardDefId = 2321;
const LATIAS_PRSV: CardDefId = 2322;
const TINKATON_PRSV: CardDefId = 2323;
const WOOPER_PRSV: CardDefId = 2325;
const QUAGSIRE_PRSV: CardDefId = 2326;
const PACHIRISU_PRSV: CardDefId = 2328;
const HOUNDSTONE_EX_PRSV: CardDefId = 2329;
const TEAL_MASK_OGERPON_EX_PRSV: CardDefId = 2330;
const FLAREON_PRSV: CardDefId = 2331;
const VAPOREON_PRSV: CardDefId = 2332;
const JOLTEON_PRSV: CardDefId = 2333;
const LEAFEON_PRSV: CardDefId = 2334;
const SYLVEON_PRSV: CardDefId = 2336;
const KYOGRE_EX_PRSV: CardDefId = 2340;
const XERNEAS_EX_PRSV: CardDefId = 2341;
const DIALGA_EX_PRSV: CardDefId = 2342;
const NS_DARMANITAN_PRSV: CardDefId = 2343;
const IONOS_KILOWATTREL_PRSV: CardDefId = 2344;
const SCRAFTY_PRSV: CardDefId = 2350;
const PIKACHU_PRSV_190: CardDefId = 2352;
const IONOS_BELLIBOLT_EX_PRSV: CardDefId = 2354;
const LILLIES_CLEFAIRY_EX_PRSV: CardDefId = 2355;
const KORAIDON_EX_PRSV: CardDefId = 2356;
const ZACIAN_EX_PRSV: CardDefId = 2357;
const ZARUDE_PRSV: CardDefId = 2358;
const ZEBSTRIKA_PRSV: CardDefId = 2359;
const KANGASKHAN_PRSV: CardDefId = 2360;
const MARNIES_MORPEKO_PRSV: CardDefId = 2361;
const VICTINI_PRSV: CardDefId = 2363;
const THUNDURUS_PRSV: CardDefId = 2364;
const TORNADUS_PRSV: CardDefId = 2365;
const GOTHITELLE_PRSV: CardDefId = 2366;
const REUNICLUS_PRSV: CardDefId = 2367;
const FERALIGATR_PRSV: CardDefId = 2368;

// Card ids from other shards referenced by these scripts (integer matching only).
const CHILL_TEASER_TOY: CardDefId = 1691;

// Script tables mirrored for tests / introspection.
#[cfg(test)]
const ATTACK_ARMS: [(CardDefId, usize); 386] = [
    (SMOOCHUM_SSP, 0),
    (LATIOS_SSP, 0),
    (UXIE_SSP, 0),
    (MESPRIT_SSP, 0),
    (MESPRIT_SSP, 1),
    (AZELF_SSP, 0),
    (COFAGRIGUS_SSP, 0),
    (SYLVEON_EX_SSP, 0),
    (SYLVEON_EX_SSP, 1),
    (ORICORIO_SSP, 0),
    (PALOSSAND_EX_SSP, 1),
    (TAPU_LELE_SSP, 1),
    (FLITTLE_SSP, 0),
    (ESPATHRA_SSP, 0),
    (FLUTTER_MANE_SSP, 0),
    (FLUTTER_MANE_SSP, 1),
    (GIMMIGHOUL_SSP, 0),
    (PRIMEAPE_SSP, 0),
    (ANNIHILAPE_SSP, 0),
    (ANNIHILAPE_SSP, 1),
    (PALDEAN_TAUROS_SSP, 1),
    (DONPHAN_SSP, 0),
    (DONPHAN_SSP, 1),
    (TRAPINCH_SSP, 0),
    (VIBRAVA_SSP, 0),
    (FLYGON_EX_SSP, 0),
    (FLYGON_EX_SSP, 1),
    (EXCADRILL_SSP, 1),
    (LANDORUS_SSP, 0),
    (LANDORUS_SSP, 1),
    (PASSIMIAN_SSP, 0),
    (GRAPPLOCT_SSP, 1),
    (GLIMMET_SSP, 0),
    (GLIMMORA_SSP, 0),
    (KORAIDON_SSP, 0),
    (HYDREIGON_EX_SSP, 1),
    (GRAFAIAI_SSP, 1),
    (ALOLAN_DUGTRIO_SSP, 0),
    (KLEFKI_SSP, 0),
    (ARCHALUDON_EX_SSP, 0),
    (GHOLDENGO_SSP, 0),
    (GHOLDENGO_SSP, 1),
    (IRON_CROWN_SSP, 0),
    (ALOLAN_EXEGGUTOR_EX_SSP, 0),
    (ALOLAN_EXEGGUTOR_EX_SSP, 1),
    (ALTARIA_SSP, 0),
    (ALTARIA_SSP, 1),
    (PALKIA_SSP, 0),
    (TURTONATOR_SSP, 0),
    (APPLIN_SSP, 0),
    (APPLETUN_SSP, 0),
    (ETERNATUS_SSP, 0),
    (ETERNATUS_SSP, 1),
    (TATSUGIRI_EX_SSP, 0),
    (SLAKOTH_SSP, 0),
    (ZANGOOSE_SSP, 0),
    (KECLEON_SSP, 0),
    (BOUFFALANT_SSP, 0),
    (HELIOLISK_SSP, 0),
    (CYCLIZAR_EX_SSP, 1),
    (FLAMIGO_EX_SSP, 0),
    (TERAPAGOS_SSP, 0),
    (LEAFEON_EX_PRE, 0),
    (LEAFEON_EX_PRE, 1),
    (FLAREON_EX_PRE, 0),
    (SLOWKING_PRE, 0),
    (VAPOREON_EX_PRE, 0),
    (GLACEON_EX_PRE, 1),
    (JOLTEON_EX_PRE, 0),
    (ESPEON_EX_PRE, 0),
    (ESPEON_EX_PRE, 1),
    (LUCARIO_EX_PRE, 1),
    (UMBREON_EX_PRE, 1),
    (HOUNDOOM_PRE, 0),
    (TYRANITAR_EX_PRE, 1),
    (LUGIA_EX_PRE, 0),
    (REGIGIGAS_PRE, 0),
    (SHAYMIN_PRE, 0),
    (HAWLUCHA_PRE, 0),
    (NOIVERN_EX_PRE, 0),
    (BUTTERFREE_JTG, 0),
    (PARAS_JTG, 0),
    (PARASECT_JTG, 1),
    (KARRABLAST_JTG, 0),
    (SHELMET_JTG, 0),
    (ACCELGOR_JTG, 0),
    (DURANT_JTG, 0),
    (FLORAGATO_JTG, 0),
    (MEOWSCARADA_JTG, 0),
    (NS_DARMANITAN_JTG, 0),
    (NS_DARMANITAN_JTG, 1),
    (VOLCANION_EX_JTG, 0),
    (ARTICUNO_JTG, 0),
    (OCTILLERY_JTG, 0),
    (WAILORD_JTG, 0),
    (REGICE_JTG, 1),
    (VELUZA_EX_JTG, 1),
    (IONOS_VOLTORB_JTG, 0),
    (IONOS_ELECTRODE_JTG, 0),
    (NS_JOLTIK_JTG, 0),
    (TOGEDEMARU_JTG, 0),
    (LILLIES_CLEFAIRY_EX_JTG, 0),
    (ALOLAN_MAROWAK_JTG, 0),
    (MR_MIME_JTG, 0),
    (METAGROSS_JTG, 1),
    (NS_SIGILYPH_JTG, 1),
    (ORICORIO_JTG, 0),
    (LILLIES_COMFEY_JTG, 0),
    (LILLIES_COMFEY_JTG, 1),
    (MIMIKYU_EX_JTG, 0),
    (GRIMMSNARL_JTG, 0),
    (SWINUB_JTG, 0),
    (MAMOSWINE_EX_JTG, 0),
    (LARVITAR_JTG, 0),
    (REGIROCK_JTG, 0),
    (ROCKRUFF_JTG, 0),
    (HOPS_SILICOBRA_JTG, 0),
    (HOPS_SANDACONDA_JTG, 1),
    (KLAWF_JTG, 0),
    (PALDEAN_CLODSIRE_EX_JTG, 0),
    (NS_PURRLOIN_JTG, 0),
    (BOMBIRDIER_JTG, 1),
    (SALAMENCE_EX_JTG, 0),
    (DRUDDIGON_JTG, 0),
    (DUDUNSPARCE_EX_JTG, 0),
    (DUDUNSPARCE_EX_JTG, 1),
    (KECLEON_JTG, 0),
    (TROPIUS_JTG, 0),
    (AUDINO_JTG, 0),
    (KOMALA_JTG, 0),
    (HOPS_ROOKIDEE_JTG, 0),
    (HOPS_CRAMORANT_JTG, 0),
    (OINKOLOGNE_JTG, 0),
    (ETHANS_PINSIR_DRI, 1),
    (YANMA_DRI, 0),
    (YANMEGA_EX_DRI, 0),
    (BRELOOM_DRI, 0),
    (MOW_ROTOM_DRI, 0),
    (MOW_ROTOM_DRI, 1),
    (CRUSTLE_DRI, 0),
    (LURANTIS_DRI, 1),
    (DIPPLIN_DRI, 0),
    (HYDRAPPLE_DRI, 0),
    (DOLLIV_DRI, 0),
    (ARBOLIVA_EX_DRI, 0),
    (ARBOLIVA_EX_DRI, 1),
    (RABSCA_EX_DRI, 0),
    (RABSCA_EX_DRI, 1),
    (TEAL_MASK_OGERPON_DRI, 0),
    (ARCANINE_DRI, 1),
    (TEAM_ROCKETS_MOLTRES_EX_DRI, 1),
    (TEAM_ROCKETS_HOUNDOOM_DRI, 0),
    (ETHANS_HO_OH_EX_DRI, 0),
    (BLAZIKEN_DRI, 1),
    (HEAT_ROTOM_DRI, 1),
    (HEARTHFLAME_MASK_OGERPON_DRI, 0),
    (MISTYS_STARMIE_DRI, 0),
    (MISTYS_GYARADOS_DRI, 0),
    (MISTYS_LAPRAS_DRI, 0),
    (TEAM_ROCKETS_ARTICUNO_DRI, 0),
    (CYNTHIAS_FEEBAS_DRI, 0),
    (CYNTHIAS_MILOTIC_DRI, 0),
    (GOREBYSS_DRI, 0),
    (FLOATZEL_DRI, 0),
    (ABOMASNOW_DRI, 1),
    (WASH_ROTOM_DRI, 0),
    (WASH_ROTOM_DRI, 1),
    (BARRASKEWDA_DRI, 1),
    (CETITAN_EX_DRI, 0),
    (DONDOZO_EX_DRI, 1),
    (WELLSPRING_MASK_OGERPON_DRI, 0),
    (ELECTIVIRE_EX_DRI, 0),
    (ELECTIVIRE_EX_DRI, 1),
    (TEAM_ROCKETS_ZAPDOS_DRI, 0),
    (TEAM_ROCKETS_ZAPDOS_DRI, 1),
    (TEAM_ROCKETS_MAREEP_DRI, 0),
    (MANECTRIC_DRI, 1),
    (ROTOM_DRI, 0),
    (ROTOM_DRI, 1),
    (ZERAORA_DRI, 1),
    (TEAM_ROCKETS_HYPNO_DRI, 1),
    (TEAM_ROCKETS_MEWTWO_EX_DRI, 0),
    (TEAM_ROCKETS_WOBBUFFET_DRI, 0),
    (STEVENS_BALTOY_DRI, 0),
    (STEVENS_CLAYDOL_DRI, 1),
    (TEAM_ROCKETS_CHINGLING_DRI, 0),
    (TEAM_ROCKETS_TYRANITAR_DRI, 0),
    (PROBOPASS_DRI, 1),
    (MEDICHAM_DRI, 0),
    (REGIROCK_EX_DRI, 0),
    (REGIROCK_EX_DRI, 1),
    (CYNTHIAS_GIBLE_DRI, 0),
    (CYNTHIAS_GARCHOMP_EX_DRI, 0),
    (CYNTHIAS_GARCHOMP_EX_DRI, 1),
    (HIPPOPOTAS_DRI, 0),
    (HIPPOWDON_DRI, 1),
    (ARVENS_TOEDSCRUEL_DRI, 0),
    (CORNERSTONE_MASK_OGERPON_DRI, 0),
    (TEAM_ROCKETS_ARBOK_DRI, 0),
    (TEAM_ROCKETS_NIDOQUEEN_DRI, 0),
    (TEAM_ROCKETS_NIDORINO_DRI, 1),
    (TEAM_ROCKETS_NIDOKING_EX_DRI, 0),
    (TEAM_ROCKETS_CROBAT_EX_DRI, 0),
    (TEAM_ROCKETS_MUK_DRI, 0),
    (TEAM_ROCKETS_MUK_DRI, 1),
    (TEAM_ROCKETS_WEEZING_DRI, 0),
    (TEAM_ROCKETS_MURKROW_DRI, 0),
    (TEAM_ROCKETS_MURKROW_DRI, 1),
    (TEAM_ROCKETS_SNEASEL_DRI, 1),
    (CYNTHIAS_SPIRITOMB_DRI, 0),
    (MARNIES_PURRLOIN_DRI, 0),
    (MARNIES_LIEPARD_DRI, 0),
    (MARNIES_SCRAGGY_DRI, 0),
    (MARNIES_MORPEKO_DRI, 0),
    (ARVENS_MABOSSTIFF_EX_DRI, 0),
    (FORRETRESS_DRI, 0),
    (SKARMORY_DRI, 0),
    (STEVENS_SKARMORY_DRI, 1),
    (TAUROS_DRI, 1),
    (TEAM_ROCKETS_PORYGON_DRI, 0),
    (ARVENS_SKWOVET_DRI, 0),
    (SQUAWKABILLY_DRI, 0),
    (SERPERIOR_EX_BLK, 0),
    (PETILIL_BLK, 0),
    (LILLIGANT_BLK, 0),
    (AMOONGUSS_BLK, 0),
    (VICTINI_BLK, 0),
    (LARVESTA_BLK, 0),
    (TIRTOUGA_BLK, 0),
    (CUBCHOO_BLK, 0),
    (BEARTIC_BLK, 1),
    (KYUREM_EX_BLK, 1),
    (EMOLGA_BLK, 0),
    (THUNDURUS_BLK, 0),
    (ZEKROM_EX_BLK, 1),
    (MUNNA_BLK, 0),
    (REUNICLUS_BLK, 1),
    (ELGYEM_BLK, 0),
    (BEHEEYEM_BLK, 1),
    (MELOETTA_EX_BLK, 0),
    (EXCADRILL_EX_BLK, 1),
    (CONKELDURR_BLK, 0),
    (THROH_BLK, 0),
    (LANDORUS_BLK, 0),
    (LANDORUS_BLK, 1),
    (WHIRLIPEDE_BLK, 0),
    (SCOLIPEDE_BLK, 0),
    (SANDILE_BLK, 0),
    (KROKOROK_BLK, 0),
    (KROOKODILE_BLK, 0),
    (KROOKODILE_BLK, 1),
    (BISHARP_BLK, 1),
    (COBALION_BLK, 0),
    (COBALION_BLK, 1),
    (AXEW_BLK, 0),
    (HAXORUS_BLK, 0),
    (HAXORUS_BLK, 1),
    (TRANQUILL_BLK, 0),
    (UNFEZANT_BLK, 1),
    (AUDINO_BLK, 0),
    (LEAVANNY_WHT, 0),
    (WHIMSICOTT_EX_WHT, 0),
    (WHIMSICOTT_EX_WHT, 1),
    (SAWSBUCK_WHT, 0),
    (ACCELGOR_WHT, 0),
    (VIRIZION_WHT, 0),
    (LITWICK_WHT, 0),
    (CHANDELURE_WHT, 0),
    (CHANDELURE_WHT, 1),
    (HEATMOR_WHT, 0),
    (RESHIRAM_EX_WHT, 1),
    (BASCULIN_WHT, 1),
    (DUCKLETT_WHT, 0),
    (VANILLUXE_WHT, 1),
    (KELDEO_EX_WHT, 0),
    (KELDEO_EX_WHT, 1),
    (GALVANTULA_WHT, 0),
    (STUNFISK_WHT, 0),
    (SWOOBAT_WHT, 0),
    (SIGILYPH_WHT, 1),
    (COFAGRIGUS_WHT, 0),
    (GOTHITELLE_WHT, 0),
    (FRILLISH_WHT, 0),
    (JELLICENT_EX_WHT, 0),
    (BOLDORE_WHT, 0),
    (GIGALITH_WHT, 0),
    (SAWK_WHT, 1),
    (ARCHEN_WHT, 0),
    (MIENSHAO_WHT, 1),
    (TERRAKION_WHT, 0),
    (PURRLOIN_WHT, 0),
    (LIEPARD_WHT, 0),
    (SCRAFTY_WHT, 0),
    (FERROTHORN_WHT, 0),
    (DURANT_WHT, 0),
    (DRUDDIGON_WHT, 0),
    (PATRAT_WHT, 0),
    (HERDIER_WHT, 0),
    (STOUTLAND_WHT, 0),
    (STOUTLAND_WHT, 1),
    (BOUFFALANT_EX_WHT, 0),
    (TORNADUS_WHT, 0),
    (TORNADUS_WHT, 1),
    (MIMIKYU_EX_PRSV, 0),
    (ARCANINE_PRSV, 0),
    (DONDOZO_PRSV, 1),
    (AMPHAROS_EX_PRSV, 1),
    (CYCLIZAR_EX_PRSV, 0),
    (TINKATINK_PRSV, 0),
    (PAWMI_PRSV, 0),
    (PALDEAN_WOOPER_PRSV, 0),
    (HOUNDSTONE_PRSV, 0),
    (EEVEE_PRSV, 0),
    (GRENINJA_EX_PRSV, 0),
    (GRENINJA_EX_PRSV, 1),
    (CETITAN_PRSV, 0),
    (PIKACHU_WITH_GREY_FELT_HAT_PRSV, 0),
    (MABOSSTIFF_EX_PRSV, 0),
    (MABOSSTIFF_EX_PRSV, 1),
    (BELLIBOLT_PRSV, 1),
    (CLEFFA_PRSV, 0),
    (CYCLIZAR_PRSV, 0),
    (GRAFAIAI_EX_PRSV, 1),
    (PIKACHU_PRSV, 0),
    (PIKACHU_PRSV_190, 0),
    (ODDISH_PRSV, 1),
    (ARMAROUGE_EX_PRSV, 0),
    (REVAVROOM_PRSV, 0),
    (REVAVROOM_PRSV, 1),
    (PECHARUNT_PRSV, 0),
    (TINKATON_PRSV, 0),
    (WOOPER_PRSV, 0),
    (QUAGSIRE_PRSV, 1),
    (PACHIRISU_PRSV, 0),
    (HOUNDSTONE_EX_PRSV, 0),
    (FLAREON_PRSV, 0),
    (FLAREON_PRSV, 1),
    (VAPOREON_PRSV, 1),
    (JOLTEON_PRSV, 0),
    (JOLTEON_PRSV, 1),
    (LEAFEON_PRSV, 0),
    (SYLVEON_PRSV, 0),
    (KYOGRE_EX_PRSV, 0),
    (XERNEAS_EX_PRSV, 1),
    (DIALGA_EX_PRSV, 1),
    (NS_DARMANITAN_PRSV, 0),
    (NS_DARMANITAN_PRSV, 1),
    (LILLIES_CLEFAIRY_EX_PRSV, 0),
    (KORAIDON_EX_PRSV, 1),
    (ZACIAN_EX_PRSV, 0),
    (ZARUDE_PRSV, 0),
    (ZEBSTRIKA_PRSV, 0),
    (KANGASKHAN_PRSV, 0),
    (MARNIES_MORPEKO_PRSV, 0),
    (VICTINI_PRSV, 0),
    (THUNDURUS_PRSV, 0),
    (TORNADUS_PRSV, 0),
    (TORNADUS_PRSV, 1),
    (GOTHITELLE_PRSV, 0),
    (REUNICLUS_PRSV, 1),
    (FERALIGATR_PRSV, 0),
    (DEDENNE_SSP, 0),
    (TATSUGIRI_EX_SSP, 1),
    (BRAVIARY_SSP, 0),
    (PRIMEAPE_DRI, 0),
    (CRYOGONAL_BLK, 0),
    (BANETTE_JTG, 0),
    (DWEBBLE_DRI, 0),
    (TEAM_ROCKETS_PUPITAR_DRI, 0),
    (ETHANS_MAGCARGO_DRI, 0),
    (TEAM_ROCKETS_ORBEETLE_DRI, 0),
    (TEAM_ROCKETS_RATICATE_DRI, 0),
    (TEAM_ROCKETS_MEOWTH_DRI, 0),
    (SCRAFTY_PRSV, 0),
    (GRAFAIAI_SSP, 0),
    (MAUSHOLD_SSP, 0),
    (TEAM_ROCKETS_PORYGON2_DRI, 0),
    (TEAM_ROCKETS_PORYGON_Z_DRI, 0),
    (TYMPOLE_BLK, 0),
    (PALPITOAD_BLK, 0),
    (SEISMITOAD_BLK, 0),
    (MUSHARNA_BLK, 0),
    (DUOSION_BLK, 0),
    (REUNICLUS_BLK, 0),
    (REUNICLUS_PRSV, 0),
    (TEAM_ROCKETS_NIDORINA_DRI, 0),
];

#[cfg(test)]
const ABILITY_CARDS: [CardDefId; 29] = [
    MEOWSTIC_SSP,
    MEOWSCARADA_JTG,
    BLAZIKEN_EX_JTG,
    VOLCANION_EX_JTG,
    IONOS_BELLIBOLT_EX_JTG,
    IONOS_BELLIBOLT_EX_PRSV,
    IONOS_KILOWATTREL_JTG,
    IONOS_KILOWATTREL_PRSV,
    ALCREMIE_EX_JTG,
    MAMOSWINE_EX_JTG,
    NS_ZOROARK_EX_JTG,
    TEAM_ROCKETS_SPIDOPS_DRI,
    RAPIDASH_DRI,
    ETHANS_HO_OH_EX_DRI,
    MISTYS_PSYDUCK_DRI,
    CYNTHIAS_GABITE_DRI,
    STEVENS_METAGROSS_EX_DRI,
    TEAM_ROCKETS_PORYGON_Z_DRI,
    VOLCARONA_BLK,
    ALOMOMOLA_BLK,
    EELEKTRIK_BLK,
    GENESECT_EX_BLK,
    SWADLOON_WHT,
    EMBOAR_WHT,
    SAMUROTT_WHT,
    GOTHITELLE_WHT,
    GOTHITELLE_PRSV,
    ARCHEOPS_WHT,
    TEAL_MASK_OGERPON_EX_PRSV,
];

#[cfg(test)]
const EVOLVE_CARDS: [CardDefId; 5] = [
    ARCHALUDON_EX_SSP,
    HOPS_DUBWOOL_JTG,
    MARNIES_GRIMMSNARL_EX_DRI,
    TEAM_ROCKETS_GOLBAT_DRI,
    TEAM_ROCKETS_CROBAT_EX_DRI,
];

#[cfg(test)]
const BENCH_CARDS: [CardDefId; 1] = [
    INDEEDEE_SSP,
];

// ---------------------------------------------------------------------------
// Card registration
// ---------------------------------------------------------------------------

/// `(CardDefId, extra flags)` for every Pokémon this shard implements.
// Gap-batch cards (issue #11): PAF / TEF / SCR.
const GENGAR_PAF: CardDefId = 984;
const SAWSBUCK_TEF: CardDefId = 1013;
const NOCTOWL_SCR: CardDefId = 1498;
const WHIMSICOTT_TEF: CardDefId = 1011;
const METAPOD_JTG: CardDefId = 1773;
const ROGGENROLA_WHT: CardDefId = 2235;
const FROSLAKE_TWM: CardDefId = 1209;
const MAGMORTAR_JTG: CardDefId = 1792;
const LYCANROC_JTG: CardDefId = 1856;
const ETHANS_QUILAVA_DRI: CardDefId = 1958;
const ARVENS_GREEDENT_DRI: CardDefId = 2084;
const SPIKY_ENERGY: CardDefId = 1926;
const ETHANS_ADVENTURE_NAME_ID: u16 = 2090;
const MILTANK_PAR: CardDefId = 917;
const ETHANS_TYPHLOSION_DRI: CardDefId = 1959;
const EEVEE_TWM: CardDefId = 1291;
const VIVILLON_SSP: CardDefId = 1532;
const PIDOVE_TEF: CardDefId = 1129;
const UNFEZANT_NAME_ID: u16 = 736;
const ELECTIVIRE_SCR: CardDefId = 1431;
const WALREIN_SSP: CardDefId = 1570;
const RILLABOOM_TWM: CardDefId = 1172;
const SLAKING_EX_PRE: CardDefId = 1672;
const THIEVUL_PAR: CardDefId = 890;
const LICKITUNG_TEF: CardDefId = 1120;
const MANDIBUZZ_WHT: CardDefId = 2253;
const LILLIES_RIBOMBEE_PRSV: CardDefId = 2345;
const MIRAIDON_SSP: CardDefId = 1594;
const RIBOMBEE_TEF: CardDefId = 1072;
const DRILBUR_TEF: CardDefId = 1081;
const GRAPPLOCT_PAF: CardDefId = 980;
const PINSIR_TWM: CardDefId = 1159;
const GLACEON_TWM: CardDefId = 1210;
const GLACEON_PRSV: CardDefId = 2335;
const TEAM_ROCKETS_GRIMER_DRI: CardDefId = 2048;
const FERALIGATR_TEF: CardDefId = 1037;
const WEEZING_JTG: CardDefId = 1863;
const MILTANK_PRE: CardDefId = 1754;
const DIALGA_SSP: CardDefId = 1660;
const DOTTLER_PRSV: CardDefId = 2013;
const GOTHORITA_WHT: CardDefId = 2231;
const CHINCHOU_PAF: CardDefId = 963;
const DIPPLIN_TWM: CardDefId = 1174;
const SEAKING_PRE: CardDefId = 1727;
const ORANGURU_SSP: CardDefId = 1681;
const ZAMAZENTA_DRI: CardDefId = 2071;
const ALCREMIE_SCR: CardDefId = 1448;
const INKAY_PAR: CardDefId = 1356;
const WATCHOG_TEF: CardDefId = 2262;
const EXEGGCUTE_SCR: CardDefId = 1526;
const CLEFABLE_TWM: CardDefId = 1235;
const ZOROARK_TWM: CardDefId = 2251;
const MIMIKYU_PRE: CardDefId = 2012;
const SUDOWOODO_DRI: CardDefId = 2018;
const SLOWKING_SSP: CardDefId = 1442;
const HYPNO_TWM: CardDefId = 1340;
const SABLEYE_PAF: CardDefId = 1103;
const PANGORO_DRI: CardDefId = 1870;
const ILLUMISE_TWM: CardDefId = 1166;
const PALAFIN_EX_TWM: CardDefId = 1217;
const PALAFIN_TWM: CardDefId = 1216;
const DELCATTY_TEF: CardDefId = 1127;
const ESPURR_SSP: CardDefId = 1609;
const PIDOVE_BLK: CardDefId = 2177;
const YANMA_PRSV: CardDefId = 2347;
const ROCKETS_BLIPBUG_DRI: CardDefId = 1941;
const EEVEE_SFA: CardDefId = 1373;
const ROCKETS_PERSIAN_EX_DRI: CardDefId = 2075;
const MIME_JR_TWM: CardDefId = 969;
const MR_MIME_TWM: CardDefId = 1059;
const ARVENS_SANDWICH_NAME_ID: u16 = 2086;

const SCRIPTS: [(CardDefId, CardFlags); 441] = [
    (SMOOCHUM_SSP, CardFlags::NONE),
    (LATIAS_EX_SSP, CardFlags::NONE),
    (LATIOS_SSP, CardFlags::NONE),
    (UXIE_SSP, CardFlags::NONE),
    (MESPRIT_SSP, CardFlags::NONE),
    (AZELF_SSP, CardFlags::NONE),
    (COFAGRIGUS_SSP, CardFlags::NONE),
    (MEOWSTIC_SSP, CardFlags::HAS_ACTIVE_ABILITY),
    (SYLVEON_EX_SSP, CardFlags::NONE),
    (DEDENNE_SSP, CardFlags::NONE),
    (ORICORIO_SSP, CardFlags::NONE),
    (PALOSSAND_EX_SSP, CardFlags::NONE),
    (TAPU_LELE_SSP, CardFlags::NONE),
    (INDEEDEE_SSP, CardFlags::HAS_ON_BENCH_ABILITY),
    (FLITTLE_SSP, CardFlags::NONE),
    (ESPATHRA_SSP, CardFlags::NONE),
    (FLUTTER_MANE_SSP, CardFlags::NONE),
    (GIMMIGHOUL_SSP, CardFlags::NONE),
    (PRIMEAPE_SSP, CardFlags::NONE),
    (ANNIHILAPE_SSP, CardFlags::NONE),
    (PALDEAN_TAUROS_SSP, CardFlags::NONE),
    (DONPHAN_SSP, CardFlags::NONE),
    (TRAPINCH_SSP, CardFlags::NONE),
    (VIBRAVA_SSP, CardFlags::NONE),
    (FLYGON_EX_SSP, CardFlags::NONE),
    (EXCADRILL_SSP, CardFlags::NONE),
    (LANDORUS_SSP, CardFlags::NONE),
    (PASSIMIAN_SSP, CardFlags::NONE),
    (GRAPPLOCT_SSP, CardFlags::NONE),
    (GLIMMET_SSP, CardFlags::NONE),
    (GLIMMORA_SSP, CardFlags::NONE),
    (KORAIDON_SSP, CardFlags::NONE),
    (HYDREIGON_EX_SSP, CardFlags::NONE),
    (GRAFAIAI_SSP, CardFlags::NONE),
    (ALOLAN_DUGTRIO_SSP, CardFlags::NONE),
    (KLEFKI_SSP, CardFlags::NONE),
    (ARCHALUDON_EX_SSP, CardFlags::HAS_ON_EVOLVE_ABILITY),
    (GHOLDENGO_SSP, CardFlags::NONE),
    (IRON_CROWN_SSP, CardFlags::NONE),
    (ALOLAN_EXEGGUTOR_EX_SSP, CardFlags::NONE),
    (ALTARIA_SSP, CardFlags::NONE),
    (PALKIA_SSP, CardFlags::NONE),
    (TURTONATOR_SSP, CardFlags::NONE),
    (APPLIN_SSP, CardFlags::NONE),
    (APPLETUN_SSP, CardFlags::NONE),
    (ETERNATUS_SSP, CardFlags::NONE),
    (TATSUGIRI_EX_SSP, CardFlags::NONE),
    (SLAKOTH_SSP, CardFlags::NONE),
    (ZANGOOSE_SSP, CardFlags::NONE),
    (KECLEON_SSP, CardFlags::NONE),
    (BOUFFALANT_SSP, CardFlags::NONE),
    (BRAVIARY_SSP, CardFlags::NONE),
    (HELIOLISK_SSP, CardFlags::NONE),
    (MAUSHOLD_SSP, CardFlags::NONE),
    (CYCLIZAR_EX_SSP, CardFlags::NONE),
    (FLAMIGO_EX_SSP, CardFlags::NONE),
    (TERAPAGOS_SSP, CardFlags::NONE),
    (LEAFEON_EX_PRE, CardFlags::NONE),
    (FLAREON_EX_PRE, CardFlags::NONE),
    (SLOWKING_PRE, CardFlags::NONE),
    (VAPOREON_EX_PRE, CardFlags::NONE),
    (GLACEON_EX_PRE, CardFlags::NONE),
    (JOLTEON_EX_PRE, CardFlags::NONE),
    (ESPEON_EX_PRE, CardFlags::NONE),
    (LUCARIO_EX_PRE, CardFlags::NONE),
    (UMBREON_EX_PRE, CardFlags::NONE),
    (HOUNDOOM_PRE, CardFlags::NONE),
    (TYRANITAR_EX_PRE, CardFlags::NONE),
    (LUGIA_EX_PRE, CardFlags::NONE),
    (REGIGIGAS_PRE, CardFlags::NONE),
    (SHAYMIN_PRE, CardFlags::NONE),
    (HAWLUCHA_PRE, CardFlags::NONE),
    (NOIVERN_EX_PRE, CardFlags::NONE),
    (BUTTERFREE_JTG, CardFlags::NONE),
    (PARAS_JTG, CardFlags::NONE),
    (PARASECT_JTG, CardFlags::NONE),
    (LILLIGANT_JTG, CardFlags::NONE),
    (KARRABLAST_JTG, CardFlags::NONE),
    (SHELMET_JTG, CardFlags::NONE),
    (ACCELGOR_JTG, CardFlags::NONE),
    (DURANT_JTG, CardFlags::NONE),
    (FLORAGATO_JTG, CardFlags::NONE),
    (MEOWSCARADA_JTG, CardFlags::HAS_ACTIVE_ABILITY),
    (BLAZIKEN_EX_JTG, CardFlags::HAS_ACTIVE_ABILITY),
    (NS_DARMANITAN_JTG, CardFlags::NONE),
    (VOLCANION_EX_JTG, CardFlags::HAS_ACTIVE_ABILITY),
    (ARTICUNO_JTG, CardFlags::NONE),
    (OCTILLERY_JTG, CardFlags::NONE),
    (LUDICOLO_JTG, CardFlags::NONE),
    (WAILORD_JTG, CardFlags::NONE),
    (REGICE_JTG, CardFlags::NONE),
    (VELUZA_EX_JTG, CardFlags::NONE),
    (IONOS_VOLTORB_JTG, CardFlags::NONE),
    (IONOS_ELECTRODE_JTG, CardFlags::NONE),
    (NS_JOLTIK_JTG, CardFlags::NONE),
    (TOGEDEMARU_JTG, CardFlags::NONE),
    (IONOS_BELLIBOLT_EX_JTG, CardFlags::HAS_ACTIVE_ABILITY),
    (IONOS_KILOWATTREL_JTG, CardFlags::HAS_ACTIVE_ABILITY),
    (LILLIES_CLEFAIRY_EX_JTG, CardFlags::NONE),
    (ALOLAN_MAROWAK_JTG, CardFlags::NONE),
    (MR_MIME_JTG, CardFlags::NONE),
    (BANETTE_JTG, CardFlags::NONE),
    (METAGROSS_JTG, CardFlags::NONE),
    (NS_SIGILYPH_JTG, CardFlags::NONE),
    (ORICORIO_JTG, CardFlags::NONE),
    (LILLIES_COMFEY_JTG, CardFlags::NONE),
    (MIMIKYU_EX_JTG, CardFlags::NONE),
    (GRIMMSNARL_JTG, CardFlags::NONE),
    (ALCREMIE_EX_JTG, CardFlags::HAS_ACTIVE_ABILITY),
    (SWINUB_JTG, CardFlags::NONE),
    (MAMOSWINE_EX_JTG, CardFlags::HAS_ACTIVE_ABILITY),
    (LARVITAR_JTG, CardFlags::NONE),
    (REGIROCK_JTG, CardFlags::NONE),
    (ROCKRUFF_JTG, CardFlags::NONE),
    (HOPS_SILICOBRA_JTG, CardFlags::NONE),
    (HOPS_SANDACONDA_JTG, CardFlags::NONE),
    (TOEDSCRUEL_JTG, CardFlags::NONE),
    (KLAWF_JTG, CardFlags::NONE),
    (PALDEAN_CLODSIRE_EX_JTG, CardFlags::NONE),
    (NS_PURRLOIN_JTG, CardFlags::NONE),
    (NS_ZOROARK_EX_JTG, CardFlags::HAS_ACTIVE_ABILITY),
    (BOMBIRDIER_JTG, CardFlags::NONE),
    (SALAMENCE_EX_JTG, CardFlags::NONE),
    (DRUDDIGON_JTG, CardFlags::NONE),
    (DUDUNSPARCE_EX_JTG, CardFlags::NONE),
    (KECLEON_JTG, CardFlags::NONE),
    (TROPIUS_JTG, CardFlags::NONE),
    (AUDINO_JTG, CardFlags::NONE),
    (KOMALA_JTG, CardFlags::NONE),
    (HOPS_ROOKIDEE_JTG, CardFlags::NONE),
    (HOPS_DUBWOOL_JTG, CardFlags::HAS_ON_EVOLVE_ABILITY),
    (HOPS_CRAMORANT_JTG, CardFlags::NONE),
    (OINKOLOGNE_JTG, CardFlags::NONE),
    (ETHANS_PINSIR_DRI, CardFlags::NONE),
    (YANMA_DRI, CardFlags::NONE),
    (YANMEGA_EX_DRI, CardFlags::NONE),
    (BRELOOM_DRI, CardFlags::NONE),
    (MOW_ROTOM_DRI, CardFlags::NONE),
    (DWEBBLE_DRI, CardFlags::NONE),
    (CRUSTLE_DRI, CardFlags::NONE),
    (LURANTIS_DRI, CardFlags::NONE),
    (DIPPLIN_DRI, CardFlags::NONE),
    (HYDRAPPLE_DRI, CardFlags::NONE),
    (TEAM_ROCKETS_SPIDOPS_DRI, CardFlags::HAS_ACTIVE_ABILITY),
    (DOLLIV_DRI, CardFlags::NONE),
    (ARBOLIVA_EX_DRI, CardFlags::NONE),
    (RABSCA_EX_DRI, CardFlags::NONE),
    (TEAL_MASK_OGERPON_DRI, CardFlags::NONE),
    (ARCANINE_DRI, CardFlags::NONE),
    (RAPIDASH_DRI, CardFlags::HAS_ACTIVE_ABILITY),
    (TEAM_ROCKETS_MOLTRES_EX_DRI, CardFlags::NONE),
    (ETHANS_MAGCARGO_DRI, CardFlags::NONE),
    (TEAM_ROCKETS_HOUNDOOM_DRI, CardFlags::NONE),
    (ETHANS_HO_OH_EX_DRI, CardFlags::HAS_ACTIVE_ABILITY),
    (BLAZIKEN_DRI, CardFlags::NONE),
    (HEAT_ROTOM_DRI, CardFlags::NONE),
    (HEARTHFLAME_MASK_OGERPON_DRI, CardFlags::NONE),
    (MISTYS_PSYDUCK_DRI, CardFlags::HAS_ACTIVE_ABILITY),
    (MISTYS_STARMIE_DRI, CardFlags::NONE),
    (MISTYS_GYARADOS_DRI, CardFlags::NONE),
    (MISTYS_LAPRAS_DRI, CardFlags::NONE),
    (TEAM_ROCKETS_ARTICUNO_DRI, CardFlags::NONE),
    (CYNTHIAS_FEEBAS_DRI, CardFlags::NONE),
    (CYNTHIAS_MILOTIC_DRI, CardFlags::NONE),
    (GOREBYSS_DRI, CardFlags::NONE),
    (FLOATZEL_DRI, CardFlags::NONE),
    (ABOMASNOW_DRI, CardFlags::NONE),
    (WASH_ROTOM_DRI, CardFlags::NONE),
    (BARRASKEWDA_DRI, CardFlags::NONE),
    (CETITAN_EX_DRI, CardFlags::NONE),
    (DONDOZO_EX_DRI, CardFlags::NONE),
    (WELLSPRING_MASK_OGERPON_DRI, CardFlags::NONE),
    (ELECTIVIRE_EX_DRI, CardFlags::NONE),
    (TEAM_ROCKETS_ZAPDOS_DRI, CardFlags::NONE),
    (TEAM_ROCKETS_MAREEP_DRI, CardFlags::NONE),
    (MANECTRIC_DRI, CardFlags::NONE),
    (ROTOM_DRI, CardFlags::NONE),
    (ZERAORA_DRI, CardFlags::NONE),
    (TEAM_ROCKETS_HYPNO_DRI, CardFlags::NONE),
    (TEAM_ROCKETS_MEWTWO_EX_DRI, CardFlags::NONE),
    (TEAM_ROCKETS_WOBBUFFET_DRI, CardFlags::NONE),
    (STEVENS_BALTOY_DRI, CardFlags::NONE),
    (STEVENS_CLAYDOL_DRI, CardFlags::NONE),
    (TEAM_ROCKETS_CHINGLING_DRI, CardFlags::NONE),
    (TEAM_ROCKETS_ORBEETLE_DRI, CardFlags::NONE),
    (PRIMEAPE_DRI, CardFlags::NONE),
    (ANNIHILAPE_DRI, CardFlags::NONE),
    (TEAM_ROCKETS_PUPITAR_DRI, CardFlags::NONE),
    (TEAM_ROCKETS_TYRANITAR_DRI, CardFlags::NONE),
    (PROBOPASS_DRI, CardFlags::NONE),
    (MEDICHAM_DRI, CardFlags::NONE),
    (REGIROCK_EX_DRI, CardFlags::NONE),
    (CYNTHIAS_GIBLE_DRI, CardFlags::NONE),
    (CYNTHIAS_GABITE_DRI, CardFlags::HAS_ACTIVE_ABILITY),
    (CYNTHIAS_GARCHOMP_EX_DRI, CardFlags::NONE),
    (HIPPOPOTAS_DRI, CardFlags::NONE),
    (HIPPOWDON_DRI, CardFlags::NONE),
    (ARVENS_TOEDSCRUEL_DRI, CardFlags::NONE),
    (CORNERSTONE_MASK_OGERPON_DRI, CardFlags::NONE),
    (TEAM_ROCKETS_ARBOK_DRI, CardFlags::NONE),
    (TEAM_ROCKETS_NIDORINA_DRI, CardFlags::NONE),
    (TEAM_ROCKETS_NIDOQUEEN_DRI, CardFlags::NONE),
    (TEAM_ROCKETS_NIDORINO_DRI, CardFlags::NONE),
    (TEAM_ROCKETS_NIDOKING_EX_DRI, CardFlags::NONE),
    (TEAM_ROCKETS_GOLBAT_DRI, CardFlags::HAS_ON_EVOLVE_ABILITY),
    (TEAM_ROCKETS_CROBAT_EX_DRI, CardFlags::HAS_ON_EVOLVE_ABILITY),
    (TEAM_ROCKETS_MUK_DRI, CardFlags::NONE),
    (TEAM_ROCKETS_WEEZING_DRI, CardFlags::NONE),
    (TEAM_ROCKETS_MURKROW_DRI, CardFlags::NONE),
    (TEAM_ROCKETS_SNEASEL_DRI, CardFlags::NONE),
    (CYNTHIAS_SPIRITOMB_DRI, CardFlags::NONE),
    (MARNIES_PURRLOIN_DRI, CardFlags::NONE),
    (MARNIES_LIEPARD_DRI, CardFlags::NONE),
    (MARNIES_SCRAGGY_DRI, CardFlags::NONE),
    (MARNIES_GRIMMSNARL_EX_DRI, CardFlags::HAS_ON_EVOLVE_ABILITY),
    (MARNIES_MORPEKO_DRI, CardFlags::NONE),
    (ARVENS_MABOSSTIFF_EX_DRI, CardFlags::NONE),
    (FORRETRESS_DRI, CardFlags::NONE),
    (SKARMORY_DRI, CardFlags::NONE),
    (STEVENS_SKARMORY_DRI, CardFlags::NONE),
    (STEVENS_METAGROSS_EX_DRI, CardFlags::HAS_ACTIVE_ABILITY),
    (TEAM_ROCKETS_RATICATE_DRI, CardFlags::NONE),
    (TEAM_ROCKETS_MEOWTH_DRI, CardFlags::NONE),
    (TAUROS_DRI, CardFlags::NONE),
    (TEAM_ROCKETS_PORYGON_DRI, CardFlags::NONE),
    (TEAM_ROCKETS_PORYGON2_DRI, CardFlags::NONE),
    (TEAM_ROCKETS_PORYGON_Z_DRI, CardFlags::HAS_ACTIVE_ABILITY),
    (ARVENS_SKWOVET_DRI, CardFlags::NONE),
    (SQUAWKABILLY_DRI, CardFlags::NONE),
    (SERPERIOR_EX_BLK, CardFlags::NONE),
    (PETILIL_BLK, CardFlags::NONE),
    (LILLIGANT_BLK, CardFlags::NONE),
    (AMOONGUSS_BLK, CardFlags::NONE),
    (VICTINI_BLK, CardFlags::NONE),
    (LARVESTA_BLK, CardFlags::NONE),
    (VOLCARONA_BLK, CardFlags::HAS_ACTIVE_ABILITY),
    (TYMPOLE_BLK, CardFlags::NONE),
    (PALPITOAD_BLK, CardFlags::NONE),
    (SEISMITOAD_BLK, CardFlags::NONE),
    (TIRTOUGA_BLK, CardFlags::NONE),
    (ALOMOMOLA_BLK, CardFlags::HAS_ACTIVE_ABILITY),
    (CUBCHOO_BLK, CardFlags::NONE),
    (BEARTIC_BLK, CardFlags::NONE),
    (CRYOGONAL_BLK, CardFlags::NONE),
    (KYUREM_EX_BLK, CardFlags::NONE),
    (EMOLGA_BLK, CardFlags::NONE),
    (EELEKTRIK_BLK, CardFlags::HAS_ACTIVE_ABILITY),
    (THUNDURUS_BLK, CardFlags::NONE),
    (ZEKROM_EX_BLK, CardFlags::NONE),
    (MUNNA_BLK, CardFlags::NONE),
    (MUSHARNA_BLK, CardFlags::NONE),
    (DUOSION_BLK, CardFlags::NONE),
    (REUNICLUS_BLK, CardFlags::NONE),
    (ELGYEM_BLK, CardFlags::NONE),
    (BEHEEYEM_BLK, CardFlags::NONE),
    (MELOETTA_EX_BLK, CardFlags::NONE),
    (EXCADRILL_EX_BLK, CardFlags::NONE),
    (CONKELDURR_BLK, CardFlags::NONE),
    (THROH_BLK, CardFlags::NONE),
    (LANDORUS_BLK, CardFlags::NONE),
    (WHIRLIPEDE_BLK, CardFlags::NONE),
    (SCOLIPEDE_BLK, CardFlags::NONE),
    (SANDILE_BLK, CardFlags::NONE),
    (KROKOROK_BLK, CardFlags::NONE),
    (KROOKODILE_BLK, CardFlags::NONE),
    (BISHARP_BLK, CardFlags::NONE),
    (COBALION_BLK, CardFlags::NONE),
    (GENESECT_EX_BLK, CardFlags::HAS_ACTIVE_ABILITY),
    (AXEW_BLK, CardFlags::NONE),
    (HAXORUS_BLK, CardFlags::NONE),
    (TRANQUILL_BLK, CardFlags::NONE),
    (UNFEZANT_BLK, CardFlags::NONE),
    (AUDINO_BLK, CardFlags::NONE),
    (SWADLOON_WHT, CardFlags::HAS_ACTIVE_ABILITY),
    (LEAVANNY_WHT, CardFlags::NONE),
    (WHIMSICOTT_EX_WHT, CardFlags::NONE),
    (SAWSBUCK_WHT, CardFlags::NONE),
    (ACCELGOR_WHT, CardFlags::NONE),
    (VIRIZION_WHT, CardFlags::NONE),
    (EMBOAR_WHT, CardFlags::HAS_ACTIVE_ABILITY),
    (LITWICK_WHT, CardFlags::NONE),
    (CHANDELURE_WHT, CardFlags::NONE),
    (HEATMOR_WHT, CardFlags::NONE),
    (RESHIRAM_EX_WHT, CardFlags::NONE),
    (SAMUROTT_WHT, CardFlags::HAS_ACTIVE_ABILITY),
    (BASCULIN_WHT, CardFlags::NONE),
    (DUCKLETT_WHT, CardFlags::NONE),
    (VANILLUXE_WHT, CardFlags::NONE),
    (KELDEO_EX_WHT, CardFlags::NONE),
    (GALVANTULA_WHT, CardFlags::NONE),
    (STUNFISK_WHT, CardFlags::NONE),
    (SWOOBAT_WHT, CardFlags::NONE),
    (SIGILYPH_WHT, CardFlags::NONE),
    (COFAGRIGUS_WHT, CardFlags::NONE),
    (GOTHITELLE_WHT, CardFlags::HAS_ACTIVE_ABILITY),
    (FRILLISH_WHT, CardFlags::NONE),
    (JELLICENT_EX_WHT, CardFlags::NONE),
    (BOLDORE_WHT, CardFlags::NONE),
    (GIGALITH_WHT, CardFlags::NONE),
    (SAWK_WHT, CardFlags::NONE),
    (ARCHEN_WHT, CardFlags::NONE),
    (ARCHEOPS_WHT, CardFlags::HAS_ACTIVE_ABILITY),
    (MIENSHAO_WHT, CardFlags::NONE),
    (TERRAKION_WHT, CardFlags::NONE),
    (PURRLOIN_WHT, CardFlags::NONE),
    (LIEPARD_WHT, CardFlags::NONE),
    (SCRAFTY_WHT, CardFlags::NONE),
    (FERROTHORN_WHT, CardFlags::NONE),
    (DURANT_WHT, CardFlags::NONE),
    (DRUDDIGON_WHT, CardFlags::NONE),
    (PATRAT_WHT, CardFlags::NONE),
    (HERDIER_WHT, CardFlags::NONE),
    (STOUTLAND_WHT, CardFlags::NONE),
    (BOUFFALANT_EX_WHT, CardFlags::NONE),
    (TORNADUS_WHT, CardFlags::NONE),
    (MIMIKYU_EX_PRSV, CardFlags::NONE),
    (ARCANINE_PRSV, CardFlags::NONE),
    (DONDOZO_PRSV, CardFlags::NONE),
    (AMPHAROS_EX_PRSV, CardFlags::NONE),
    (CYCLIZAR_EX_PRSV, CardFlags::NONE),
    (TINKATINK_PRSV, CardFlags::NONE),
    (PAWMI_PRSV, CardFlags::NONE),
    (PALDEAN_WOOPER_PRSV, CardFlags::NONE),
    (HOUNDSTONE_PRSV, CardFlags::NONE),
    (EEVEE_PRSV, CardFlags::NONE),
    (GRENINJA_EX_PRSV, CardFlags::NONE),
    (CETITAN_PRSV, CardFlags::NONE),
    (PIKACHU_WITH_GREY_FELT_HAT_PRSV, CardFlags::NONE),
    (MABOSSTIFF_EX_PRSV, CardFlags::NONE),
    (BELLIBOLT_PRSV, CardFlags::NONE),
    (CLEFFA_PRSV, CardFlags::NONE),
    (CYCLIZAR_PRSV, CardFlags::NONE),
    (GRAFAIAI_EX_PRSV, CardFlags::NONE),
    (PIKACHU_PRSV, CardFlags::NONE),
    (ODDISH_PRSV, CardFlags::NONE),
    (ARMAROUGE_EX_PRSV, CardFlags::NONE),
    (REVAVROOM_PRSV, CardFlags::NONE),
    (PECHARUNT_PRSV, CardFlags::NONE),
    (LATIAS_PRSV, CardFlags::NONE),
    (TINKATON_PRSV, CardFlags::NONE),
    (WOOPER_PRSV, CardFlags::NONE),
    (QUAGSIRE_PRSV, CardFlags::NONE),
    (PACHIRISU_PRSV, CardFlags::NONE),
    (HOUNDSTONE_EX_PRSV, CardFlags::NONE),
    (TEAL_MASK_OGERPON_EX_PRSV, CardFlags::HAS_ACTIVE_ABILITY),
    (FLAREON_PRSV, CardFlags::NONE),
    (VAPOREON_PRSV, CardFlags::NONE),
    (JOLTEON_PRSV, CardFlags::NONE),
    (LEAFEON_PRSV, CardFlags::NONE),
    (SYLVEON_PRSV, CardFlags::NONE),
    (KYOGRE_EX_PRSV, CardFlags::NONE),
    (XERNEAS_EX_PRSV, CardFlags::NONE),
    (DIALGA_EX_PRSV, CardFlags::NONE),
    (NS_DARMANITAN_PRSV, CardFlags::NONE),
    (IONOS_KILOWATTREL_PRSV, CardFlags::HAS_ACTIVE_ABILITY),
    (SCRAFTY_PRSV, CardFlags::NONE),
    (PIKACHU_PRSV_190, CardFlags::NONE),
    (IONOS_BELLIBOLT_EX_PRSV, CardFlags::HAS_ACTIVE_ABILITY),
    (LILLIES_CLEFAIRY_EX_PRSV, CardFlags::NONE),
    (KORAIDON_EX_PRSV, CardFlags::NONE),
    (ZACIAN_EX_PRSV, CardFlags::NONE),
    (ZARUDE_PRSV, CardFlags::NONE),
    (ZEBSTRIKA_PRSV, CardFlags::NONE),
    (KANGASKHAN_PRSV, CardFlags::NONE),
    (MARNIES_MORPEKO_PRSV, CardFlags::NONE),
    (VICTINI_PRSV, CardFlags::NONE),
    (THUNDURUS_PRSV, CardFlags::NONE),
    (TORNADUS_PRSV, CardFlags::NONE),
    (GOTHITELLE_PRSV, CardFlags::HAS_ACTIVE_ABILITY),
    (REUNICLUS_PRSV, CardFlags::NONE),
    (FERALIGATR_PRSV, CardFlags::NONE),
    // Cynthia's Roserade: passive outgoing-damage aura resolved by
    // `query_outgoing_damage_bonus` (no active Ability action).
    (1934, CardFlags::HAS_ABILITY),
    (GENGAR_PAF, CardFlags::HAS_ACTIVE_ABILITY),
    (SAWSBUCK_TEF, CardFlags::HAS_ACTIVE_ABILITY),
    (NOCTOWL_SCR, CardFlags::HAS_ON_EVOLVE_ABILITY),
    (WHIMSICOTT_TEF, CardFlags::HAS_ON_EVOLVE_ABILITY),
    (METAPOD_JTG, CardFlags::NONE),
    (ROGGENROLA_WHT, CardFlags::NONE),
    (FROSLAKE_TWM, CardFlags::NONE),
    (MAGMORTAR_JTG, CardFlags::NONE),
    (LYCANROC_JTG, CardFlags::HAS_ON_EVOLVE_ABILITY),
    (ETHANS_QUILAVA_DRI, CardFlags::HAS_ACTIVE_ABILITY),
    (ARVENS_GREEDENT_DRI, CardFlags::HAS_ON_EVOLVE_ABILITY),
    (MILTANK_PAR, CardFlags::NONE),
    (ETHANS_TYPHLOSION_DRI, CardFlags::NONE),
    (1888, CardFlags::NONE),
    (2346, CardFlags::NONE),
    (EEVEE_TWM, CardFlags::NONE),
    (VIVILLON_SSP, CardFlags::NONE),
    (PIDOVE_TEF, CardFlags::HAS_ACTIVE_ABILITY),
    (ELECTIVIRE_SCR, CardFlags::NONE),
    (WALREIN_SSP, CardFlags::NONE),
    (RILLABOOM_TWM, CardFlags::NONE),
    (SLAKING_EX_PRE, CardFlags::NONE),
    (THIEVUL_PAR, CardFlags::HAS_ON_EVOLVE_ABILITY),
    (LICKITUNG_TEF, CardFlags::NONE),
    (MANDIBUZZ_WHT, CardFlags::HAS_ACTIVE_ABILITY),
    (LILLIES_RIBOMBEE_PRSV, CardFlags::HAS_ON_EVOLVE_ABILITY),
    (MIRAIDON_SSP, CardFlags::NONE),
    (RIBOMBEE_TEF, CardFlags::NONE),
    (DRILBUR_TEF, CardFlags::HAS_ON_BENCH_ABILITY),
    (GRAPPLOCT_PAF, CardFlags::NONE),
    (PINSIR_TWM, CardFlags::NONE),
    (GLACEON_TWM, CardFlags::NONE),
    (GLACEON_PRSV, CardFlags::NONE),
    (TEAM_ROCKETS_GRIMER_DRI, CardFlags::NONE),
    (FERALIGATR_TEF, CardFlags::HAS_ACTIVE_ABILITY),
    (WEEZING_JTG, CardFlags::NONE),
    (MILTANK_PRE, CardFlags::NONE),
    (DIALGA_SSP, CardFlags::NONE),
    (DOTTLER_PRSV, CardFlags::NONE),
    (GOTHORITA_WHT, CardFlags::NONE),
    (CHINCHOU_PAF, CardFlags::NONE),
    (DIPPLIN_TWM, CardFlags::NONE),
    (SEAKING_PRE, CardFlags::NONE),
    (ORANGURU_SSP, CardFlags::NONE),
    (ZAMAZENTA_DRI, CardFlags::NONE),
    (ALCREMIE_SCR, CardFlags::NONE),
    (INKAY_PAR, CardFlags::NONE),
    (WATCHOG_TEF, CardFlags::NONE),
    (EXEGGCUTE_SCR, CardFlags::NONE),
    (CLEFABLE_TWM, CardFlags::NONE),
    (ZOROARK_TWM, CardFlags::NONE),
    (MIMIKYU_PRE, CardFlags::NONE),
    (SUDOWOODO_DRI, CardFlags::NONE),
    (SLOWKING_SSP, CardFlags::NONE),
    (HYPNO_TWM, CardFlags::NONE),
    (SABLEYE_PAF, CardFlags::NONE),
    (PANGORO_DRI, CardFlags::NONE),
    (ILLUMISE_TWM, CardFlags::NONE),
    (PALAFIN_EX_TWM, CardFlags::NONE),
    (PALAFIN_TWM, CardFlags::NONE),
    (DELCATTY_TEF, CardFlags::HAS_ACTIVE_ABILITY),
    (ESPURR_SSP, CardFlags::NONE),
    (PIDOVE_BLK, CardFlags::NONE),
    (YANMA_PRSV, CardFlags::NONE),
    (ROCKETS_BLIPBUG_DRI, CardFlags::NONE),
    (EEVEE_SFA, CardFlags::NONE),
    (ROCKETS_PERSIAN_EX_DRI, CardFlags::NONE),
    (MIME_JR_TWM, CardFlags::NONE),
    (MR_MIME_TWM, CardFlags::NONE),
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

#[inline]
fn n_energy_typed(state: &GameState, p: PlayerId, slot: SlotRef, et: EnergyType) -> u16 {
    get_slot(state, p, slot)
        .energies
        .as_slice()
        .iter()
        .filter(|&&e| card_def(state.cards[e as usize].def_id).energy_type == et)
        .count() as u16
}

#[inline]
fn n_basic_energy(state: &GameState, p: PlayerId, slot: SlotRef) -> u16 {
    get_slot(state, p, slot)
        .energies
        .as_slice()
        .iter()
        .filter(|&&e| {
            card_def(state.cards[e as usize].def_id)
                .flags
                .contains(CardFlags::IS_BASIC_ENERGY)
        })
        .count() as u16
}

#[inline]
fn n_basic_energy_typed(state: &GameState, p: PlayerId, slot: SlotRef, et: EnergyType) -> u16 {
    get_slot(state, p, slot)
        .energies
        .as_slice()
        .iter()
        .filter(|&&e| {
            let d = card_def(state.cards[e as usize].def_id);
            d.flags.contains(CardFlags::IS_BASIC_ENERGY) && d.energy_type == et
        })
        .count() as u16
}

#[inline]
fn n_special_energy(state: &GameState, p: PlayerId, slot: SlotRef) -> u16 {
    get_slot(state, p, slot)
        .energies
        .as_slice()
        .iter()
        .filter(|&&e| {
            !card_def(state.cards[e as usize].def_id)
                .flags
                .contains(CardFlags::IS_BASIC_ENERGY)
        })
        .count() as u16
}

#[inline]
fn opp_energy_total(state: &GameState, of: PlayerId) -> u16 {
    let mut n = n_energy(state, of, SlotRef::Active);
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        n += n_energy(state, of, SlotRef::Bench(b));
        b += 1;
    }
    n
}

#[inline]
fn bench_has_type(state: &GameState, p: PlayerId, et: EnergyType) -> bool {
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        let s = get_slot(state, p, SlotRef::Bench(b));
        if let Some(top) = s.top_card() {
            if card_def(state.cards[top as usize].def_id).energy_type == et {
                return true;
            }
        }
        b += 1;
    }
    false
}

#[inline]
fn bench_has_damage(state: &GameState, p: PlayerId) -> bool {
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        if get_slot(state, p, SlotRef::Bench(b)).damage > 0 {
            return true;
        }
        b += 1;
    }
    false
}

#[inline]
#[allow(dead_code)]
fn bench_damage_total(state: &GameState, p: PlayerId) -> u16 {
    let mut n = 0u16;
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        n += get_slot(state, p, SlotRef::Bench(b)).damage;
        b += 1;
    }
    n
}

#[inline]
fn in_play_by_def(state: &GameState, p: PlayerId, id: CardDefId) -> bool {
    let mut s = 0usize;
    while s < MAX_SLOTS {
        let slot = get_slot(state, p, SlotRef::from_index(s).unwrap());
        if let Some(top) = slot.top_card() {
            if state.cards[top as usize].def_id == id {
                return true;
            }
        }
        s += 1;
    }
    false
}

#[inline]
fn bench_by_name(state: &GameState, p: PlayerId, name_id: u16) -> bool {
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        if let Some(top) = get_slot(state, p, SlotRef::Bench(b)).top_card() {
            if card_def(state.cards[top as usize].def_id).name_id == name_id {
                return true;
            }
        }
        b += 1;
    }
    false
}

#[inline]
fn in_play_count_type(state: &GameState, p: PlayerId, et: EnergyType) -> u16 {
    let mut n = 0u16;
    let mut s = 0usize;
    while s < MAX_SLOTS {
        let slot = get_slot(state, p, SlotRef::from_index(s).unwrap());
        if let Some(top) = slot.top_card() {
            if card_def(state.cards[top as usize].def_id).energy_type == et {
                n += 1;
            }
        }
        s += 1;
    }
    n
}

#[inline]
fn bench_basic_n(state: &GameState, p: PlayerId) -> u16 {
    let mut n = 0u16;
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        if let Some(top) = get_slot(state, p, SlotRef::Bench(b)).top_card() {
            if card_def(state.cards[top as usize].def_id).stage == Stage::Basic {
                n += 1;
            }
        }
        b += 1;
    }
    n
}

#[inline]
fn in_play_evolution_n(state: &GameState, p: PlayerId) -> u16 {
    let mut n = 0u16;
    let mut s = 0usize;
    while s < MAX_SLOTS {
        let slot = get_slot(state, p, SlotRef::from_index(s).unwrap());
        if let Some(top) = slot.top_card() {
            if card_def(state.cards[top as usize].def_id).stage != Stage::Basic {
                n += 1;
            }
        }
        s += 1;
    }
    n
}

#[inline]
fn opp_bench_ex_n(state: &GameState, opp: PlayerId) -> u16 {
    let mut n = 0u16;
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        if let Some(top) = get_slot(state, opp, SlotRef::Bench(b)).top_card() {
            if card_def(state.cards[top as usize].def_id)
                .flags
                .contains(CardFlags::IS_EX)
            {
                n += 1;
            }
        }
        b += 1;
    }
    n
}

#[inline]
fn discard_n_basic_energy(state: &GameState, p: PlayerId) -> u16 {
    state.players[p as usize]
        .discard
        .as_slice()
        .iter()
        .filter(|&&c| {
            card_def(state.cards[c as usize].def_id)
                .flags
                .contains(CardFlags::IS_BASIC_ENERGY)
        })
        .count() as u16
}

#[inline]
fn discard_n_basic_energy_typed(state: &GameState, p: PlayerId, et: EnergyType) -> u16 {
    state.players[p as usize]
        .discard
        .as_slice()
        .iter()
        .filter(|&&c| matches_card_filter(state.cards[c as usize].def_id, CardFilter::BasicEnergyOfType(et)))
        .count() as u16
}

#[inline]
fn discard_n_items(state: &GameState, p: PlayerId) -> u16 {
    state.players[p as usize]
        .discard
        .as_slice()
        .iter()
        .filter(|&&c| matches_card_filter(state.cards[c as usize].def_id, CardFilter::Item))
        .count() as u16
}

#[inline]
fn tools_in_play(state: &GameState, p: PlayerId) -> u16 {
    let mut n = 0u16;
    let mut s = 0usize;
    while s < MAX_SLOTS {
        n += get_slot(state, p, SlotRef::from_index(s).unwrap()).tools.len() as u16;
        s += 1;
    }
    n
}

#[inline]
fn slot_has_tool(state: &GameState, p: PlayerId, slot: SlotRef) -> bool {
    !get_slot(state, p, slot).tools.is_empty()
}

#[inline]
fn hand_basic_energy_n(state: &GameState, p: PlayerId) -> u16 {
    state.players[p as usize]
        .hand
        .as_slice()
        .iter()
        .filter(|&&c| matches_card_filter(state.cards[c as usize].def_id, CardFilter::BasicEnergy))
        .count() as u16
}

#[inline]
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

#[inline]
fn retreated_or_switched_in(state: &GameState, p: PlayerId) -> bool {
    state.players[p as usize].retreated_turn == state.turn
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

/// Deal PutDamage to one of the opponent's Benched Pokémon (Tera bench shield applies).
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

/// Put `n` damage counters on one bench slot (PutCounters: ignores attack-damage shields).
fn counters_bench_slot(state: &mut GameState, attacker: PlayerId, b: u8, n: u16) {
    let opp = opponent(attacker);
    let s = get_slot_mut(state, opp, SlotRef::Bench(b));
    if !s.is_empty() {
        s.damage = s.damage.saturating_add(n.saturating_mul(10));
    }
}

fn counters_bench_all(state: &mut GameState, attacker: PlayerId, n: u16) {
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        counters_bench_slot(state, attacker, b, n);
        b += 1;
    }
}

fn counters_all_opp(state: &mut GameState, attacker: PlayerId, n: u16) {
    add_damage(state, opponent(attacker), SlotRef::Active, n.saturating_mul(10));
    counters_bench_all(state, attacker, n);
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

fn heal_own_bench(state: &mut GameState, p: PlayerId, amt: u16) {
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        let sref = SlotRef::Bench(b);
        if !get_slot(state, p, sref).is_empty() {
            heal_slot(state, p, sref, amt);
        }
        b += 1;
    }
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
fn clear_conditions(state: &mut GameState, p: PlayerId) {
    state.players[p as usize].active.conditions.clear();
}

#[inline]
fn push_modifier(state: &mut GameState, owner: PlayerId, slot: SlotRef, m: TimedModifier) {
    get_slot_mut(state, owner, slot).modifiers.push(m);
}

/// Prevent all damage from and effects of attacks done to this Pokémon during the
/// opponent's next turn.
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

#[inline]
fn reduce_incoming(state: &mut GameState, p: PlayerId, amt: u16, source: CardDefId) {
    let opp = opponent(p);
    push_modifier(
        state,
        p,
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

/// "During your opponent's next turn, attacks used by the Defending Pokémon do N less damage."
#[inline]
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

#[inline]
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

#[inline]
fn cannot_retreat_self(state: &mut GameState, p: PlayerId, source: CardDefId) {
    push_modifier(
        state,
        p,
        SlotRef::Active,
        TimedModifier {
            kind: ModifierKind::CannotRetreat,
            expiry: Expiry::UntilLeaveActiveOrEvolve {
                player: p,
                turns_remaining: 1,
            },
            source_card: source,
        },
    );
}

#[inline]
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

// ---------------------------------------------------------------------------
// Energy / card movement
// ---------------------------------------------------------------------------

/// Discard up to `n` attached Energy cards from a slot; returns how many were discarded.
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

/// Discard up to `n` attached Basic Energy cards from a slot.
/// Discard 1 Energy attached to the opponent's Active Pokémon.
fn discard_opp_energy(state: &mut GameState, chooser: PlayerId) -> bool {
    let opp = opponent(chooser);
    if let Some(e) = get_slot_mut(state, opp, SlotRef::Active).energies.pop() {
        state.players[opp as usize].discard.push(e);
        return true;
    }
    false
}

/// Discard up to `n` Energy attached to the opponent's Active Pokémon.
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

/// Discard 1 Special Energy attached to the opponent's Active Pokémon.
fn discard_opp_special_energy(state: &mut GameState, chooser: PlayerId) -> bool {
    let opp = opponent(chooser);
    let mut idx = None;
    for (i, &e) in get_slot(state, opp, SlotRef::Active)
        .energies
        .as_slice()
        .iter()
        .enumerate()
    {
        if !card_def(state.cards[e as usize].def_id)
            .flags
            .contains(CardFlags::IS_BASIC_ENERGY)
        {
            idx = Some(i);
            break;
        }
    }
    let Some(i) = idx else { return false };
    let e = get_slot_mut(state, opp, SlotRef::Active)
        .energies
        .remove_at(i)
        .unwrap();
    state.players[opp as usize].discard.push(e);
    true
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

/// Move 1 Energy from this player's Active to the first occupied Bench slot.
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

/// Attach up to `n` Basic Energy cards from hand (optionally of one type) to `slot`.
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

/// Attach up to `n` Basic Energy cards from the discard pile (optionally typed) to `slot`.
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

/// Discard up to `n` Basic Energy cards from hand; returns how many were discarded.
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

/// Discard up to `n` cards from hand (any cards).
fn discard_hand_n(state: &mut GameState, p: PlayerId, n: u8) -> u8 {
    let mut k = 0u8;
    while k < n {
        let Some(c) = state.players[p as usize].hand.pop() else {
            break;
        };
        state.players[p as usize].discard.push(c);
        k += 1;
    }
    k
}

/// Discard the top `n` cards of a player's deck.
fn mill(state: &mut GameState, owner: PlayerId, n: u8) {
    let mut k = 0u8;
    while k < n {
        let Some(c) = state.players[owner as usize].deck.pop() else {
            break;
        };
        state.players[owner as usize].discard.push(c);
        k += 1;
    }
}

/// Mill `n` cards and return how many were Energy cards.
fn mill_count_energy(state: &mut GameState, owner: PlayerId, n: u8) -> u16 {
    let mut k = 0u8;
    let mut e = 0u16;
    while k < n {
        let Some(c) = state.players[owner as usize].deck.pop() else {
            break;
        };
        if card_def(state.cards[c as usize].def_id).kind == ct_core::types::CardKind::Energy {
            e += 1;
        }
        state.players[owner as usize].discard.push(c);
        k += 1;
    }
    e
}

/// Mill `n` cards and return how many matched `filter`.
#[allow(dead_code)]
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

/// Mill the top card of the opponent's deck (Stomp Off style).
/// Discard a random card from the opponent's hand.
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

/// Shuffle a random card from the opponent's hand into their deck.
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

/// Discard the bottom card of the player's own deck.
fn discard_bottom(state: &mut GameState, p: PlayerId) -> bool {
    let Some(c) = state.players[p as usize].deck.remove_at(0) else {
        return false;
    };
    state.players[p as usize].discard.push(c);
    true
}

/// Take `n` Prize cards (auto-pick order).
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

/// Discard the Stadium in play (goes to its owner's discard pile).
fn discard_stadium(state: &mut GameState) -> bool {
    if let Some((owner, inst)) = state.stadium.take() {
        state.players[owner as usize].discard.push(inst);
        return true;
    }
    false
}

/// Discard all Pokémon Tools attached to the opponent's Active Pokémon.
fn discard_tools_opp_active(state: &mut GameState, attacker: PlayerId) -> bool {
    let opp = opponent(attacker);
    let mut any = false;
    while let Some(t) = get_slot_mut(state, opp, SlotRef::Active).tools.pop() {
        state.players[opp as usize].discard.push(t);
        any = true;
    }
    any
}

/// Put this Pokémon (and everything attached) back into its owner's hand.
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

/// Shuffle this Pokémon (and everything attached) into its owner's deck.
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

/// `true` if the player's deck contains at least one card matching `filter`.
fn deck_has_filter(state: &GameState, player: PlayerId, filter: CardFilter) -> bool {
    state.players[player as usize]
        .deck
        .as_slice()
        .iter()
        .any(|&c| matches_card_filter(state.cards[c as usize].def_id, filter))
}

/// `true` if the player has any Tera Pokémon in play.
fn has_tera_in_play(state: &GameState, player: PlayerId) -> bool {
    (0..MAX_SLOTS).any(|i| {
        SlotRef::from_index(i)
            .map(|sref| {
                get_slot(state, player, sref)
                    .top_card()
                    .map(|c| {
                        card_def(state.cards[c as usize].def_id)
                            .flags
                            .contains(CardFlags::IS_TERA)
                    })
                    .unwrap_or(false)
            })
            .unwrap_or(false)
    })
}

/// Swap one of the player's Bench slots with their Active Pokémon.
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

/// Put 1 of the player's Benched Pokémon (and everything attached) into their hand.
fn return_bench_to_hand(state: &mut GameState, p: PlayerId) -> bool {
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        if !get_slot(state, p, SlotRef::Bench(b)).is_empty() {
            return_self_to_hand(state, p, SlotRef::Bench(b));
            return true;
        }
        b += 1;
    }
    false
}

/// Devolve the first evolved opponent Pokémon by returning its top card to the owner's hand.
fn devolve_one(state: &mut GameState, opp: PlayerId) -> bool {
    let mut s = 0usize;
    while s < MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        if get_slot(state, opp, sref).pokemon_stack.len() >= 2 {
            let card = get_slot_mut(state, opp, sref).pokemon_stack.pop().unwrap();
            let ok = state.players[opp as usize].hand.push(card);
            if !ok {
                state.players[opp as usize].discard.push(card);
            }
            get_slot_mut(state, opp, sref).clear_on_leave_active_or_evolve();
            return true;
        }
        s += 1;
    }
    false
}

/// Put a Basic Pokémon with 70 HP or less from the discard pile onto the Bench.
fn bench_basic_from_discard(state: &mut GameState, p: PlayerId, max_hp: u16) -> bool {
    if state.players[p as usize].first_empty_bench().is_none() {
        return false;
    }
    let mut idx = None;
    for (i, &c) in state.players[p as usize].discard.as_slice().iter().enumerate() {
        if matches_card_filter(
            state.cards[c as usize].def_id,
            CardFilter::BasicPokemonMaxHp(max_hp),
        ) {
            idx = Some(i);
            break;
        }
    }
    let Some(i) = idx else { return false };
    let card = state.players[p as usize].discard.remove_at(i).unwrap();
    let Some(b) = state.players[p as usize].first_empty_bench() else {
        state.players[p as usize].discard.push(card);
        return false;
    };
    let slot = &mut state.players[p as usize].bench[b];
    slot.pokemon_stack.push(card);
    slot.played_turn = state.turn;
    true
}

/// Move all damage counters from the most damaged own Benched Pokémon onto the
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

/// Count damage counters on every opponent Pokémon (active + bench).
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

/// Shuffle `n` of the opponent's Benched Pokémon (with all attached cards) into their deck.
fn shuffle_opp_bench_to_deck(state: &mut GameState, attacker: PlayerId, n: u8) -> u8 {
    let opp = opponent(attacker);
    let mut k = 0u8;
    let mut b = 0u8;
    while b < MAX_BENCH as u8 && k < n {
        if !get_slot(state, opp, SlotRef::Bench(b)).is_empty() {
            let mut s = *get_slot(state, opp, SlotRef::Bench(b));
            get_slot_mut(state, opp, SlotRef::Bench(b)).reset_empty();
            while let Some(c) = s.tools.pop() {
                state.players[opp as usize].deck.push(c);
            }
            while let Some(c) = s.energies.pop() {
                state.players[opp as usize].deck.push(c);
            }
            while let Some(c) = s.pokemon_stack.pop() {
                state.players[opp as usize].deck.push(c);
            }
            k += 1;
        }
        b += 1;
    }
    if k > 0 {
        state
            .rng
            .shuffle(state.players[opp as usize].deck.as_mut_slice());
    }
    k
}

/// Deal `dmg` to every Pokémon ex the opponent has in play (no Weakness / Resistance).
fn damage_ex_all(state: &mut GameState, attacker: PlayerId, dmg: u16) {
    let opp = opponent(attacker);
    if opp_active_is_ex(state, attacker) {
        add_damage(state, opp, SlotRef::Active, dmg);
    }
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        let sref = SlotRef::Bench(b);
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
        b += 1;
    }
}

/// Devolve every evolved Pokémon of `opp`, shuffling the top stage into their deck.
fn devolve_all_opp(state: &mut GameState, opp: PlayerId) -> u8 {
    let mut k = 0u8;
    let mut s = 0usize;
    while s < MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        while get_slot(state, opp, sref).pokemon_stack.len() >= 2 {
            let card = get_slot_mut(state, opp, sref).pokemon_stack.pop().unwrap();
            state.players[opp as usize].deck.push(card);
            k += 1;
        }
        if k > 0 {
            get_slot_mut(state, opp, sref).clear_on_leave_active_or_evolve();
        }
        s += 1;
    }
    if k > 0 {
        state
            .rng
            .shuffle(state.players[opp as usize].deck.as_mut_slice());
    }
    k
}

/// Discard up to `n` Basic Energy from the player's Benched Pokémon; returns the count.
fn discard_basic_energy_from_bench(state: &mut GameState, p: PlayerId, n: u8) -> u8 {
    let mut k = 0u8;
    let mut b = 0u8;
    while b < MAX_BENCH as u8 && k < n {
        while k < n {
            let slot = SlotRef::Bench(b);
            let mut idx = None;
            for (i, &e) in get_slot(state, p, slot).energies.as_slice().iter().enumerate() {
                if card_def(state.cards[e as usize].def_id)
                    .flags
                    .contains(CardFlags::IS_BASIC_ENERGY)
                {
                    idx = Some(i);
                    break;
                }
            }
            let Some(i) = idx else { break };
            let e = get_slot_mut(state, p, slot).energies.remove_at(i).unwrap();
            state.players[p as usize].discard.push(e);
            k += 1;
        }
        b += 1;
    }
    k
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

/// Put damage counters on each opponent Benched Pokémon until its remaining HP is `leave_hp`.
fn damage_bench_to_remaining(state: &mut GameState, attacker: PlayerId, leave_hp: u16) {
    let opp = opponent(attacker);
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        let sref = SlotRef::Bench(b);
        if !get_slot(state, opp, sref).is_empty() {
            let hp = core_max_hp(state, opp, sref);
            if hp > leave_hp {
                let want = hp - leave_hp;
                if get_slot(state, opp, sref).damage < want {
                    add_damage(state, opp, sref, want - get_slot(state, opp, sref).damage);
                }
            }
        }
        b += 1;
    }
}

/// Knock Out the first opponent Pokémon (Active first, then Bench) with exactly `counters`
/// damage counters on it.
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

/// Knock Out the first opponent Benched Pokémon with `damage` > 0 (used with a filter flag).
fn ko_bench_matching(state: &mut GameState, attacker: PlayerId, basic_only: bool) -> bool {
    let opp = opponent(attacker);
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        let sref = SlotRef::Bench(b);
        if let Some(top) = get_slot(state, opp, sref).top_card() {
            let d = card_def(state.cards[top as usize].def_id);
            if !basic_only || d.stage == Stage::Basic {
                ko_slot(state, opp, sref);
                return true;
            }
        }
        b += 1;
    }
    false
}

/// Attach up to `n` Basic Energy cards from the deck directly to `slot` (then shuffle).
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

/// Deal PutDamage to the first occupied Pokémon on the opponent's Bench.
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

/// Move 1 Energy from the opponent's Active Pokémon to the first occupied slot of their Bench.
fn move_opp_energy_to_bench(state: &mut GameState, chooser: PlayerId) -> bool {
    let opp = opponent(chooser);
    let Some(e) = get_slot_mut(state, opp, SlotRef::Active).energies.pop() else {
        return false;
    };
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        if !get_slot(state, opp, SlotRef::Bench(b)).is_empty() {
            get_slot_mut(state, opp, SlotRef::Bench(b)).energies.push(e);
            return true;
        }
        b += 1;
    }
    get_slot_mut(state, opp, SlotRef::Active).energies.push(e);
    false
}

/// Draw `n` cards from the bottom of the deck.
fn draw_bottom(state: &mut GameState, p: PlayerId, n: u8) {
    let mut k = 0u8;
    while k < n {
        let Some(c) = state.players[p as usize].deck.remove_at(0) else {
            break;
        };
        let ok = state.players[p as usize].hand.push(c);
        if !ok {
            state.players[p as usize].discard.push(c);
        }
        k += 1;
    }
}

/// Number of Stage 2 Pokémon on the player's Bench.
fn bench_stage2_n(state: &GameState, p: PlayerId) -> u16 {
    let mut n = 0u16;
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        if let Some(top) = get_slot(state, p, SlotRef::Bench(b)).top_card() {
            if card_def(state.cards[top as usize].def_id).stage == Stage::Stage2 {
                n += 1;
            }
        }
        b += 1;
    }
    n
}

/// Deal `dmg` to the first occupied own Bench slot.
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

/// Deal `dmg` to every own Benched Pokémon.
fn damage_own_bench_all(state: &mut GameState, p: PlayerId, dmg: u16) {
    damage_all_own_bench(state, p, dmg);
}

/// Deal `20 * counters` to the opponent Bench slot holding the most damage counters.
fn damage_bench_by_its_counters(state: &mut GameState, attacker: PlayerId, per_counter: u16) {
    let opp = opponent(attacker);
    let mut best = 0u8;
    let mut best_dmg = 0u16;
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        let d = get_slot(state, opp, SlotRef::Bench(b)).damage;
        if d > best_dmg {
            best_dmg = d;
            best = b;
        }
        b += 1;
    }
    if best_dmg > 0 {
        damage_bench_slot(state, attacker, best, per_counter * (best_dmg / 10));
    }
}

/// Deal `dmg` to each Benched Pokémon (both players) that already has damage counters.
fn damage_damaged_bench_both(state: &mut GameState, attacker: PlayerId, dmg: u16) {
    for owner in 0..2u8 {
        let mut b = 0u8;
        while b < MAX_BENCH as u8 {
            let sref = SlotRef::Bench(b);
            let slot = get_slot(state, owner, sref);
            if !slot.is_empty() && slot.damage > 0 {
                // damage on own bench is direct; opponent bench respects attack-damage shields
                if owner == attacker {
                    add_damage(state, owner, sref, dmg);
                } else {
                    damage_bench_slot(state, attacker, b, dmg);
                }
            }
            b += 1;
        }
    }
}

/// Count all Special Conditions currently affecting the opponent's Active Pokémon.
fn opp_active_condition_n(state: &GameState, attacker: PlayerId) -> u16 {
    state.players[opponent(attacker) as usize]
        .active
        .conditions
        .0
        .count_ones() as u16
}

/// Count Pokémon in play (both sides) whose functional name id is in `ids`.
fn in_play_count_any_name(state: &GameState, ids: &[u16]) -> u16 {
    let mut n = 0u16;
    let mut s = 0usize;
    while s < MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        for owner in 0..2u8 {
            if let Some(top) = get_slot(state, owner, sref).top_card() {
                let name = card_def(state.cards[top as usize].def_id).name_id;
                if ids.contains(&name) {
                    n += 1;
                }
            }
        }
        s += 1;
    }
    n
}

/// Sum of Energy attached to all of a player's Pokémon in play.
/// Sum of Energy of one type attached to all of a player's Pokémon in play.
fn own_energy_total_typed(state: &GameState, p: PlayerId, et: EnergyType) -> u16 {
    let mut n = n_energy_typed(state, p, SlotRef::Active, et);
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        n += n_energy_typed(state, p, SlotRef::Bench(b), et);
        b += 1;
    }
    n
}

/// Discard 1 Special Energy attached to this player's Active Pokémon.
fn discard_self_special_energy(state: &mut GameState, p: PlayerId) -> bool {
    let mut idx = None;
    for (i, &e) in get_slot(state, p, SlotRef::Active)
        .energies
        .as_slice()
        .iter()
        .enumerate()
    {
        if !card_def(state.cards[e as usize].def_id)
            .flags
            .contains(CardFlags::IS_BASIC_ENERGY)
        {
            idx = Some(i);
            break;
        }
    }
    let Some(i) = idx else { return false };
    let e = get_slot_mut(state, p, SlotRef::Active)
        .energies
        .remove_at(i)
        .unwrap();
    state.players[p as usize].discard.push(e);
    true
}

/// Number of Trainer cards in a player's hand.
fn hand_trainer_n(state: &GameState, p: PlayerId) -> u16 {
    state.players[p as usize]
        .hand
        .as_slice()
        .iter()
        .filter(|&&c| card_def(state.cards[c as usize].def_id).kind == CardKind::Trainer)
        .count() as u16
}

/// Discard 1 Energy of a specific type attached to the opponent's Active Pokémon.
fn discard_opp_energy_typed(state: &mut GameState, chooser: PlayerId, et: EnergyType) -> bool {
    let opp = opponent(chooser);
    let mut idx = None;
    for (i, &e) in get_slot(state, opp, SlotRef::Active)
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
    let e = get_slot_mut(state, opp, SlotRef::Active)
        .energies
        .remove_at(i)
        .unwrap();
    state.players[opp as usize].discard.push(e);
    true
}

/// Heal `amt` from each of the player's Basic Pokémon in play.
fn heal_basic_own(state: &mut GameState, p: PlayerId, amt: u16) {
    let mut s = 0usize;
    while s < MAX_SLOTS {
        let sref = SlotRef::from_index(s).unwrap();
        if let Some(top) = get_slot(state, p, sref).top_card() {
            if card_def(state.cards[top as usize].def_id).stage == Stage::Basic {
                heal_slot(state, p, sref, amt);
            }
        }
        s += 1;
    }
}

/// Index of the first occupied own Bench slot.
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

/// Total damage counters on the player's Benched Pokémon of one type.
fn bench_damage_typed(state: &GameState, p: PlayerId, et: EnergyType) -> u16 {
    let mut n = 0u16;
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        let sref = SlotRef::Bench(b);
        if let Some(top) = get_slot(state, p, sref).top_card() {
            if card_def(state.cards[top as usize].def_id).energy_type == et {
                n += get_slot(state, p, sref).damage / 10;
            }
        }
        b += 1;
    }
    n
}

/// Discard all Energy of one type attached to a slot.
fn discard_typed_energy_n(state: &mut GameState, owner: PlayerId, slot: SlotRef, et: EnergyType, max: u8) -> u8 {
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

/// Does the Pokémon in `slot` have a Resistance of `et`?
fn slot_resists(state: &GameState, owner: PlayerId, slot: SlotRef, et: EnergyType) -> bool {
    match get_slot(state, owner, slot).top_card() {
        Some(top) => match card_def(state.cards[top as usize].def_id).resistance {
            Some((r, _)) => r == et,
            None => false,
        },
        None => false,
    }
}

/// Discard a random card from the opponent's hand into their discard pile (`n` times).
/// Does any of the player's Benched Pokémon have damage counters?
fn own_bench_has_damage(state: &GameState, p: PlayerId) -> bool {
    bench_has_damage(state, p)
}

#[inline]
fn opponent_has_bench(state: &GameState, p: PlayerId) -> bool {
    bench_n(state, opponent(p)) > 0
}

/// Put the first Trainer card found in the discard pile into hand.
fn recover_first_trainer_to_hand(state: &mut GameState, p: PlayerId) -> bool {
    let mut idx = None;
    for (i, &c) in state.players[p as usize].discard.as_slice().iter().enumerate() {
        if card_def(state.cards[c as usize].def_id).kind == CardKind::Trainer {
            idx = Some(i);
            break;
        }
    }
    let Some(i) = idx else { return false };
    let c = state.players[p as usize].discard.remove_at(i).unwrap();
    let ok = state.players[p as usize].hand.push(c);
    if !ok {
        state.players[p as usize].discard.push(c);
    }
    true
}

/// Put up to `max_bench` Pokémon from the top `look` cards of the deck onto the Bench.
fn bench_pokemon_from_top_deck(state: &mut GameState, p: PlayerId, look: u8, max_bench: u8) -> u8 {
    let mut placed = 0u8;
    let mut scanned = 0u8;
    let mut i = state.players[p as usize].deck.len();
    while i > 0 && scanned < look && placed < max_bench {
        i -= 1;
        scanned += 1;
        let c = state.players[p as usize].deck.get(i).unwrap();
        if card_def(state.cards[c as usize].def_id).kind == CardKind::Pokemon {
            let Some(b) = state.players[p as usize].first_empty_bench() else {
                break;
            };
            let _ = state.players[p as usize].deck.remove_at(i);
            let slot = &mut state.players[p as usize].bench[b];
            slot.pokemon_stack.push(c);
            slot.played_turn = state.turn;
            placed += 1;
        }
    }
    if placed > 0 {
        state
            .rng
            .shuffle(state.players[p as usize].deck.as_mut_slice());
    }
    placed
}

/// Switch the opponent's Active Pokémon with their first Benched Pokémon (deterministic choice).
fn switch_opp_active_direct(state: &mut GameState, attacker: PlayerId) -> bool {
    let opp = opponent(attacker);
    let Some(b) = first_bench_idx(state, opp) else {
        return false;
    };
    let pl = &mut state.players[opp as usize];
    let mut old = pl.active;
    old.clear_on_leave_active_or_evolve();
    let new = pl.bench[b as usize];
    pl.active = new;
    pl.bench[b as usize] = old;
    state.pending.push(PendingStep::RunCheckState);
    true
}

/// Evolve a slot using a card found in the deck (Ascension-style).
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

/// Count cards in a player's discard pile whose functional name id is in `names`.
fn count_discard_by_names(state: &GameState, p: PlayerId, names: &[u16]) -> u16 {
    state.players[p as usize]
        .discard
        .as_slice()
        .iter()
        .filter(|&&c| names.contains(&card_def(state.cards[c as usize].def_id).name_id))
        .count() as u16
}

/// Count in-play Pokémon of a player whose functional card id is in `ids`.
fn in_play_count_defs(state: &GameState, p: PlayerId, ids: &[CardDefId]) -> u16 {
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

/// Put up to `n` Pokémon from the deck whose functional name id is in `names` onto the Bench.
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

/// Put up to `n` cards from the deck whose functional name id is in `names` into hand.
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

/// Evolve every occupied Bench slot using a matching card from the deck (best effort).
fn evolve_bench_from_deck(state: &mut GameState, p: PlayerId) -> u8 {
    let mut n = 0u8;
    let mut b = 0u8;
    while b < MAX_BENCH as u8 {
        if !get_slot(state, p, SlotRef::Bench(b)).is_empty() && evolve_from_deck(state, p, SlotRef::Bench(b)) {
            n += 1;
        }
        b += 1;
    }
    n
}

/// Evolve up to `n` of the player's in-play Pokémon of one type using the deck (best effort).
fn evolve_typed_from_deck(state: &mut GameState, p: PlayerId, et: EnergyType, n: u8) -> u8 {
    let mut done = 0u8;
    let mut s = 0usize;
    while s < MAX_SLOTS && done < n {
        let sref = SlotRef::from_index(s).unwrap();
        if let Some(top) = get_slot(state, p, sref).top_card() {
            if card_def(state.cards[top as usize].def_id).energy_type == et
                && evolve_from_deck(state, p, sref)
            {
                done += 1;
            }
        }
        s += 1;
    }
    done
}
pub fn can_use_ability(
    state: &GameState,
    player: PlayerId,
    slot: SlotRef,
    def_id: CardDefId,
) -> bool {
    match def_id {
        DELCATTY_TEF => get_slot(state, player, slot).ability_used_turn != state.turn,
        FERALIGATR_TEF => {
            get_slot(state, player, slot).ability_used_turn != state.turn
                && core_max_hp(state, player, slot)
                    .saturating_sub(get_slot(state, player, slot).damage)
                    > 50
        }
        MANDIBUZZ_WHT => {
            let opp = opponent(player);
            get_slot(state, player, slot).ability_used_turn != state.turn
                && state.players[opp as usize].first_empty_bench().is_some()
                && state.players[opp as usize]
                    .hand
                    .as_slice()
                    .iter()
                    .any(|&c| {
                        matches_card_filter(
                            state.cards[c as usize].def_id,
                            CardFilter::BasicPokemonMaxHp(70),
                        )
                    })
        }
        PIDOVE_TEF => {
            get_slot(state, player, slot).ability_used_turn != state.turn
                && slot == SlotRef::Active
                && core_max_hp(state, player, SlotRef::Active)
                    .saturating_sub(get_slot(state, player, SlotRef::Active).damage)
                    <= 30
                && deck_has_filter(state, player, CardFilter::NameId(UNFEZANT_NAME_ID))
        }
        ETHANS_QUILAVA_DRI => {
            get_slot(state, player, slot).ability_used_turn != state.turn
                && deck_has_filter(state, player, CardFilter::NameId(ETHANS_ADVENTURE_NAME_ID))
        }
        GENGAR_PAF => {
            slot == SlotRef::Active
                && get_slot(state, player, slot).ability_used_turn != state.turn
                && state.players[player as usize].bench_count() > 0
        }
        SAWSBUCK_TEF => {
            get_slot(state, player, slot).ability_used_turn != state.turn
                && deck_has_filter(state, player, CardFilter::Stadium)
        }
        MEOWSTIC_SSP => {
            opponent_has_bench(state, player)
                && state.players[player as usize]
                    .hand
                    .as_slice()
                    .iter()
                    .any(|&c| state.cards[c as usize].def_id == CHILL_TEASER_TOY)
        }
        MEOWSCARADA_JTG => {
            matches!(slot, SlotRef::Bench(_))
                && get_slot(state, player, slot).ability_used_turn != state.turn
        }
        BLAZIKEN_EX_JTG => {
            get_slot(state, player, slot).ability_used_turn != state.turn
                && discard_n_basic_energy(state, player) > 0
        }
        VOLCANION_EX_JTG => {
            matches!(slot, SlotRef::Active)
                && get_slot(state, player, slot).ability_used_turn != state.turn
                && !state.players[opponent(player) as usize].active.is_empty()
                && !state.players[opponent(player) as usize]
                    .active
                    .conditions
                    .has(SC::BURNED)
        }
        IONOS_BELLIBOLT_EX_JTG | IONOS_BELLIBOLT_EX_PRSV => {
            hand_basic_energy_n_typed(state, player, EnergyType::Lightning) > 0
        }
        IONOS_KILOWATTREL_JTG | IONOS_KILOWATTREL_PRSV => {
            get_slot(state, player, slot).ability_used_turn != state.turn
                && n_basic_energy_typed(state, player, slot, EnergyType::Lightning) > 0
        }
        ALCREMIE_EX_JTG => {
            get_slot(state, player, slot).ability_used_turn != state.turn
                && (0..MAX_SLOTS).any(|s| {
                    get_slot(state, player, SlotRef::from_index(s).unwrap()).damage > 0
                })
        }
        MAMOSWINE_EX_JTG => {
            get_slot(state, player, slot).ability_used_turn != state.turn
                && !state.players[player as usize].deck.is_empty()
        }
        NS_ZOROARK_EX_JTG => {
            get_slot(state, player, slot).ability_used_turn != state.turn
                && !state.players[player as usize].hand.is_empty()
        }
        TEAM_ROCKETS_SPIDOPS_DRI => {
            get_slot(state, player, slot).ability_used_turn != state.turn
                && discard_n_basic_energy(state, player) > 0
        }
        RAPIDASH_DRI => {
            get_slot(state, player, slot).ability_used_turn != state.turn
                && !state.players[player as usize].deck.is_empty()
        }
        ETHANS_HO_OH_EX_DRI => {
            get_slot(state, player, slot).ability_used_turn != state.turn
                && hand_basic_energy_n_typed(state, player, EnergyType::Fire) > 0
                && first_bench_idx(state, player).is_some()
        }
        MISTYS_PSYDUCK_DRI => {
            matches!(slot, SlotRef::Bench(_))
                && get_slot(state, player, slot).ability_used_turn != state.turn
                && !state.players[player as usize].deck.is_empty()
        }
        CYNTHIAS_GABITE_DRI => {
            get_slot(state, player, slot).ability_used_turn != state.turn
                && !state.players[player as usize].deck.is_empty()
        }
        STEVENS_METAGROSS_EX_DRI => {
            get_slot(state, player, slot).ability_used_turn != state.turn
                && state.players[player as usize]
                    .deck
                    .as_slice()
                    .iter()
                    .any(|&c| {
                        matches_card_filter(
                            state.cards[c as usize].def_id,
                            CardFilter::BasicEnergyMask(
                                (1u16 << (EnergyType::Psychic as u8))
                                    | (1u16 << (EnergyType::Metal as u8)),
                            ),
                        )
                    })
        }
        TEAM_ROCKETS_PORYGON_Z_DRI => {
            get_slot(state, player, slot).ability_used_turn != state.turn
                && hand_len(state, player) >= 2
        }
        VOLCARONA_BLK => {
            get_slot(state, player, slot).ability_used_turn != state.turn
                && hand_basic_energy_n_typed(state, player, EnergyType::Fire) > 0
                && !state.players[opponent(player) as usize].active.is_empty()
        }
        ALOMOMOLA_BLK => {
            matches!(slot, SlotRef::Active)
                && get_slot(state, player, slot).ability_used_turn != state.turn
                && state.players[player as usize].first_empty_bench().is_some()
                && state.players[player as usize]
                    .discard
                    .as_slice()
                    .iter()
                    .any(|&c| {
                        matches_card_filter(
                            state.cards[c as usize].def_id,
                            CardFilter::BasicPokemonMaxHp(70),
                        )
                    })
        }
        EELEKTRIK_BLK => {
            get_slot(state, player, slot).ability_used_turn != state.turn
                && discard_n_basic_energy_typed(state, player, EnergyType::Lightning) > 0
                && first_bench_idx(state, player).is_some()
        }
        GENESECT_EX_BLK => {
            get_slot(state, player, slot).ability_used_turn != state.turn
                && !state.players[player as usize].deck.is_empty()
        }
        SWADLOON_WHT => {
            get_slot(state, player, slot).ability_used_turn != state.turn
                && state.players[player as usize].active.damage > 0
        }
        EMBOAR_WHT => hand_basic_energy_n_typed(state, player, EnergyType::Fire) > 0,
        SAMUROTT_WHT => {
            get_slot(state, player, slot).ability_used_turn != state.turn
                && bench_n(state, player) > 0
        }
        GOTHITELLE_WHT | GOTHITELLE_PRSV => {
            matches!(slot, SlotRef::Active)
                && get_slot(state, player, slot).ability_used_turn != state.turn
                && !state.players[opponent(player) as usize].hand.is_empty()
        }
        ARCHEOPS_WHT => {
            matches!(slot, SlotRef::Active)
                && get_slot(state, player, slot).ability_used_turn != state.turn
                && (0..MAX_SLOTS).any(|s| {
                    get_slot(state, opponent(player), SlotRef::from_index(s).unwrap())
                        .pokemon_stack
                        .len()
                        >= 2
                })
        }
        TEAL_MASK_OGERPON_EX_PRSV => {
            get_slot(state, player, slot).ability_used_turn != state.turn
                && hand_basic_energy_n_typed(state, player, EnergyType::Grass) > 0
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
    match def_id {
        DELCATTY_TEF => {
            let turn = state.turn;
            get_slot_mut(state, player, slot).ability_used_turn = turn;
            state.pending.push(PendingStep::MoveEnergyAny {
                player,
                source: None,
            });
            true
        }
        FERALIGATR_TEF => {
            let turn = state.turn;
            let s = get_slot_mut(state, player, slot);
            s.damage = s.damage.saturating_add(50);
            s.ability_used_turn = turn;
            s.modifiers.push(TimedModifier {
                kind: ModifierKind::AttackDamageBonus(120),
                expiry: Expiry::EndOfTurn {
                    player,
                    turns_remaining: 1,
                },
                source_card: def_id,
            });
            true
        }
        MANDIBUZZ_WHT => {
            get_slot_mut(state, player, slot).ability_used_turn = state.turn;
            state.pending.push(PendingStep::ChooseOpponentHandCard {
                player,
                filter: CardFilter::BasicPokemonMaxHp(70),
                remaining: 1,
                dest: OpponentHandDest::Bench,
                allow_done: true,
            });
            true
        }
        PIDOVE_TEF => {
            let target = state.players[player as usize]
                .deck
                .as_slice()
                .iter()
                .position(|&c| {
                    card_def(state.cards[c as usize].def_id).name_id == UNFEZANT_NAME_ID
                });
            let Some(idx) = target else { return false };
            let card = state.players[player as usize].deck.remove_at(idx).unwrap();
            let evo_def = state.cards[card as usize].def_id;
            let cur_turn = state.turn;
            let s = get_slot_mut(state, player, SlotRef::Active);
            s.pokemon_stack.push(card);
            s.played_turn = cur_turn;
            s.clear_on_leave_active_or_evolve();
            s.ability_used_turn = cur_turn;
            state.pending.push(PendingStep::RunCheckState);
            crate::scripts::on_evolve(state, player, SlotRef::Active, evo_def);
            state
                .rng
                .shuffle(state.players[player as usize].deck.as_mut_slice());
            true
        }
        ETHANS_QUILAVA_DRI => {
            if !deck_has_filter(state, player, CardFilter::NameId(ETHANS_ADVENTURE_NAME_ID)) {
                return false;
            }
            get_slot_mut(state, player, slot).ability_used_turn = state.turn;
            primitives::search_deck_to_hand(
                state,
                player,
                CardFilter::NameId(ETHANS_ADVENTURE_NAME_ID),
                1,
                true,
            );
            true
        }
        GENGAR_PAF => {
            if !matches!(slot, SlotRef::Active) || state.players[player as usize].bench_count() == 0 {
                return false;
            }
            get_slot_mut(state, player, SlotRef::Active).ability_used_turn = state.turn;
            state.pending.push(PendingStep::GustSwitch {
                chooser: player,
                target_player: player,
            });
            true
        }
        SAWSBUCK_TEF => {
            if !deck_has_filter(state, player, CardFilter::Stadium) {
                return false;
            }
            get_slot_mut(state, player, slot).ability_used_turn = state.turn;
            primitives::search_deck_to_hand(state, player, CardFilter::Stadium, 1, true);
            true
        }
        MEOWSTIC_SSP => {
            let mut idx = None;
            for (i, &c) in state.players[player as usize].hand.as_slice().iter().enumerate() {
                if state.cards[c as usize].def_id == CHILL_TEASER_TOY {
                    idx = Some(i);
                    break;
                }
            }
            let Some(i) = idx else { return false };
            let c = state.players[player as usize].hand.remove_at(i).unwrap();
            state.players[player as usize].discard.push(c);
            primitives::gust_switch_opponent(state, player);
            true
        }
        MEOWSCARADA_JTG => {
            if !matches!(slot, SlotRef::Bench(_)) {
                return false;
            }
            swap_with_active(state, player, slot);
            state.players[player as usize].active.ability_used_turn = state.turn;
            true
        }
        BLAZIKEN_EX_JTG => {
            let ok = attach_basic_from_discard(state, player, slot, None, 1) > 0;
            if ok {
                get_slot_mut(state, player, slot).ability_used_turn = state.turn;
            }
            ok
        }
        VOLCANION_EX_JTG => {
            if !matches!(slot, SlotRef::Active) {
                return false;
            }
            get_slot_mut(state, player, slot).ability_used_turn = state.turn;
            status(state, opponent(player), SC::BURNED);
            true
        }
        IONOS_BELLIBOLT_EX_JTG | IONOS_BELLIBOLT_EX_PRSV => {
            attach_basic_from_hand(state, player, slot, Some(EnergyType::Lightning), 1) > 0
        }
        IONOS_KILOWATTREL_JTG | IONOS_KILOWATTREL_PRSV => {
            if discard_typed_energy_n(state, player, slot, EnergyType::Lightning, 1) == 0 {
                return false;
            }
            get_slot_mut(state, player, slot).ability_used_turn = state.turn;
            primitives::draw_up_to(state, player, 6);
            true
        }
        ALCREMIE_EX_JTG => {
            get_slot_mut(state, player, slot).ability_used_turn = state.turn;
            primitives::heal_choice(state, player, SlotFilter::HasDamage, 30);
            true
        }
        MAMOSWINE_EX_JTG => {
            get_slot_mut(state, player, slot).ability_used_turn = state.turn;
            primitives::search_deck_to_hand(state, player, CardFilter::AnyPokemon, 1, true);
            true
        }
        NS_ZOROARK_EX_JTG => {
            get_slot_mut(state, player, slot).ability_used_turn = state.turn;
            state.pending.push(PendingStep::DrawCards { player, count: 2 });
            state.pending.push(PendingStep::DiscardHand { player, remaining: 1 });
            true
        }
        TEAM_ROCKETS_SPIDOPS_DRI => {
            let ok = attach_basic_from_discard(state, player, slot, None, 1) > 0;
            if ok {
                get_slot_mut(state, player, slot).ability_used_turn = state.turn;
            }
            ok
        }
        RAPIDASH_DRI => {
            get_slot_mut(state, player, slot).ability_used_turn = state.turn;
            primitives::draw_cards(state, player, 1);
            true
        }
        ETHANS_HO_OH_EX_DRI => {
            let Some(b) = first_bench_idx(state, player) else {
                return false;
            };
            let ok = attach_basic_from_hand(state, player, SlotRef::Bench(b), Some(EnergyType::Fire), 2) > 0;
            if ok {
                get_slot_mut(state, player, slot).ability_used_turn = state.turn;
            }
            ok
        }
        MISTYS_PSYDUCK_DRI => {
            if !matches!(slot, SlotRef::Bench(_)) || !discard_bottom(state, player) {
                return false;
            }
            let mut s = *get_slot(state, player, slot);
            get_slot_mut(state, player, slot).reset_empty();
            while let Some(c) = s.tools.pop() {
                state.players[player as usize].deck.push(c);
            }
            while let Some(c) = s.energies.pop() {
                state.players[player as usize].deck.push(c);
            }
            while let Some(c) = s.pokemon_stack.pop() {
                state.players[player as usize].deck.push(c);
            }
            state.pending.push(PendingStep::RunCheckState);
            true
        }
        CYNTHIAS_GABITE_DRI => {
            get_slot_mut(state, player, slot).ability_used_turn = state.turn;
            primitives::search_deck_to_hand(state, player, CardFilter::AnyPokemon, 1, true);
            true
        }
        STEVENS_METAGROSS_EX_DRI => {
            let a = attach_basic_from_deck(state, player, slot, Some(EnergyType::Psychic), 1);
            let b = attach_basic_from_deck(state, player, slot, Some(EnergyType::Metal), 1);
            let ok = a + b > 0;
            if ok {
                get_slot_mut(state, player, slot).ability_used_turn = state.turn;
            }
            ok
        }
        TEAM_ROCKETS_PORYGON_Z_DRI => {
            get_slot_mut(state, player, slot).ability_used_turn = state.turn;
            state.pending.push(PendingStep::DrawCards { player, count: 1 });
            state.pending.push(PendingStep::DiscardHand { player, remaining: 2 });
            true
        }
        VOLCARONA_BLK => {
            if discard_hand_basic_energy(state, player, Some(EnergyType::Fire), 1) == 0 {
                return false;
            }
            get_slot_mut(state, player, slot).ability_used_turn = state.turn;
            status(state, opponent(player), SC::BURNED);
            true
        }
        ALOMOMOLA_BLK => {
            let ok = bench_basic_from_discard(state, player, 70);
            if ok {
                get_slot_mut(state, player, slot).ability_used_turn = state.turn;
            }
            ok
        }
        EELEKTRIK_BLK => {
            let Some(b) = first_bench_idx(state, player) else {
                return false;
            };
            let ok = attach_basic_from_discard(state, player, SlotRef::Bench(b), Some(EnergyType::Lightning), 1) > 0;
            if ok {
                get_slot_mut(state, player, slot).ability_used_turn = state.turn;
            }
            ok
        }
        GENESECT_EX_BLK => {
            get_slot_mut(state, player, slot).ability_used_turn = state.turn;
            primitives::search_deck_to_hand(state, player, CardFilter::AnyPokemon, 2, true);
            true
        }
        SWADLOON_WHT => {
            if state.players[player as usize].active.damage == 0 {
                return false;
            }
            heal_slot(state, player, SlotRef::Active, 20);
            get_slot_mut(state, player, slot).ability_used_turn = state.turn;
            true
        }
        EMBOAR_WHT => attach_basic_from_hand(state, player, slot, Some(EnergyType::Fire), 1) > 0,
        SAMUROTT_WHT => {
            if bench_n(state, player) == 0 {
                return false;
            }
            get_slot_mut(state, player, slot).ability_used_turn = state.turn;
            primitives::switch_self(state, player);
            let opp = opponent(player);
            state.pending.push(PendingStep::GustSwitch { chooser: opp, target_player: opp });
            true
        }
        GOTHITELLE_WHT | GOTHITELLE_PRSV => {
            if !matches!(slot, SlotRef::Active) || state.players[opponent(player) as usize].hand.is_empty() {
                return false;
            }
            get_slot_mut(state, player, slot).ability_used_turn = state.turn;
            primitives::shuffle_hand_and_draw(state, opponent(player), 3);
            true
        }
        ARCHEOPS_WHT => {
            if !matches!(slot, SlotRef::Active) {
                return false;
            }
            let ok = devolve_one(state, opponent(player));
            if ok {
                get_slot_mut(state, player, slot).ability_used_turn = state.turn;
                state.pending.push(PendingStep::RunCheckState);
            }
            ok
        }
        TEAL_MASK_OGERPON_EX_PRSV => {
            if attach_basic_from_hand(state, player, slot, Some(EnergyType::Grass), 1) == 0 {
                return false;
            }
            get_slot_mut(state, player, slot).ability_used_turn = state.turn;
            primitives::draw_cards(state, player, 1);
            true
        }
        _ => false,
    }
}
pub fn on_evolve(
    state: &mut GameState,
    player: PlayerId,
    slot: SlotRef,
    def_id: CardDefId,
) -> bool {
    let _ = slot;
    match def_id {
        THIEVUL_PAR => {
            state.pending.push(PendingStep::ChooseOpponentHandCard {
                player,
                filter: CardFilter::Energy,
                remaining: 2,
                dest: OpponentHandDest::ShuffleIntoDeck,
                allow_done: true,
            });
            true
        }
        LILLIES_RIBOMBEE_PRSV => {
            state.pending.push(PendingStep::ChooseOpponentHandCard {
                player,
                filter: CardFilter::BasicPokemon,
                remaining: 8,
                dest: OpponentHandDest::Bench,
                allow_done: true,
            });
            true
        }
        LYCANROC_JTG => {
            // Spike-Clad: attach up to 2 Spiky Energy from the discard to this Pokémon.
            let mut attached = 0u8;
            let mut i = 0usize;
            while i < state.players[player as usize].discard.len() && attached < 2 {
                let c = state.players[player as usize].discard.get(i).unwrap();
                if state.cards[c as usize].def_id == SPIKY_ENERGY {
                    let removed = state.players[player as usize].discard.remove_at(i).unwrap();
                    get_slot_mut(state, player, slot).energies.push(removed);
                    attached += 1;
                } else {
                    i += 1;
                }
            }
            attached > 0
        }
        ARVENS_GREEDENT_DRI => {
            // Greedy Order: recover up to 2 Arven's Sandwich from the discard.
            primitives::recover_from_discard_to_hand(
                state,
                player,
                CardFilter::NameId(ARVENS_SANDWICH_NAME_ID),
                2,
                true,
            );
            true
        }
        WHIMSICOTT_TEF => {
            // Wafting Heal: heal all damage from the Active {G} Pokémon, then
            // discard all Energy from it if any damage was healed.
            let active_is_grass = get_slot(state, player, SlotRef::Active)
                .top_card()
                .map(|c| card_def(state.cards[c as usize].def_id).energy_type == EnergyType::Grass)
                .unwrap_or(false);
            if !active_is_grass {
                return false;
            }
            let healed = heal_slot(state, player, SlotRef::Active, u16::MAX);
            if healed > 0 {
                let n = state.players[player as usize].active.energies.len();
                for _ in 0..n {
                    let e = state.players[player as usize].active.energies.pop().unwrap();
                    state.players[player as usize].discard.push(e);
                }
            }
            healed > 0
        }
        NOCTOWL_SCR => {
            if !has_tera_in_play(state, player)
                || !deck_has_filter(state, player, CardFilter::Trainer)
            {
                return false;
            }
            primitives::search_deck_to_hand(state, player, CardFilter::Trainer, 2, true);
            true
        }
        ARCHALUDON_EX_SSP => {
            primitives::accelerate_energy_from_discard(
                state,
                player,
                CardFilter::BasicEnergyOfType(EnergyType::Metal),
                SlotFilter::IsType(EnergyType::Metal),
                2,
                0,
                0,
                true,
            );
            true
        }
        HOPS_DUBWOOL_JTG => {
            if !opponent_has_bench(state, player) {
                return false;
            }
            primitives::gust_switch_opponent(state, player);
            true
        }
        MARNIES_GRIMMSNARL_EX_DRI => {
            primitives::search_deck_and_attach(
                state,
                player,
                CardFilter::BasicEnergyOfType(EnergyType::Darkness),
                SlotFilter::Any,
                5,
                true,
            );
            true
        }
        TEAM_ROCKETS_GOLBAT_DRI => {
            primitives::place_damage_counters(state, player, opponent(player), 2, false);
            true
        }
        TEAM_ROCKETS_CROBAT_EX_DRI => {
            primitives::place_damage_counters(state, player, opponent(player), 2, false);
            primitives::place_damage_counters(state, player, opponent(player), 2, false);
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
    let _ = slot;
    match def_id {
        DRILBUR_TEF => {
            if deck_has_filter(
                state,
                player,
                CardFilter::BasicEnergyOfType(EnergyType::Fighting),
            ) {
                state.pending.push(PendingStep::SearchDeck {
                    player,
                    filter: CardFilter::BasicEnergyOfType(EnergyType::Fighting),
                    remaining: 3,
                    dest: SearchDest::Discard,
                    allow_fail_to_find: true,
                    shuffle_after: true,
                });
                true
            } else {
                false
            }
        }
        INDEEDEE_SSP => {
            heal_slot(state, player, SlotRef::Active, 30);
            clear_conditions(state, player);
            true
        }
        _ => false,
    }
}

pub fn execute_attack(
    state: &mut GameState,
    attacker: PlayerId,
    def_id: CardDefId,
    attack_idx: usize,
) -> bool {
    let defender = opponent(attacker);
    match (def_id, attack_idx) {
        // Team Rocket's Persian ex (DRI 116) Haughty Order: reveal the top 10 of
        // the opponent's deck, choose a Pokémon's attack there and use it, then
        // shuffle those cards back.
        (ROCKETS_PERSIAN_EX_DRI, 0) => {
            let opp = opponent(attacker);
            state.step_ctx.top_deck_selected.clear();
            let n = state.players[opp as usize].deck.len().min(10);
            for _ in 0..n {
                let c = state.players[opp as usize].deck.pop().unwrap();
                state.step_ctx.top_deck_selected.push(c);
            }
            state.pending.push(PendingStep::ChooseRevealedAttack {
                player: attacker,
            });
            true
        }
        // Mime Jr. (TWM 30) Mimed Games: the opponent chooses an attack from one
        // of their Pokémon in play; auto-pick the Active's attack.
        (MIME_JR_TWM, 0) => {
            if let Some(top) = get_slot(state, defender, SlotRef::Active).top_card() {
                let source = state.cards[top as usize].def_id;
                let n = card_def(source).attacks.len();
                if n > 0 {
                    let idx = state.rng.gen_range(n);
                    state.pending.push(PendingStep::ExecuteCopiedAttack {
                        attacker,
                        source_def: source,
                        attack_idx: idx as u8,
                    });
                }
            }
            true
        }
        // Mr. Mime (TWM 64) Look-Alike Show: reveal the opponent's hand and use
        // the effect of a Supporter found there.
        (MR_MIME_TWM, 0) => {
            state.players[attacker as usize].revealed_opp_hand_turn = state.turn;
            let opp = opponent(attacker);
            let supp = state.players[opp as usize]
                .hand
                .as_slice()
                .iter()
                .find(|&&c| {
                    card_def(state.cards[c as usize].def_id).trainer_kind
                        == Some(ct_core::types::TrainerKind::Supporter)
                })
                .copied();
            if let Some(c) = supp {
                let sid = state.cards[c as usize].def_id;
                if let Some(h) = ct_core::cards::script_hooks() {
                    (h.play_trainer)(state, attacker, sid);
                }
            }
            true
        }
        // Eevee (SFA 50): search up to 3 Basic Energy of different types.
        (EEVEE_SFA, 0) => {
            if !state.players[attacker as usize].deck.is_empty() {
                state.step_ctx.top_deck_selected.clear();
                state.pending.push(PendingStep::SearchDeck {
                    player: attacker,
                    filter: CardFilter::BasicEnergy,
                    remaining: 3,
                    dest: SearchDest::HandDistinctEnergy,
                    allow_fail_to_find: true,
                    shuffle_after: true,
                });
            }
            true
        }
        // Team Rocket's Blipbug: look at one of the opponent's face-down Prizes.
        (ROCKETS_BLIPBUG_DRI, 0) => {
            state.pending.push(PendingStep::LookAtOpponentPrize {
                player: attacker,
            });
            true
        }
        // Espurr / Pidove: reveal the opponent's hand.
        (ESPURR_SSP, 0) | (PIDOVE_BLK, 0) => {
            state.players[attacker as usize].revealed_opp_hand_turn = state.turn;
            true
        }
        // Yanma: 20 damage and reveal the opponent's hand.
        (YANMA_PRSV, 0) => {
            hit(state, attacker, 20);
            state.players[attacker as usize].revealed_opp_hand_turn = state.turn;
            true
        }
        // Pangoro (DRI 118) Torment: lock one of the Defending Pokémon's attacks.
        (PANGORO_DRI, 0) => {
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
        // Illumise (TWM 10) Slowing Perfume: bounce one of the opponent's
        // Benched Pokémon and all attached cards into their deck.
        (ILLUMISE_TWM, 0) => {
            let opp = opponent(attacker);
            let b = (1..MAX_SLOTS).find(|&i| {
                !get_slot(state, opp, SlotRef::from_index(i).unwrap()).is_empty()
            });
            if let Some(i) = b {
                let sref = SlotRef::from_index(i).unwrap();
                let mut cards = [0u8; 32];
                let mut n = 0usize;
                {
                    let slot = get_slot_mut(state, opp, sref);
                    while let Some(c) = slot.pokemon_stack.pop() {
                        cards[n] = c;
                        n += 1;
                    }
                    while let Some(c) = slot.energies.pop() {
                        cards[n] = c;
                        n += 1;
                    }
                    while let Some(c) = slot.tools.pop() {
                        cards[n] = c;
                        n += 1;
                    }
                    *slot = PokemonSlot::empty();
                }
                for &c in &cards[..n] {
                    state.players[opp as usize].deck.push(c);
                }
                state.rng.shuffle(state.players[opp as usize].deck.as_mut_slice());
            }
            true
        }
        // Hypno (TWM 85) Daydream: attaching Energy to the Defending Pokémon
        // ends the opponent's turn.
        (HYPNO_TWM, 0) => {
            hit(state, attacker, 80);
            get_slot_mut(state, defender, SlotRef::Active)
                .modifiers
                .push(TimedModifier {
                    kind: ModifierKind::EnergyAttachEndsTurnNextTurn,
                    expiry: Expiry::UntilLeaveActiveOrEvolve {
                        player: defender,
                        turns_remaining: 1,
                    },
                    source_card: def_id,
                });
            true
        }
        // Sableye (PAF 29) Damage Collection: move counters from the opponent's
        // Bench to their Active.
        (SABLEYE_PAF, 1) => {
            state.pending.push(PendingStep::MoveCountersToActive {
                player: attacker,
            });
            true
        }
        // Clefable / Zoroark: copy one of the opponent's Active attacks.
        (CLEFABLE_TWM, 0) | (ZOROARK_TWM, 1) => {
            if let Some(top) = get_slot(state, defender, SlotRef::Active).top_card() {
                let source = state.cards[top as usize].def_id;
                state.pending.push(PendingStep::ChooseAttack {
                    player: attacker,
                    source_def: source,
                });
            }
            true
        }
        // Mimikyu: copy an attack of the opponent's Active Tera Pokémon.
        (MIMIKYU_PRE, 0) => {
            if let Some(top) = get_slot(state, defender, SlotRef::Active).top_card() {
                let source = state.cards[top as usize].def_id;
                if card_def(source).flags.contains(CardFlags::IS_TERA) {
                    state.pending.push(PendingStep::ChooseAttack {
                        player: attacker,
                        source_def: source,
                    });
                }
            }
            true
        }
        // Sudowoodo: flip a coin; on heads copy the opponent's Active attack.
        (SUDOWOODO_DRI, 1) => {
            if state.rng.flip_coin() {
                if let Some(top) = get_slot(state, defender, SlotRef::Active).top_card() {
                    let source = state.cards[top as usize].def_id;
                    state.pending.push(PendingStep::ChooseAttack {
                        player: attacker,
                        source_def: source,
                    });
                }
            }
            true
        }
        // Slowking: discard the top card; if it is a non-Rule-Box Pokémon,
        // copy one of its attacks.
        (SLOWKING_SSP, 0) => {
            if let Some(card) = state.players[attacker as usize].deck.pop() {
                state.players[attacker as usize].discard.push(card);
                let def = card_def(state.cards[card as usize].def_id);
                if def.kind == CardKind::Pokemon
                    && !def.flags.contains(CardFlags::IS_RULE_BOX)
                {
                    state.pending.push(PendingStep::ChooseAttack {
                        player: attacker,
                        source_def: def.id,
                    });
                }
            }
            true
        }
        // Watchog (TEF 152) Focus Energy: Hyper Fang's base damage is 240
        // during your next turn.
        (WATCHOG_TEF, 0) => {
            get_slot_mut(state, attacker, SlotRef::Active)
                .modifiers
                .push(TimedModifier {
                    kind: ModifierKind::AttackBaseDamageOverride {
                        attack_idx: 1,
                        amount: 240,
                    },
                    expiry: Expiry::EndOfTurn {
                        player: attacker,
                        turns_remaining: 2,
                    },
                    source_card: def_id,
                });
            true
        }
        // Watchog (TEF 152) Hyper Fang: 240 base damage if Focus Energy was used.
        (WATCHOG_TEF, 1) => {
            let boosted = get_slot(state, attacker, SlotRef::Active)
                .modifiers
                .as_slice()
                .iter()
                .any(|m| {
                    matches!(
                        m.kind,
                        ModifierKind::AttackBaseDamageOverride {
                            attack_idx: 1,
                            amount: 240
                        }
                    )
                });
            if state.rng.flip_coin() {
                hit(state, attacker, if boosted { 240 } else { 80 });
            }
            true
        }
        // Exeggcute (SCR 1): evolve this Pokémon with a card from the deck.
        (EXEGGCUTE_SCR, 0) => {
            let name_id = card_def(def_id).name_id;
            if deck_has_filter(state, attacker, CardFilter::EvolvesFrom(name_id)) {
                state.pending.push(PendingStep::SearchDeck {
                    player: attacker,
                    filter: CardFilter::EvolvesFrom(name_id),
                    remaining: 1,
                    dest: SearchDest::EvolveOnto {
                        slot: SlotRef::Active,
                    },
                    allow_fail_to_find: true,
                    shuffle_after: true,
                });
            }
            true
        }
        // Inkay (PAR 73): look at the top of the opponent's deck, then they may
        // shuffle it.
        (INKAY_PAR, 0) => {
            state.pending.push(PendingStep::ShuffleOwnerDeck {
                player: attacker,
                owner: opponent(attacker),
            });
            true
        }
        // Alcremie (SCR 65) Colorful Confection: search up to 5 Pokémon sharing
        // a type with a Basic Energy attached to this Pokémon.
        (ALCREMIE_SCR, 0) => {
            let active = get_slot(state, attacker, SlotRef::Active);
            let etype = active.energies.as_slice().iter().find_map(|&c| {
                let def = card_def(state.cards[c as usize].def_id);
                if def.flags.contains(CardFlags::IS_BASIC_ENERGY) {
                    Some(def.energy_type)
                } else {
                    None
                }
            });
            if let Some(et) = etype {
                state.pending.push(PendingStep::SearchDeck {
                    player: attacker,
                    filter: CardFilter::PokemonOfType(et),
                    remaining: 5,
                    dest: SearchDest::Hand,
                    allow_fail_to_find: true,
                    shuffle_after: true,
                });
            }
            true
        }
        // Zamazenta (DRI 146) Strong Bash: 70 damage + reflect next turn.
        (ZAMAZENTA_DRI, 0) => {
            hit(state, attacker, 70);
            get_slot_mut(state, attacker, SlotRef::Active)
                .modifiers
                .push(TimedModifier {
                    kind: ModifierKind::ReflectDamageNextTurn,
                    expiry: Expiry::UntilLeaveActiveOrEvolve {
                        player: defender,
                        turns_remaining: 1,
                    },
                    source_card: def_id,
                });
            true
        }
        // Oranguru (SSP 156): the Defending Pokémon's Weakness becomes Colorless
        // until the end of your next turn.
        (ORANGURU_SSP, 0) => {
            get_slot_mut(state, defender, SlotRef::Active)
                .modifiers
                .push(TimedModifier {
                    kind: ModifierKind::WeaknessToColorlessNextTurn,
                    expiry: Expiry::EndOfTurn {
                        player: attacker,
                        turns_remaining: 2,
                    },
                    source_card: def_id,
                });
            true
        }
        // Dottler (DRI 88) / Gothorita (WHT 42): reorder the top 5 of the
        // opponent's deck.
        (DOTTLER_PRSV, 0) | (GOTHORITA_WHT, 0) => {
            let opp = opponent(attacker);
            let len = state.players[opp as usize].deck.len();
            if len > 0 {
                state.step_ctx.top_deck_selected.clear();
                state.pending.push(PendingStep::ReorderTopDeck {
                    player: attacker,
                    owner: opp,
                    count: len.min(5) as u8,
                });
            }
            true
        }
        // Chinchou (PAF 20) Shine On: look at the top card, may put it on the bottom.
        (CHINCHOU_PAF, 0) => {
            if !state.players[attacker as usize].deck.is_empty() {
                state.pending.push(PendingStep::TopCardToBottom {
                    player: attacker,
                    owner: attacker,
                });
            }
            true
        }
        // Dialga (SSP 135) Time Manipulation: search 2 cards and put them on
        // top of the deck in any order.
        (DIALGA_SSP, 0) => {
            if !state.players[attacker as usize].deck.is_empty() {
                state.step_ctx.top_deck_selected.clear();
                state.pending.push(PendingStep::SearchDeck {
                    player: attacker,
                    filter: CardFilter::Any,
                    remaining: 2,
                    dest: SearchDest::TopDeck,
                    allow_fail_to_find: true,
                    shuffle_after: false,
                });
            }
            true
        }
        // Weezing (JTG 92) Crazy Blast: +120 if Pervasive Gas was used last turn.
        (WEEZING_JTG, 1) => {
            let s = get_slot(state, attacker, SlotRef::Active);
            let boosted = s.last_attack == 0 && s.last_attack_turn < state.turn;
            hit(state, attacker, if boosted { 170 } else { 50 });
            true
        }
        // Grapploct (PAF 52) Slow-Acting Syncope: KO at the end of the
        // opponent's next turn.
        (GRAPPLOCT_PAF, 0) => {
            hit(state, attacker, 30);
            get_slot_mut(state, defender, SlotRef::Active)
                .modifiers
                .push(TimedModifier {
                    kind: ModifierKind::DelayedKoNextTurn,
                    expiry: Expiry::WhileActive,
                    source_card: def_id,
                });
            true
        }
        // Pinsir (TWM 3) Slow Crunch: discard all Energy, delayed KO.
        (PINSIR_TWM, 0) => {
            let n = state.players[attacker as usize].active.energies.len();
            for _ in 0..n {
                let e = state.players[attacker as usize].active.energies.pop().unwrap();
                state.players[attacker as usize].discard.push(e);
            }
            get_slot_mut(state, defender, SlotRef::Active)
                .modifiers
                .push(TimedModifier {
                    kind: ModifierKind::DelayedKoNextTurn,
                    expiry: Expiry::WhileActive,
                    source_card: def_id,
                });
            true
        }
        // Glaceon (TWM 54 / PR-SV 171) Permeating Chill: 9 counters next turn.
        (GLACEON_TWM, 0) | (GLACEON_PRSV, 0) => {
            hit(state, attacker, 30);
            get_slot_mut(state, defender, SlotRef::Active)
                .modifiers
                .push(TimedModifier {
                    kind: ModifierKind::DelayedCountersNextTurn(9),
                    expiry: Expiry::WhileActive,
                    source_card: def_id,
                });
            true
        }
        // Team Rocket's Grimer (DRI 123) Corrosive Sludge: discard the Defending
        // Pokémon at the end of the opponent's next turn.
        (TEAM_ROCKETS_GRIMER_DRI, 0) => {
            get_slot_mut(state, defender, SlotRef::Active)
                .modifiers
                .push(TimedModifier {
                    kind: ModifierKind::DelayedKoNextTurn,
                    expiry: Expiry::WhileActive,
                    source_card: def_id,
                });
            true
        }
        // Ribombee (TEF 76) Plentiful Pollen: +2 Prizes if the Defending
        // Pokémon is KO'd during your next turn.
        (RIBOMBEE_TEF, 0) => {
            hit(state, attacker, 30);
            get_slot_mut(state, defender, SlotRef::Active)
                .modifiers
                .push(TimedModifier {
                    kind: ModifierKind::PrizeBonusNextTurn(2),
                    expiry: Expiry::EndOfTurn {
                        player: attacker,
                        turns_remaining: 1,
                    },
                    source_card: def_id,
                });
            true
        }
        // Miraidon (SSP 69) C.O.D.E.: Protect: 40 damage + Future shield next turn.
        (MIRAIDON_SSP, 0) => {
            hit(state, attacker, 40);
            get_slot_mut(state, attacker, SlotRef::Active)
                .modifiers
                .push(TimedModifier {
                    kind: ModifierKind::PreventFutureDamageFromExNextTurn,
                    expiry: Expiry::UntilLeaveActiveOrEvolve {
                        player: defender,
                        turns_remaining: 1,
                    },
                    source_card: def_id,
                });
            true
        }
        // Lickitung (TEF 124) Tongue Pull: put up to 2 Basic Pokémon from the
        // opponent's hand onto their Bench.
        (LICKITUNG_TEF, 0) => {
            state.pending.push(PendingStep::ChooseOpponentHandCard {
                player: attacker,
                filter: CardFilter::BasicPokemon,
                remaining: 2,
                dest: OpponentHandDest::Bench,
                allow_done: true,
            });
            true
        }
        // Electivire (SCR 47) Unleash Lightning: your Pokémon can't attack next turn.
        (ELECTIVIRE_SCR, 1) => {
            hit(state, attacker, 220);
            state.players[attacker as usize]
                .modifiers
                .push(TimedModifier {
                    kind: ModifierKind::CannotAttackNextTurn,
                    expiry: Expiry::EndOfTurn {
                        player: defender,
                        turns_remaining: 1,
                    },
                    source_card: def_id,
                });
            true
        }
        // Walrein (SSP 45) Frigid Fangs: Pokémon with <=2 Energy can't attack next turn.
        (WALREIN_SSP, 0) => {
            hit(state, attacker, 60);
            state.players[defender as usize]
                .modifiers
                .push(TimedModifier {
                    kind: ModifierKind::CannotAttackWithEnergyAtMostNextTurn(2),
                    expiry: Expiry::EndOfTurn {
                        player: defender,
                        turns_remaining: 1,
                    },
                    source_card: def_id,
                });
            true
        }
        // Rillaboom (TWM 16) Drum Beating: Defending attacks and retreat cost more.
        (RILLABOOM_TWM, 0) => {
            hit(state, attacker, 60);
            let slot = get_slot_mut(state, defender, SlotRef::Active);
            slot.modifiers.push(TimedModifier {
                kind: ModifierKind::AttackCostSurchargeNextTurn(1),
                expiry: Expiry::UntilLeaveActiveOrEvolve {
                    player: defender,
                    turns_remaining: 1,
                },
                source_card: def_id,
            });
            slot.modifiers.push(TimedModifier {
                kind: ModifierKind::RetreatCostBonusNextTurn(1),
                expiry: Expiry::UntilLeaveActiveOrEvolve {
                    player: defender,
                    turns_remaining: 1,
                },
                source_card: def_id,
            });
            true
        }
        // Eevee (TWM 135) Ascension: search the evolution and evolve this Pokémon.
        (EEVEE_TWM, 0) => {
            if !state.players[attacker as usize].deck.is_empty() {
                state.pending.push(PendingStep::SearchDeck {
                    player: attacker,
                    filter: CardFilter::Any,
                    remaining: 1,
                    dest: SearchDest::EvolveOnto {
                        slot: SlotRef::Active,
                    },
                    allow_fail_to_find: true,
                    shuffle_after: true,
                });
            }
            true
        }
        // Vivillon (SSP 7) Evo-Powder: evolve each of your Benched Pokémon.
        (VIVILLON_SSP, 0) => {
            if !state.players[attacker as usize].deck.is_empty() {
                for b in (0..MAX_BENCH).rev() {
                    if !get_slot(state, attacker, SlotRef::Bench(b as u8)).is_empty() {
                        state.pending.push(PendingStep::SearchDeck {
                            player: attacker,
                            filter: CardFilter::Any,
                            remaining: 1,
                            dest: SearchDest::EvolveOnto {
                                slot: SlotRef::Bench(b as u8),
                            },
                            allow_fail_to_find: true,
                            shuffle_after: true,
                        });
                    }
                }
            }
            true
        }
        // Harden: during the opponent's next turn, prevent attack damage at
        // or below the threshold.
        (METAPOD_JTG, 0) | (ROGGENROLA_WHT, 0) => {
            let max = if def_id == METAPOD_JTG { 60 } else { 40 };
            get_slot_mut(state, attacker, SlotRef::Active)
                .modifiers
                .push(TimedModifier {
                    kind: ModifierKind::PreventAttackDamageAtMostNextTurn(max),
                    expiry: Expiry::UntilLeaveActiveOrEvolve {
                        player: defender,
                        turns_remaining: 1,
                    },
                    source_card: def_id,
                });
            true
        }
(SMOOCHUM_SSP, 0) => {
            primitives::search_deck_and_attach(state, attacker, CardFilter::BasicEnergyOfType(EnergyType::Psychic), SlotFilter::BenchOnly, 2, true);
            true
        }
        (LATIOS_SSP, 0) => {
            primitives::snipe_any_target(state, attacker, 50);
            true
        }
        (UXIE_SSP, 0) => {
            counters_all_opp(state, attacker, 2);
            true
        }
        (MESPRIT_SSP, 0) => {
            attach_basic_from_hand(state, attacker, SlotRef::Active, Some(EnergyType::Psychic), 2);
            true
        }
        (MESPRIT_SSP, 1) => {
            if bench_by_name(state, attacker, 908) && bench_by_name(state, attacker, 910) {
                hit(state, attacker, 160);
            }
            true
        }
        (AZELF_SSP, 0) => {
            let d = 10u16.saturating_add(10 * opp_damage_counters(state, attacker));
            hit(state, attacker, d);
            true
        }
        (COFAGRIGUS_SSP, 0) => {
            let mut s = 0usize;
            while s < MAX_SLOTS {
                let sref = SlotRef::from_index(s).unwrap();
                for owner in 0..2u8 {
                    if let Some(top) = get_slot(state, owner, sref).top_card() {
                        if card_def(state.cards[top as usize].def_id).flags.contains(CardFlags::HAS_ABILITY) {
                            add_damage(state, owner, sref, 60);
                        }
                    }
                }
                s += 1;
            }
            true
        }
        (SYLVEON_EX_SSP, 0) => {
            hit(state, attacker, 160);
            weaken_opp_active(state, attacker, 100, def_id);
            true
        }
        (SYLVEON_EX_SSP, 1) => {
            shuffle_opp_bench_to_deck(state, attacker, 2);
            true
        }
        (ORICORIO_SSP, 0) => {
            primitives::accelerate_energy_from_discard(state, attacker, CardFilter::BasicEnergy, SlotFilter::BenchOnly, 2, 0, 0, true);
            true
        }
        (PALOSSAND_EX_SSP, 1) => {
            damage_bench_to_remaining(state, attacker, 100);
            true
        }
        (TAPU_LELE_SSP, 1) => {
            let d = if state.players[defender as usize].active.conditions.has(SC::CONFUSED) { 180 } else { 90 };
            hit(state, attacker, d);
            true
        }
        (FLITTLE_SSP, 0) => {
            hit(state, attacker, 10);
            if state.rng.flip_coin() {
                protect_self(state, attacker, def_id);
            }
            true
        }
        (ESPATHRA_SSP, 0) => {
            devolve_one(state, defender);
            state.pending.push(PendingStep::RunCheckState);
            true
        }
        (FLUTTER_MANE_SSP, 0) => {
            move_bench_damage_to_opp_active(state, attacker);
            true
        }
        (FLUTTER_MANE_SSP, 1) => {
            hit(state, attacker, 70);
            weaken_opp_active(state, attacker, 30, def_id);
            true
        }
        (GIMMIGHOUL_SSP, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::BasicEnergy, 2, true);
            true
        }
        (PRIMEAPE_SSP, 0) => {
            hit(state, attacker, 30);
            if state.rng.flip_coin() {
                discard_opp_energy(state, attacker);
            }
            true
        }
        (ANNIHILAPE_SSP, 0) => {
            hit(state, attacker, 130);
            self_status(state, attacker, SC::CONFUSED);
            true
        }
        (ANNIHILAPE_SSP, 1) => {
            ko_slot(state, attacker, SlotRef::Active);
            ko_slot(state, defender, SlotRef::Active);
            true
        }
        (PALDEAN_TAUROS_SSP, 1) => {
            hit(state, attacker, 90);
            if active_stage(state, defender) == Stage::Basic {
                cannot_attack_opp(state, attacker, def_id);
            }
            true
        }
        (DONPHAN_SSP, 0) => {
            hit(state, attacker, 40);
            true
        }
        (DONPHAN_SSP, 1) => {
            hit(state, attacker, 120);
            discard_attached_n(state, attacker, SlotRef::Active, 2);
            reduce_incoming(state, attacker, 100, def_id);
            true
        }
        (TRAPINCH_SSP, 0) => {
            primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 2, true);
            true
        }
        (VIBRAVA_SSP, 0) => {
            bonus_next_turn(state, attacker, 50, def_id);
            true
        }
        (FLYGON_EX_SSP, 0) => {
            hit(state, attacker, 130);
            if bench_n(state, attacker) > 0 {
                primitives::switch_self(state, attacker);
            }
            true
        }
        (FLYGON_EX_SSP, 1) => {
            damage_ex_all(state, attacker, 100);
            true
        }
        (EXCADRILL_SSP, 1) => {
            let d = if bench_has_type(state, attacker, EnergyType::Metal) { 140 } else { 60 };
            hit(state, attacker, d);
            true
        }
        (LANDORUS_SSP, 0) => {
            hit(state, attacker, 30);
            attach_basic_from_discard(state, attacker, SlotRef::Active, None, 1);
            true
        }
        (LANDORUS_SSP, 1) => {
            hit(state, attacker, 130);
            true
        }
        (PASSIMIAN_SSP, 0) => {
            let mut n = bench_basic_n(state, attacker);
            if active_stage(state, attacker) == Stage::Basic {
                n += 1;
            }
            hit(state, attacker, 20 * n);
            true
        }
        (GRAPPLOCT_SSP, 1) => {
            hit(state, attacker, 130);
            true
        }
        (GLIMMET_SSP, 0) => {
            hit(state, attacker, 10);
            true
        }
        (GLIMMORA_SSP, 0) => {
            hit(state, attacker, 20);
            status(state, defender, SC::POISONED);
            true
        }
        (KORAIDON_SSP, 0) => {
            hit(state, attacker, 30);
            true
        }
        (HYDREIGON_EX_SSP, 1) => {
            hit(state, attacker, 130);
            primitives::snipe_any_target(state, attacker, 130);
            primitives::snipe_any_target(state, attacker, 130);
            true
        }
        (GRAFAIAI_SSP, 1) => {
            hit(state, attacker, 40 * opp_energy_total(state, defender));
            true
        }
        (ALOLAN_DUGTRIO_SSP, 0) => {
            if hand_len(state, attacker) == 3 {
                hit(state, attacker, 120);
            }
            true
        }
        (KLEFKI_SSP, 0) => {
            if !state.players[attacker as usize].hand.is_empty() {
                state.pending.push(PendingStep::DrawCards { player: attacker, count: 2 });
                state.pending.push(PendingStep::DiscardHand { player: attacker, remaining: 1 });
            }
            true
        }
        (ARCHALUDON_EX_SSP, 0) => {
            hit(state, attacker, 220);
            true
        }
        (GHOLDENGO_SSP, 0) => {
            let mut d = 30u16;
            let slot = &state.players[attacker as usize].active;
            if slot.played_turn == state.turn && slot.pokemon_stack.len() >= 2 {
                let prev = slot.pokemon_stack.get(slot.pokemon_stack.len() - 2).unwrap();
                if card_def(state.cards[prev as usize].def_id).name_id == 583 {
                    d = 120;
                }
            }
            hit(state, attacker, d);
            true
        }
        (GHOLDENGO_SSP, 1) => {
            hit(state, attacker, 100);
            shuffle_self_into_deck(state, attacker, SlotRef::Active);
            true
        }
        (IRON_CROWN_SSP, 0) => {
            let d = if bench_n(state, defender) >= 3 { 120 } else { 40 };
            hit(state, attacker, d);
            true
        }
        (ALOLAN_EXEGGUTOR_EX_SSP, 0) => {
            hit(state, attacker, 150);
            let n = hand_basic_energy_n(state, attacker) as u8;
            attach_basic_from_hand(state, attacker, SlotRef::Active, None, n);
            true
        }
        (ALOLAN_EXEGGUTOR_EX_SSP, 1) => {
            if state.rng.flip_coin() {
                if active_stage(state, defender) == Stage::Basic {
                    ko_slot(state, defender, SlotRef::Active);
                }
            } else {
                ko_bench_matching(state, attacker, true);
            }
            true
        }
        (ALTARIA_SSP, 0) => {
            primitives::search_deck_and_attach(state, attacker, CardFilter::BasicEnergy, SlotFilter::Any, 2, true);
            true
        }
        (ALTARIA_SSP, 1) => {
            hit(state, attacker, 100);
            if state.rng.flip_coin() {
                protect_self(state, attacker, def_id);
            }
            true
        }
        (PALKIA_SSP, 0) => {
            hit(state, attacker, 40 * n_basic_energy(state, attacker, SlotRef::Active));
            true
        }
        (TURTONATOR_SSP, 0) => {
            if opp_active_is_ex(state, attacker) {
                discard_opp_energy(state, attacker);
            }
            true
        }
        (APPLIN_SSP, 0) => {
            primitives::heal_choice(state, attacker, SlotFilter::HasDamage, 30);
            true
        }
        (APPLETUN_SSP, 0) => {
            hit(state, attacker, 50);
            cannot_attack_opp(state, attacker, def_id);
            true
        }
        (ETERNATUS_SSP, 0) => {
            let d = if opp_active_is_ex(state, attacker) { 90 } else { 10 };
            hit(state, attacker, d);
            true
        }
        (ETERNATUS_SSP, 1) => {
            if discard_stadium(state) {
                hit(state, attacker, 230);
            }
            true
        }
        (TATSUGIRI_EX_SSP, 0) => {
            hit(state, attacker, 100);
            true
        }
        (SLAKOTH_SSP, 0) => {
            heal_slot(state, attacker, SlotRef::Active, 60);
            cannot_retreat_self(state, attacker, def_id);
            true
        }
        (ZANGOOSE_SSP, 0) => {
            let mut heads = 0u16;
            for _ in 0..3 {
                if state.rng.flip_coin() {
                    heads += 1;
                }
            }
            let bonus = match heads {
                0 => 0,
                1 => 20,
                2 => 50,
                _ => 80,
            };
            hit(state, attacker, 10 + bonus);
            true
        }
        (KECLEON_SSP, 0) => {
            primitives::snipe_any_target(state, attacker, 30);
            true
        }
        (BOUFFALANT_SSP, 0) => {
            hit(state, attacker, 40);
            true
        }
        (HELIOLISK_SSP, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::BasicEnergy, 4, true);
            true
        }
        (CYCLIZAR_EX_SSP, 1) => {
            hit(state, attacker, 180);
            primitives::draw_cards(state, attacker, 5);
            true
        }
        (FLAMIGO_EX_SSP, 0) => {
            let same = n_energy(state, attacker, SlotRef::Active) == n_energy(state, defender, SlotRef::Active);
            let d = if same { 130 } else { 30 };
            hit(state, attacker, d);
            true
        }
        (TERAPAGOS_SSP, 0) => {
            primitives::search_deck_and_attach(state, attacker, CardFilter::BasicEnergy, SlotFilter::HasFlag(CardFlags::IS_TERA), 3, true);
            true
        }
        (LEAFEON_EX_PRE, 0) => {
            hit(state, attacker, 60 * opp_energy_total(state, defender));
            true
        }
        (LEAFEON_EX_PRE, 1) => {
            hit(state, attacker, 230);
            heal_own_bench(state, attacker, 100);
            true
        }
        (FLAREON_EX_PRE, 0) => {
            hit(state, attacker, 130);
            primitives::search_deck_and_attach(state, attacker, CardFilter::BasicEnergy, SlotFilter::Any, 2, true);
            true
        }
        (SLOWKING_PRE, 0) => {
            hit(state, attacker, 70);
            bounce_opp_energy(state, attacker);
            bounce_opp_energy(state, attacker);
            true
        }
        (VAPOREON_EX_PRE, 0) => {
            damage_ex_all(state, attacker, 60);
            true
        }
        (GLACEON_EX_PRE, 1) => {
            ko_exact_counters(state, attacker, 6);
            true
        }
        (JOLTEON_EX_PRE, 0) => {
            let k = discard_basic_energy_from_bench(state, attacker, 2);
            hit(state, attacker, 60 + 90 * (k as u16));
            true
        }
        (ESPEON_EX_PRE, 0) => {
            hit(state, attacker, 160);
            discard_random_opp(state, attacker);
            true
        }
        (ESPEON_EX_PRE, 1) => {
            devolve_all_opp(state, defender);
            true
        }
        (LUCARIO_EX_PRE, 1) => {
            hit(state, attacker, 100);
            bonus_next_turn(state, attacker, 100, def_id);
            true
        }
        (UMBREON_EX_PRE, 1) => {
            discard_attached_n(state, attacker, SlotRef::Active, 60);
            take_prizes(state, attacker, 1);
            true
        }
        (HOUNDOOM_PRE, 0) => {
            primitives::search_deck_and_attach(state, attacker, CardFilter::BasicEnergy, SlotFilter::Any, 2, true);
            true
        }
        (TYRANITAR_EX_PRE, 1) => {
            hit(state, attacker, 150);
            discard_random_opp(state, attacker);
            true
        }
        (LUGIA_EX_PRE, 0) => {
            hit(state, attacker, 140);
            let mut guard = 0u8;
            while guard < 20 && state.rng.flip_coin() {
                if !discard_opp_energy(state, attacker) {
                    break;
                }
                guard += 1;
            }
            true
        }
        (REGIGIGAS_PRE, 0) => {
            let tera = card_def(active_id(state, defender)).flags.contains(CardFlags::IS_TERA);
            let d = if tera { 330 } else { 100 };
            hit(state, attacker, d);
            true
        }
        (SHAYMIN_PRE, 0) => {
            hit(state, attacker, 60);
            move_energy_active_to_bench(state, attacker);
            true
        }
        (HAWLUCHA_PRE, 0) => {
            let d = if opp_active_is_ex(state, attacker) { 60 } else { 10 };
            hit(state, attacker, d);
            true
        }
        (NOIVERN_EX_PRE, 0) => {
            hit(state, attacker, 50);
            if bench_n(state, attacker) > 0 {
                primitives::switch_self(state, attacker);
            }
            true
        }
        (BUTTERFREE_JTG, 0) => {
            let mut heads = 0u16;
            for _ in 0..4 {
                if state.rng.flip_coin() {
                    heads += 1;
                }
            }
            hit(state, attacker, 60 * heads);
            if heads >= 2 {
                status(state, defender, SC::PARALYZED);
            }
            true
        }
        (PARAS_JTG, 0) => {
            hit(state, attacker, 10);
            heal_slot(state, attacker, SlotRef::Active, 10);
            true
        }
        (PARASECT_JTG, 1) => {
            let mut heads = 0u16;
            for _ in 0..2 {
                if state.rng.flip_coin() {
                    heads += 1;
                }
            }
            hit(state, attacker, 60 + 30 * heads);
            true
        }
        (KARRABLAST_JTG, 0) => {
            hit(state, attacker, 10);
            state.pending.push(PendingStep::GustSwitch { chooser: defender, target_player: defender });
            true
        }
        (SHELMET_JTG, 0) => {
            hit(state, attacker, 20);
            if state.rng.flip_coin() {
                protect_self(state, attacker, def_id);
            }
            true
        }
        (ACCELGOR_JTG, 0) => {
            hit(state, attacker, 70);
            status(state, defender, SC::CONFUSED);
            status(state, defender, SC::POISONED);
            if bench_n(state, attacker) > 0 {
                primitives::switch_self(state, attacker);
            }
            true
        }
        (DURANT_JTG, 0) => {
            hit(state, attacker, 50);
            if state.rng.flip_coin() {
                discard_opp_energy(state, attacker);
            }
            true
        }
        (FLORAGATO_JTG, 0) => {
            let heads = state.rng.flip_coin();
            hit(state, attacker, if heads { 60 } else { 30 });
            if heads {
                heal_slot(state, attacker, SlotRef::Active, 30);
            }
            true
        }
        (MEOWSCARADA_JTG, 0) => {
            let d = if opp_active_is_ex(state, attacker) { 180 } else { 90 };
            hit(state, attacker, d);
            true
        }
        (NS_DARMANITAN_JTG, 0) => {
            hit(state, attacker, 30 * discard_n_basic_energy(state, defender));
            true
        }
        (NS_DARMANITAN_JTG, 1) => {
            hit(state, attacker, 90);
            discard_attached_n(state, attacker, SlotRef::Active, 60);
            damage_first_bench(state, attacker, 90);
            true
        }
        (VOLCANION_EX_JTG, 0) => {
            hit(state, attacker, 160);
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
        (ARTICUNO_JTG, 0) => {
            attach_basic_from_deck(state, attacker, SlotRef::Active, Some(EnergyType::Water), 2);
            true
        }
        (OCTILLERY_JTG, 0) => {
            hit(state, attacker, 20);
            bounce_opp_energy(state, attacker);
            true
        }
        (WAILORD_JTG, 0) => {
            hit(state, attacker, 10 + 50 * n_energy_typed(state, attacker, SlotRef::Active, EnergyType::Water));
            true
        }
        (REGICE_JTG, 1) => {
            hit(state, attacker, 90);
            damage_bench_all(state, attacker, 10);
            true
        }
        (VELUZA_EX_JTG, 1) => {
            let n = hand_len(state, attacker) as u8;
            let discarded = discard_hand_n(state, attacker, n);
            hit(state, attacker, if discarded > 0 { 240 } else { 120 });
            true
        }
        (IONOS_VOLTORB_JTG, 0) => {
            hit(state, attacker, 20 + 20 * own_energy_total_typed(state, attacker, EnergyType::Lightning));
            true
        }
        (IONOS_ELECTRODE_JTG, 0) => {
            recoil(state, attacker, 100);
            if state.rng.flip_coin() {
                ko_slot(state, defender, SlotRef::Active);
            }
            true
        }
        (NS_JOLTIK_JTG, 0) => {
            let had_tool = discard_tools_opp_active(state, attacker);
            hit(state, attacker, 30);
            if had_tool {
                status(state, defender, SC::PARALYZED);
            }
            true
        }
        (TOGEDEMARU_JTG, 0) => {
            hit(state, attacker, 40);
            if state.rng.flip_coin() {
                protect_self(state, attacker, def_id);
            }
            true
        }
        (LILLIES_CLEFAIRY_EX_JTG, 0) => {
            let n = bench_n(state, attacker) + bench_n(state, defender);
            hit(state, attacker, 20 + 20 * n);
            true
        }
        (ALOLAN_MAROWAK_JTG, 0) => {
            let d = if state.players[attacker as usize].last_ko_turn + 1 == state.turn { 120 } else { 30 };
            hit(state, attacker, d);
            true
        }
        (MR_MIME_JTG, 0) => {
            state.pending.push(PendingStep::ShuffleHandAndDraw { player: attacker, count: hand_len(state, defender) as u8 });
            true
        }
        (METAGROSS_JTG, 1) => {
            let b = bench_by_name(state, attacker, 722) && bench_by_name(state, attacker, 723);
            hit(state, attacker, if b { 280 } else { 130 });
            true
        }
        (NS_SIGILYPH_JTG, 1) => {
            if state.players[attacker as usize].prizes_left() == 1 {
                state.winner = Some(GameOutcome::Winner(attacker));
                state.phase = ct_core::state::GamePhase::Finished;
                state.pending.clear();
            }
            true
        }
        (ORICORIO_JTG, 0) => {
            primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 2, true);
            true
        }
        (LILLIES_COMFEY_JTG, 0) => {
            primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 8, true);
            true
        }
        (LILLIES_COMFEY_JTG, 1) => {
            hit(state, attacker, 30);
            return_self_to_hand(state, attacker, SlotRef::Active);
            true
        }
        (MIMIKYU_EX_JTG, 0) => {
            state.pending.push(PendingStep::PlaceDamageCounters { chooser: attacker, target_player: defender, remaining: 3, bench_only: false });
            state.pending.push(PendingStep::PlaceDamageCounters { chooser: attacker, target_player: defender, remaining: 3, bench_only: false });
            true
        }
        (GRIMMSNARL_JTG, 0) => {
            let rc = card_def(active_id(state, defender)).retreat_cost as u16;
            hit(state, attacker, 50 * rc);
            true
        }
        (SWINUB_JTG, 0) => {
            primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 2, true);
            true
        }
        (MAMOSWINE_EX_JTG, 0) => {
            hit(state, attacker, 180 + 40 * bench_stage2_n(state, attacker));
            true
        }
        (LARVITAR_JTG, 0) => {
            hit(state, attacker, 20);
            if state.rng.flip_coin() {
                discard_opp_energy(state, attacker);
            }
            true
        }
        (REGIROCK_JTG, 0) => {
            hit(state, attacker, 120);
            true
        }
        (ROCKRUFF_JTG, 0) => {
            mill(state, attacker, 1);
            true
        }
        (HOPS_SILICOBRA_JTG, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::Stadium, 1, true);
            true
        }
        (HOPS_SANDACONDA_JTG, 1) => {
            hit(state, attacker, 140);
            damage_own_bench_all(state, attacker, 20);
            true
        }
        (KLAWF_JTG, 0) => {
            let mut heads = 0u8;
            for _ in 0..2 {
                if state.rng.flip_coin() {
                    heads += 1;
                }
            }
            discard_opp_energy_n(state, attacker, heads);
            true
        }
        (PALDEAN_CLODSIRE_EX_JTG, 0) => {
            hit(state, attacker, 60);
            status(state, defender, SC::POISONED);
            cannot_retreat_opp(state, attacker, def_id);
            true
        }
        (NS_PURRLOIN_JTG, 0) => {
            hit(state, attacker, 30);
            shuffle_random_opp_hand_to_deck(state, attacker);
            true
        }
        (BOMBIRDIER_JTG, 1) => {
            discard_attached_n(state, attacker, SlotRef::Active, 60);
            primitives::snipe_any_target(state, attacker, 120);
            true
        }
        (SALAMENCE_EX_JTG, 0) => {
            damage_bench_all(state, attacker, 50);
            true
        }
        (DRUDDIGON_JTG, 0) => {
            hit(state, attacker, 20);
            attach_basic_from_discard(state, attacker, SlotRef::Active, Some(EnergyType::Fire), 1);
            true
        }
        (DUDUNSPARCE_EX_JTG, 0) => {
            let n = opp_bench_ex_n(state, defender) + if opp_active_is_ex(state, attacker) { 1 } else { 0 };
            hit(state, attacker, 60 * n);
            true
        }
        (DUDUNSPARCE_EX_JTG, 1) => {
            hit(state, attacker, 150);
            true
        }
        (KECLEON_JTG, 0) => {
            hit(state, attacker, 80);
            if state.rng.flip_coin() {
                protect_self(state, attacker, def_id);
            }
            true
        }
        (TROPIUS_JTG, 0) => {
            if !state.players[attacker as usize].hand.is_empty() {
                state.pending.push(PendingStep::DrawCards { player: attacker, count: 3 });
                state.pending.push(PendingStep::DiscardHand { player: attacker, remaining: 1 });
            }
            true
        }
        (AUDINO_JTG, 0) => {
            primitives::recover_from_discard_to_hand(state, attacker, CardFilter::Supporter, 1, false);
            true
        }
        (KOMALA_JTG, 0) => {
            hit(state, attacker, 30);
            status(state, attacker, SC::ASLEEP);
            status(state, defender, SC::ASLEEP);
            bonus_next_turn(state, attacker, 100, def_id);
            true
        }
        (HOPS_ROOKIDEE_JTG, 0) => {
            weaken_opp_active(state, attacker, 20, def_id);
            true
        }
        (HOPS_CRAMORANT_JTG, 0) => {
            let left = state.players[defender as usize].prizes_left();
            if left == 3 || left == 4 {
                hit(state, attacker, 120);
            }
            true
        }
        (OINKOLOGNE_JTG, 0) => {
            hit(state, attacker, 50);
            if state.rng.flip_coin() {
                cannot_attack_opp(state, attacker, def_id);
            }
            true
        }
        (ETHANS_PINSIR_DRI, 1) => {
            let d = if state.players[attacker as usize].last_ko_turn + 1 == state.turn { 170 } else { 70 };
            hit(state, attacker, d);
            true
        }
        (YANMA_DRI, 0) => {
            state.pending.push(PendingStep::GustSwitch { chooser: defender, target_player: defender });
            true
        }
        (YANMEGA_EX_DRI, 0) => {
            hit(state, attacker, 210);
            primitives::move_energy_choice(
                state,
                attacker,
                Some(SlotRef::Active),
                None,
                3,
                false,
                None,
            );
            true
        }
        (BRELOOM_DRI, 0) => {
            let mut heads = 0u16;
            while heads < 20 && state.rng.flip_coin() {
                heads += 1;
            }
            hit(state, attacker, 30 + 50 * heads);
            true
        }
        (MOW_ROTOM_DRI, 0) => {
            hit(state, attacker, 20);
            discard_stadium(state);
            true
        }
        (MOW_ROTOM_DRI, 1) => {
            hit(state, attacker, 30 * tools_in_play(state, attacker));
            true
        }
        (CRUSTLE_DRI, 0) => {
            hit(state, attacker, 120);
            true
        }
        (LURANTIS_DRI, 1) => {
            if discard_hand_basic_energy(state, attacker, Some(EnergyType::Grass), 2) == 2 {
                hit(state, attacker, 130);
            }
            true
        }
        (DIPPLIN_DRI, 0) => {
            hit(state, attacker, 50);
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
        (HYDRAPPLE_DRI, 0) => {
            if discard_hand_basic_energy(state, attacker, Some(EnergyType::Grass), 6) == 6 {
                ko_slot(state, defender, SlotRef::Active);
            }
            true
        }
        (DOLLIV_DRI, 0) => {
            primitives::heal_choice(state, attacker, SlotFilter::HasDamage, 40);
            true
        }
        (ARBOLIVA_EX_DRI, 0) => {
            for _ in 0..6 {
                primitives::snipe_any_target(state, attacker, 20);
            }
            true
        }
        (ARBOLIVA_EX_DRI, 1) => {
            hit(state, attacker, 160);
            clear_conditions(state, attacker);
            true
        }
        (RABSCA_EX_DRI, 0) => {
            draw_bottom(state, attacker, 3);
            true
        }
        (RABSCA_EX_DRI, 1) => {
            hit(state, attacker, 20 + 90 * n_energy(state, defender, SlotRef::Active));
            true
        }
        (TEAL_MASK_OGERPON_DRI, 0) => {
            primitives::search_deck_and_attach(state, attacker, CardFilter::BasicEnergyOfType(EnergyType::Grass), SlotFilter::Any, 1, true);
            true
        }
        (ARCANINE_DRI, 1) => {
            let d = if active_type(state, defender) == EnergyType::Darkness { 200 } else { 100 };
            hit(state, attacker, d);
            true
        }
        (TEAM_ROCKETS_MOLTRES_EX_DRI, 1) => {
            if discard_self_special_energy(state, attacker) {
                state.discard_pokemon_slot(defender, SlotRef::Active);
                state.pending.push(PendingStep::RunCheckState);
            }
            true
        }
        (TEAM_ROCKETS_HOUNDOOM_DRI, 0) => {
            status(state, defender, SC::BURNED);
            status(state, defender, SC::CONFUSED);
            true
        }
        (ETHANS_HO_OH_EX_DRI, 0) => {
            hit(state, attacker, 160);
            heal_all_own(state, attacker, 50);
            true
        }
        (BLAZIKEN_DRI, 1) => {
            hit(state, attacker, 120);
            discard_attached_n(state, attacker, SlotRef::Active, 2);
            damage_first_bench(state, attacker, 120);
            true
        }
        (HEAT_ROTOM_DRI, 1) => {
            hit(state, attacker, 30 * tools_in_play(state, attacker));
            true
        }
        (HEARTHFLAME_MASK_OGERPON_DRI, 0) => {
            primitives::search_deck_and_attach(state, attacker, CardFilter::BasicEnergyOfType(EnergyType::Fire), SlotFilter::Any, 1, true);
            true
        }
        (MISTYS_STARMIE_DRI, 0) => {
            let slot = &state.players[attacker as usize].active;
            let evolved_now = slot.played_turn == state.turn && slot.pokemon_stack.len() >= 2;
            hit(state, attacker, if evolved_now { 140 } else { 60 });
            true
        }
        (MISTYS_GYARADOS_DRI, 0) => {
            let mut n = 0u16;
            for _ in 0..7 {
                if let Some(c) = state.players[attacker as usize].deck.pop() {
                    if is_mistys_pokemon(state.cards[c as usize].def_id) {
                        n += 1;
                    }
                    state.players[attacker as usize].discard.push(c);
                }
            }
            hit(state, attacker, 70 * n);
            true
        }
        (MISTYS_LAPRAS_DRI, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::AnyPokemon, 3, true);
            true
        }
        (TEAM_ROCKETS_ARTICUNO_DRI, 0) => {
            let d = if n_special_energy(state, attacker, SlotRef::Active) > 0 { 120 } else { 60 };
            hit(state, attacker, d);
            true
        }
        (CYNTHIAS_FEEBAS_DRI, 0) => {
            hit(state, attacker, 10);
            if state.rng.flip_coin() {
                protect_self(state, attacker, def_id);
            }
            true
        }
        (CYNTHIAS_MILOTIC_DRI, 0) => {
            hit(state, attacker, 60);
            primitives::snipe_any_target(state, attacker, 30);
            primitives::snipe_any_target(state, attacker, 30);
            true
        }
        (GOREBYSS_DRI, 0) => {
            let n = hand_basic_energy_n_typed(state, attacker, EnergyType::Water) as u8;
            attach_basic_from_hand(state, attacker, SlotRef::Active, Some(EnergyType::Water), n);
            hit(state, attacker, 30 * n_energy_typed(state, attacker, SlotRef::Active, EnergyType::Water));
            true
        }
        (FLOATZEL_DRI, 0) => {
            hit(state, attacker, 30);
            discard_opp_energy(state, attacker);
            true
        }
        (ABOMASNOW_DRI, 1) => {
            let d = if n_energy_typed(state, attacker, SlotRef::Active, EnergyType::Grass) >= 2 { 240 } else { 120 };
            hit(state, attacker, d);
            true
        }
        (WASH_ROTOM_DRI, 0) => {
            hit(state, attacker, 20);
            heal_all_own(state, attacker, 10);
            true
        }
        (WASH_ROTOM_DRI, 1) => {
            hit(state, attacker, 30 * tools_in_play(state, attacker));
            true
        }
        (BARRASKEWDA_DRI, 1) => {
            hit(state, attacker, 60);
            if state.rng.flip_coin() {
                protect_self(state, attacker, def_id);
            }
            true
        }
        (CETITAN_EX_DRI, 0) => {
            let d = if discard_stadium(state) { 280 } else { 140 };
            hit(state, attacker, d);
            true
        }
        (DONDOZO_EX_DRI, 1) => {
            hit(state, attacker, 240);
            recoil(state, attacker, 50);
            true
        }
        (WELLSPRING_MASK_OGERPON_DRI, 0) => {
            primitives::search_deck_and_attach(state, attacker, CardFilter::BasicEnergyOfType(EnergyType::Water), SlotFilter::Any, 1, true);
            true
        }
        (ELECTIVIRE_EX_DRI, 0) => {
            primitives::snipe_any_target(state, attacker, 50);
            primitives::snipe_any_target(state, attacker, 50);
            true
        }
        (ELECTIVIRE_EX_DRI, 1) => {
            let d = if n_energy(state, attacker, SlotRef::Active) >= 5 { 280 } else { 180 };
            hit(state, attacker, d);
            true
        }
        (TEAM_ROCKETS_ZAPDOS_DRI, 0) => {
            hit(state, attacker, 30);
            move_opp_energy_to_bench(state, attacker);
            true
        }
        (TEAM_ROCKETS_ZAPDOS_DRI, 1) => {
            let d = if n_special_energy(state, attacker, SlotRef::Active) > 0 { 120 } else { 60 };
            hit(state, attacker, d);
            true
        }
        (TEAM_ROCKETS_MAREEP_DRI, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::Item, 1, true);
            true
        }
        (MANECTRIC_DRI, 1) => {
            hit(state, attacker, 120);
            damage_own_bench_first(state, attacker, 40);
            true
        }
        (ROTOM_DRI, 0) => {
            hit(state, attacker, 20);
            shuffle_random_opp_hand_to_deck(state, attacker);
            true
        }
        (ROTOM_DRI, 1) => {
            hit(state, attacker, 30 * tools_in_play(state, attacker));
            true
        }
        (ZERAORA_DRI, 1) => {
            discard_attached_n(state, attacker, SlotRef::Active, 60);
            let mut b = 0u8;
            while b < MAX_BENCH as u8 {
                if let Some(top) = get_slot(state, defender, SlotRef::Bench(b)).top_card() {
                    if card_def(state.cards[top as usize].def_id).flags.contains(CardFlags::IS_EX) {
                        damage_bench_slot(state, attacker, b, 210);
                        break;
                    }
                }
                b += 1;
            }
            true
        }
        (TEAM_ROCKETS_HYPNO_DRI, 1) => {
            let mut tails = 0u16;
            for _ in 0..bench_n(state, defender) {
                if !state.rng.flip_coin() {
                    tails += 1;
                }
            }
            add_damage(state, defender, SlotRef::Active, 80 * tails);
            true
        }
        (TEAM_ROCKETS_MEWTWO_EX_DRI, 0) => {
            let k = discard_basic_energy_from_bench(state, attacker, 2);
            hit(state, attacker, 160 + 60 * (k as u16));
            true
        }
        (TEAM_ROCKETS_WOBBUFFET_DRI, 0) => {
            let mut moved = 0u16;
            for b in &mut state.players[attacker as usize].bench {
                if let Some(c) = b.top_card() {
                    if is_team_rockets_pokemon(state.cards[c as usize].def_id) && b.damage > 0 {
                        moved = b.damage;
                        b.damage = 0;
                        break;
                    }
                }
            }
            if moved > 0 {
                let d = &mut state.players[defender as usize].active.damage;
                *d = d.saturating_add(moved);
            }
            true
        }
        (STEVENS_BALTOY_DRI, 0) => {
            primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 2, true);
            true
        }
        (STEVENS_CLAYDOL_DRI, 1) => {
            hit(state, attacker, 220);
            discard_attached_n(state, attacker, SlotRef::Active, 60);
            true
        }
        (TEAM_ROCKETS_CHINGLING_DRI, 0) => {
            discard_random_opp(state, attacker);
            true
        }
        (TEAM_ROCKETS_TYRANITAR_DRI, 0) => {
            hit(state, attacker, 180);
            discard_opp_energy(state, attacker);
            true
        }
        (PROBOPASS_DRI, 1) => {
            let d = if state.stadium.is_some() { 140 } else { 70 };
            hit(state, attacker, d);
            true
        }
        (MEDICHAM_DRI, 0) => {
            let same = n_energy(state, attacker, SlotRef::Active) == n_energy(state, defender, SlotRef::Active);
            hit(state, attacker, if same { 170 } else { 50 });
            true
        }
        (REGIROCK_EX_DRI, 0) => {
            attach_basic_from_discard(state, attacker, SlotRef::Active, Some(EnergyType::Fighting), 2);
            true
        }
        (REGIROCK_EX_DRI, 1) => {
            let d = if active_stage(state, defender) == Stage::Stage2 { 280 } else { 140 };
            hit(state, attacker, d);
            true
        }
        (CYNTHIAS_GIBLE_DRI, 0) => {
            hit(state, attacker, 20);
            true
        }
        (CYNTHIAS_GARCHOMP_EX_DRI, 0) => {
            hit(state, attacker, 100);
            primitives::draw_up_to(state, attacker, 6);
            true
        }
        (CYNTHIAS_GARCHOMP_EX_DRI, 1) => {
            hit(state, attacker, 260);
            discard_attached_n(state, attacker, SlotRef::Active, 60);
            true
        }
        (HIPPOPOTAS_DRI, 0) => {
            hit(state, attacker, 10);
            state.pending.push(PendingStep::GustSwitch { chooser: defender, target_player: defender });
            true
        }
        (HIPPOWDON_DRI, 1) => {
            hit(state, attacker, 150);
            damage_damaged_bench_both(state, attacker, 40);
            true
        }
        (ARVENS_TOEDSCRUEL_DRI, 0) => {
            primitives::gust_switch_opponent(state, attacker);
            true
        }
        (CORNERSTONE_MASK_OGERPON_DRI, 0) => {
            primitives::search_deck_and_attach(state, attacker, CardFilter::BasicEnergyOfType(EnergyType::Fighting), SlotFilter::Any, 1, true);
            true
        }
        (TEAM_ROCKETS_ARBOK_DRI, 0) => {
            add_damage(state, defender, SlotRef::Active, 30);
            damage_bench_all(state, attacker, 30);
            true
        }
        (TEAM_ROCKETS_NIDOQUEEN_DRI, 0) => {
            let b = bench_by_name(state, attacker, 1114) || bench_by_name(state, attacker, 53);
            hit(state, attacker, if b { 180 } else { 60 });
            true
        }
        (TEAM_ROCKETS_NIDORINO_DRI, 1) => {
            let d = if state.players[defender as usize].active.damage > 0 { 120 } else { 60 };
            hit(state, attacker, d);
            true
        }
        (TEAM_ROCKETS_NIDOKING_EX_DRI, 0) => {
            hit(state, attacker, 100);
            status(state, defender, SC::POISONED);
            if !state.players[defender as usize].active.is_empty() {
                state.players[defender as usize].active.poison_damage = 80;
            }
            true
        }
        (TEAM_ROCKETS_CROBAT_EX_DRI, 0) => {
            hit(state, attacker, 120);
            return_self_to_hand(state, attacker, SlotRef::Active);
            true
        }
        (TEAM_ROCKETS_MUK_DRI, 0) => {
            hit(state, attacker, 40);
            status(state, defender, SC::CONFUSED);
            cannot_retreat_opp(state, attacker, def_id);
            true
        }
        (TEAM_ROCKETS_MUK_DRI, 1) => {
            hit(state, attacker, 100 * opp_active_condition_n(state, attacker));
            true
        }
        (TEAM_ROCKETS_WEEZING_DRI, 0) => {
            let n = in_play_count_any_name(state, &[128, 1120, 129, 1121]);
            hit(state, attacker, 40 * n);
            true
        }
        (TEAM_ROCKETS_MURKROW_DRI, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::Supporter, 1, true);
            true
        }
        (TEAM_ROCKETS_MURKROW_DRI, 1) => {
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
        (TEAM_ROCKETS_SNEASEL_DRI, 1) => {
            damage_bench_by_its_counters(state, attacker, 20);
            true
        }
        (CYNTHIAS_SPIRITOMB_DRI, 0) => {
            let mut total = 0u16;
            for b in &state.players[attacker as usize].bench {
                if let Some(c) = b.top_card() {
                    if is_cynthias_pokemon(state.cards[c as usize].def_id) {
                        total = total.saturating_add(b.damage);
                    }
                }
            }
            hit(state, attacker, total);
            true
        }
        (MARNIES_PURRLOIN_DRI, 0) => {
            let d = if opp_active_is_ex(state, attacker) { 60 } else { 20 };
            hit(state, attacker, d);
            true
        }
        (MARNIES_LIEPARD_DRI, 0) => {
            let d = if opp_active_is_ex(state, attacker) { 140 } else { 70 };
            hit(state, attacker, d);
            true
        }
        (MARNIES_SCRAGGY_DRI, 0) => {
            hit(state, attacker, 50);
            primitives::choose_attached_card(
                state,
                attacker,
                opponent(attacker),
                SlotRef::Active,
                false,
                true,
                true,
                None,
                false,
                AttachedCardDest::Discard,
            );
            true
        }
        (MARNIES_MORPEKO_DRI, 0) => {
            hit(state, attacker, 20 + 40 * n_energy_typed(state, attacker, SlotRef::Active, EnergyType::Darkness));
            true
        }
        (ARVENS_MABOSSTIFF_EX_DRI, 0) => {
            let d = if state.players[attacker as usize].active.damage == 0 { 150 } else { 30 };
            hit(state, attacker, d);
            true
        }
        (FORRETRESS_DRI, 0) => {
            hit(state, attacker, 20);
            true
        }
        (SKARMORY_DRI, 0) => {
            heal_slot(state, attacker, SlotRef::Active, 50);
            cannot_retreat_self(state, attacker, def_id);
            true
        }
        (STEVENS_SKARMORY_DRI, 1) => {
            primitives::snipe_any_target(state, attacker, 50);
            primitives::snipe_any_target(state, attacker, 50);
            true
        }
        (TAUROS_DRI, 1) => {
            let d = if active_stage(state, defender) != Stage::Basic { 100 } else { 50 };
            hit(state, attacker, d);
            true
        }
        (TEAM_ROCKETS_PORYGON_DRI, 0) => {
            if !state.players[attacker as usize].hand.is_empty() {
                state.pending.push(PendingStep::DiscardHand { player: defender, remaining: 1 });
                state.pending.push(PendingStep::DiscardHand { player: attacker, remaining: 1 });
            }
            true
        }
        (ARVENS_SKWOVET_DRI, 0) => {
            discard_tools_opp_active(state, attacker);
            hit(state, attacker, 10);
            true
        }
        (SQUAWKABILLY_DRI, 0) => {
            hit(state, attacker, 20);
            state.pending.push(PendingStep::GustSwitch { chooser: defender, target_player: defender });
            true
        }
        (SERPERIOR_EX_BLK, 0) => {
            hit(state, attacker, 150);
            primitives::search_deck_to_hand(state, attacker, CardFilter::Any, 3, true);
            true
        }
        (PETILIL_BLK, 0) => {
            if state.rng.flip_coin() {
                protect_self(state, attacker, def_id);
            }
            true
        }
        (LILLIGANT_BLK, 0) => {
            hit(state, attacker, 30);
            if state.rng.flip_coin() {
                status(state, defender, SC::PARALYZED);
                status(state, defender, SC::POISONED);
            } else {
                status(state, defender, SC::CONFUSED);
            }
            true
        }
        (AMOONGUSS_BLK, 0) => {
            let d = if opp_active_condition_n(state, attacker) > 0 { 150 } else { 30 };
            hit(state, attacker, d);
            true
        }
        (VICTINI_BLK, 0) => {
            if bench_n(state, attacker) >= 5 {
                hit(state, attacker, 120);
            }
            true
        }
        (LARVESTA_BLK, 0) => {
            discard_tools_opp_active(state, attacker);
            hit(state, attacker, 10);
            true
        }
        (TIRTOUGA_BLK, 0) => {
            hit(state, attacker, 30 * discard_n_items(state, defender));
            true
        }
        (CUBCHOO_BLK, 0) => {
            hit(state, attacker, 10);
            cannot_attack_opp(state, attacker, def_id);
            true
        }
        (BEARTIC_BLK, 1) => {
            hit(state, attacker, 150);
            cannot_attack_opp(state, attacker, def_id);
            true
        }
        (KYUREM_EX_BLK, 1) => {
            hit(state, attacker, 130);
            let n = prizes_taken(state, defender) as u16;
            let mut b = 0u8;
            while b < MAX_BENCH as u8 {
                damage_bench_slot(state, attacker, b, 10 * n);
                b += 1;
            }
            true
        }
        (EMOLGA_BLK, 0) => {
            primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 2, true);
            true
        }
        (THUNDURUS_BLK, 0) => {
            attach_basic_from_deck(state, attacker, SlotRef::Active, Some(EnergyType::Lightning), 1);
            true
        }
        (ZEKROM_EX_BLK, 1) => {
            hit(state, attacker, 130 + 50 * prizes_taken(state, defender));
            recoil(state, attacker, 30);
            true
        }
        (MUNNA_BLK, 0) => {
            self_status(state, attacker, SC::ASLEEP);
            heal_slot(state, attacker, SlotRef::Active, 30);
            true
        }
        (REUNICLUS_BLK, 1) => {
            hit(state, attacker, 40 + 40 * in_play_evolution_n(state, attacker));
            true
        }
        (ELGYEM_BLK, 0) => {
            move_opp_energy_to_bench(state, attacker);
            true
        }
        (BEHEEYEM_BLK, 1) => {
            hit(state, attacker, 80 + 30 * n_energy(state, defender, SlotRef::Active));
            true
        }
        (MELOETTA_EX_BLK, 0) => {
            hit(state, attacker, 30);
            bonus_next_turn(state, attacker, 80, def_id);
            true
        }
        (EXCADRILL_EX_BLK, 1) => {
            hit(state, attacker, 200);
            true
        }
        (CONKELDURR_BLK, 0) => {
            let mut heads = 0u16;
            for _ in 0..2 {
                if state.rng.flip_coin() {
                    heads += 1;
                }
            }
            hit(state, attacker, 100 + 50 * heads);
            true
        }
        (THROH_BLK, 0) => {
            let rc = card_def(active_id(state, defender)).retreat_cost as u16;
            hit(state, attacker, 120u16.saturating_sub(30 * rc));
            true
        }
        (LANDORUS_BLK, 0) => {
            attach_basic_from_discard(state, attacker, SlotRef::Active, Some(EnergyType::Fighting), 1);
            true
        }
        (LANDORUS_BLK, 1) => {
            hit(state, attacker, 110);
            damage_own_bench_all(state, attacker, 10);
            true
        }
        (WHIRLIPEDE_BLK, 0) => {
            let d = if state.players[defender as usize].active.conditions.has(SC::POISONED) { 90 } else { 30 };
            hit(state, attacker, d);
            true
        }
        (SCOLIPEDE_BLK, 0) => {
            let d = if state.players[defender as usize].active.conditions.has(SC::POISONED) { 180 } else { 90 };
            hit(state, attacker, d);
            true
        }
        (SANDILE_BLK, 0) => {
            hit(state, attacker, 10);
            state.pending.push(PendingStep::DiscardHand { player: defender, remaining: 1 });
            true
        }
        (KROKOROK_BLK, 0) => {
            hit(state, attacker, 40);
            state.pending.push(PendingStep::DiscardHand { player: defender, remaining: 2 });
            true
        }
        (KROOKODILE_BLK, 0) => {
            hit(state, attacker, 60);
            state.pending.push(PendingStep::DiscardHand { player: defender, remaining: 2 });
            true
        }
        (KROOKODILE_BLK, 1) => {
            let d = if hand_len(state, defender) <= 3 { 240 } else { 120 };
            hit(state, attacker, d);
            true
        }
        (BISHARP_BLK, 1) => {
            let d = if state.players[defender as usize].active.damage > 0 { 120 } else { 60 };
            hit(state, attacker, d);
            true
        }
        (COBALION_BLK, 0) => {
            hit(state, attacker, 20);
            discard_opp_special_energy(state, attacker);
            true
        }
        (COBALION_BLK, 1) => {
            let d = if slot_has_tool(state, attacker, SlotRef::Active) { 120 } else { 80 };
            hit(state, attacker, d);
            true
        }
        (AXEW_BLK, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::BasicEnergy, 2, true);
            true
        }
        (HAXORUS_BLK, 0) => {
            let d = if active_stage(state, defender) != Stage::Basic { 160 } else { 80 };
            hit(state, attacker, d);
            true
        }
        (HAXORUS_BLK, 1) => {
            if active_stage(state, defender) == Stage::Basic {
                ko_slot(state, defender, SlotRef::Active);
            }
            true
        }
        (TRANQUILL_BLK, 0) => {
            if state.rng.flip_coin() {
                hit(state, attacker, 40);
                protect_self(state, attacker, def_id);
            }
            true
        }
        (UNFEZANT_BLK, 1) => {
            hit(state, attacker, 120);
            if state.rng.flip_coin() {
                protect_self(state, attacker, def_id);
            }
            true
        }
        (AUDINO_BLK, 0) => {
            hit(state, attacker, 30);
            primitives::draw_up_to(state, attacker, 6);
            true
        }
        (LEAVANNY_WHT, 0) => {
            heal_basic_own(state, attacker, 100);
            true
        }
        (WHIMSICOTT_EX_WHT, 0) => {
            primitives::search_deck_and_attach(state, attacker, CardFilter::BasicEnergy, SlotFilter::Any, 3, true);
            true
        }
        (WHIMSICOTT_EX_WHT, 1) => {
            hit(state, attacker, 50 * hand_trainer_n(state, defender));
            true
        }
        (SAWSBUCK_WHT, 0) => {
            hit(state, attacker, 50);
            state.pending.push(PendingStep::GustSwitch { chooser: defender, target_player: defender });
            true
        }
        (ACCELGOR_WHT, 0) => {
            hit(state, attacker, 50);
            if state.rng.flip_coin() {
                discard_opp_energy(state, attacker);
            }
            true
        }
        (VIRIZION_WHT, 0) => {
            hit(state, attacker, 30);
            heal_slot(state, attacker, SlotRef::Active, 30);
            true
        }
        (LITWICK_WHT, 0) => {
            mill(state, attacker, 1);
            true
        }
        (CHANDELURE_WHT, 0) => {
            let d = if discard_n_basic_energy_typed(state, attacker, EnergyType::Fire) >= 10 { 150 } else { 50 };
            hit(state, attacker, d);
            true
        }
        (CHANDELURE_WHT, 1) => {
            hit(state, attacker, 180);
            discard_attached_n(state, attacker, SlotRef::Active, 60);
            true
        }
        (HEATMOR_WHT, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::BasicEnergyOfType(EnergyType::Fire), 3, true);
            true
        }
        (RESHIRAM_EX_WHT, 1) => {
            hit(state, attacker, 130 + 50 * prizes_taken(state, defender));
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
            true
        }
        (BASCULIN_WHT, 1) => {
            if state.players[defender as usize].active.damage > 0 {
                hit(state, attacker, 50);
            }
            true
        }
        (DUCKLETT_WHT, 0) => {
            primitives::choose_attached_card(
                state,
                attacker,
                opponent(attacker),
                SlotRef::Active,
                false,
                true,
                true,
                Some(EnergyType::Fire),
                false,
                AttachedCardDest::Discard,
            );
            true
        }
        (VANILLUXE_WHT, 1) => {
            let mut heads = 0u16;
            for _ in 0..2 {
                if state.rng.flip_coin() {
                    heads += 1;
                }
            }
            hit(state, attacker, 90 * heads);
            if heads >= 1 {
                status(state, defender, SC::PARALYZED);
            }
            true
        }
        (KELDEO_EX_WHT, 0) => {
            let d = if retreated_or_switched_in(state, attacker) { 120 } else { 30 };
            hit(state, attacker, d);
            true
        }
        (KELDEO_EX_WHT, 1) => {
            hit(state, attacker, 120);
            true
        }
        (GALVANTULA_WHT, 0) => {
            let k = discard_typed_energy_n(state, attacker, SlotRef::Active, EnergyType::Lightning, 60);
            hit(state, attacker, 50 * (k as u16));
            true
        }
        (STUNFISK_WHT, 0) => {
            let d = if n_energy_typed(state, attacker, SlotRef::Active, EnergyType::Fighting) > 0 { 40 } else { 20 };
            hit(state, attacker, d);
            true
        }
        (SWOOBAT_WHT, 0) => {
            return_bench_to_hand(state, attacker);
            true
        }
        (SIGILYPH_WHT, 1) => {
            primitives::snipe_any_target(state, attacker, 70);
            true
        }
        (COFAGRIGUS_WHT, 0) => {
            move_bench_damage_to_opp_active(state, attacker);
            true
        }
        (GOTHITELLE_WHT, 0) => {
            let d = if hand_len(state, attacker) == hand_len(state, defender) { 180 } else { 90 };
            hit(state, attacker, d);
            true
        }
        (FRILLISH_WHT, 0) => {
            hit(state, attacker, 20);
            primitives::apply_item_lock_next_turn(state, attacker, def_id);
            true
        }
        (JELLICENT_EX_WHT, 0) => {
            let d = if n_energy(state, attacker, SlotRef::Active) >= 4 { 160 } else { 80 };
            hit(state, attacker, d);
            true
        }
        (BOLDORE_WHT, 0) => {
            let d = if slot_resists(state, defender, SlotRef::Active, EnergyType::Fighting) { 80 } else { 30 };
            hit(state, attacker, d);
            true
        }
        (GIGALITH_WHT, 0) => {
            hit(state, attacker, 20 * bench_damage_typed(state, attacker, EnergyType::Fighting));
            true
        }
        (SAWK_WHT, 1) => {
            if opp_active_is_ex(state, attacker) {
                add_damage(state, defender, SlotRef::Active, 90);
            }
            true
        }
        (ARCHEN_WHT, 0) => {
            let mut heads = 0u16;
            for _ in 0..2 {
                if state.rng.flip_coin() {
                    heads += 1;
                }
            }
            hit(state, attacker, 30 + 30 * heads);
            true
        }
        (MIENSHAO_WHT, 1) => {
            hit(state, attacker, 80);
            true
        }
        (TERRAKION_WHT, 0) => {
            let d = if state.players[attacker as usize].last_ko_turn + 1 == state.turn { 130 } else { 50 };
            hit(state, attacker, d);
            true
        }
        (PURRLOIN_WHT, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::AnyPokemon, 3, true);
            true
        }
        (LIEPARD_WHT, 0) => {
            hit(state, attacker, 50);
            discard_random_opp(state, attacker);
            true
        }
        (SCRAFTY_WHT, 0) => {
            let mut heads = 0u16;
            for _ in 0..in_play_count_type(state, attacker, EnergyType::Darkness) {
                if state.rng.flip_coin() {
                    heads += 1;
                }
            }
            hit(state, attacker, 60 * heads);
            true
        }
        (FERROTHORN_WHT, 0) => {
            primitives::snipe_any_target(state, attacker, 20 * n_energy(state, attacker, SlotRef::Active));
            true
        }
        (DURANT_WHT, 0) => {
            let d = if bench_by_name(state, attacker, 613) { 40 } else { 20 };
            hit(state, attacker, d);
            true
        }
        (DRUDDIGON_WHT, 0) => {
            hit(state, attacker, 40);
            true
        }
        (PATRAT_WHT, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::Item, 1, true);
            true
        }
        (HERDIER_WHT, 0) => {
            state.pending.push(PendingStep::GustSwitch { chooser: defender, target_player: defender });
            true
        }
        (STOUTLAND_WHT, 0) => {
            let mut heads = 0u8;
            for _ in 0..3 {
                if state.rng.flip_coin() {
                    heads += 1;
                }
            }
            primitives::recover_from_discard_to_hand(state, attacker, CardFilter::PokemonOrBasicEnergy, heads, true);
            true
        }
        (STOUTLAND_WHT, 1) => {
            let d = if n_special_energy(state, attacker, SlotRef::Active) > 0 { 200 } else { 100 };
            hit(state, attacker, d);
            true
        }
        (BOUFFALANT_EX_WHT, 0) => {
            let d = if opp_active_is_ex(state, attacker) { 200 } else { 100 };
            hit(state, attacker, d);
            true
        }
        (TORNADUS_WHT, 0) => {
            attach_basic_from_hand(state, attacker, SlotRef::Active, None, 1);
            true
        }
        (TORNADUS_WHT, 1) => {
            hit(state, attacker, 100);
            move_energy_active_to_bench(state, attacker);
            true
        }
        (MIMIKYU_EX_PRSV, 0) => {
            hit(state, attacker, 30);
            if bench_n(state, attacker) > 0 {
                primitives::switch_self(state, attacker);
            }
            true
        }
        (ARCANINE_PRSV, 0) => {
            hit(state, attacker, 30);
            if state.rng.flip_coin() {
                discard_opp_energy(state, attacker);
            }
            true
        }
        (DONDOZO_PRSV, 1) => {
            let mut heads = 0u8;
            for _ in 0..2 {
                if state.rng.flip_coin() {
                    heads += 1;
                }
            }
            hit(state, attacker, if heads == 2 { 200 } else { 100 });
            true
        }
        (AMPHAROS_EX_PRSV, 1) => {
            hit(state, attacker, 240);
            discard_attached_n(state, attacker, SlotRef::Active, 2);
            true
        }
        (CYCLIZAR_EX_PRSV, 0) => {
            hit(state, attacker, 30);
            attach_basic_from_deck(state, attacker, SlotRef::Active, None, 1);
            true
        }
        (TINKATINK_PRSV, 0) => {
            hit(state, attacker, 10);
            if state.rng.flip_coin() {
                discard_opp_energy(state, attacker);
            }
            true
        }
        (PAWMI_PRSV, 0) => {
            hit(state, attacker, 20);
            if state.rng.flip_coin() {
                discard_opp_energy(state, attacker);
            }
            true
        }
        (PALDEAN_WOOPER_PRSV, 0) => {
            status(state, defender, SC::POISONED);
            self_status(state, attacker, SC::POISONED);
            true
        }
        (HOUNDSTONE_PRSV, 0) => {
            primitives::recover_from_discard_to_hand(state, attacker, CardFilter::Item, 2, true);
            true
        }
        (EEVEE_PRSV, 0) => {
            primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 1, true);
            true
        }
        (GRENINJA_EX_PRSV, 0) => {
            primitives::snipe_any_target(state, attacker, 40);
            true
        }
        (GRENINJA_EX_PRSV, 1) => {
            let d = if state.players[defender as usize].active.damage > 0 { 240 } else { 120 };
            hit(state, attacker, d);
            true
        }
        (CETITAN_PRSV, 0) => {
            hit(state, attacker, 30);
            damage_bench_all(state, attacker, 10);
            true
        }
        (PIKACHU_WITH_GREY_FELT_HAT_PRSV, 0) => {
            primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 1, true);
            true
        }
        (MABOSSTIFF_EX_PRSV, 0) => {
            hit(state, attacker, 30);
            weaken_opp_active(state, attacker, 50, def_id);
            true
        }
        (MABOSSTIFF_EX_PRSV, 1) => {
            let d = if own_bench_has_damage(state, attacker) { 220 } else { 100 };
            hit(state, attacker, d);
            true
        }
        (BELLIBOLT_PRSV, 1) => {
            let k = discard_typed_energy_n(state, attacker, SlotRef::Active, EnergyType::Lightning, 2);
            hit(state, attacker, 10 + 80 * (k as u16));
            true
        }
        (CLEFFA_PRSV, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::BasicEnergy, 2, true);
            true
        }
        (CYCLIZAR_PRSV, 0) => {
            let mut heads = 0u8;
            while heads < 20 && state.rng.flip_coin() {
                heads += 1;
            }
            primitives::draw_cards(state, attacker, heads);
            true
        }
        (GRAFAIAI_EX_PRSV, 1) => {
            hit(state, attacker, 180);
            status(state, defender, SC::POISONED);
            true
        }
        (PIKACHU_PRSV, 0) => {
            let mut heads = 0u16;
            while heads < 20 && state.rng.flip_coin() {
                heads += 1;
            }
            hit(state, attacker, 30 + 30 * heads);
            true
        }
        (PIKACHU_PRSV_190, 0) => {
            let mut heads = 0u16;
            while heads < 20 && state.rng.flip_coin() {
                heads += 1;
            }
            hit(state, attacker, 30 + 30 * heads);
            true
        }
        (ODDISH_PRSV, 1) => {
            let rc = card_def(active_id(state, defender)).retreat_cost as u16;
            hit(state, attacker, 20 * rc);
            true
        }
        (ARMAROUGE_EX_PRSV, 0) => {
            hit(state, attacker, 200);
            discard_opp_energy_typed(state, attacker, EnergyType::Fire);
            true
        }
        (REVAVROOM_PRSV, 0) => {
            if state.rng.flip_coin() {
                discard_opp_energy(state, attacker);
            }
            true
        }
        (REVAVROOM_PRSV, 1) => {
            let d = if hand_len(state, attacker) > hand_len(state, defender) { 150 } else { 70 };
            hit(state, attacker, d);
            true
        }
        (PECHARUNT_PRSV, 0) => {
            hit(state, attacker, 10);
            status(state, defender, SC::POISONED);
            // Toxic Subjugation: +5 damage counters (50) during Checkup while Pecharunt is Active.
            state.players[defender as usize].active.poison_damage = 60;
            cannot_retreat_opp(state, attacker, def_id);
            true
        }
        (TINKATON_PRSV, 0) => {
            hit(state, attacker, 40);
            discard_random_opp(state, attacker);
            true
        }
        (WOOPER_PRSV, 0) => {
            primitives::shuffle_from_discard_to_deck(state, attacker, CardFilter::BasicEnergyOfType(EnergyType::Water), 3);
            true
        }
        (QUAGSIRE_PRSV, 1) => {
            let n = mill_count_energy(state, attacker, 3);
            hit(state, attacker, 80 * n);
            true
        }
        (PACHIRISU_PRSV, 0) => {
            let mut heads = 0u8;
            for _ in 0..3 {
                if state.rng.flip_coin() {
                    heads += 1;
                }
            }
            if let Some(b) = first_bench_idx(state, attacker) {
                attach_basic_from_discard(state, attacker, SlotRef::Bench(b), Some(EnergyType::Lightning), heads);
            }
            true
        }
        (HOUNDSTONE_EX_PRSV, 0) => {
            let mut heads = 0u16;
            while heads < 20 && state.rng.flip_coin() {
                heads += 1;
            }
            hit(state, attacker, 100 + 20 * heads);
            true
        }
        (FLAREON_PRSV, 0) => {
            hit(state, attacker, 30);
            if state.rng.flip_coin() {
                discard_opp_energy(state, attacker);
            }
            true
        }
        (FLAREON_PRSV, 1) => {
            let d = if opp_active_is_ex(state, attacker) { 180 } else { 90 };
            hit(state, attacker, d);
            true
        }
        (VAPOREON_PRSV, 1) => {
            let d = if opp_active_is_ex(state, attacker) { 180 } else { 90 };
            hit(state, attacker, d);
            true
        }
        (JOLTEON_PRSV, 0) => {
            primitives::snipe_any_target(state, attacker, 30);
            true
        }
        (JOLTEON_PRSV, 1) => {
            let d = if opp_active_is_ex(state, attacker) { 180 } else { 90 };
            hit(state, attacker, d);
            true
        }
        (LEAFEON_PRSV, 0) => {
            if let Some(b) = first_bench_idx(state, attacker) {
                let n = attach_basic_from_hand(state, attacker, SlotRef::Bench(b), Some(EnergyType::Grass), 1);
                if n > 0 {
                    heal_slot(state, attacker, SlotRef::Bench(b), u16::MAX);
                }
            }
            true
        }
        (SYLVEON_PRSV, 0) => {
            if state.rng.flip_coin() {
                shuffle_opp_bench_to_deck(state, attacker, 1);
            }
            true
        }
        (KYOGRE_EX_PRSV, 0) => {
            hit(state, attacker, 80);
            state.pending.push(PendingStep::GustSwitch { chooser: defender, target_player: defender });
            true
        }
        (XERNEAS_EX_PRSV, 1) => {
            let d = if opp_active_is_ex(state, attacker) { 220 } else { 120 };
            hit(state, attacker, d);
            true
        }
        (DIALGA_EX_PRSV, 1) => {
            hit(state, attacker, 100 + 20 * n_energy_typed(state, attacker, SlotRef::Active, EnergyType::Metal));
            true
        }
        (NS_DARMANITAN_PRSV, 0) => {
            hit(state, attacker, 30 * discard_n_basic_energy(state, defender));
            true
        }
        (NS_DARMANITAN_PRSV, 1) => {
            hit(state, attacker, 90);
            discard_attached_n(state, attacker, SlotRef::Active, 60);
            damage_first_bench(state, attacker, 90);
            true
        }
        (LILLIES_CLEFAIRY_EX_PRSV, 0) => {
            let n = bench_n(state, attacker) + bench_n(state, defender);
            hit(state, attacker, 20 + 20 * n);
            true
        }
        (KORAIDON_EX_PRSV, 1) => {
            let d = if own_bench_has_damage(state, attacker) { 220 } else { 100 };
            hit(state, attacker, d);
            true
        }
        (ZACIAN_EX_PRSV, 0) => {
            hit(state, attacker, 20);
            attach_basic_from_deck(state, attacker, SlotRef::Active, Some(EnergyType::Metal), 1);
            true
        }
        (ZARUDE_PRSV, 0) => {
            primitives::search_deck_to_hand(state, attacker, CardFilter::BasicEnergyOfType(EnergyType::Grass), 3, true);
            true
        }
        (ZEBSTRIKA_PRSV, 0) => {
            primitives::discard_hand_and_draw(state, attacker, 6);
            true
        }
        (KANGASKHAN_PRSV, 0) => {
            primitives::search_deck_to_bench(state, attacker, CardFilter::BasicPokemon, 1, true);
            true
        }
        (MARNIES_MORPEKO_PRSV, 0) => {
            hit(state, attacker, 20 + 40 * n_energy_typed(state, attacker, SlotRef::Active, EnergyType::Darkness));
            true
        }
        (VICTINI_PRSV, 0) => {
            if bench_n(state, attacker) >= 5 {
                hit(state, attacker, 120);
            }
            true
        }
        (THUNDURUS_PRSV, 0) => {
            attach_basic_from_deck(state, attacker, SlotRef::Active, Some(EnergyType::Lightning), 1);
            true
        }
        (TORNADUS_PRSV, 0) => {
            attach_basic_from_hand(state, attacker, SlotRef::Active, None, 1);
            true
        }
        (TORNADUS_PRSV, 1) => {
            hit(state, attacker, 100);
            move_energy_active_to_bench(state, attacker);
            true
        }
        (GOTHITELLE_PRSV, 0) => {
            let d = if hand_len(state, attacker) == hand_len(state, defender) { 180 } else { 90 };
            hit(state, attacker, d);
            true
        }
        (REUNICLUS_PRSV, 1) => {
            hit(state, attacker, 40 + 40 * in_play_evolution_n(state, attacker));
            true
        }
        (FERALIGATR_PRSV, 0) => {
            hit(state, attacker, 140);
            if state.rng.flip_coin() {
                protect_self(state, attacker, def_id);
            }
            true
        }
        (DEDENNE_SSP, 0) => {
            recover_first_trainer_to_hand(state, attacker);
            true
        }
        (TATSUGIRI_EX_SSP, 1) => {
            let space = state.players[attacker as usize]
                .first_empty_bench()
                .map(|_| (state.players[attacker as usize].bench_limit as u8).saturating_sub(bench_n(state, attacker) as u8))
                .unwrap_or(0);
            bench_pokemon_from_top_deck(state, attacker, 10, space);
            true
        }
        (BRAVIARY_SSP, 0) => {
            if switch_opp_active_direct(state, attacker) {
                hit(state, attacker, 40);
            }
            true
        }
        (PRIMEAPE_DRI, 0) => {
            if switch_opp_active_direct(state, attacker) {
                hit(state, attacker, 30);
            }
            true
        }
        (CRYOGONAL_BLK, 0) => {
            if switch_opp_active_direct(state, attacker) {
                hit(state, attacker, 20);
            }
            true
        }
        (BANETTE_JTG, 0) => {
            for _ in 0..3 {
                if !shuffle_random_opp_hand_to_deck(state, attacker) {
                    break;
                }
            }
            true
        }
        (DWEBBLE_DRI, 0) => {
            primitives::search_deck_evolve(state, attacker, SlotRef::Active);
            true
        }
        (TEAM_ROCKETS_PUPITAR_DRI, 0) => {
            hit(state, attacker, 30);
            primitives::search_deck_evolve(state, attacker, SlotRef::Active);
            true
        }
        (ETHANS_MAGCARGO_DRI, 0) => {
            let k = discard_typed_energy_n(state, attacker, SlotRef::Active, EnergyType::Fire, 5);
            hit(state, attacker, 70 * (k as u16));
            true
        }
        (TEAM_ROCKETS_ORBEETLE_DRI, 0) => {
            hit(state, attacker, 40 + 40 * n_energy(state, defender, SlotRef::Active));
            true
        }
        (TEAM_ROCKETS_RATICATE_DRI, 0) => {
            hit(state, attacker, 90);
            let mut tails = 0u8;
            for _ in 0..2 {
                if !state.rng.flip_coin() {
                    tails += 1;
                }
            }
            if tails == 2 {
                recoil(state, attacker, 90);
            }
            true
        }
        (TEAM_ROCKETS_MEOWTH_DRI, 0) => {
            shuffle_random_opp_hand_to_deck(state, attacker);
            true
        }
        (SCRAFTY_PRSV, 0) => {
            let n = bench_n(state, attacker) as u8;
            if n > 0 {
                primitives::search_deck_to_hand(state, attacker, CardFilter::Any, n, true);
            }
            true
        }
        (GRAFAIAI_SSP, 0) => {
            attach_basic_from_discard(state, defender, SlotRef::Active, None, 3);
            true
        }
        (MAUSHOLD_SSP, 0) => {
            bench_from_deck_by_names(state, attacker, &[297, 630], 2);
            true
        }
        (TEAM_ROCKETS_PORYGON2_DRI, 0) => {
            let n = count_discard_by_names(state, attacker, &[2094, 2095, 2098, 2100, 2101]);
            hit(state, attacker, 20 * n);
            true
        }
        (TEAM_ROCKETS_PORYGON_Z_DRI, 0) => {
            let n = count_discard_by_names(state, attacker, &[2094, 2095, 2098, 2100, 2101]);
            hit(state, attacker, 20 * n);
            true
        }
        (TYMPOLE_BLK, 0) => {
            let n = in_play_count_defs(state, attacker, &[TYMPOLE_BLK, PALPITOAD_BLK, SEISMITOAD_BLK]);
            hit(state, attacker, 20 * n);
            true
        }
        (PALPITOAD_BLK, 0) => {
            let n = in_play_count_defs(state, attacker, &[TYMPOLE_BLK, PALPITOAD_BLK, SEISMITOAD_BLK]);
            hit(state, attacker, 40 * n);
            true
        }
        (SEISMITOAD_BLK, 0) => {
            let n = in_play_count_defs(state, attacker, &[TYMPOLE_BLK, PALPITOAD_BLK, SEISMITOAD_BLK]);
            hit(state, attacker, 70 * n);
            true
        }
        (MUSHARNA_BLK, 0) => {
            hand_from_deck_by_names(state, attacker, &[2187], 8);
            true
        }
        (DUOSION_BLK, 0) => {
            evolve_from_deck(state, attacker, SlotRef::Active);
            true
        }
        (REUNICLUS_BLK, 0) => {
            evolve_bench_from_deck(state, attacker);
            true
        }
        (REUNICLUS_PRSV, 0) => {
            evolve_bench_from_deck(state, attacker);
            true
        }
        (TEAM_ROCKETS_NIDORINA_DRI, 0) => {
            evolve_typed_from_deck(state, attacker, EnergyType::Darkness, 2);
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
        // Conkeldurr (BLK 49) Craftsmanship: +40 HP for each {F} Energy attached.
        CONKELDURR_BLK => {
            hp = hp.saturating_add(40 * n_energy_typed(state, owner, slot, EnergyType::Fighting));
        }
        _ => {}
    }
    // Ludicolo (JTG 37) Vibrant Dance: all of your Pokémon get +40 HP.
    if in_play_by_def(state, owner, LUDICOLO_JTG) {
        hp = hp.saturating_add(40);
    }
    hp
}

pub fn query_retreat_cost(state: &GameState, player: PlayerId, cost: u8) -> u8 {
    let top = match state.players[player as usize].active.top_card() {
        Some(c) => c,
        None => return cost,
    };
    let def_id = state.cards[top as usize].def_id;
    // Latias ex (SSP 76) Skyliner: your Basic Pokémon in play have no Retreat Cost.
    if in_play_by_def(state, player, LATIAS_EX_SSP)
        && card_def(def_id).stage == Stage::Basic
    {
        return 0;
    }
    match def_id {
        // Latias (PR-SV 139) Mist Float: no Retreat Cost with a {P} Energy attached.
        LATIAS_PRSV => {
            if n_energy_typed(state, player, SlotRef::Active, EnergyType::Psychic) > 0 {
                return 0;
            }
        }
        // Ethan's Magcargo (DRI 36) Melt Away: no Energy attached -> no Retreat Cost.
        ETHANS_MAGCARGO_DRI => {
            if state.players[player as usize].active.energies.is_empty() {
                return 0;
            }
        }
        _ => {}
    }
    // Toedscruel (JTG 89) Secret Forest Path: Active's Retreat Cost is {C}{C} less.
    if in_play_by_def(state, player, TOEDSCRUEL_JTG) {
        return cost.saturating_sub(2);
    }
    cost
}

#[inline]
const fn is_cynthias_pokemon(id: CardDefId) -> bool {
    matches!(id, 1933 | 1934 | 1977 | 1978 | 2027 | 2028 | 2029 | 2054)
}

#[inline]
const fn is_hops_pokemon(id: CardDefId) -> bool {
    matches!(
        id,
        1857 | 1858 | 1879 | 1882 | 1888 | 1904 | 1905 | 1906 | 1907 | 1909 | 2346 | 2353 | 2640
            | 2651 | 2652
    )
}

#[inline]
const fn is_mistys_pokemon(id: CardDefId) -> bool {
    matches!(id, 1970 | 1971 | 1972 | 1973 | 1974 | 1975)
}

#[inline]
const fn is_team_rockets_pokemon(id: CardDefId) -> bool {
    matches!(
        id,
        1941 | 1945 | 1946 | 1956 | 1962 | 1963 | 1976 | 1995 | 1997..=1999 | 2004..=2007
            | 2010 | 2012..=2014 | 2019..=2021 | 2037..=2053 | 2072..=2075 | 2078..=2080
            | 2642 | 2643 | 2654 | 2655 | 2669 | 2693
    )
}

pub fn query_outgoing_damage_bonus(state: &GameState, attacker: PlayerId, bonus: i16) -> i16 {
    let mut bonus = bonus;
    let atk_id = active_id(state, attacker);
    // Serperior ex (BLK 3) Regal Cheer: attacks used by your Pokémon do 20 more.
    if in_play_by_def(state, attacker, SERPERIOR_EX_BLK) {
        bonus = bonus.saturating_add(20);
    }
    // Lilligant (JTG 7) Sunny Day: {G} and {R} attacks do 20 more.
    if in_play_by_def(state, attacker, LILLIGANT_JTG) {
        let t = active_type(state, attacker);
        if t == EnergyType::Grass || t == EnergyType::Fire {
            bonus = bonus.saturating_add(20);
        }
    }
    // Annihilape (DRI 92) Lose Cool: 2+ damage counters -> +120.
    if atk_id == ANNIHILAPE_DRI && state.players[attacker as usize].active.damage >= 20 {
        bonus = bonus.saturating_add(120);
    }
    // Cynthia's Roserade (DRI 184) Glorious Cheer: +30 per Roserade for Cynthia's Pokémon.
    if is_cynthias_pokemon(atk_id) {
        let p = &state.players[attacker as usize];
        let mut cnt = 0i16;
        if p.active.top_card().is_some_and(|c| state.cards[c as usize].def_id == 1934) {
            cnt += 1;
        }
        for b in &p.bench {
            if b.top_card().is_some_and(|c| state.cards[c as usize].def_id == 1934) {
                cnt += 1;
            }
        }
        bonus = bonus.saturating_add(cnt * 30);
    }
    // Miltank (PAR 147) Lively Tackle: +90 if this Pokémon was healed this turn.
    if atk_id == MILTANK_PAR
        && get_slot(state, attacker, SlotRef::Active).healed_turn == state.turn
    {
        bonus = bonus.saturating_add(90);
    }
    // Ethan's Typhlosion (DRI 34): +60 per Ethan's Adventure in the discard pile.
    if atk_id == ETHANS_TYPHLOSION_DRI {
        let n = state.players[attacker as usize]
            .discard
            .as_slice()
            .iter()
            .filter(|&&c| {
                card_def(state.cards[c as usize].def_id).name_id == ETHANS_ADVENTURE_NAME_ID
            })
            .count() as i16;
        bonus = bonus.saturating_add(n.saturating_mul(60));
    }
    // Hop's Snorlax (JTG 117 / SVP 184) Extra Helpings: +30 (non-stacking) for Hop's Pokémon.
    if is_hops_pokemon(atk_id)
        && (in_play_by_def(state, attacker, 1888) || in_play_by_def(state, attacker, 2346))
    {
        bonus = bonus.saturating_add(30);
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
        SMOOCHUM_SSP,
        LATIOS_SSP,
        UXIE_SSP,
        AZELF_SSP,
        MESPRIT_SSP,
        FLITTLE_SSP,
        GIMMIGHOUL_SSP,
        TRAPINCH_SSP,
        GLIMMET_SSP,
        PASSIMIAN_SSP,
        LANDORUS_SSP,
        ORICORIO_SSP,
    ];

    fn shard_deck() -> [CardDefId; 60] {
        let mut d = [CARD_PSYCHIC_ENERGY; 60];
        for (i, &id) in DECK_BASICS.iter().enumerate() {
            for k in 0..4 {
                d[i * 4 + k] = id;
            }
        }
        d
    }

    /// Finish the opening setup with deterministic choices.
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

    /// Put a Basic Pokémon on player `p`'s first empty Bench slot (conservation-safe).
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
        g.cards[card as usize].def_id = SMOOCHUM_SSP;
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

    /// Stock the hand with `n` Basic Energy of every available type.
    fn stock_hand_energy(g: &mut GameState, p: PlayerId, n: u8) {
        for t in 0..EnergyType::COUNT {
            let et = [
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
            ][t];
            let Some(def) = energy_def_for(et) else { continue };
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

    /// Stock the discard pile with `n` Basic Energy of every available type plus Basics.
    fn stock_discard_energy(g: &mut GameState, p: PlayerId, n: u8) {
        for t in 0..EnergyType::COUNT {
            let et = [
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
            ][t];
            let Some(def) = energy_def_for(et) else { continue };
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
        let mut k = 0u8;
        while k < 2 {
            let Some(card) = g.players[p as usize].deck.pop() else {
                return;
            };
            g.cards[card as usize].def_id = SMOOCHUM_SSP;
            g.players[p as usize].discard.push(card);
            k += 1;
        }
    }

    fn opp_damage_total(state: &GameState, attacker: PlayerId) -> u16 {
        let opp = opponent(attacker);
        let mut n = get_slot(state, opp, SlotRef::Active).damage;
        let mut b = 0u8;
        while b < MAX_BENCH as u8 {
            n += get_slot(state, opp, SlotRef::Bench(b)).damage;
            b += 1;
        }
        n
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

    /// Attach `n` Basic Energy of every available type to `slot`.
    fn attach_all_types(g: &mut GameState, p: PlayerId, slot: SlotRef, n: u8) -> u8 {
        let mut total = 0u8;
        for t in 0..EnergyType::COUNT {
            let et = [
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
            ][t];
            let Some(def) = energy_def_for(et) else { continue };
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

    #[test]
    fn every_attack_script_executes_cleanly() {
        init_standard();
        let mut skipped = 0usize;
        for (i, &(id, idx)) in ATTACK_ARMS.iter().enumerate() {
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
                continue;
            }
            g.step(action)
                .unwrap_or_else(|e| panic!("attack {id}/{idx} failed to start: {e}"));
            drive(&mut g);
            check_invariants(&g).unwrap_or_else(|e| panic!("arm {id}/{idx}: {e}"));
        }
        eprintln!("attack arms: {} skipped(unpayable): {skipped}", ATTACK_ARMS.len());
        assert!(ATTACK_ARMS.len() > 300);
        assert!(skipped < 40, "too many unpayable attacks: {skipped}");
    }

    #[test]
    fn every_ability_script_executes_cleanly() {
        init_standard();
        let mut fired = 0usize;
        for (i, &id) in ABILITY_CARDS.iter().enumerate() {
            for slot_idx in 0..2usize {
                let mut g = started_game(i as u64 + 201 + slot_idx as u64);
                ensure_bench(&mut g, 1);
                ensure_bench(&mut g, 0);
                let slot = if slot_idx == 0 {
                    SlotRef::Active
                } else {
                    match first_bench(&g, 0) {
                        Some(b) => SlotRef::Bench(b),
                        None => continue,
                    }
                };
                let Some(inst) = get_slot(&g, 0, slot).top_card() else {
                    continue;
                };
                g.cards[inst as usize].def_id = id;
                attach_all_types(&mut g, 0, slot, 1);
                stock_hand_energy(&mut g, 0, 2);
                stock_discard_energy(&mut g, 0, 2);
                if let Some(card) = g.players[0usize].deck.pop() {
                    g.cards[card as usize].def_id = CHILL_TEASER_TOY;
                    let _ = g.players[0usize].hand.push(card);
                }
                g.players[0 as usize].active.damage = 40;
                let action = Action::UseAbility(slot.to_index() as u8);
                if !g.legal_mask()[action.encode()] {
                    continue;
                }
                g.step(action)
                    .unwrap_or_else(|e| panic!("ability {id} failed to start: {e}"));
                drive(&mut g);
                check_invariants(&g).unwrap_or_else(|e| panic!("ability {id}: {e}"));
                fired += 1;
            }
        }
        eprintln!("ability scripts fired: {fired} of {} cards", ABILITY_CARDS.len());
        assert!(fired > 10, "only {fired} abilities exercised");
    }

    #[test]
    fn evolve_and_bench_scripts_execute_cleanly() {
        init_standard();
        for (i, &id) in EVOLVE_CARDS.iter().enumerate() {
            let mut g = started_game(i as u64 + 401);
            ensure_bench(&mut g, 1);
            let inst = g.players[0].active.top_card().unwrap();
            g.cards[inst as usize].def_id = id;
            on_evolve(&mut g, 0, SlotRef::Active, id);
            drive(&mut g);
            check_invariants(&g).unwrap_or_else(|e| panic!("on_evolve {id}: {e}"));
        }
        for (i, &id) in BENCH_CARDS.iter().enumerate() {
            let mut g = started_game(i as u64 + 501);
            ensure_bench(&mut g, 1);
            let inst = g.players[0].active.top_card().unwrap();
            g.cards[inst as usize].def_id = id;
            on_bench(&mut g, 0, SlotRef::Active, id);
            drive(&mut g);
            check_invariants(&g).unwrap_or_else(|e| panic!("on_bench {id}: {e}"));
        }
    }

    #[test]
    fn snipe_and_counter_effects_apply_damage() {
        init_standard();
        // Latios: 50 damage to 1 of the opponent's Pokémon.
        let mut g = started_game(9001);
        ensure_bench(&mut g, 1);
        let inst = g.players[0].active.top_card().unwrap();
        g.cards[inst as usize].def_id = LATIOS_SSP;
        assert!(execute_attack(&mut g, 0, LATIOS_SSP, 0));
        drive(&mut g);
        assert_eq!(opp_damage_total(&g, 0), 50, "Skill Dive should snipe 50");

        // Uxie: 2 damage counters on each of the opponent's Pokémon.
        let mut g = started_game(9002);
        ensure_bench(&mut g, 1);
        let inst = g.players[0].active.top_card().unwrap();
        g.cards[inst as usize].def_id = UXIE_SSP;
        let in_play = 1 + g.players[1 as usize].bench_count() as u16;
        assert!(execute_attack(&mut g, 0, UXIE_SSP, 0));
        drive(&mut g);
        assert_eq!(
            opp_damage_total(&g, 0),
            20 * in_play,
            "Painful Memories should place 2 counters on each opponent Pokémon"
        );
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
// Passive (non-activatable) modifiers — `ct_core::cards::ScriptHooks` has no
// "incoming damage" hook, so these are intentionally not scripted:
//   * Damage reduction: Sylveon (PRE 40) Safeguard, Bronzong (PRE 67) Protective
//     Bell, Furfrou (PRE 88) Fur Coat, Mudsdale (DRI 108) Mud Coat, Regirock
//     (JTG 82) Rock Armor, Bouffalant ex (WHT 77) Bouffer, Klinklang (BLK 63)
//     Gear Coating, Steven's Carbink (DRI 86) Stone Palace.
//   * Conditional prevention: Metapod (JTG 2) / Roggenrola (WHT 46) Harden,
//     Crustle (BLK 52) Sturdy, Kecleon (SSP 150) Expert Hider, Crustle (DRI 12)
//     Mysterious Rock Inn, Carracosta (BLK 23) Mighty Shell, Shaymin (DRI 10)
//     Flower Curtain, Misty's Magikarp (DRI 48) So Submerged, Sylveon (PRE 40).
//   * Damage-punish reactions: Bouffalant (SSP 151) Ready to Ram, Zamazenta
//     (DRI 146) Strong Bash, Maractus (JTG 8) Exploding Needles, Scolipede
//     (BLK 56) Poison Point, Team Rocket's Koffing (DRI 125) Smog Signals,
//     Team Rocket's Ampharos (DRI 74) Darkest Impulse.
//   * Check-up modifiers: Magmortar (JTG 21) Magma Surge, Pecharunt (PR-SV 129)
//     Toxic Subjugation, Team Rocket's Tyranitar (DRI 96) Sand Stream.
//   * Item / Supporter lock from a Pokémon in play: Tyranitar (JTG 95) Daunting
//     Gaze, Jellicent ex (WHT 45) Oceanic Curse, Team Rocket's Arbok (DRI 113)
//     Potent Glare. `can_play_trainer` lives in `standard.rs` and has no shard
//     dispatch for in-play lockers.
//   * Ability locks from Bench: Gastrodon (SSP 107) Sticky Bind. `query_ability_locked`
//     is implemented in `standard.rs` with hard-coded ids only.
//   * Attack-legality passives: Slaking ex (SSP 147) Born to Slack, Team Rocket's
//     Mewtwo ex (DRI 81) Power Saver (no "cannot attack" query hook).
//   * Cost/weakness overrides: Grapploct (SSP 113), Noivern (JTG 128) Tuning Echo,
//     Seaking (PRE 21) Festival Lead, Bloodmoon Ursaluna ex (PR-SV 177) Seasoned
//     Skill, Oranguru (SSP 156), Archaludon ex (SSP 130) Metal Defender,
//     Meloetta ex (BLK 44) Debut Performance, Eevee / Eevee ex evolution timing.
//   * Attach-time triggers: Magearna (JTG 107) Auto Heal, Huntail (DRI 55) Diver's
//     Catch (no attach/KO-redirect hooks).
//
// Family-scoped ("N's", "Cynthia's", "Ethan's", "Misty's", "Team Rocket's",
// "Hop's", "Iono's", "Lillie's", "Steven's", "Arven's", "Marnie's") effects that
// need name-prefix matching are approximated or skipped: Extra Helpings, Cheer On
// to Glory, Rocket Rush, Buddy Blast, Inviting Wink, Look for Prey, Buzzing Boost,
// Bonded by the Journey, Greedy Order, Spike-Clad, Night Joker, Fairy Zone, and
// the family-scoped search cards (Champion's Call / Metallic Signal / Swim
// Together / Inviting Flowers search any Pokémon instead of the named family).
//
// Attack copying: Zoroark (WHT 62) Foul Play, N's Zoroark ex (JTG 98) Night Joker,
// Team Rocket's Mimikyu (DRI 87) Gemstone Mimicry, Ethan's Sudowoodo (DRI 93)
// Try to Imitate, Team Rocket's Persian ex (DRI 150) Haughty Order.
//
// Delayed / scheduled effects (no `PendingStep` variant for "at the end of your
// opponent's next turn"): Team Rocket's Grimer (DRI 123) Corrosive Sludge,
// Glaceon (PR-SV 171) Permeating Chill.
//
// Deck-top manipulation that is private information only: Dialga (SSP 135) Time
// Manipulation, Team Rocket's Dottler (DRI 88), Gothorita (WHT 42).
//
// Search-by-deck for evolution lines (no `CardFilter` / `SearchDest` support for
// "evolves from"): Dwebble (DRI 11), Team Rocket's Pupitar (DRI 95), Duosion
// (BLK 38), Reuniclus (BLK 39 / PR-SV 212) and Team Rocket's Nidorina (DRI 115)
// are handled by a direct deck lookup that does not fire on-evolve Abilities.
// Named-card searches resolve through hard-coded functional name ids: Fennel
// (BLK 42 Musharna), Maushold / Maushold ex (SSP 158), Team Rocket's Supporters
// (DRI 154/155), the "Round" attackers (BLK 19/20/21) and Chill Teaser Toy.
// Cards not present in the pool (Ethan's Adventure, Arven's Sandwich, Spiky
// Energy, Team Rocket's Energy, Fennel reprints outside BLK) are treated as
// absent, so those bonus-damage clauses evaluate to zero.
//
// "Cannot be used again next turn" markers (Grafaiai ex PR-SV 100, Sylveon ex
// SSP 86 Angelite, Moomoo Rolling, Crazy Blast, Focus Energy) have no per-attack
// usage history in `GameState` and are only modelled as plain damage.
//
// Deterministic-choice approximations (a legal but non-interactive choice is
// made where the rules let the player pick freely): energy attachment targets use
// this Pokémon / the first Benched Pokémon / the most damaged Pokémon; "shuffle 2
// of your opponent's Benched Pokémon into their deck" picks the first occupied
// slots; "switch in 1 of your opponent's Benched Pokémon, then damage it" swaps
// with the first Benched slot; damage from multi-target effects routes through
// the shared pending steps where a real choice exists.
