//! `HealthComponent`: hit points on an object, damaged by the `Damage` event
//! (`game::apply_damage`).
//!
//! The component hears `Damage` on its object's channel, and says what became of
//! it with the engine's events: `HealthChanged` (the object's channel) whenever
//! its health or maximum differs from what it last said, however it was written
//! (damage, a method, a property), and `Died` (the object's channel and the
//! global one) when it reaches 0. Nothing has to poll it.
//!
//! In a multiplayer game the server decides: a client's component takes nothing
//! from a `Damage` event, and says `HealthChanged` and `Died` when the server's
//! values reach it.
//!
//! Spawn protection (`spawn_protection`, seconds, off by default) makes damage
//! do nothing for a while after the object begins play, as a respawned
//! character does, and after `revive`. `protect` starts it from a script.
//!
//! An object without the component subscribes to nothing and costs nothing. An
//! instance's frame is a comparison; it writes only when something changed.

use engine_backend::scene::{ClassSpec, ComponentsBuilder};
use engine_class_derive::{engine_class, world_component};
use pulsar_events::gamma::DynValue;
use pulsar_scenedb::{Entity, World};
use pulsar_world_registry::pulsar_component_lifecycle::{ActorCx, ActorTable};

use crate::events::{DIED, HEALTH_CHANGED};

/// The class name scripts and level files use.
pub const HEALTH_CLASS_NAME: &str = "HealthComponent";

/// The event the component hears (`pulsar_events::builtin::Damage`).
const DAMAGE_EVENT: &str = "Damage";

/// Hit points: damaged by `Damage`, reporting `HealthChanged` and `Died`.
#[engine_class(category = "Gameplay", clone, debug, serialize, deserialize)]
#[category("Health", category_color = "#E63946")]
#[serde(default)]
pub struct HealthComponent {
    /// The most health the object can have.
    #[property(
        min = 0.0,
        max = 1000000.0,
        step = 1.0,
        category = "Health",
        replicated
    )]
    pub max_health: f32,
    /// What is left. 0 is dead: it takes no damage and no healing until revived.
    #[property(
        min = 0.0,
        max = 1000000.0,
        step = 1.0,
        category = "Health",
        replicated
    )]
    pub health: f32,
    /// Off: `Damage` does nothing (spawn protection, a shield). Healing still works.
    #[property(category = "Health")]
    pub can_be_damaged: bool,
    /// Seconds after play begins, and after `revive`, in which damage does
    /// nothing (a respawned character's grace period). 0 is off.
    #[property(min = 0.0, max = 600.0, step = 0.5, category = "Health")]
    pub spawn_protection: f32,
    /// What is left of a protection running now. Never saved.
    #[serde(skip)]
    pub protected_for: f32,
    /// Health and maximum as last reported; `None` before play. Never saved.
    #[serde(skip)]
    pub reported: Option<(f32, f32)>,
    /// Who dealt the last damage since the last report. Never saved.
    #[serde(skip)]
    pub last_instigator: u64,
}

impl Default for HealthComponent {
    fn default() -> Self {
        Self {
            max_health: 100.0,
            health: 100.0,
            can_be_damaged: true,
            spawn_protection: 0.0,
            protected_for: 0.0,
            reported: None,
            last_instigator: 0,
        }
    }
}

/// What the component has to say about its health.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HealthChange {
    pub health: f32,
    pub max_health: f32,
    /// It reached 0: who dealt the last damage (0 when unknown).
    pub died: Option<u64>,
}

impl HealthComponent {
    /// Take `amount` (negative heals) from `instigator`. The dead take nothing.
    pub fn take(&mut self, amount: f64, instigator: u64) {
        let shielded = !self.can_be_damaged || self.protected_for > 0.0;
        if !amount.is_finite() || self.health <= 0.0 || (amount > 0.0 && shielded) {
            return;
        }
        let most = f64::from(self.max_health.max(0.0));
        self.health = (f64::from(self.health) - amount).max(0.0).min(most) as f32;
        if amount > 0.0 {
            self.last_instigator = instigator;
        }
    }

