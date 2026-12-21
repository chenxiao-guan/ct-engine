//! `ct-ui/1`: read-only, legal-perspective UI protocol primitives.
//!
//! This module is the engine-side contract consumed by UI/server layers such as
//! `ct-arena`. It deliberately holds **no rules logic**: it decodes the existing
//! flat action space, labels legal actions, and packages the existing
//! `ObserverView` into a deterministic snapshot. Replay/undo/session management
//! stay in the product layer; `ct-core` only exposes immutable state.
//!
//! Fog-of-war contract:
//! * [`GameState::action_descriptors`] and [`GameState::ui_snapshot`] return
//!   actions only for the player currently acting. The opponent receives an
//!   empty action list, never the acting player's hand/deck descriptors.
//! * A face-down prize slot is never exposed through `SelectPrize`; only
//!   face-up prizes carry a `card_def`.
//! * Incremental events use [`crate::knowledge::EventLog::visible_events_from`],
//!   which keeps the existing redaction rules for private events.

use serde::{Deserialize, Serialize};

use crate::action::{Action, N_ACTIONS};
use crate::cards::card_def;
use crate::effect::get_slot;
use crate::obs::ObserverView;
use crate::pending::{OptionPurpose, OpponentHandDest, PendingStep, SlotPurpose};
use crate::state::{GamePhase, GameState};
use crate::types::{CardDefId, CardKind, PlayerId, SlotRef, opponent};

/// Stable identifier of the on-wire UI contract.
pub const UI_PROTOCOL: &str = "ct-ui/1";
/// Size of the flat discrete action space exposed by this protocol.
pub const UI_ACTION_SPACE: u16 = N_ACTIONS as u16;

/// Semantic action family. Serialized as `snake_case` in JSON.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiActionKind {
    EndOrDone,
    Attack,
    RetreatToBench,
    SelectBench,
    SelectPrize,
    SelectActiveEnergy,
    SelectNumber,
    SelectHand,
    PlayHandOnSlot,
    UseAbility,
    UseStadium,
    SelectSlot,
    SelectDeck,
    SelectDiscard,
}

impl From<Action> for UiActionKind {
    fn from(action: Action) -> Self {
        match action {
            Action::EndOrDone => Self::EndOrDone,
            Action::Attack(_) => Self::Attack,
            Action::RetreatToBench(_) => Self::RetreatToBench,
            Action::SelectBench(_) => Self::SelectBench,
            Action::SelectPrize(_) => Self::SelectPrize,
            Action::SelectActiveEnergy(_) => Self::SelectActiveEnergy,
            Action::SelectNumber(_) => Self::SelectNumber,
            Action::SelectHand(_) => Self::SelectHand,
            Action::PlayHandOnSlot { .. } => Self::PlayHandOnSlot,
            Action::UseAbility(_) => Self::UseAbility,
            Action::UseStadium => Self::UseStadium,
            Action::SelectSlot(_) => Self::SelectSlot,
            Action::SelectDeck(_) => Self::SelectDeck,
            Action::SelectDiscard(_) => Self::SelectDiscard,
        }
    }
}

/// A single legal action, decoded from the flat `0..N_ACTIONS` space.
///
/// Optional fields are omitted from JSON when not applicable, so consumers can
/// treat "absent" as "not part of this action". `index` is the exact value to
/// pass back to `Game::step`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiAction {
    pub index: u16,
    pub kind: UiActionKind,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hand_index: Option<u8>,
    /// Board slot index: `0` = Active, `1..=8` = Bench slot `0..=7`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot_index: Option<u8>,
    /// Bench index `0..=7` (without the Active offset).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bench_index: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prize_index: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub energy_index: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deck_index: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub discard_index: Option<u8>,
    /// Attack index `0..=3` (`3` = TM Tool attack).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attack_index: Option<u8>,
    /// Numeric choice for `SelectNumber`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number: Option<u8>,
    /// Card that performs / is selected by the action, when legally visible to
    /// the acting player.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card_def: Option<CardDefId>,
    /// Public target card (board slot) when the action targets one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_def: Option<CardDefId>,
    /// Owner of the target slot, when the action targets a board slot.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_player: Option<PlayerId>,
}

impl UiAction {
    fn base(index: usize, kind: UiActionKind) -> Self {
        Self {
            index: index as u16,
            kind,
            label: String::new(),
            hand_index: None,
            slot_index: None,
            bench_index: None,
            prize_index: None,
            energy_index: None,
            deck_index: None,
            discard_index: None,
            attack_index: None,
            number: None,
            card_def: None,
            target_def: None,
            target_player: None,
        }
    }

