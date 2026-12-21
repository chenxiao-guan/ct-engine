use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::types::{CardDefId, CardFlags, CardInstId, CardStack, EnergyType, PlayerId, SlotRef};

/// Pure-data card predicate for zero-closure deck/hand/discard filtering.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CardFilter {
    Any,
    BasicPokemon,
    BasicPokemonMaxHp(u16),
    BasicNonRuleBox,
    AnyPokemon,
    Stage2Pokemon,
    Item,
    Tool,
    Supporter,
    Stadium,
    BasicEnergy,
    BasicEnergyOfType(EnergyType),
    /// Bitmask over `1u16 << (energy_type as u8)`.
    BasicEnergyMask(u16),
    PokemonOrBasicEnergy,
    /// Any Trainer card (Item / Supporter / Stadium / Tool).
    Trainer,
    /// Any card whose `CardDef::name_id` equals this value (reprints share it).
    NameId(u16),
    /// Any card matching either of two `name_id`s (e.g. Maushold / Maushold ex).
    NameIdPair(u16, u16),
    /// Any Energy card (Basic or Special).
    Energy,
    /// Supporter or Stadium card.
    SupporterOrStadium,
    /// Pokémon of a given energy type.
    PokemonOfType(EnergyType),
    /// Any Pokémon of a given energy type with printed HP <= `max_hp`.
    PokemonOfTypeMaxHp(EnergyType, u16),
    /// A card that evolves from the card with this `name_id`.
    EvolvesFrom(u16),
    /// Any Pokémon with the `ex` rule box (`CardFlags::IS_EX`).
    PokemonEx,
    /// A Stage 1 Pokémon.
    Stage1Pokemon,
    /// Any Evolution Pokémon (Stage 1 or Stage 2).
    EvolutionPokemon,
    /// Any Pokémon without a Rule Box.
    NonRuleBoxPokemon,
    /// Any Tera Pokémon (`CardFlags::IS_TERA`).
    TeraPokemon,
    /// Any Future Pokémon (`CardFlags::IS_FUTURE`).
    FuturePokemon,
    /// Any "Team Rocket's" Pokémon.
    TeamRocketsPokemon,
    /// A Basic "Team Rocket's" Pokémon.
    BasicTeamRocketsPokemon,
    /// An Evolution "Team Rocket's" Pokémon.
    EvolutionTeamRocketsPokemon,
    /// A Supporter card in the "Team Rocket's" group.
    TeamRocketsSupporter,
    /// A Basic "Hop's" Pokémon.
    BasicHopsPokemon,
    /// An "Ethan's" Pokémon or a Basic Fire Energy.
    EthanPokemonOrBasicFireEnergy,
    /// A Pokémon Tool whose name starts with "Technical Machine".
    TmTool,
    /// A Pokémon without a Rule Box or a Basic Energy card.
    NonRuleBoxPokemonOrBasicEnergy,
    /// A Basic Pokémon that is not a Pokémon-GX (Sun & Moon Lunala GX).
    BasicPokemonNotGx,
    /// A card that evolves from `name_id` and is of the given energy type
    /// (Eevee Energy Evolution).
    EvolvesFromOfType(u16, EnergyType),
}

/// Where a card chosen from the opponent's hand goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OpponentHandDest {
    Discard,
    ShuffleIntoDeck,
    Bench,
    BottomDeck,
    /// Use the selected Supporter's effect without removing it from the
    /// opponent's hand (Mr. Mime Look-Alike Show).
    UseSupporterEffect,
}

/// Pure-data destination for cards selected via `SearchDeck`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SearchDest {
    Hand,
    Bench,
    /// Keep selected cards aside, shuffle the remaining deck, then put the
    /// selected cards on top in selection order (bottom-most first).
    TopDeck,
    AttachToOwnPokemon { slot_filter: SlotFilter },
    /// Put the selected card onto the target slot to evolve it.
    EvolveOnto { slot: SlotRef },
    /// Attach the selected card directly to a fixed slot.
    AttachToSlot { slot: SlotRef },
    /// Attach to a fixed slot, then Poison the selecting player's Active
    /// Pokémon if at least one card was attached (Okidogi ex).
    AttachToSlotPoisonSelf { slot: SlotRef },
    /// Discard the selected card.
    Discard,
    /// Put the selected Basic Energy into hand, one per distinct type.
    HandDistinctEnergy,
}

