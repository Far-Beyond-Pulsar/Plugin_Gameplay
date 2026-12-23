//! `ScoreComponent`: a number of points on an object (the game state's team
//! score, a controller's or character's own).
//!
//! It is the score other objects can read (a component getter on another
//! object; a Blueprint variable cannot be read from outside) and it reports
//! every change with the engine's `ScoreChanged` event, on the object's
//! channel and the global one, so a HUD or the match rules react without
//! polling.
//!
//! An object without the component costs nothing. An instance's frame is a
//! comparison; it writes only when something changed.

use engine_backend::scene::{ClassSpec, ComponentsBuilder};
use engine_class_derive::{engine_class, world_component};
use pulsar_events::builtin::ScoreChanged;
use pulsar_events::gamma::Channel;
use pulsar_scenedb::{Entity, World};
use pulsar_world_registry::pulsar_component_lifecycle::{ActorCx, ActorTable};

/// The class name scripts and level files use.
pub const SCORE_CLASS_NAME: &str = "ScoreComponent";

/// Points, reporting `ScoreChanged`.
#[engine_class(category = "Gameplay", clone, debug, serialize, deserialize)]
#[category("Score", category_color = "#F4A261")]
#[serde(default)]
#[derive(Default)]
pub struct ScoreComponent {
    /// The points.
    #[property(min = -1000000000.0, max = 1000000000.0, step = 1.0, category = "Score")]
    pub score: i32,
    /// The score as last reported; `None` before play. Never saved.
    #[serde(skip)]
    pub reported: Option<i32>,
}

impl ScoreComponent {
    /// `(score, change)` since the last call, if it changed.
    pub fn take_change(&mut self) -> Option<(i32, i64)> {
        let before = self.reported.replace(self.score)?;
        (before != self.score).then(|| (self.score, i64::from(self.score) - i64::from(before)))
    }
}

/// A `World` class; [`build`] registers it.
#[world_component]
impl ScoreComponent {}

/// The script surface. Reading and writing the score itself is the `score`
/// property.
#[pulsar_scenedb::component_methods]
impl ScoreComponent {
    /// Add `points` (negative takes away).
    #[reflect_method(category = "Score")]
    fn add_points(&mut self, points: i32) {
        self.score = self.score.saturating_add(points);
    }

    /// Back to 0.
    #[reflect_method(category = "Score")]
    fn reset_score(&mut self) {
        self.score = 0;
    }
}

pub(crate) fn build(p: &mut pulsar_plugins::PluginBuilder) {
    p.components().class::<ScoreComponent>(ClassSpec {
        actor: Some(table()),
        ..ClassSpec::default()
    });
}

fn table() -> ActorTable {
    ActorTable {
        component_type: pulsar_scenedb::component_id::<ScoreComponent>,
        type_name: std::any::type_name::<ScoreComponent>(),
        instances,
        is_instance,
        construct: None,
        begin_play: Some(begin_play),
        tick: Some(tick),
        end_play: None,
        end_play_world: None,
        handler_events: &[],
        event: None,
    }
}

fn instances(world: &World, out: &mut Vec<Entity>) {
    out.extend(world.query::<&ScoreComponent>().map(|(entity, _)| entity));
}

fn is_instance(world: &World, entity: Entity) -> bool {
    world.get::<ScoreComponent>(entity).is_some()
}

fn begin_play(world: &mut World, _cx: &mut ActorCx<'_>, instance: Entity) {
    if let Some(mut score) = world.get_mut::<ScoreComponent>(instance) {
        score.reported = Some(score.score);
    }
}

fn tick(world: &mut World, cx: &mut ActorCx<'_>, instance: Entity, _delta_seconds: f32) {
    // Read first: a write marks the component changed for everything that watches.
    let unchanged = world
        .get::<ScoreComponent>(instance)
        .is_none_or(|s| s.reported == Some(s.score));
    if unchanged {
        return;
    }
    let Some((score, delta)) = world
        .get_mut::<ScoreComponent>(instance)
        .and_then(|mut score| score.take_change())
    else {
        return;
    };
    let entity = cx.entity.bits();
    let changed = ScoreChanged {
        entity,
        score: i64::from(score),
        delta,
    };
    cx.events.publish(Channel::Entity(entity), changed);
    cx.events.publish(Channel::Global, changed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_are_reported_once_with_their_size() {
        let mut score = ScoreComponent::default();
        assert_eq!(score.take_change(), None);
        score.add_points(10);
        score.add_points(-3);
        assert_eq!(score.take_change(), Some((7, 7)));
        assert_eq!(score.take_change(), None);
        score.reset_score();
        assert_eq!(score.take_change(), Some((0, -7)));
        score.add_points(i32::MAX);
        score.add_points(1);
        assert_eq!(score.score, i32::MAX, "no wrap around");
    }
}