    /// Decode an action index without consulting game state.
    ///
    /// This is the pure `Action::decode` mirror used by clients and contract
    /// fixtures. Labels are generic; state-aware labels are produced by
    /// [`GameState::action_descriptors`].
    pub fn decode(index: usize) -> Option<Self> {
        let action = Action::decode(index)?;
        let mut out = Self::base(index, UiActionKind::from(action));
        match action {
            Action::EndOrDone => out.label = "End turn or confirm".to_string(),
            Action::Attack(i) => {
                out.attack_index = Some(i);
                out.slot_index = Some(0);
                out.label = format!("Use attack {i}");
            }
            Action::RetreatToBench(b) => {
                out.bench_index = Some(b);
                out.slot_index = Some(1 + b);
                out.label = format!("Retreat to bench slot {b}");
            }
            Action::SelectBench(b) => {
                out.bench_index = Some(b);
                out.slot_index = Some(1 + b);
                out.label = format!("Select bench slot {b}");
            }
            Action::SelectPrize(p) => {
                out.prize_index = Some(p);
                out.label = format!("Select prize slot {p}");
            }
            Action::SelectActiveEnergy(e) => {
                out.energy_index = Some(e);
                out.label = format!("Select active energy {e}");
            }
            Action::SelectNumber(n) => {
                out.number = Some(n);
                out.label = format!("Select number {n}");
            }
            Action::SelectHand(h) => {
                out.hand_index = Some(h);
                out.label = format!("Select hand card {h}");
            }
            Action::PlayHandOnSlot { hand_idx, slot_idx } => {
                out.hand_index = Some(hand_idx);
                out.slot_index = Some(slot_idx);
                out.label = format!("Play hand card {hand_idx} on slot {slot_idx}");
            }
            Action::UseAbility(s) => {
                out.slot_index = Some(s);
                out.label = format!("Use ability on slot {s}");
            }
            Action::UseStadium => out.label = "Use stadium".to_string(),
            Action::SelectSlot(s) => {
                out.slot_index = Some(s);
                out.label = format!("Select slot {s}");
            }
            Action::SelectDeck(d) => {
                out.deck_index = Some(d);
                out.label = format!("Select deck card {d}");
            }
            Action::SelectDiscard(d) => {
                out.discard_index = Some(d);
                out.label = format!("Select discard card {d}");
            }
        }
        Some(out)
    }

