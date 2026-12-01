use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::types::{CardDefId, CardInstId, CardStack, PRIZE_COUNT, PlayerId};

/// Capacity of the fixed-size in-state event ring buffer (zero heap allocation).
pub const EVENT_LOG_CAP: usize = 64;

/// Who is legally allowed to observe a recorded `GameEvent`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum EventVisibility {
    #[default]
    Public = 0,
    PlayerOnly(PlayerId) = 1,
}

/// High-level semantic event types emitted by `ct-core` during `step()`.
/// Aligns with `cabt`'s `logs` stream and serves as the foundation for UI animations (M5).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum EventKind {
    #[default]
    ActionTaken = 0,
    TurnStarted = 1,
    AttackUsed = 2,
    PokemonKO = 3,
    PrizeTaken = 4,
    DeckShuffled = 5,
    GameFinished = 6,
}

/// Compact, zero-allocation event record stored in `GameState::event_log`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameEvent {
    pub seq: u32,
    pub turn: u16,
    pub actor: PlayerId,
    pub kind: EventKind,
    /// Relevant `CardDefId` (0 if hidden or not applicable — never leaks opponent's hidden cards).
    pub card_def: CardDefId,
    /// Action index, damage/prize count, or winner code depending on `kind`.
    pub value: u16,
    /// Board slot index (0 = Active, 1..=8 = Bench, 0xFF = N/A).
    pub slot: u8,
    pub visibility: EventVisibility,
}

/// Fixed-capacity ring buffer of recent `GameEvent`s with zero heap allocation.
#[derive(Clone, Copy, Debug)]
pub struct EventLog {
    entries: [GameEvent; EVENT_LOG_CAP],
    head: u8,
    len: u8,
    next_seq: u32,
}

impl Default for EventLog {
    fn default() -> Self {
        Self::new()
    }
}

impl PartialEq for EventLog {
    fn eq(&self, other: &Self) -> bool {
        if self.len != other.len || self.next_seq != other.next_seq {
            return false;
        }
        for i in 0..(self.len as usize) {
            if self.get(i) != other.get(i) {
                return false;
            }
        }
        true
    }
}

impl Eq for EventLog {}

impl EventLog {
    pub const fn new() -> Self {
        Self {
            entries: [GameEvent {
                seq: 0,
                turn: 0,
                actor: 0,
                kind: EventKind::ActionTaken,
                card_def: 0,
                value: 0,
                slot: 0xFF,
                visibility: EventVisibility::Public,
            }; EVENT_LOG_CAP],
            head: 0,
            len: 0,
            next_seq: 0,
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
    pub const fn total_events(&self) -> u32 {
        self.next_seq
    }

    #[inline]
    pub fn push(&mut self, mut ev: GameEvent) {
        ev.seq = self.next_seq;
        self.next_seq = self.next_seq.wrapping_add(1);
        let idx = ((self.head as usize) + (self.len as usize)) % EVENT_LOG_CAP;
        self.entries[idx] = ev;
        if (self.len as usize) < EVENT_LOG_CAP {
            self.len += 1;
        } else {
            self.head = ((self.head as usize + 1) % EVENT_LOG_CAP) as u8;
        }
    }

    #[inline]
    pub fn get(&self, offset: usize) -> Option<GameEvent> {
        if offset >= self.len as usize {
            return None;
        }
        let idx = ((self.head as usize) + offset) % EVENT_LOG_CAP;
        Some(self.entries[idx])
    }

    /// Oldest sequence number still retained by the ring buffer.
    ///
    /// `None` means no events have been recorded yet. A client polling with
    /// `events_from(cursor)` can detect a dropped tail when `cursor < oldest_seq`.
    #[inline]
    pub fn oldest_seq(&self) -> Option<u32> {
        self.get(0).map(|ev| ev.seq)
    }

    /// Return all events in chronological order (omniscient).
    pub fn all_events(&self) -> Vec<GameEvent> {
        let mut out = Vec::with_capacity(self.len as usize);
        for i in 0..(self.len as usize) {
            if let Some(ev) = self.get(i) {
                out.push(ev);
            }
        }
        out
    }

    /// Return events with `seq >= from_seq` (omniscient).
    pub fn events_from(&self, from_seq: u32) -> Vec<GameEvent> {
        let mut out = Vec::new();
        for i in 0..(self.len as usize) {
            if let Some(ev) = self.get(i) {
                if ev.seq >= from_seq {
                    out.push(ev);
                }
            }
        }
        out
    }

    /// Return events legally visible to `viewer`, strictly redacting opponent-private events.
    pub fn visible_events(&self, viewer: PlayerId) -> Vec<GameEvent> {
        self.visible_events_from(viewer, 0)
    }

    /// Return events with `seq >= from_seq` that are legally visible to `viewer`.
    ///
    /// Private events owned by the opponent are redacted exactly like
    /// [`Self::visible_events`], preserving sequence continuity.
    pub fn visible_events_from(&self, viewer: PlayerId, from_seq: u32) -> Vec<GameEvent> {
        let mut out = Vec::with_capacity(self.len as usize);
        for i in 0..(self.len as usize) {
            if let Some(ev) = self.get(i) {
                if ev.seq < from_seq {
                    continue;
                }
                out.push(redact_event(ev, viewer));
            }
        }
        out
    }
}

#[inline]
fn redact_event(mut ev: GameEvent, viewer: PlayerId) -> GameEvent {
    match ev.visibility {
        EventVisibility::Public => ev,
        EventVisibility::PlayerOnly(p) if p == viewer => ev,
        EventVisibility::PlayerOnly(_) => {
            // Redact hidden details while preserving public sequence continuity.
            ev.card_def = 0;
            ev.value = 0;
            ev.slot = 0xFF;
            ev
        }
    }
}

impl Serialize for EventLog {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let items = self.all_events();
        (self.next_seq, items).serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for EventLog {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let (next_seq, items) = <(u32, Vec<GameEvent>)>::deserialize(deserializer)?;
        let mut log = EventLog::new();
        for ev in items {
            // Preserve the recorded sequence number: `push` normally assigns
            // `next_seq`, which would renumber a wrapped ring on roundtrip.
            log.next_seq = ev.seq;
            log.push(ev);
        }
        log.next_seq = next_seq;
        Ok(log)
    }
}

/// Engine-maintained legal card-counting & prize tracker for a single player.
/// Strictly records only information that this player has legally observed during the match.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerKnowledge {
    /// Whether this player has legally inspected their deck (e.g. via `SearchDeck`),
    /// allowing exact deduction of their remaining face-down prize card multiset.
    pub has_searched_deck: bool,
    /// Sorted multiset of `CardDefId`s locked in remaining face-down prizes once `has_searched_deck == true`.
    /// Stored sorted so it never leaks which specific prize slot holds which card.
    pub known_prize_pool: [CardDefId; PRIZE_COUNT],
    pub known_prize_pool_len: u8,
    /// Cards legally known to be at the very top of this player's deck (top = `len - 1`).
    pub known_deck_top: CardStack<8>,
    /// Cards legally known to be at the bottom of this player's deck (index 0 = deepest bottom).
    pub known_deck_bottom: CardStack<16>,
    /// True if `known_deck_bottom` was shuffled before being placed on bottom (e.g. Iono).
    /// When true, `observe_view` exposes the multiset sorted rather than in internal order.
    pub known_bottom_unordered: bool,
}

impl Default for PlayerKnowledge {
    fn default() -> Self {
        Self::new()
    }
}

impl PlayerKnowledge {
    pub const fn new() -> Self {
        Self {
            has_searched_deck: false,
            known_prize_pool: [0; PRIZE_COUNT],
            known_prize_pool_len: 0,
            known_deck_top: CardStack::new(),
            known_deck_bottom: CardStack::new(),
            known_bottom_unordered: false,
        }
    }

