use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub type PlayerId = u8;
pub type CardInstId = u8;
pub type CardDefId = u16;

pub const NUM_PLAYERS: usize = 2;
pub const DECK_SIZE: usize = 60;
pub const TOTAL_CARDS: usize = NUM_PLAYERS * DECK_SIZE;
pub const MAX_BENCH: usize = 8;
pub const DEFAULT_BENCH_LIMIT: u8 = 5;
pub const PRIZE_COUNT: usize = 6;
pub const MAX_SLOTS: usize = 1 + MAX_BENCH; // 0 = Active, 1..=8 = Bench(0..8)

#[inline]
pub const fn opponent(p: PlayerId) -> PlayerId {
    1 - p
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum EnergyType {
    Grass = 0,
    Fire = 1,
    Water = 2,
    Lightning = 3,
    Psychic = 4,
    Fighting = 5,
    Darkness = 6,
    Metal = 7,
    Dragon = 8,
    Colorless = 9,
    /// Legacy Sun & Moon-era type, needed for the historical pool.
    Fairy = 10,
}

impl EnergyType {
    pub const COUNT: usize = 11;
    #[inline]
    pub const fn idx(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum CardKind {
    Pokemon = 0,
    Trainer = 1,
    Energy = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum TrainerKind {
    Item = 0,
    Supporter = 1,
    Stadium = 2,
    Tool = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Stage {
    Basic = 0,
    Stage1 = 1,
    Stage2 = 2,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CardFlags(pub u64);

impl CardFlags {
    pub const NONE: Self = Self(0);
    pub const IS_EX: Self = Self(1 << 0);
    pub const IS_TERA: Self = Self(1 << 1);
    pub const IS_RULE_BOX: Self = Self(1 << 2);
    pub const IS_BASIC_ENERGY: Self = Self(1 << 3);
    pub const IS_FOSSIL_DOLL: Self = Self(1 << 4);
    pub const IS_ANCIENT: Self = Self(1 << 5);
    pub const IS_FUTURE: Self = Self(1 << 6);
    pub const IS_ACE_SPEC: Self = Self(1 << 7);
    pub const HAS_ABILITY: Self = Self(1 << 8);
    pub const HAS_ACTIVE_ABILITY: Self = Self(1 << 9);
    pub const HAS_ON_EVOLVE_ABILITY: Self = Self(1 << 10);
    pub const HAS_ON_BENCH_ABILITY: Self = Self(1 << 11);
    pub const IS_ABILITY_LOCKER: Self = Self(1 << 12);
    pub const IS_TM_TOOL: Self = Self(1 << 13);
    /// Card text contains at least one attack/Ability/Trainer effect that the
    /// pure-data `AttackExtra` compiler could not lower. Set by
    /// `tools/gen_carddb`; the card only counts as *behaviourally implemented*
    /// once a `ct-sets` script claims it (`CardDef::script != 0`).
    pub const NEEDS_SCRIPT: Self = Self(1 << 14);
    /// The card's regulation mark is outside the active Standard rotation
    /// profile used to generate this database. Kept in the pool so Functional
    /// Card IDs stay stable across rotations, but rejected by Standard deck
    /// legality checks.
    pub const IS_ROTATED: Self = Self(1 << 15);
    /// Card belongs to the "Team Rocket's" group (name prefix), used by deck searches.
    pub const IS_TEAM_ROCKET_POKEMON: Self = Self(1 << 16);
    pub const IS_TEAM_ROCKET_SUPPORTER: Self = Self(1 << 17);
    /// "Hop's" Pokémon group.
    pub const IS_HOP_POKEMON: Self = Self(1 << 18);
    /// "Ethan's" Pokémon group.
    pub const IS_ETHAN_POKEMON: Self = Self(1 << 19);
    /// GX Pokémon (Sun & Moon era). They are Rule Box Pokémon worth 2 Prizes,
    /// but are distinct from modern `ex` Pokémon (IS_EX stays false).
    pub const IS_GX: Self = Self(1 << 20);

    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    #[inline]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SpecialConditions(pub u8);

impl SpecialConditions {
    pub const NONE: u8 = 0;
    pub const POISONED: u8 = 1 << 0;
    pub const BURNED: u8 = 1 << 1;
    pub const ASLEEP: u8 = 1 << 2;
    pub const PARALYZED: u8 = 1 << 3;
    pub const CONFUSED: u8 = 1 << 4;
    pub const ROTATION_MASK: u8 = Self::ASLEEP | Self::PARALYZED | Self::CONFUSED;

    #[inline]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    #[inline]
    pub const fn has(self, flag: u8) -> bool {
        (self.0 & flag) != 0
    }

    /// Apply a special condition respecting PTCG mutual exclusion:
    /// Asleep, Paralyzed, and Confused overwrite each other, while
    /// Poisoned and Burned can coexist with any condition.
    #[inline]
    pub fn apply(&mut self, cond: u8) {
        if (cond & Self::ROTATION_MASK) != 0 {
            self.0 &= !Self::ROTATION_MASK;
        }
        self.0 |= cond;
    }

    #[inline]
    pub fn remove(&mut self, cond: u8) {
        self.0 &= !cond;
    }

    #[inline]
    pub fn clear(&mut self) {
        self.0 = 0;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SlotRef {
    Active,
    Bench(u8),
}

impl SlotRef {
    #[inline]
    pub const fn to_index(self) -> usize {
        match self {
            SlotRef::Active => 0,
            SlotRef::Bench(b) => 1 + (b as usize),
        }
    }

    #[inline]
    pub const fn from_index(idx: usize) -> Option<Self> {
        if idx == 0 {
            Some(SlotRef::Active)
        } else if idx <= MAX_BENCH {
            Some(SlotRef::Bench((idx - 1) as u8))
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct EventMask(pub u32);

impl EventMask {
    pub const NONE: Self = Self(0);
    pub const CHECK_HP: Self = Self(1 << 0);
    pub const CHECK_BENCH_LIMIT: Self = Self(1 << 1);
    pub const CHECK_RETREAT_COST: Self = Self(1 << 2);
    pub const CHECK_ATTACK_COST: Self = Self(1 << 3);
    pub const CHECK_PROVIDED_ENERGY: Self = Self(1 << 4);
    pub const PUT_DAMAGE: Self = Self(1 << 5);
    pub const DEAL_DAMAGE: Self = Self(1 << 6);
    pub const PUT_COUNTERS: Self = Self(1 << 7);

    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }

    #[inline]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ZoneMask(pub u8);

impl ZoneMask {
    pub const NONE: Self = Self(0);
    pub const ACTIVE: Self = Self(1 << 0);
    pub const BENCH: Self = Self(1 << 1);
    pub const STADIUM: Self = Self(1 << 2);
    pub const HAND: Self = Self(1 << 3);
    pub const DISCARD: Self = Self(1 << 4);
    pub const IN_PLAY: Self = Self(Self::ACTIVE.0 | Self::BENCH.0);

    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }
}

/// Fixed-capacity stack of card instance IDs with zero heap allocation.
#[derive(Clone, Copy, Debug)]
pub struct CardStack<const N: usize> {
    items: [CardInstId; N],
    len: u8,
}

impl<const N: usize> PartialEq for CardStack<N> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}
impl<const N: usize> Eq for CardStack<N> {}

impl<const N: usize> Default for CardStack<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> CardStack<N> {
    #[inline]
    pub const fn new() -> Self {
        Self {
            items: [0; N],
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
    pub fn as_slice(&self) -> &[CardInstId] {
        &self.items[..self.len as usize]
    }

    #[inline]
    pub fn as_mut_slice(&mut self) -> &mut [CardInstId] {
        let l = self.len as usize;
        &mut self.items[..l]
    }

    #[inline]
    pub fn get(&self, idx: usize) -> Option<CardInstId> {
        if idx < self.len as usize {
            Some(self.items[idx])
        } else {
            None
        }
    }

    #[inline]
    pub fn top(&self) -> Option<CardInstId> {
        if self.len == 0 {
            None
        } else {
            Some(self.items[(self.len - 1) as usize])
        }
    }

    #[inline]
    pub fn push(&mut self, id: CardInstId) -> bool {
        let l = self.len as usize;
        if l >= N {
            return false;
        }
        self.items[l] = id;
        self.len += 1;
        true
    }

    #[inline]
    pub fn pop(&mut self) -> Option<CardInstId> {
        if self.len == 0 {
            return None;
        }
        self.len -= 1;
        Some(self.items[self.len as usize])
    }

    pub fn remove_at(&mut self, idx: usize) -> Option<CardInstId> {
        let l = self.len as usize;
        if idx >= l {
            return None;
        }
        let val = self.items[idx];
        let mut i = idx;
        while i + 1 < l {
            self.items[i] = self.items[i + 1];
            i += 1;
        }
        self.len -= 1;
        Some(val)
    }

    pub fn remove_item(&mut self, id: CardInstId) -> bool {
        let l = self.len as usize;
        for i in 0..l {
            if self.items[i] == id {
                self.remove_at(i);
                return true;
            }
        }
        false
    }

    #[inline]
    pub fn contains(&self, id: CardInstId) -> bool {
        self.as_slice().contains(&id)
    }

    #[inline]
    pub fn clear(&mut self) {
        self.len = 0;
    }
}

impl<const N: usize> Serialize for CardStack<N> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.as_slice().serialize(serializer)
    }
}

impl<'de, const N: usize> Deserialize<'de> for CardStack<N> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let v = Vec::<CardInstId>::deserialize(deserializer)?;
        if v.len() > N {
            return Err(serde::de::Error::custom("CardStack capacity exceeded"));
        }
        let mut stack = CardStack::new();
        for id in v {
            stack.push(id);
        }
        Ok(stack)
    }
}