    fn state_aware(state: &GameState, actor: PlayerId, index: usize) -> Self {
        let action = Action::decode(index).expect("legal action index must decode");
        let mut out = Self::base(index, UiActionKind::from(action));
        match action {
            Action::EndOrDone => {
                out.label = if state.pending.is_empty() && state.phase == GamePhase::PlayerTurn {
                    "End turn".to_string()
                } else {
                    "Done".to_string()
                };
            }
            Action::Attack(i) => {
                out.attack_index = Some(i);
                out.slot_index = Some(0);
                out.card_def = slot_def(state, actor, SlotRef::Active);
                out.target_player = Some(opponent(actor));
                out.target_def = slot_def(state, opponent(actor), SlotRef::Active);
                out.label = match out.card_def.map(card_def).and_then(|d| d.attacks.get(i as usize)) {
                    Some(atk) => format!("Use {} ({})", atk.name, card_name(out.card_def)),
                    None => format!("Use TM attack ({})", card_name(out.card_def)),
                };
            }
            Action::RetreatToBench(b) => {
                out.bench_index = Some(b);
                out.slot_index = Some(1 + b);
                out.card_def = slot_def(state, actor, SlotRef::Active);
                out.target_player = Some(actor);
                out.target_def = slot_def(state, actor, SlotRef::Bench(b));
                out.label = match out.target_def {
                    Some(def_id) => format!("Retreat to {}", card_def(def_id).name),
                    None => format!("Retreat to bench slot {b}"),
                };
            }
            Action::SelectBench(b) => {
                out.bench_index = Some(b);
                out.slot_index = Some(1 + b);
                let target_player = pending_target_player(state, actor);
                out.target_player = Some(target_player);
                out.target_def = slot_def(state, target_player, SlotRef::Bench(b));
                let name = card_name(out.target_def);
                out.label = match state.pending.top() {
                    Some(PendingStep::PromoteActive { .. }) => format!("Promote {name} to Active"),
                    Some(PendingStep::DiscardBenchToLimit { .. }) => {
                        format!("Discard {name} to bench limit")
                    }
                    Some(PendingStep::GustSwitch { .. }) => format!("Switch in {name}"),
                    Some(PendingStep::GustSwitchFiltered { .. }) => {
                        format!("Switch in {name}")
                    }
                    Some(PendingStep::ShuffleBenchToDeck { .. }) => {
                        format!("Shuffle {name} into deck")
                    }
                    _ => format!("Select {name}"),
                };
            }
            Action::SelectPrize(p) => {
                out.prize_index = Some(p);
                // Never reveal a face-down prize card.
                let prize = state.players[actor as usize]
                    .prizes
                    .get(p as usize)
                    .copied()
                    .unwrap_or_default();
                if prize.face_up {
                    out.card_def = prize.card.map(|c| state.cards[c as usize].def_id);
                }
                out.label = match out.card_def {
                    Some(def_id) => format!("Choose prize {}", card_def(def_id).name),
                    None => format!("Choose prize slot {p}"),
                };
            }
            Action::SelectActiveEnergy(e) => {
                out.energy_index = Some(e);
                if let Some(PendingStep::ChooseAttachedCard {
                    target_player,
                    slot,
                    dest,
                    ..
                }) = state.pending.top()
                {
                    out.target_player = Some(target_player);
                    out.slot_index = Some(slot.to_index() as u8);
                    out.card_def = get_slot(state, target_player, slot)
                        .energies
                        .get(e as usize)
                        .map(|c| state.cards[c as usize].def_id);
                    out.label = match dest {
                        crate::pending::AttachedCardDest::Discard => {
                            format!("Discard {}", card_name(out.card_def))
                        }
                        crate::pending::AttachedCardDest::Hand => {
                            format!("Put {} into hand", card_name(out.card_def))
                        }
                        crate::pending::AttachedCardDest::TopDeck => {
                            format!("Put {} on top of deck", card_name(out.card_def))
                        }
                    };
                } else if let Some(PendingStep::MoveEnergyChoice {
                    player,
                    source: Some(src),
                    ..
                }) = state.pending.top()
                {
                    out.target_player = Some(player);
                    out.slot_index = Some(src.to_index() as u8);
                    out.card_def = get_slot(state, player, src)
                        .energies
                        .get(e as usize)
                        .map(|c| state.cards[c as usize].def_id);
                    out.label = format!("Move {}", card_name(out.card_def));
                } else if let Some(PendingStep::MoveOpponentEnergyChoice {
                    target_player,
                    source: Some(src),
                    ..
                }) = state.pending.top()
                {
                    out.target_player = Some(target_player);
                    out.slot_index = Some(src.to_index() as u8);
                    out.card_def = get_slot(state, target_player, src)
                        .energies
                        .get(e as usize)
                        .map(|c| state.cards[c as usize].def_id);
                    out.label = format!("Move {}", card_name(out.card_def));
                } else if let Some(PendingStep::DiscardEnergyForDamage {
                    player,
                    source: Some(src),
                    ..
                }) = state.pending.top()
                {
                    out.target_player = Some(player);
                    out.slot_index = Some(src.to_index() as u8);
                    out.card_def = get_slot(state, player, src)
                        .energies
                        .get(e as usize)
                        .map(|c| state.cards[c as usize].def_id);
                    out.label = format!("Discard {}", card_name(out.card_def));
                } else if let Some(PendingStep::ChooseAttachedEnergyToHand {
                    target_player,
                    slot,
                    ..
                }) = state.pending.top()
                {
                    out.target_player = Some(target_player);
                    out.slot_index = Some(slot.to_index() as u8);
                    out.card_def = get_slot(state, target_player, slot)
                        .energies
                        .get(e as usize)
                        .map(|c| state.cards[c as usize].def_id);
                    out.label = format!("Put {} into hand", card_name(out.card_def));
                } else {
                    out.card_def = state.players[actor as usize]
                        .active
                        .energies
                        .get(e as usize)
                        .map(|c| state.cards[c as usize].def_id);
                    out.slot_index = Some(0);
                    out.label =
                        format!("Discard {} to pay retreat cost", card_name(out.card_def));
                }
            }
            Action::SelectNumber(n) => {
                out.number = Some(n);
                match state.pending.top() {
                    Some(PendingStep::ChooseOpponentDiscardTarget {
                        include_stadium: true,
                        ..
                    }) if n == 0 => {
                        out.card_def = state
                            .stadium
                            .map(|(_, c)| state.cards[c as usize].def_id);
                        out.label = format!("Discard Stadium {}", card_name(out.card_def));
                    }
                    Some(PendingStep::ChooseAttachedCard {
                        target_player,
                        slot,
                        dest,
                        ..
                    }) => {
                        out.target_player = Some(target_player);
                        out.slot_index = Some(slot.to_index() as u8);
                        out.card_def = get_slot(state, target_player, slot)
                            .tools
                            .as_slice()
                            .get(n as usize)
                            .map(|c| state.cards[*c as usize].def_id);
                        out.label = match dest {
                            crate::pending::AttachedCardDest::Discard => {
                                format!("Discard {}", card_name(out.card_def))
                            }
                            crate::pending::AttachedCardDest::Hand => {
                                format!("Put {} into hand", card_name(out.card_def))
                            }
                            crate::pending::AttachedCardDest::TopDeck => {
                                format!("Put {} on top of deck", card_name(out.card_def))
                            }
                        };
                    }
                    Some(PendingStep::ChooseOption {
                        purpose: OptionPurpose::CrobatEchoingMadness,
                        ..
                    }) => {
                        out.label = if n == 0 {
                            "Choose Item cards".to_string()
                        } else {
                            "Choose Supporter cards".to_string()
                        };
                    }
                    Some(PendingStep::ChooseOption {
                        purpose: OptionPurpose::AbsolFutureSight,
                        ..
                    }) => {
                        out.label = if n == 0 {
                            "Order your deck".to_string()
                        } else {
                            "Order opponent's deck".to_string()
                        };
                    }
                    Some(PendingStep::ChooseOption {
                        purpose: OptionPurpose::WalkingWakeUndulatingSlice,
                        ..
                    }) => {
                        out.label = format!("Place {n} damage counters on self");
                    }
                    Some(PendingStep::ChooseOption {
                        purpose: OptionPurpose::Kieran,
                        ..
                    }) => {
                        out.label = if n == 0 {
                            "Switch Active with a Benched Pokémon".to_string()
                        } else {
                            "Attacks do 30 more to ex/V".to_string()
                        };
                    }
                    Some(PendingStep::ChooseOption {
                        purpose: OptionPurpose::TymeGuessGroup { .. },
                        ..
                    }) => {
                        let base = n as u16 * 100;
                        out.label = format!("Guess {}–{} HP", base + 10, base + 100);
                    }
                    Some(PendingStep::ChooseOption {
                        purpose: OptionPurpose::TymeGuess { base, .. },
                        ..
                    }) => {
                        out.label = format!("Guess {} HP", base + (n as u16 + 1) * 10);
                    }
                    _ => {
                        out.label = format!("Choose {n}");
                    }
                }
            }
            Action::SelectHand(h) => {
                out.hand_index = Some(h);
                let hand_owner = pending_target_player(state, actor);
                out.card_def = hand_def(state, hand_owner, h);
                if hand_owner != actor {
                    out.target_player = Some(hand_owner);
                }
                let name = card_name(out.card_def);
                out.label = match state.pending.top() {
                    Some(PendingStep::SetupChooseActive { .. }) => {
                        format!("Choose {name} as Active")
                    }
                    Some(PendingStep::SetupChooseBench { .. }) => format!("Bench {name}"),
                    Some(PendingStep::DiscardHand { .. }) => format!("Discard {name}"),
                    Some(PendingStep::DiscardHandFiltered { .. }) => format!("Discard {name}"),
                    Some(PendingStep::DiscardHandForDamage { .. }) => {
                        format!("Discard {name}")
                    }
                    Some(PendingStep::AttachHandEnergy { .. }) => {
                        format!("Attach {name}")
                    }
                    Some(PendingStep::HandToBottom { .. }) => {
                        format!("Put {name} on bottom of deck")
                    }
                    Some(PendingStep::ShuffleHandToDeck { .. }) => {
                        format!("Shuffle {name} into deck")
                    }
                    Some(PendingStep::RevealHandPokemonForDamage { .. }) => {
                        format!("Reveal {name}")
                    }
                    Some(PendingStep::TymeChoosePokemon { .. }) => {
                        format!("Show {name} face down")
                    }
                    Some(PendingStep::ChooseOpponentHandCard { dest, .. }) => match dest {
                        OpponentHandDest::Discard => format!("Discard {name}"),
                        OpponentHandDest::ShuffleIntoDeck => {
                            format!("Shuffle {name} into deck")
                        }
                        OpponentHandDest::Bench => format!("Bench {name}"),
                        OpponentHandDest::BottomDeck => {
                            format!("Put {name} on bottom of deck")
                        }
                        OpponentHandDest::UseSupporterEffect => {
                            format!("Use {name}'s effect")
                        }
                    },
                    Some(PendingStep::RareCandyChooseStage2 { .. }) => {
                        format!("Evolve into {name} with Rare Candy")
                    }
                    _ => match out.card_def.map(card_def).map(|d| d.kind) {
                        Some(CardKind::Pokemon) => format!("Bench {name}"),
                        Some(CardKind::Trainer) => format!("Play {name}"),
                        _ => format!("Play {name}"),
                    },
                };
            }
            Action::PlayHandOnSlot { hand_idx, slot_idx } => {
                out.hand_index = Some(hand_idx);
                out.slot_index = Some(slot_idx);
                out.card_def = hand_def(state, actor, hand_idx);
                out.target_player = Some(actor);
                out.target_def = slot_def(
                    state,
                    actor,
                    SlotRef::from_index(slot_idx as usize).expect("slot index in range"),
                );
                let name = card_name(out.card_def);
                let target = card_name(out.target_def);
                out.label = match out.card_def.map(card_def).map(|d| d.kind) {
                    Some(CardKind::Pokemon) => format!("Evolve {target} into {name}"),
                    Some(CardKind::Energy) => format!("Attach {name} to {target}"),
                    Some(CardKind::Trainer) => format!("Attach {name} to {target}"),
                    None => format!("Attach {name} to {target}"),
                };
            }
            Action::UseAbility(s) => {
                out.slot_index = Some(s);
                out.card_def = slot_def(
                    state,
                    actor,
                    SlotRef::from_index(s as usize).expect("slot index in range"),
                );
                out.label = format!("Use {}'s ability", card_name(out.card_def));
            }
            Action::UseStadium => {
                out.card_def = state
                    .stadium
                    .map(|(_, c)| state.cards[c as usize].def_id);
                out.label = format!("Use stadium {}", card_name(out.card_def));
            }
            Action::SelectSlot(s) => {
                out.slot_index = Some(s);
                let target_player = pending_target_player(state, actor);
                let slot = SlotRef::from_index(s as usize).expect("slot index in range");
                out.target_player = Some(target_player);
                out.target_def = slot_def(state, target_player, slot);
                let name = card_name(out.target_def);
                out.label = match state.pending.top() {
                    Some(PendingStep::PlaceDamageCounters { .. }) => {
                        format!("Place damage counter on {name}")
                    }
                    Some(PendingStep::SnipeChooseTarget { .. }) => format!("Snipe {name}"),
                    Some(PendingStep::MoveDamageTarget { .. }) => {
                        format!("Move damage counter to {name}")
                    }
                    Some(PendingStep::MoveDamageAny { source, .. }) => {
                        if source.is_none() {
                            format!("Move damage counter from {name}")
                        } else {
                            format!("Move damage counter to {name}")
                        }
                    }
                    Some(PendingStep::ChooseOpponentDiscardTarget { .. }) => {
                        format!("Discard attached card from {name}")
                    }
                    Some(PendingStep::MoveEnergyChoice { source, .. }) => {
                        if source.is_none() {
                            format!("Move energy from {name}")
                        } else {
                            format!("Move energy to {name}")
                        }
                    }
                    Some(PendingStep::MoveOpponentEnergyChoice { source, .. }) => {
                        if source.is_none() {
                            format!("Move energy from {name}")
                        } else {
                            format!("Move energy to {name}")
                        }
                    }
                    Some(PendingStep::AttachHandEnergy { .. }) => {
                        format!("Attach Energy to {name}")
                    }
                    Some(PendingStep::DiscardEnergyForDamage { .. }) => {
                        format!("Discard energy from {name}")
                    }
                    Some(PendingStep::PutCountersUntilRemainingHp { .. }) => {
                        format!("Put counters on {name}")
                    }
                    Some(PendingStep::KnockOutExactCounters { .. }) => {
                        format!("Knock out {name}")
                    }
                    Some(PendingStep::MultiTargetDamage { .. }) => {
                        format!("Damage {name}")
                    }
                    Some(PendingStep::ChooseOwnSlot {
                        purpose: SlotPurpose::Heal { .. },
                        ..
                    }) => format!("Heal {name}"),
                    Some(PendingStep::ChooseOwnSlot {
                        purpose: SlotPurpose::HealThenDiscardEnergy { .. },
                        ..
                    }) => format!("Heal {name}"),
                    Some(PendingStep::ChooseOwnSlot {
                        purpose: SlotPurpose::ReturnToHand { .. },
                        ..
                    }) => format!("Return {name} to hand"),
                    Some(PendingStep::ChooseOwnSlot {
                        purpose: SlotPurpose::SwitchSelfThenMoveEnergy { .. },
                        ..
                    }) => format!("Switch to {name}"),
                    Some(PendingStep::ChooseOwnSlot {
                        purpose: SlotPurpose::SwitchSelfThenEvolve,
                        ..
                    }) => format!("Switch to {name}"),
                    Some(PendingStep::ChooseOwnSlot {
                        purpose: SlotPurpose::SwitchSelf,
                        ..
                    }) => format!("Switch to {name}"),
                    Some(PendingStep::ChooseOwnSlot {
                        purpose: SlotPurpose::DamageOwnBench { .. },
                        ..
                    }) => format!("Damage {name}"),
                    Some(PendingStep::ChooseOwnSlot {
                        purpose: SlotPurpose::AttachDiscardEnergyToSlot { .. },
                        ..
                    }) => format!("Attach energy to {name}"),
                    Some(PendingStep::DiscardBasicEnergyFromPlay { .. }) => {
                        format!("Discard energy from {name}")
                    }
                    _ => format!("Select {name}"),
                };
            }
            Action::SelectDeck(d) => {
                out.deck_index = Some(d);
                if let Some(PendingStep::OpponentTopToBench { owner, .. }) =
                    state.pending.top()
                {
                    out.target_player = Some(owner);
                    out.card_def = state.players[owner as usize]
                        .deck
                        .get(d as usize)
                        .map(|c| state.cards[c as usize].def_id);
                    out.label = format!("Put {} onto Bench", card_name(out.card_def));
                } else {
                    out.card_def = state.players[actor as usize]
                        .deck
                        .get(d as usize)
                        .map(|c| state.cards[c as usize].def_id);
                    out.label = format!("Choose {} from deck", card_name(out.card_def));
                }
            }
            Action::SelectDiscard(d) => {
                out.discard_index = Some(d);
                out.card_def = state.players[actor as usize]
                    .discard
                    .get(d as usize)
                    .map(|c| state.cards[c as usize].def_id);
                out.label = format!("Choose {} from discard", card_name(out.card_def));
            }
        }
        out
    }
}