/// Pure-data destination for cards selected via `SearchDiscard`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiscardDest {
    Hand,
    ShuffleIntoDeck,
    AttachToOwnPokemon {
        slot_filter: SlotFilter,
        damage_counters_after: u8,
    },
    /// Attach directly to a pre-selected slot (Squawkabilly ex).
    AttachToFixedSlot { slot: SlotRef },
}

/// Pure-data board slot predicate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SlotFilter {
    Any,
    ActiveOnly,
    BenchOnly,
    HasDamage,
    BasicPokemon,
    /// A Benched Pokémon with at least one damage counter.
    BenchHasDamage,
    /// A damaged Pokémon whose remaining HP is at most the given value.
    DamagedRemainingHpAtMost(u16),
    IsType(EnergyType),
    HasFlag(CardFlags),
    HasBasicEnergy,
    BasicEligibleForRareCandy,
}

/// What happens once a slot is selected in `ChooseOwnSlot`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SlotPurpose {
    AttachFromStepCtx { damage_counters_after: u8 },
    RareCandySelectBasic,
    MoveDamageSource,
    /// Heal up to `amount` damage from the selected slot (u16::MAX = all).
    Heal { amount: u16 },
    /// Heal up to `amount`, then (if any damage was healed) discard one Energy
    /// attached to that Pokémon (Super Potion).
    HealThenDiscardEnergy { amount: u16 },
    /// Return the selected Pokémon to hand. With `discard_attachments`, Energy
    /// and Tools are discarded instead of returned (Professor Turo's Scenario).
    ReturnToHand { discard_attachments: bool },
    /// Switch the Active with the selected Benched Pokémon, then move any amount
    /// (or exactly one) Energy from the old Active to the new Active.
    SwitchSelfThenMoveEnergy { move_all: bool },
    /// Switch the Active with the selected Benched Pokémon, then search the
    /// deck to evolve the Pokémon that moved to the Bench (Finizen).
    SwitchSelfThenEvolve,
    /// Switch the Active with the selected Benched Pokémon.
    SwitchSelf,
    /// After choosing a Bench target, attach up to `remaining` cards matching
    /// `filter` from the discard pile to that slot.
    AttachDiscardEnergyToSlot { filter: CardFilter, remaining: u8 },
    /// Deal `amount` damage to the selected own Benched Pokémon (attack text:
    /// "also does X damage to 1 of your Benched Pokémon").
    DamageOwnBench { amount: u16 },
}

/// Where a selected attached card is moved by `ChooseAttachedCard`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttachedCardDest {
    Discard,
    Hand,
    TopDeck,
}

/// Which modal choice a `ChooseOption` step asks about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OptionPurpose {
    /// Brock's Scouting: 2 Basic Pokemon, or 1 Evolution Pokemon.
    BrockScouting,
    /// Deduction Kit: keep the top cards in order, or shuffle them to the bottom.
    DeductionKit,
    /// Crobat PAR: choose Item cards or Supporter cards to lock next turn.
    CrobatEchoingMadness,
    /// Absol ex OBF: reorder the top 3 cards of either player's deck.
    AbsolFutureSight,
    /// Walking Wake TWM: choose 0..9 damage counters to place on self.
    WalkingWakeUndulatingSlice,
    /// Kieran TWM: switch Active with a Benched Pokémon, or attacks deal +30
    /// to the opponent's Active ex/V this turn.
    Kieran,
    /// Tyme SSP: choose the hundreds-ish HP group (10–100, 110–200, ...).
    TymeGuessGroup { hp: u16 },
    /// Tyme SSP: choose the exact HP within the selected group.
    TymeGuess { hp: u16, base: u16 },
    /// Umbreon GX Strafe: optionally switch this Pokémon with a Benched one.
    OptionalSwitchSelf,
    /// Bewear Superpower: optionally deal extra damage and take recoil.
    OptionalExtraDamage {
        base: u16,
        bonus: u16,
        recoil: u16,
    },
    /// Big Malasada: remove one of the present Special Conditions.
    /// `mask` uses the `SpecialConditions` bit values.
    RemoveSpecialCondition { mask: u8 },
}

