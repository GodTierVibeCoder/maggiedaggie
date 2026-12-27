//! Priority-ordered simulation events and the message log.
//!
//! Systems never mutate each other's state directly; they push [`SimEvent`]s, which are
//! drained in `(priority, insertion order)` order. Handlers may push follow-up events
//! (an attack produces damage, damage may produce a death).

use crate::grid::GridPos;
use bevy_ecs::prelude::*;
use std::cmp::{Ordering, Reverse};
use std::collections::{BinaryHeap, VecDeque};

/// Lower values are processed first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EventPriority {
    Movement = 10,
    Inventory = 15,
    Cultivation = 16,
    Attack = 20,
    Damage = 30,
    Death = 40,
    Narrative = 100,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimEvent {
    Moved { entity: Entity, from: GridPos, to: GridPos },
    CloudVault { actor: Entity, from: GridPos, obstacle: GridPos },
    ItemPickedUp { actor: Entity, item: Entity },
    ItemDropped { actor: Entity, item: Entity },
    /// Equip `item` on body part index `part` of `actor`.
    ItemEquipped { actor: Entity, item: Entity, part: usize },
    ItemUnequipped { actor: Entity, item: Entity },
    ItemUsed { actor: Entity, item: Entity },
    ItemThrown { actor: Entity, item: Entity, target: GridPos },
    Meditated { actor: Entity },
    BreakthroughAttempted { actor: Entity },
    TechniqueUsed { actor: Entity, slot: u8, target: GridPos },
    AttackAttempt { attacker: Entity, target: Entity },
    AimedAttackAttempt { attacker: Entity, target: Entity, aim: crate::components::AimTarget },
    SmashProp { actor: Entity, target: Entity, damage: i32 },
    Damage { target: Entity, source: Option<Entity>, amount: i32 },
    Died { entity: Entity, killer: Option<Entity> },
    /// Free-form narrative line appended to the log after all mechanical events resolve.
    Message(String),
}

impl SimEvent {
    pub fn priority(&self) -> EventPriority {
        match self {
            SimEvent::Moved { .. } | SimEvent::CloudVault { .. } => EventPriority::Movement,
            SimEvent::ItemPickedUp { .. }
            | SimEvent::ItemDropped { .. }
            | SimEvent::ItemEquipped { .. }
            | SimEvent::ItemUnequipped { .. }
            | SimEvent::ItemUsed { .. } => EventPriority::Inventory,
            SimEvent::ItemThrown { .. } => EventPriority::Attack,
            SimEvent::Meditated { .. } | SimEvent::BreakthroughAttempted { .. } => EventPriority::Cultivation,
            SimEvent::TechniqueUsed { .. } => EventPriority::Attack,
            SimEvent::AttackAttempt { .. }
            | SimEvent::AimedAttackAttempt { .. }
            | SimEvent::SmashProp { .. } => EventPriority::Attack,
            SimEvent::Damage { .. } => EventPriority::Damage,
            SimEvent::Died { .. } => EventPriority::Death,
            SimEvent::Message(_) => EventPriority::Narrative,
        }
    }
}

#[derive(Debug)]
struct QueuedEvent {
    priority: EventPriority,
    seq: u64,
    event: SimEvent,
}

impl PartialEq for QueuedEvent {
    fn eq(&self, other: &Self) -> bool {
        (self.priority, self.seq) == (other.priority, other.seq)
    }
}
impl Eq for QueuedEvent {}
impl PartialOrd for QueuedEvent {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for QueuedEvent {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.priority, self.seq).cmp(&(other.priority, other.seq))
    }
}

/// Deterministic min-priority queue of pending events.
#[derive(Resource, Debug, Default)]
pub struct EventQueue {
    heap: BinaryHeap<Reverse<QueuedEvent>>,
    next_seq: u64,
}

impl EventQueue {
    pub fn push(&mut self, event: SimEvent) {
        let queued = QueuedEvent { priority: event.priority(), seq: self.next_seq, event };
        self.next_seq += 1;
        self.heap.push(Reverse(queued));
    }

    pub fn pop(&mut self) -> Option<SimEvent> {
        self.heap.pop().map(|Reverse(q)| q.event)
    }

    pub fn is_empty(&self) -> bool {
        self.heap.is_empty()
    }

    pub fn len(&self) -> usize {
        self.heap.len()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LogEntry {
    pub tick: u64,
    pub text: String,
}

/// Player-facing message history (bounded).
#[derive(Resource, Debug, Default)]
pub struct MessageLog {
    entries: VecDeque<LogEntry>,
    total: u64,
}

impl MessageLog {
    pub const CAPACITY: usize = 500;

    pub fn push(&mut self, tick: u64, text: impl Into<String>) {
        if self.entries.len() == Self::CAPACITY {
            self.entries.pop_front();
        }
        self.entries.push_back(LogEntry { tick, text: text.into() });
        self.total += 1;
    }

    pub fn entries(&self) -> impl DoubleEndedIterator<Item = &LogEntry> + ExactSizeIterator {
        self.entries.iter()
    }

    /// Replace the log contents (used when loading a save).
    pub(crate) fn restore(&mut self, entries: Vec<LogEntry>, total: u64) {
        self.entries = entries.into_iter().collect();
        self.total = total;
    }

    /// Total messages ever logged (monotonic; useful for change detection).
    pub fn total(&self) -> u64 {
        self.total
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_drain_by_priority_then_fifo() {
        let mut q = EventQueue::default();
        q.push(SimEvent::Message("narrative".into()));
        q.push(SimEvent::Message("narrative 2".into()));
        let e = Entity::from_raw_u32(1).unwrap();
        q.push(SimEvent::Died { entity: e, killer: None });
        q.push(SimEvent::Moved { entity: e, from: GridPos::new(0, 0), to: GridPos::new(1, 0) });

        assert!(matches!(q.pop(), Some(SimEvent::Moved { .. })));
        assert!(matches!(q.pop(), Some(SimEvent::Died { .. })));
        assert_eq!(q.pop(), Some(SimEvent::Message("narrative".into())));
        assert_eq!(q.pop(), Some(SimEvent::Message("narrative 2".into())));
        assert!(q.pop().is_none());
    }
}