/// Decode one action index without consulting game state (pure `Action::decode`).
pub fn describe_action(index: usize) -> Option<UiAction> {
    UiAction::decode(index)
}

/// Return a pure structural descriptor for every index in `0..N_ACTIONS`.
///
/// This is the canonical source of `ct-ui/1` action-index golden fixtures.
pub fn action_index_descriptors() -> Vec<UiAction> {
    (0..N_ACTIONS)
        .map(|idx| UiAction::decode(idx).expect("every action index decodes"))
        .collect()
}

/// Name of the currently pending engine step, stable for UI protocols.
pub fn pending_kind_name(step: PendingStep) -> &'static str {
    match step {
        PendingStep::SetupChooseActive { .. } => "setup_choose_active",
        PendingStep::SetupChooseBench { .. } => "setup_choose_bench",
        PendingStep::SetupMulliganDraw { .. } => "setup_mulligan_draw",
        PendingStep::DiscardHand { .. } => "discard_hand",
        PendingStep::DiscardHandFiltered { .. } => "discard_hand_filtered",
        PendingStep::DiscardHandForDamage { .. } => "discard_hand_for_damage",
        PendingStep::AttachHandEnergy { .. } => "attach_hand_energy",
        PendingStep::DiscardEnergyForDamage { .. } => "discard_energy_for_damage",
        PendingStep::HandToBottom { .. } => "hand_to_bottom",
        PendingStep::OpponentTopToBench { .. } => "opponent_top_to_bench",
        PendingStep::ShuffleHandToDeck { .. } => "shuffle_hand_to_deck",
        PendingStep::RevealHandPokemonForDamage { .. } => "reveal_hand_pokemon_for_damage",
        PendingStep::PutCountersUntilRemainingHp { .. } => "put_counters_until_remaining_hp",
        PendingStep::KnockOutExactCounters { .. } => "knock_out_exact_counters",
        PendingStep::ShuffleBenchToDeck { .. } => "shuffle_bench_to_deck",
        PendingStep::MultiTargetDamage { .. } => "multi_target_damage",
        PendingStep::GustSwitchFiltered { .. } => "gust_switch_filtered",
        PendingStep::ChooseAttachedEnergyToHand { .. } => "choose_attached_energy_to_hand",
        PendingStep::TymeChoosePokemon { .. } => "tyme_choose_pokemon",
        PendingStep::DrawCards { .. } => "draw_cards",
        PendingStep::DrawUpTo { .. } => "draw_up_to",
        PendingStep::ShuffleDeck { .. } => "shuffle_deck",
        PendingStep::ShuffleHandAndDraw { .. } => "shuffle_hand_and_draw",
        PendingStep::BottomHandAndDraw { .. } => "bottom_hand_and_draw",
        PendingStep::DiscardHandAndDraw { .. } => "discard_hand_and_draw",
        PendingStep::SearchDeck { .. } => "search_deck",
        PendingStep::SearchDiscard { .. } => "search_discard",
        PendingStep::LookTopDeckPick { .. } => "look_top_deck_pick",
        PendingStep::SearchTopDeck { .. } => "search_top_deck",
        PendingStep::GustSwitch { .. } => "gust_switch",
        PendingStep::ChooseOwnSlot { .. } => "choose_own_slot",
        PendingStep::RareCandyChooseStage2 { .. } => "rare_candy_choose_stage2",
        PendingStep::PlaceDamageCounters { .. } => "place_damage_counters",
        PendingStep::MoveDamageTarget { .. } => "move_damage_target",
        PendingStep::DiscardBasicEnergyFromPlay { .. } => "discard_basic_energy_from_play",
        PendingStep::DealAccumulatedDamage { .. } => "deal_accumulated_damage",
        PendingStep::SnipeChooseTarget { .. } => "snipe_choose_target",
        PendingStep::DiscardRetreatEnergy { .. } => "discard_retreat_energy",
        PendingStep::DiscardBenchToLimit { .. } => "discard_bench_to_limit",
        PendingStep::ChoosePrizes { .. } => "choose_prizes",
        PendingStep::PromoteActive { .. } => "promote_active",
        PendingStep::ChooseOpponentHandCard { .. } => "choose_opponent_hand_card",
        PendingStep::ReorderTopDeck { .. } => "reorder_top_deck",
        PendingStep::ChooseOption { .. } => "choose_option",
        PendingStep::HandToDeck { .. } => "hand_to_deck",
        PendingStep::DiscardFromTop { .. } => "discard_from_top",
        PendingStep::TopCardToBottom { .. } => "top_card_to_bottom",
        PendingStep::ShuffleOwnerDeck { .. } => "shuffle_owner_deck",
        PendingStep::ChooseAttack { .. } => "choose_attack",
        PendingStep::MoveCountersToActive { .. } => "move_counters_to_active",
        PendingStep::ChooseAttackLock { .. } => "choose_attack_lock",
        PendingStep::EvolveFromDeckChoose { .. } => "evolve_from_deck_choose",
        PendingStep::MoveEnergyAny { .. } => "move_energy_any",
        PendingStep::MoveEnergyChoice { .. } => "move_energy_choice",
        PendingStep::MoveOpponentEnergyChoice { .. } => "move_opponent_energy_choice",
        PendingStep::MoveDamageAny { .. } => "move_damage_any",
        PendingStep::ChooseOpponentDiscardTarget { .. } => "choose_opponent_discard_target",
        PendingStep::ChooseAttachedCard { .. } => "choose_attached_card",
        PendingStep::LookAtOpponentPrize { .. } => "look_at_opponent_prize",
        PendingStep::LookAtOwnPrize { .. } => "look_at_own_prize",
        PendingStep::ChooseRevealedAttack { .. } => "choose_revealed_attack",
        PendingStep::ChooseRevealedAttackIndex { .. } => "choose_revealed_attack_index",
        PendingStep::ExecuteCopiedAttack { .. } => "execute_copied_attack",
        PendingStep::ChooseOpponentHandCard { .. } => "choose_opponent_hand_card",
        PendingStep::ReorderTopDeck { .. } => "reorder_top_deck",
        PendingStep::TopCardToBottom { .. } => "top_card_to_bottom",
        PendingStep::ShuffleOwnerDeck { .. } => "shuffle_owner_deck",
        PendingStep::ChooseAttack { .. } => "choose_attack",
        PendingStep::MoveCountersToActive { .. } => "move_counters_to_active",
        PendingStep::ChooseAttackLock { .. } => "choose_attack_lock",
        PendingStep::EvolveFromDeckChoose { .. } => "evolve_from_deck_choose",
        PendingStep::MoveEnergyAny { .. } => "move_energy_any",
        PendingStep::LookAtOpponentPrize { .. } => "look_at_opponent_prize",
        PendingStep::ChooseRevealedAttack { .. } => "choose_revealed_attack",
        PendingStep::ChooseRevealedAttackIndex { .. } => "choose_revealed_attack_index",
        PendingStep::ExecuteCopiedAttack { .. } => "execute_copied_attack",
        PendingStep::RunCheckState => "run_check_state",
        PendingStep::FinishEndTurn => "finish_end_turn",
    }
}