/// Explicit, pure-data continuation steps (zero closures, 100% Clone & Serialize).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PendingStep {
    SetupChooseActive {
        player: PlayerId,
    },
    SetupChooseBench {
        player: PlayerId,
    },
    SetupMulliganDraw {
        player: PlayerId,
        max_draw: u8,
    },
    /// Player must discard `remaining` cards from hand (one per step).
    DiscardHand {
        player: PlayerId,
        remaining: u8,
    },
    /// Player must discard `remaining` cards from hand matching `filter` (one per step).
    /// `allow_done` permits stopping before `remaining` reaches zero (e.g. "up to").
    DiscardHandFiltered {
        player: PlayerId,
        filter: CardFilter,
        remaining: u8,
        allow_done: bool,
    },
    /// Discard up to `remaining` cards from hand matching `filter` (optionally
    /// ending early), then deal `base + per_count * discarded` damage to the
    /// opponent's Active and optionally draw `draw_per * discarded` cards.
    DiscardHandForDamage {
        player: PlayerId,
        filter: CardFilter,
        remaining: u8,
        allow_done: bool,
        base: u16,
        per_count: u16,
        draw_per: u8,
        discarded: u8,
    },
    /// Attach up to `remaining` cards from hand matching `filter` to own
    /// Pokémon matching `slot_filter`. Choosing a card moves to a slot-choice
    /// phase; `allow_done` permits stopping before selecting the next card.
    AttachHandEnergy {
        player: PlayerId,
        filter: CardFilter,
        remaining: u8,
        slot_filter: SlotFilter,
        allow_done: bool,
        /// Increment `step_ctx.last_count` for each attached card (used by
        /// `DealAccumulatedDamage` follow-ups such as Gorebyss).
        #[serde(default)]
        count_into_last_count: bool,
    },
    /// Discard up to `remaining` attached Energy cards matching `filter` from
    /// the player's own Pokémon (`fixed_source` limits to one slot), then deal
    /// `base + per_count * discarded` damage to the opponent's Active.
    DiscardEnergyForDamage {
        player: PlayerId,
        filter: CardFilter,
        fixed_source: Option<SlotRef>,
        source: Option<SlotRef>,
        remaining: u8,
        allow_done: bool,
        base: u16,
        per_count: u16,
        discarded: u8,
        /// If nonzero and at least this many Energy were discarded, Paralyze
        /// the opponent's Active Pokémon.
        #[serde(default)]
        then_paralyze_at: u8,
        /// If nonzero, after discarding, choose an opponent Benched Pokémon and
        /// deal this much damage to it.
        #[serde(default)]
        then_snipe_damage: u16,
    },
    /// Automatic step: draw `count` cards for `player` (no deck-out loss on effect draw).
    DrawCards {
        player: PlayerId,
        count: u8,
    },
    /// Automatic step: draw until `player`'s hand reaches `target_hand_size`.
    DrawUpTo {
        player: PlayerId,
        target_hand_size: u8,
    },
    /// Automatic step: shuffle `player`'s deck.
    ShuffleDeck {
        player: PlayerId,
    },
    /// Automatic step: shuffle `player`'s hand into deck and draw `count`.
    ShuffleHandAndDraw {
        player: PlayerId,
        count: u8,
    },
    /// Automatic step (Iono): shuffle `player`'s hand, put on bottom of deck, draw `count`
    /// (`count == 0xFF` means draw equal to `player.prizes_left()`).
    BottomHandAndDraw {
        player: PlayerId,
        count: u8,
    },
    /// Automatic step (Professor's Research / Squawk and Seize): discard hand and draw `count`.
    DiscardHandAndDraw {
        player: PlayerId,
        count: u8,
    },
    /// Interactive search in `player`'s deck with PTCG `allow_fail_to_find` semantics.
    SearchDeck {
        player: PlayerId,
        filter: CardFilter,
        remaining: u8,
        dest: SearchDest,
        allow_fail_to_find: bool,
        shuffle_after: bool,
    },
    /// Interactive search in `player`'s discard pile (Night Stretcher, Super Rod, Psychic Embrace, Sada).
    SearchDiscard {
        player: PlayerId,
        filter: CardFilter,
        remaining: u8,
        dest: DiscardDest,
        allow_done: bool,
        shuffle_after: bool,
    },
    /// Interactive look at top `count` cards of `player`'s deck, pick 1 to hand, rest to bottom (Drakloak).
    LookTopDeckPick {
        player: PlayerId,
        count: u8,
    },
    /// Interactive top-N deck search (Electric Generator, Pokégear 3.0, Great Ball, Bug Catching Set).
    /// Inspects `deck[len-look_count..len]`, picks up to `remaining` cards matching `filter` to `dest`,
    /// then either shuffles the deck (`shuffle_remainder = true`), discards the looked cards that
    /// were not picked (`discard_remainder = true`), or puts them on the bottom.
    SearchTopDeck {
        player: PlayerId,
        look_count: u8,
        filter: CardFilter,
        remaining: u8,
        dest: SearchDest,
        shuffle_remainder: bool,
        #[serde(default)]
        discard_remainder: bool,
        /// When set, completion pops this step and pushes a second look at the
        /// same window with this filter (Drayton: one Pokemon, then one Trainer).
        #[serde(default)]
        then_filter: Option<CardFilter>,
    },
    /// Reveal the top `look_count` cards of `owner`'s deck; `chooser` may put
    /// Basic Pokémon matching `filter` onto `owner`'s Bench. Remaining cards
    /// are shuffled back into `owner`'s deck (Sableye, Accompanying Flute).
    OpponentTopToBench {
        chooser: PlayerId,
        owner: PlayerId,
        look_count: u8,
        remaining: u8,
        filter: CardFilter,
    },
    /// Interactive Gust / Switch: `chooser` picks a benched Pokémon of `target_player` to swap to Active.
    GustSwitch {
        chooser: PlayerId,
        target_player: PlayerId,
    },
    /// Filtered gust: `chooser` picks a Benched Pokémon of `target_player`
    /// matching `slot_filter`, switches it in, then may Confuse it.
    GustSwitchFiltered {
        chooser: PlayerId,
        target_player: PlayerId,
        slot_filter: SlotFilter,
        confuse: bool,
    },
    /// Interactive selection of one of `player`'s own board slots.
    ChooseOwnSlot {
        player: PlayerId,
        filter: SlotFilter,
        purpose: SlotPurpose,
    },
    /// Interactive Stage 2 selection from hand after choosing Basic for Rare Candy.
    RareCandyChooseStage2 {
        player: PlayerId,
        target_slot: SlotRef,
    },
    /// Interactive placement of damage counters (10 dmg each, Layer 3 PutCounters) onto `target_player`.
    PlaceDamageCounters {
        chooser: PlayerId,
        target_player: PlayerId,
        remaining: u8,
        bench_only: bool,
    },
    /// Interactive move of 1 damage counter from `step_ctx.aux_slot` (own) to an opponent slot (Munkidori).
    MoveDamageTarget {
        player: PlayerId,
        remaining: u8,
    },
    /// Interactive discard of Basic Energies from own Pokémon in play (Raging Bolt ex).
    DiscardBasicEnergyFromPlay {
        player: PlayerId,
        remaining: u8,
    },
    /// Automatic step: deal `base + per_count * step_ctx.last_count` via Layer 1 DealDamage.
    DealAccumulatedDamage {
        attacker: PlayerId,
        base: u16,
        per_count: u16,
    },
    /// Interactive snipe: `chooser` picks any slot of `target_player` to take `damage` via PutDamage (Scream Tail).
    SnipeChooseTarget {
        attacker: PlayerId,
        target_player: PlayerId,
        damage: u16,
        /// Restrict the target to the opponent's Bench ("1 of your opponent's
        /// Benched Pokémon") instead of any of their Pokémon.
        #[serde(default)]
        bench_only: bool,
        /// Additional damage per damage counter already on the chosen target.
        #[serde(default)]
        per_damage_counter: u16,
        /// Optional filter restricting which target Pokémon may be chosen.
        #[serde(default)]
        target_filter: Option<CardFilter>,
    },
    /// Player must discard `remaining` attached energies from Active to pay retreat cost,
    /// then swap Active with `bench_idx`.
    DiscardRetreatEnergy {
        player: PlayerId,
        bench_idx: u8,
        remaining: u8,
    },
    /// Forced bench shrink when `bench_limit` drops (e.g. Area Zero / Probe 5 leaves play).
    DiscardBenchToLimit {
        player: PlayerId,
        target_limit: u8,
    },
    /// Player chooses `remaining` face-down/face-up prize slots to add to hand.
    ChoosePrizes {
        player: PlayerId,
        remaining: u8,
    },
    /// Player chooses up to `remaining` cards from the opponent's revealed hand.
    ChooseOpponentHandCard {
        player: PlayerId,
        filter: CardFilter,
        remaining: u8,
        dest: OpponentHandDest,
        allow_done: bool,
    },
    /// Chooser reorders the top `count` cards of `owner`'s deck (one pick per step).
    ReorderTopDeck {
        player: PlayerId,
        owner: PlayerId,
        count: u8,
    },
    /// Modal choice: `SelectNumber(0..count)` picks one option.
    ChooseOption {
        player: PlayerId,
        purpose: OptionPurpose,
        count: u8,
    },
    /// Choose a Pokémon from hand to show face down for Tyme.
    TymeChoosePokemon { player: PlayerId },
    /// Reveal up to `max` Pokemon from hand, put them into the deck, then search
    /// for up to that many Pokemon (Perrin).
    HandToDeck {
        player: PlayerId,
        max: u8,
        remaining: u8,
    },
    /// Put exactly `remaining` cards from hand on the bottom of the deck, then
    /// draw `draw_after` cards (Kofu).
    HandToBottom {
        player: PlayerId,
        remaining: u8,
        draw_after: u8,
    },
    /// `player` chooses `remaining` cards from their own hand and shuffles
    /// those cards into their deck (Banette).
    ShuffleHandToDeck {
        player: PlayerId,
        remaining: u8,
    },
    /// Reveal any number of Pokémon from hand; the attack then deals
    /// `per_type_damage` for each distinct Pokémon type revealed.
    RevealHandPokemonForDamage {
        player: PlayerId,
        seen_types: u16,
        per_type_damage: u16,
    },
    /// Choose one opponent Pokémon and place damage counters until its
    /// remaining HP is `remaining_hp` (Tsareena ex Icicle Sole).
    PutCountersUntilRemainingHp {
        attacker: PlayerId,
        target_player: PlayerId,
        remaining_hp: u16,
    },
    /// Choose one opponent Pokémon with exactly `required_damage` damage and
    /// knock it out (Glaceon ex Euclase).
    KnockOutExactCounters {
        attacker: PlayerId,
        target_player: PlayerId,
        required_damage: u16,
    },
    /// Choose up to `remaining` of `target_player`'s Benched Pokémon and shuffle
    /// them (with all attached cards) into their deck (Illumise, Sylveon ex).
    ShuffleBenchToDeck {
        chooser: PlayerId,
        target_player: PlayerId,
        remaining: u8,
        allow_done: bool,
        chosen: u8,
    },
    /// Choose up to `remaining` opponent Pokémon and deal `damage` to each
    /// (Iron Crown ex Twin Shotels, Iron Jugulis Homing Headbutt).
    MultiTargetDamage {
        attacker: PlayerId,
        target_player: PlayerId,
        remaining: u8,
        damage: u16,
        bench_only: bool,
        target_filter: Option<CardFilter>,
        require_damage: bool,
        ignore_effects: bool,
        chosen_mask: u16,
    },
    /// Choose up to `remaining` attached Energy cards on `slot` and put them
    /// into `target_player`'s hand (Unfezant Opposing Winds).
    ChooseAttachedEnergyToHand {
        chooser: PlayerId,
        target_player: PlayerId,
        slot: SlotRef,
        remaining: u8,
        allow_done: bool,
        chosen: u8,
    },
    /// Look at the top `look_count` cards and discard any number of them; the rest
    /// stay on top (Raifort).
    DiscardFromTop {
        player: PlayerId,
        look_count: u8,
    },
    /// Chooser may put the top card of `owner`'s deck on the bottom.
    TopCardToBottom {
        player: PlayerId,
        owner: PlayerId,
    },
    /// Chooser may shuffle `owner`'s deck (Inkay).
    ShuffleOwnerDeck {
        player: PlayerId,
        owner: PlayerId,
    },
    /// Chooser picks one of `source_def`'s attacks to use as this attack.
    ChooseAttack {
        player: PlayerId,
        source_def: CardDefId,
    },
    /// Move damage counters from the opponent's Bench to their Active.
    MoveCountersToActive {
        player: PlayerId,
        /// Whose Bench supplies the damage counters.
        source_owner: PlayerId,
        /// Move all counters from the chosen slot at once (otherwise one
        /// counter per selection, repeatable).
        move_all: bool,
    },
    /// Chooser picks one of `source_def`'s attacks; that attack is locked next turn.
    ChooseAttackLock {
        player: PlayerId,
        source_def: CardDefId,
    },
    /// TM Evolution: choose up to `remaining` Benched Pokémon to evolve from deck.
    EvolveFromDeckChoose {
        player: PlayerId,
        remaining: u8,
        /// Also allow choosing the Active slot (not just Bench).
        #[serde(default)]
        include_active: bool,
    },
    /// Delcatty: move any amount of Energy between your Pokémon.
    MoveEnergyAny {
        player: PlayerId,
        source: Option<SlotRef>,
        /// When set, only Energy on this slot may be moved, and all of it must
        /// be distributed before the step ends (Deoxys).
        #[serde(default)]
        fixed_source: Option<SlotRef>,
    },
    /// Move up to `remaining` own Energy cards from one own slot to another.
    /// Phases: source slot -> destination slot -> specific attached Energy.
    MoveEnergyChoice {
        player: PlayerId,
        source: Option<SlotRef>,
        destination: Option<SlotRef>,
        remaining: u8,
        allow_done: bool,
        include_basic_energy: bool,
        include_special_energy: bool,
        /// Optional Energy-type filter; affects both source and selected Energy.
        #[serde(default)]
        energy_type: Option<EnergyType>,
    },
    /// Move one or more Energy cards on `target_player`'s side, chosen by
    /// `chooser`. Phases: source slot -> destination slot -> attached Energy.
    MoveOpponentEnergyChoice {
        chooser: PlayerId,
        target_player: PlayerId,
        source: Option<SlotRef>,
        destination: Option<SlotRef>,
        remaining: u8,
        allow_done: bool,
    },
    /// Alakazam: move any number of damage counters between `target_player`'s
    /// Pokémon, one counter at a time. `source == None` selects the source slot.
    MoveDamageAny {
        player: PlayerId,
        target_player: PlayerId,
        source: Option<SlotRef>,
    },
    /// Choose an opponent Pokémon (or optionally the Stadium) to discard an
    /// attached Tool / Energy from.
    ChooseOpponentDiscardTarget {
        chooser: PlayerId,
        target_player: PlayerId,
        include_tools: bool,
        include_basic_energy: bool,
        include_special_energy: bool,
        include_stadium: bool,
    },
    /// Choose the specific Tool or attached Energy from `slot` and move it.
    ChooseAttachedCard {
        chooser: PlayerId,
        target_player: PlayerId,
        slot: SlotRef,
        include_tools: bool,
        include_basic_energy: bool,
        include_special_energy: bool,
        /// Optional attached-Energy type filter ({R}, {W}, ...).
        #[serde(default)]
        energy_type: Option<EnergyType>,
        /// Optional effect: the chooser may decline to move any card.
        #[serde(default)]
        allow_done: bool,
        dest: AttachedCardDest,
    },
    /// Look at one of the opponent's face-down Prize cards.
    LookAtOpponentPrize {
        player: PlayerId,
    },
    /// Look at one of your own face-down Prize cards.
    LookAtOwnPrize {
        player: PlayerId,
    },
    /// Choose a Pokémon revealed in `top_deck_selected`.
    ChooseRevealedAttack {
        player: PlayerId,
    },
    /// Choose which attack of the revealed Pokémon to copy.
    ChooseRevealedAttackIndex {
        player: PlayerId,
        source_def: CardDefId,
    },
    /// Automatically execute a copied attack.
    ExecuteCopiedAttack {
        attacker: PlayerId,
        source_def: CardDefId,
        attack_idx: u8,
    },
    /// Player must promote a Benched Pokémon to Active.
    PromoteActive {
        player: PlayerId,
    },
    /// Automatic step: run SBA check_state loop.
    RunCheckState,
    /// Automatic step: execute BetweenTurns checkup and advance to next turn.
    FinishEndTurn,
}

