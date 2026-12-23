//! The plugin's events: what its components say happened.
//!
//! Each is declared here once and offered to scripts by a
//! `ComponentEventRegistration` of the component that raises it, so with the
//! plugin disabled they are on no hub and in no palette. The names have no
//! `Class.` part: a script hears them as `On <Name>`, scoped to its object or
//! to the whole game, and saved graphs name them so.

use pulsar_events::gamma::{Channel, DynValue, EventDescriptor, FieldType};
use pulsar_events::EventHub;
use pulsar_world_registry::pulsar_script_vm::{EventDecl, EventField, Type};
use pulsar_world_registry::ComponentEventRegistration;

use crate::health::HEALTH_CLASS_NAME;
use crate::interaction::{INTERACTABLE_CLASS_NAME, INTERACTOR_CLASS_NAME};
use crate::score::SCORE_CLASS_NAME;

/// One event: its name and fields, in order.
#[derive(Clone, Copy, Debug)]
pub struct GameplayEvent {
    pub name: &'static str,
    pub fields: &'static [(&'static str, FieldType)],
}

/// `entity`'s health changed, for any reason. On `entity`'s channel.
pub const HEALTH_CHANGED: GameplayEvent = GameplayEvent {
    name: "HealthChanged",
    fields: &[
        ("entity", FieldType::U64),
        ("health", FieldType::F64),
        ("max_health", FieldType::F64),
    ],
};

/// `entity`'s health reached 0; `instigator` dealt the last damage (0 when
/// unknown). On `entity`'s channel and the global one.
pub const DIED: GameplayEvent = GameplayEvent {
    name: "Died",
    fields: &[("entity", FieldType::U64), ("instigator", FieldType::U64)],
};

/// `entity`'s score is now `score`, `delta` more than before. On `entity`'s
/// channel and the global one.
pub const SCORE_CHANGED: GameplayEvent = GameplayEvent {
    name: "ScoreChanged",
    fields: &[
        ("entity", FieldType::U64),
        ("score", FieldType::I64),
        ("delta", FieldType::I64),
    ],
};

/// What `entity` can use changed: `target` is the object, none (with an empty
/// `prompt`) when nothing is in reach. On `entity`'s channel and the global
/// one.
pub const INTERACTION_FOCUS_CHANGED: GameplayEvent = GameplayEvent {
    name: "InteractionFocusChanged",
    fields: &[
        ("entity", FieldType::U64),
        ("target", FieldType::U64),
        ("prompt", FieldType::Str),
    ],
};

/// `instigator` used `entity`. On `entity`'s channel and the global one.
pub const INTERACTED: GameplayEvent = GameplayEvent {
    name: "Interacted",
    fields: &[("entity", FieldType::U64), ("instigator", FieldType::U64)],
};

impl GameplayEvent {
    /// The hub's descriptor: the same one scripts' declaration makes.
    pub fn descriptor(&self) -> EventDescriptor {
        EventDescriptor::dynamic(self.name, self.fields.iter().cloned())
    }

    /// The script-side declaration (`u64` fields are entities).
    pub fn declaration(&self) -> EventDecl {
        EventDecl {
            name: self.name.to_owned(),
            fields: self
                .fields
                .iter()
                .map(|(name, ty)| {
                    let ty = match ty {
                        FieldType::Bool => Type::Bool,
                        FieldType::I64 => Type::Int,
                        FieldType::F64 => Type::Float,
                        FieldType::U64 => Type::Entity,
                        // No event here carries bytes.
                        FieldType::Str | FieldType::Bytes => Type::Str,
                    };
                    EventField::new(*name, ty)
                })
                .collect(),
        }
    }

    /// Queue it on the channel of each entity in `to`, and on the global one
    /// when `global`.
    pub(crate) fn publish(
        &self,
        hub: &EventHub,
        to: u64,
        global: bool,
        fields: impl Fn() -> Vec<DynValue>,
    ) {
        let channels =
            std::iter::once(Channel::Entity(to)).chain(global.then_some(Channel::Global));
        for channel in channels {
            if let Err(error) = hub.publish_named(channel, self.name, fields()) {
                tracing::warn!(event = self.name, %error, "gameplay event was refused");
            }
        }
    }
}

/// Offers `$event` to scripts as an event of the component class `$class`.
macro_rules! offer {
    ($($class:expr => $event:ident),* $(,)?) => {$(
        inventory::submit! {
            ComponentEventRegistration {
                class_name: $class,
                descriptor: || $event.descriptor(),
                declaration: || $event.declaration(),
            }
        }
    )*};
}

offer! {
    HEALTH_CLASS_NAME => HEALTH_CHANGED,
    HEALTH_CLASS_NAME => DIED,
    SCORE_CLASS_NAME => SCORE_CHANGED,
    INTERACTOR_CLASS_NAME => INTERACTION_FOCUS_CHANGED,
    INTERACTABLE_CLASS_NAME => INTERACTED,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_event_is_offered_under_its_own_component() {
        let offered = |class: &str, event: &GameplayEvent| {
            pulsar_world_registry::component_event_registrations().any(|r| {
                r.class_name == class
                    && (r.descriptor)() == event.descriptor()
                    && (r.declaration)() == event.declaration()
            })
        };
        assert!(offered(HEALTH_CLASS_NAME, &HEALTH_CHANGED));
        assert!(offered(HEALTH_CLASS_NAME, &DIED));
        assert!(offered(SCORE_CLASS_NAME, &SCORE_CHANGED));
        assert!(offered(INTERACTOR_CLASS_NAME, &INTERACTION_FOCUS_CHANGED));
        assert!(offered(INTERACTABLE_CLASS_NAME, &INTERACTED));
    }
}