    #[inline]
    pub fn known_prize_pool_slice(&self) -> &[CardDefId] {
        &self.known_prize_pool[..self.known_prize_pool_len as usize]
    }

    /// Lock the remaining face-down prize multiset after the player legally inspects their deck.
    pub fn lock_prize_pool(&mut self, face_down_prize_defs: &[CardDefId]) {
        self.has_searched_deck = true;
        let n = face_down_prize_defs.len().min(PRIZE_COUNT);
        self.known_prize_pool[..n].copy_from_slice(&face_down_prize_defs[..n]);
        self.known_prize_pool[..n].sort_unstable();
        self.known_prize_pool_len = n as u8;
    }

    /// Remove one copy of `def_id` from `known_prize_pool` when a face-down prize is taken.
    pub fn on_prize_taken(&mut self, def_id: CardDefId) {
        if !self.has_searched_deck {
            return;
        }
        let n = self.known_prize_pool_len as usize;
        for i in 0..n {
            if self.known_prize_pool[i] == def_id {
                let mut j = i;
                while j + 1 < n {
                    self.known_prize_pool[j] = self.known_prize_pool[j + 1];
                    j += 1;
                }
                self.known_prize_pool[n - 1] = 0;
                self.known_prize_pool_len -= 1;
                return;
            }
        }
    }

    /// Clear known deck ordering whenever this player's deck is shuffled.
    #[inline]
    pub fn on_deck_shuffled(&mut self) {
        self.known_deck_top.clear();
        self.known_deck_bottom.clear();
        self.known_bottom_unordered = false;
    }

    /// Update known top/bottom tracking after a card is popped from the top of `deck`.
    #[inline]
    pub fn on_deck_pop(&mut self, remaining_deck_len: usize) {
        if !self.known_deck_top.is_empty() {
            self.known_deck_top.pop();
        }
        while self.known_deck_bottom.len() > remaining_deck_len {
            self.known_deck_bottom.pop();
        }
    }

    /// Update known bottom tracking when cards are inserted at the bottom (index 0) of `deck`.
    pub fn on_deck_push_bottom(&mut self, cards: &[CardInstId], unordered: bool) {
        if cards.is_empty() {
            return;
        }
        if cards.len() + self.known_deck_bottom.len() > 16 {
            // Keep the deepest 16 known bottom cards
            let mut tmp = [0u8; 16];
            let mut k = 0usize;
            for &c in cards {
                if k < 16 {
                    tmp[k] = c;
                    k += 1;
                }
            }
            for &c in self.known_deck_bottom.as_slice() {
                if k < 16 {
                    tmp[k] = c;
                    k += 1;
                }
            }
            self.known_deck_bottom.clear();
            for &c in &tmp[..k] {
                self.known_deck_bottom.push(c);
            }
        } else {
            let mut tmp = [0u8; 16];
            let mut k = 0usize;
            for &c in cards {
                tmp[k] = c;
                k += 1;
            }
            for &c in self.known_deck_bottom.as_slice() {
                tmp[k] = c;
                k += 1;
            }
            self.known_deck_bottom.clear();
            for &c in &tmp[..k] {
                self.known_deck_bottom.push(c);
            }
        }
        if unordered {
            self.known_bottom_unordered = true;
        }
    }

    /// Remove a specific card from known top/bottom if it was plucked out of the deck.
    #[inline]
    pub fn on_deck_remove_card(&mut self, card: CardInstId) {
        self.known_deck_top.remove_item(card);
        self.known_deck_bottom.remove_item(card);
    }
}