impl PendingStep {
    #[inline]
    pub const fn is_automatic(self) -> bool {
        matches!(
            self,
            PendingStep::DrawCards { .. }
                | PendingStep::DrawUpTo { .. }
                | PendingStep::ShuffleDeck { .. }
                | PendingStep::ShuffleHandAndDraw { .. }
                | PendingStep::BottomHandAndDraw { .. }
                | PendingStep::DiscardHandAndDraw { .. }
                | PendingStep::DealAccumulatedDamage { .. }
                | PendingStep::RunCheckState
                | PendingStep::FinishEndTurn
                | PendingStep::ExecuteCopiedAttack { .. }
        )
    }

    #[inline]
    pub const fn acting_player(self) -> Option<PlayerId> {
        match self {
            PendingStep::SetupChooseActive { player }
            | PendingStep::SetupChooseBench { player }
            | PendingStep::SetupMulliganDraw { player, .. }
            | PendingStep::DiscardHand { player, .. }
            | PendingStep::DiscardHandFiltered { player, .. }
            | PendingStep::DiscardHandForDamage { player, .. }
            | PendingStep::AttachHandEnergy { player, .. }
            | PendingStep::DiscardEnergyForDamage { player, .. }
            | PendingStep::SearchDeck { player, .. }
            | PendingStep::SearchDiscard { player, .. }
            | PendingStep::LookTopDeckPick { player, .. }
            | PendingStep::SearchTopDeck { player, .. }
            | PendingStep::ChooseOwnSlot { player, .. }
            | PendingStep::RareCandyChooseStage2 { player, .. }
            | PendingStep::MoveDamageTarget { player, .. }
            | PendingStep::DiscardBasicEnergyFromPlay { player, .. }
            | PendingStep::DiscardRetreatEnergy { player, .. }
            | PendingStep::DiscardBenchToLimit { player, .. }
            | PendingStep::ChoosePrizes { player, .. }
            | PendingStep::ChooseOpponentHandCard { player, .. }
            | PendingStep::ReorderTopDeck { player, .. }
            | PendingStep::ChooseOption { player, .. }
            | PendingStep::TymeChoosePokemon { player }
            | PendingStep::HandToDeck { player, .. }
            | PendingStep::HandToBottom { player, .. }
            | PendingStep::ShuffleHandToDeck { player, .. }
            | PendingStep::RevealHandPokemonForDamage { player, .. }
            | PendingStep::DiscardFromTop { player, .. }
            | PendingStep::TopCardToBottom { player, .. }
            | PendingStep::ShuffleOwnerDeck { player, .. }
            | PendingStep::ChooseAttack { player, .. }
            | PendingStep::MoveCountersToActive { player, .. }
            | PendingStep::ChooseAttackLock { player, .. }
            | PendingStep::EvolveFromDeckChoose { player, .. }
            | PendingStep::MoveEnergyAny { player, .. }
            | PendingStep::MoveEnergyChoice { player, .. }
            | PendingStep::MoveOpponentEnergyChoice { chooser: player, .. }
            | PendingStep::MoveDamageAny { player, .. }
            | PendingStep::LookAtOpponentPrize { player }
            | PendingStep::LookAtOwnPrize { player }
            | PendingStep::ChooseRevealedAttack { player }
            | PendingStep::ChooseRevealedAttackIndex { player, .. }
            | PendingStep::PromoteActive { player } => Some(player),
            PendingStep::GustSwitch { chooser, .. }
            | PendingStep::GustSwitchFiltered { chooser, .. }
            | PendingStep::OpponentTopToBench { chooser, .. }
            | PendingStep::ShuffleBenchToDeck { chooser, .. }
            | PendingStep::ChooseAttachedEnergyToHand { chooser, .. }
            | PendingStep::PlaceDamageCounters { chooser, .. }
            | PendingStep::ChooseOpponentDiscardTarget { chooser, .. }
            | PendingStep::ChooseAttachedCard { chooser, .. } => Some(chooser),
            PendingStep::SnipeChooseTarget { attacker, .. } => Some(attacker),
            PendingStep::PutCountersUntilRemainingHp { attacker, .. }
            | PendingStep::KnockOutExactCounters { attacker, .. }
            | PendingStep::MultiTargetDamage { attacker, .. } => Some(attacker),
            PendingStep::DrawCards { .. }
            | PendingStep::DrawUpTo { .. }
            | PendingStep::ShuffleDeck { .. }
            | PendingStep::ShuffleHandAndDraw { .. }
            | PendingStep::BottomHandAndDraw { .. }
            | PendingStep::DiscardHandAndDraw { .. }
            | PendingStep::DealAccumulatedDamage { .. }
            | PendingStep::RunCheckState
            | PendingStep::FinishEndTurn
            | PendingStep::ExecuteCopiedAttack { .. } => None,
        }
    }
}