/// UI-facing description of the current prompt (`PendingStep`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiPending {
    pub kind: String,
    /// Player who must answer this prompt (`None` for automatic steps).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerId>,
    pub automatic: bool,
    /// Number of remaining selections, when the prompt is a repeated choice.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remaining: Option<u8>,
    /// Numeric bound/count relevant to the prompt (draw count, look count, ...).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<u8>,
}

/// Describe the current `PendingStep`, if any.
pub fn pending_descriptor(state: &GameState) -> Option<UiPending> {
    let step = state.pending.top()?;
    let (remaining, count) = match step {
        PendingStep::SetupMulliganDraw { max_draw, .. } => (None, Some(max_draw)),
        PendingStep::DiscardHand { remaining, .. } => (Some(remaining), None),
        PendingStep::DiscardHandFiltered { remaining, .. } => (Some(remaining), None),
        PendingStep::DiscardHandForDamage { remaining, .. } => (Some(remaining), None),
        PendingStep::AttachHandEnergy { remaining, .. } => (Some(remaining), None),
        PendingStep::DiscardEnergyForDamage { remaining, .. } => (Some(remaining), None),
        PendingStep::HandToBottom { remaining, .. } => (Some(remaining), None),
        PendingStep::OpponentTopToBench { remaining, .. } => (Some(remaining), None),
        PendingStep::ShuffleHandToDeck { remaining, .. } => (Some(remaining), None),
        PendingStep::PutCountersUntilRemainingHp { remaining_hp, .. } => {
            (None, Some(remaining_hp.min(u8::MAX as u16) as u8))
        }
        PendingStep::KnockOutExactCounters {
            required_damage, ..
        } => (None, Some((required_damage / 10).min(u8::MAX as u16) as u8)),
        PendingStep::ShuffleBenchToDeck { remaining, .. } => (Some(remaining), None),
        PendingStep::MultiTargetDamage { remaining, .. } => (Some(remaining), None),
        PendingStep::ChooseAttachedEnergyToHand { remaining, .. } => (Some(remaining), None),
        PendingStep::DrawCards { count, .. } => (None, Some(count)),
        PendingStep::DrawUpTo { target_hand_size, .. } => (None, Some(target_hand_size)),
        PendingStep::ShuffleHandAndDraw { count, .. } => (None, Some(count)),
        PendingStep::BottomHandAndDraw { count, .. } => (None, Some(count)),
        PendingStep::DiscardHandAndDraw { count, .. } => (None, Some(count)),
        PendingStep::SearchDeck { remaining, .. } => (Some(remaining), None),
        PendingStep::SearchDiscard { remaining, .. } => (Some(remaining), None),
        PendingStep::LookTopDeckPick { count, .. } => (None, Some(count)),
        PendingStep::SearchTopDeck {
            look_count,
            remaining,
            ..
        } => (Some(remaining), Some(look_count)),
        PendingStep::ChooseOption { count, .. } => (None, Some(count)),
        PendingStep::HandToDeck { max, remaining, .. } => (Some(remaining), Some(max)),
        PendingStep::DiscardFromTop { look_count, .. } => (Some(look_count), None),
        PendingStep::PlaceDamageCounters { remaining, .. } => (Some(remaining), None),
        PendingStep::MoveDamageTarget { remaining, .. } => (Some(remaining), None),
        PendingStep::DiscardBasicEnergyFromPlay { remaining, .. } => (Some(remaining), None),
        PendingStep::DiscardRetreatEnergy { remaining, .. } => (Some(remaining), None),
        PendingStep::DiscardBenchToLimit { target_limit, .. } => (None, Some(target_limit)),
        PendingStep::ChoosePrizes { remaining, .. } => (Some(remaining), None),
        PendingStep::ChooseOpponentHandCard { remaining, .. } => (Some(remaining), None),
        PendingStep::ReorderTopDeck { count, .. } => (None, Some(count)),
        PendingStep::EvolveFromDeckChoose { remaining, .. } => (Some(remaining), None),
        PendingStep::TopCardToBottom { .. }
        | PendingStep::ShuffleOwnerDeck { .. }
        | PendingStep::ChooseAttack { .. }
        | PendingStep::MoveCountersToActive { .. }
        | PendingStep::ChooseAttackLock { .. }
        | PendingStep::MoveEnergyAny { .. }
        | PendingStep::MoveEnergyChoice { .. }
        | PendingStep::MoveOpponentEnergyChoice { .. }
        | PendingStep::MoveDamageAny { .. }
        | PendingStep::ChooseOpponentDiscardTarget { .. }
        | PendingStep::ChooseAttachedCard { .. }
        | PendingStep::LookAtOpponentPrize { .. }
        | PendingStep::LookAtOwnPrize { .. }
        | PendingStep::ChooseRevealedAttack { .. }
        | PendingStep::ChooseRevealedAttackIndex { .. }
        | PendingStep::ExecuteCopiedAttack { .. }
        | PendingStep::RevealHandPokemonForDamage { .. }
        | PendingStep::GustSwitchFiltered { .. }
        | PendingStep::TymeChoosePokemon { .. } => (None, None),
        PendingStep::SetupChooseActive { .. }
        | PendingStep::SetupChooseBench { .. }
        | PendingStep::ShuffleDeck { .. }
        | PendingStep::GustSwitch { .. }
        | PendingStep::ChooseOwnSlot { .. }
        | PendingStep::RareCandyChooseStage2 { .. }
        | PendingStep::SnipeChooseTarget { .. }
        | PendingStep::DealAccumulatedDamage { .. }
        | PendingStep::PromoteActive { .. }
        | PendingStep::RunCheckState
        | PendingStep::FinishEndTurn => (None, None),
    };
    Some(UiPending {
        kind: pending_kind_name(step).to_string(),
        player: step.acting_player(),
        automatic: step.is_automatic(),
        remaining,
        count,
    })
}