    /// Damage does nothing for `seconds` from now; a longer protection already
    /// running is kept.
    pub fn shield(&mut self, seconds: f32) {
        if seconds.is_finite() {
            self.protected_for = self.protected_for.max(seconds);
        }
    }

    /// `delta_seconds` of protection passed.
    pub fn advance(&mut self, delta_seconds: f32) {
        self.protected_for = (self.protected_for - delta_seconds.max(0.0)).max(0.0);
    }

    /// What changed since the last call, if anything did.
    pub fn take_change(&mut self) -> Option<HealthChange> {
        let now = (self.health, self.max_health);
        let before = self.reported.replace(now)?;
        if before == now {
            return None;
        }
        let instigator = std::mem::take(&mut self.last_instigator);
        Some(HealthChange {
            health: now.0,
            max_health: now.1,
            died: (before.0 > 0.0 && now.0 <= 0.0).then_some(instigator),
        })
    }
}

/// A `World` class; [`build`] registers it.
#[world_component]
impl HealthComponent {}

/// The script surface. Damage from another object is `game::apply_damage`.
#[pulsar_scenedb::component_methods]
impl HealthComponent {
    /// Lose `amount` health.
    #[reflect_method(category = "Health")]
    fn damage(&mut self, amount: f32) {
        self.take(f64::from(amount.max(0.0)), 0);
    }

    /// Gain `amount` health, up to the maximum. The dead are not healed.
    #[reflect_method(category = "Health")]
    fn heal(&mut self, amount: f32) {
        self.take(-f64::from(amount.max(0.0)), 0);
    }

    /// Full health again, also when dead, with the spawn protection.
    #[reflect_method(category = "Health")]
    fn revive(&mut self) {
        self.health = self.max_health.max(0.0);
        self.shield(self.spawn_protection);
    }

    /// Take no damage for `seconds`.
    #[reflect_method(category = "Health")]
    fn protect(&mut self, seconds: f32) {
        self.shield(seconds);
    }

    /// Whether damage does nothing right now.
    #[reflect_method(category = "Health")]
    fn is_protected(&self) -> bool {
        !self.can_be_damaged || self.protected_for > 0.0
    }

    /// Whether there is any health left.
    #[reflect_method(category = "Health")]
    fn is_alive(&self) -> bool {
        self.health > 0.0
    }
}

pub(crate) fn build(p: &mut pulsar_plugins::PluginBuilder) {
    p.components().class::<HealthComponent>(ClassSpec {
        actor: Some(table()),
        ..ClassSpec::default()
    });
}

fn table() -> ActorTable {
    ActorTable {
        component_type: pulsar_scenedb::component_id::<HealthComponent>,
        type_name: std::any::type_name::<HealthComponent>(),
        instances,
        is_instance,
        construct: None,
        begin_play: Some(begin_play),
        tick: Some(tick),
        end_play: None,
        end_play_world: None,
        handler_events: &[DAMAGE_EVENT],
        event: Some(on_event),
    }
}

fn instances(world: &World, out: &mut Vec<Entity>) {
    out.extend(world.query::<&HealthComponent>().map(|(entity, _)| entity));
}

fn is_instance(world: &World, entity: Entity) -> bool {
    world.get::<HealthComponent>(entity).is_some()
}

fn begin_play(world: &mut World, _cx: &mut ActorCx<'_>, instance: Entity) {
    if let Some(mut health) = world.get_mut::<HealthComponent>(instance) {
        health.reported = Some((health.health, health.max_health));
        health.last_instigator = 0;
        health.protected_for = 0.0;
        let grace = health.spawn_protection;
        health.shield(grace);
    }
}

fn on_event(
    world: &mut World,
    _cx: &mut ActorCx<'_>,
    instance: Entity,
    name: &str,
    fields: &[DynValue],
) {
    // `Damage { target, amount, instigator }`.
    let [_, DynValue::F64(amount), DynValue::U64(instigator)] = fields else {
        tracing::warn!(
            event = name,
            "HealthComponent: an event with unexpected fields"
        );
        return;
    };
    if !pulsar_class::replication::has_authority(world) {
        return;
    }
    if let Some(mut health) = world.get_mut::<HealthComponent>(instance) {
        health.take(*amount, *instigator);
    }
}