pub const MAX_PENDING: usize = 24;

#[derive(Clone, Copy, Debug)]
pub struct PendingStack {
    items: [PendingStep; MAX_PENDING],
    len: u8,
}

impl PartialEq for PendingStack {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}
impl Eq for PendingStack {}

impl Default for PendingStack {
    fn default() -> Self {
        Self::new()
    }
}

impl PendingStack {
    pub const fn new() -> Self {
        Self {
            items: [PendingStep::RunCheckState; MAX_PENDING],
            len: 0,
        }
    }

    #[inline]
    pub const fn len(&self) -> usize {
        self.len as usize
    }

    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    #[inline]
    pub fn top(&self) -> Option<PendingStep> {
        if self.len == 0 {
            None
        } else {
            Some(self.items[(self.len - 1) as usize])
        }
    }

    #[inline]
    pub fn top_mut(&mut self) -> Option<&mut PendingStep> {
        if self.len == 0 {
            None
        } else {
            Some(&mut self.items[(self.len - 1) as usize])
        }
    }

    #[inline]
    pub fn push(&mut self, step: PendingStep) -> bool {
        let l = self.len as usize;
        if l >= MAX_PENDING {
            return false;
        }
        self.items[l] = step;
        self.len += 1;
        true
    }

    #[inline]
    pub fn pop(&mut self) -> Option<PendingStep> {
        if self.len == 0 {
            return None;
        }
        self.len -= 1;
        Some(self.items[self.len as usize])
    }