/// Complete, deterministic UI snapshot for one legal viewer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiSnapshot {
    pub protocol: String,
    pub action_space: u16,
    /// Existing strictly fog-of-war-isolated structured view.
    pub view: ObserverView,
    /// UI descriptor of the current prompt, if one is pending.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pending: Option<UiPending>,
    /// One descriptor per entry in `view.legal_actions`, in the same order.
    pub actions: Vec<UiAction>,
    /// Sequence number that will be assigned to the next event. Pass this to
    /// `event_log_from` to poll only new events.
    pub next_event_seq: u32,
    /// Oldest event still present in the fixed 64-entry ring buffer, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub oldest_event_seq: Option<u32>,
}

impl GameState {
    /// One descriptor per legal action for `viewer`, in ascending index order.
    ///
    /// Returns an empty vector when `viewer` is not the acting player, which
    /// prevents the opponent from learning the acting player's hand/deck via
    /// descriptors.
    pub fn action_descriptors(&self, viewer: PlayerId) -> Vec<UiAction> {
        if self.acting_player() != Some(viewer) {
            return Vec::new();
        }
        let mask = self.legal_mask();
        let mut out = Vec::with_capacity(mask.iter().filter(|&&ok| ok).count());
        for (idx, ok) in mask.iter().enumerate() {
            if *ok {
                out.push(UiAction::state_aware(self, viewer, idx));
            }
        }
        out
    }