fn tick(world: &mut World, cx: &mut ActorCx<'_>, instance: Entity, delta_seconds: f32) {
    // Written only while a protection runs.
    let protected = world
        .get::<HealthComponent>(instance)
        .is_some_and(|h| h.protected_for > 0.0);
    if protected {
        if let Some(mut health) = world.get_mut::<HealthComponent>(instance) {
            health.advance(delta_seconds);
        }
    }
    // Read first: a write marks the component changed for everything that watches.
    let unchanged = world
        .get::<HealthComponent>(instance)
        .is_none_or(|h| h.reported == Some((h.health, h.max_health)));
    if unchanged {
        return;
    }
    let Some(change) = world
        .get_mut::<HealthComponent>(instance)
        .and_then(|mut health| health.take_change())
    else {
        return;
    };
    let entity = cx.entity.bits();
    // The game's rules hear a death anywhere; the change stays the object's.
    HEALTH_CHANGED.publish(cx.events, entity, false, || {
        vec![
            DynValue::U64(entity),
            DynValue::F64(f64::from(change.health)),
            DynValue::F64(f64::from(change.max_health)),
        ]
    });
    if let Some(instigator) = change.died {
        DIED.publish(cx.events, entity, true, || {
            vec![DynValue::U64(entity), DynValue::U64(instigator)]
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing() -> HealthComponent {
        let mut health = HealthComponent::default();
        assert_eq!(health.take_change(), None);
        health
    }

    #[test]
    fn damage_is_reported_once_and_death_names_the_instigator() {
        let mut health = playing();
        health.take(30.0, 7);
        let change = health.take_change().expect("a change");
        assert_eq!((change.health, change.died), (70.0, None));
        assert_eq!(health.take_change(), None);

        health.take(1000.0, 9);
        let change = health.take_change().expect("a change");
        assert_eq!((change.health, change.died), (0.0, Some(9)));
    }

    #[test]
    fn the_dead_take_nothing_until_revived() {
        let mut health = playing();
        health.damage(100.0);
        assert!(!health.is_alive());
        health.take_change();
        health.heal(50.0);
        health.damage(10.0);
        assert_eq!(health.take_change(), None);
        health.revive();
        let change = health.take_change().expect("revived");
        assert_eq!((change.health, change.died), (100.0, None));
    }

    #[test]
    fn a_protected_object_takes_damage_only_once_the_time_has_passed() {
        let mut health = playing();
        health.spawn_protection = 2.0;
        health.damage(100.0);
        health.take_change();
        health.revive();
        assert!(health.is_protected());
        health.take_change();
        health.damage(30.0);
        assert_eq!(health.take_change(), None);
        health.advance(1.5);
        health.damage(30.0);
        assert_eq!(health.take_change(), None);
        health.advance(1.0);
        assert!(!health.is_protected());
        health.damage(30.0);
        assert_eq!(health.take_change().expect("hurt").health, 70.0);
    }

    #[test]
    fn a_shorter_protection_does_not_cut_a_longer_one() {
        let mut health = playing();
        health.protect(5.0);
        health.protect(1.0);
        health.protect(f32::NAN);
        health.advance(4.0);
        assert!(health.is_protected());
        health.advance(4.0);
        assert!(!health.is_protected());
    }

    #[test]
    fn protection_and_nonsense_do_nothing() {
        let mut health = playing();
        health.can_be_damaged = false;
        health.damage(10.0);
        health.take(f64::NAN, 1);
        assert_eq!(health.take_change(), None);
        health.can_be_damaged = true;
        health.damage(40.0);
        health.heal(100.0);
        assert_eq!(
            health.take_change(),
            None,
            "healed back before anyone looked"
        );
    }
}