    #[inline]
    pub fn as_slice(&self) -> &[PendingStep] {
        &self.items[..self.len as usize]
    }

    #[inline]
    pub fn clear(&mut self) {
        self.len = 0;
    }
}

impl Serialize for PendingStack {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.as_slice().serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for PendingStack {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let v = Vec::<PendingStep>::deserialize(deserializer)?;
        if v.len() > MAX_PENDING {
            return Err(serde::de::Error::custom("PendingStack capacity exceeded"));
        }
        let mut stack = PendingStack::new();
        for s in v {
            stack.push(s);
        }
        Ok(stack)
    }
}

/// Shared scratchpad carrying selections across chained PendingSteps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepCtx {
    pub source_card: Option<CardDefId>,
    pub selected: CardStack<16>,
    /// Cards removed from the deck for a `SearchDest::TopDeck` search while the
    /// remaining deck is shuffled; they are put back on top when the search ends.
    #[serde(default)]
    pub top_deck_selected: CardStack<16>,
    pub last_count: u8,
    pub aux_slot: Option<SlotRef>,
    /// Owning transit slot for a single card removed from deck/discard/hand awaiting target slot selection.
    pub in_flight: Option<CardInstId>,
}

impl StepCtx {
    pub fn reset(&mut self) {
        self.source_card = None;
        self.selected.clear();
        self.top_deck_selected.clear();
        self.last_count = 0;
        self.aux_slot = None;
        self.in_flight = None;
    }

    pub fn push_selected(&mut self, id: CardInstId) {
        self.selected.push(id);
    }
}