    /// Describe one action by index, but only when it is legal for `viewer`.
    pub fn describe_action(&self, viewer: PlayerId, index: usize) -> Option<UiAction> {
        if self.acting_player() != Some(viewer) {
            return None;
        }
        if !self.legal_mask().get(index).copied().unwrap_or(false) {
            return None;
        }
        Some(UiAction::state_aware(self, viewer, index))
    }

    /// Build the `ct-ui/1` snapshot for `viewer`.
    pub fn ui_snapshot(&self, viewer: PlayerId) -> UiSnapshot {
        UiSnapshot {
            protocol: UI_PROTOCOL.to_string(),
            action_space: UI_ACTION_SPACE,
            view: self.observe_view(viewer),
            pending: pending_descriptor(self),
            actions: self.action_descriptors(viewer),
            next_event_seq: self.event_log.total_events(),
            oldest_event_seq: self.event_log.oldest_seq(),
        }
    }
}

#[inline]
fn card_name(def_id: Option<CardDefId>) -> &'static str {
    def_id.map(|id| card_def(id).name).unwrap_or("card")
}

#[inline]
fn slot_def(state: &GameState, owner: PlayerId, slot: SlotRef) -> Option<CardDefId> {
    get_slot(state, owner, slot)
        .top_card()
        .map(|c| state.cards[c as usize].def_id)
}

#[inline]
fn hand_def(state: &GameState, player: PlayerId, index: u8) -> Option<CardDefId> {
    state.players[player as usize]
        .hand
        .get(index as usize)
        .map(|c| state.cards[c as usize].def_id)
}

fn pending_target_player(state: &GameState, actor: PlayerId) -> PlayerId {
    match state.pending.top() {
        Some(PendingStep::GustSwitch { target_player, .. }) => target_player,
        Some(PendingStep::GustSwitchFiltered { target_player, .. }) => target_player,
        Some(PendingStep::ChooseOpponentHandCard { .. }) => opponent(actor),
        Some(PendingStep::PlaceDamageCounters { target_player, .. }) => target_player,
        Some(PendingStep::SnipeChooseTarget { target_player, .. }) => target_player,
        Some(
            PendingStep::PutCountersUntilRemainingHp { target_player, .. }
            | PendingStep::KnockOutExactCounters { target_player, .. },
        ) => target_player,
        Some(PendingStep::ShuffleBenchToDeck { target_player, .. }) => target_player,
        Some(PendingStep::MultiTargetDamage { target_player, .. }) => target_player,
        Some(PendingStep::ChooseAttachedEnergyToHand { target_player, .. }) => target_player,
        Some(PendingStep::MoveDamageAny { target_player, .. }) => target_player,
        Some(PendingStep::MoveOpponentEnergyChoice { target_player, .. }) => target_player,
        Some(PendingStep::OpponentTopToBench { owner, .. }) => owner,
        Some(PendingStep::MoveCountersToActive { source_owner, .. }) => source_owner,
        Some(PendingStep::ChooseOpponentDiscardTarget { target_player, .. })
        | Some(PendingStep::ChooseAttachedCard { target_player, .. }) => target_player,
        Some(PendingStep::MoveDamageTarget { .. }) => opponent(actor),
        Some(
            PendingStep::ChooseOwnSlot { player, .. }
            | PendingStep::DiscardBasicEnergyFromPlay { player, .. }
            | PendingStep::RareCandyChooseStage2 { player, .. }
            | PendingStep::PromoteActive { player }
            | PendingStep::DiscardBenchToLimit { player, .. },
        ) => player,
        _ => actor,
    }
}
