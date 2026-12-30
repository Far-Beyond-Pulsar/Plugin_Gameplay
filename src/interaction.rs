//! Interaction ("press E"): `InteractorComponent` on the one who acts,
//! `InteractableComponent` on the things that can be used.
//!
//! An interactor keeps the interactable it is aimed at: the nearest enabled
//! one within reach and in front of it (of its camera, when the camera follows
//! the control rotation). `InteractionFocusChanged` says when that changes,
//! with the prompt for a HUD. A script calls `interact` (from its own input
//! action), and the focused object hears `Interacted`. With `prompt_widget`
//! set, the interactor shows that widget with the prompt itself (`prompt`).
//!
//! The search is geometry only, unless the interactor's `blocked_by_walls` is
//! on (then a solid collider between the two hides the object, `sight`). It
//! costs a look at every interactable per frame per interactor (and a ray per
//! one in reach when walls block), and nothing in a level with no interactor.

use engine_backend::scene::hierarchy_transform::{world_matrix_of, world_transform_of};
use engine_backend::scene::{attachments, ClassSpec, ComponentsBuilder};
use engine_class_derive::{engine_class, world_component};
use glam::{DQuat, DVec3};
use helio_component::components::CameraComponent;
use pulsar_events::gamma::DynValue;
use pulsar_scenedb::{Entity, World};
use pulsar_world_registry::pulsar_component_lifecycle::{ActorCx, ActorTable};
use pulsar_world_registry::pulsar_scene_model::motion::Stance;

use crate::events::{INTERACTED, INTERACTION_FOCUS_CHANGED};
use crate::prompt::{self, PromptWidgetPath};

/// The class names scripts and level files use.
pub const INTERACTABLE_CLASS_NAME: &str = "InteractableComponent";
pub const INTERACTOR_CLASS_NAME: &str = "InteractorComponent";

/// Something that can be used.
#[engine_class(category = "Gameplay", clone, debug, serialize, deserialize)]
#[category("Interaction", category_color = "#2A9D8F")]
#[serde(default)]
pub struct InteractableComponent {
    /// What a HUD shows while this is focused ("Open", "Pick up").
    #[property(category = "Interaction")]
    pub prompt: String,
    /// Off: nobody can focus or use it.
    #[property(category = "Interaction")]
    pub enabled: bool,
    /// Added to the interactor's reach, for a big object whose origin is far
    /// from where it is used.
    #[property(min = 0.0, max = 1000.0, step = 0.1, category = "Interaction")]
    pub extra_reach: f32,
}

impl Default for InteractableComponent {
    fn default() -> Self {
        Self {
            prompt: "Use".to_owned(),
            enabled: true,
            extra_reach: 0.0,
        }
    }
}

/// The one who uses things: usually the player's character.
#[engine_class(category = "Gameplay", clone, debug, serialize, deserialize)]
#[category("Interaction", category_color = "#2A9D8F")]
#[serde(default)]
pub struct InteractorComponent {
    /// How far it reaches, metres.
    #[property(min = 0.0, max = 1000.0, step = 0.1, category = "Interaction")]
    pub reach: f32,
    /// How far to each side of where it faces an object may be, degrees,
    /// seen from above. 180 takes any direction.
    #[property(min = 0.0, max = 180.0, step = 1.0, category = "Interaction")]
    pub half_angle_deg: f32,
    /// Solid colliders between hide an object (needs the physics plugin's
    /// simulation; without one nothing is hidden).
    #[property(category = "Interaction")]
    pub blocked_by_walls: bool,
    /// The widget shown on screen while something is focused, with the
    /// object's prompt in its text parameter `Prompt`; empty shows none.
    /// `InteractPrompt.widget` in the Gameplay plugin's folder is one.
    #[property(category = "Interaction")]
    pub prompt_widget: PromptWidgetPath,
    /// `interact` was called since the last frame. Never saved.
    #[serde(skip)]
    pub requested: bool,
    /// The object last reported as focused. Never saved.
    #[serde(skip)]
    pub focused: Option<u64>,
}

impl Default for InteractorComponent {
    fn default() -> Self {
        Self {
            reach: 2.5,
            half_angle_deg: 60.0,
            blocked_by_walls: false,
            prompt_widget: PromptWidgetPath::default(),
            requested: false,
            focused: None,
        }
    }
}

/// `World` classes; [`build`] registers them.
#[world_component]
impl InteractableComponent {}

#[world_component]
impl InteractorComponent {}

/// The script surface.
#[pulsar_scenedb::component_methods]
impl InteractorComponent {
    /// Use what is focused: it hears `Interacted` this frame. Nothing
    /// happens when nothing is in reach.
    #[reflect_method(category = "Interaction")]
    fn interact(&mut self) {
        self.requested = true;
    }
}

/// How far away (less the object's extra reach) a thing at `offset` from the
/// interactor (seen as if it stood level) is, when the interactor facing `forward` (x, z) can use it.
fn reachable(
    offset: [f64; 3],
    forward: [f64; 2],
    reach: f64,
    half_angle_deg: f32,
    extra_reach: f32,
) -> Option<f64> {
    let distance = offset.iter().map(|v| v * v).sum::<f64>().sqrt() - f64::from(extra_reach);
    if distance.is_nan() || distance > reach {
        return None;
    }
    let flat = [offset[0], offset[2]];
    let length = flat[0].hypot(flat[1]) * forward[0].hypot(forward[1]);
    // Right above, below or on it: no direction to disagree with.
    if half_angle_deg < 180.0 && length > 1.0e-6 {
        let cosine = (flat[0] * forward[0] + flat[1] * forward[1]) / length;
        if cosine < f64::from(half_angle_deg).to_radians().cos() {
            return None;
        }
    }
    Some(distance)
}

/// Where `owner`, which stands as `stance` says, faces, seen from above it:
/// its camera's yaw when the camera follows the control rotation, else its own
/// -Z.
fn forward_of(world: &World, owner: Entity, stance: DQuat) -> [f64; 2] {
    let looking = attachments::instances(world, owner)
        .into_iter()
        .filter_map(|component| world.get::<CameraComponent>(component))
        .find(|camera| camera.enabled && camera.use_pawn_control_rotation);
    if let Some(camera) = looking {
        let (sin, cos) = f64::from(camera.control_yaw_deg).to_radians().sin_cos();
        return [-sin, -cos];
    }
    world_matrix_of(world, owner).map_or([0.0, -1.0], |m| {
        let back = stance.inverse() * m.z_axis.truncate();
        [-back.x, -back.z]
    })
}

/// The interactable `owner` is aimed at, with its prompt.
pub(crate) fn focus_of(
    world: &World,
    owner: Entity,
    reach: f32,
    half_angle_deg: f32,
    blocked_by_walls: bool,
) -> Option<(Entity, String)> {
    let origin = world_transform_of(world, owner)?.position;
    let stance = Stance::of(world, owner).as_dquat();
    let forward = forward_of(world, owner, stance);
    world
        .query::<&InteractableComponent>()
        .filter(|(_, target)| target.enabled)
        .filter_map(|(component, target)| {
            let object = attachments::owner_of(world, component)?;
            if object == owner {
                return None;
            }
            let at = world_transform_of(world, object)?.position;
            let offset = DVec3::from(at) - DVec3::from(origin);
            let offset = (stance.inverse() * offset).to_array();
            let distance = reachable(
                offset,
                forward,
                f64::from(reach),
                half_angle_deg,
                target.extra_reach,
            )?;
            let seen =
                !blocked_by_walls || crate::sight::clear(world, (owner, origin), (object, at));
            seen.then_some((distance, object, target))
        })
        // Equal distances: the lower entity, so the answer does not flicker.
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.bits().cmp(&b.1.bits())))
        .map(|(_, object, target)| (object, target.prompt.clone()))
}

pub(crate) fn build(p: &mut pulsar_plugins::PluginBuilder) {
    p.components()
        .class::<InteractableComponent>(ClassSpec::default());
    p.components().class::<InteractorComponent>(ClassSpec {
        actor: Some(table()),
        ..ClassSpec::default()
    });
}

fn table() -> ActorTable {
    ActorTable {
        component_type: pulsar_scenedb::component_id::<InteractorComponent>,
        type_name: std::any::type_name::<InteractorComponent>(),
        instances,
        is_instance,
        construct: None,
        begin_play: Some(begin_play),
        tick: Some(tick),
        end_play: None,
        end_play_world: Some(end_play),
        handler_events: &[],
        event: None,
    }
}

fn instances(world: &World, out: &mut Vec<Entity>) {
    out.extend(
        world
            .query::<&InteractorComponent>()
            .map(|(entity, _)| entity),
    );
}

fn is_instance(world: &World, entity: Entity) -> bool {
    world.get::<InteractorComponent>(entity).is_some()
}

fn begin_play(world: &mut World, cx: &mut ActorCx<'_>, instance: Entity) {
    // A saved game can hold the prompt that was on screen.
    prompt::remove(world, cx.entity, instance);
    if let Some(mut interactor) = world.get_mut::<InteractorComponent>(instance) {
        interactor.requested = false;
        interactor.focused = None;
    }
}

/// Turned off or gone: its prompt goes too.
fn end_play(world: &mut World, cx: &mut ActorCx<'_>) {
    if let Some(instance) = cx.instance {
        prompt::remove(world, cx.entity, instance);
    }
}

fn tick(world: &mut World, cx: &mut ActorCx<'_>, instance: Entity, _delta_seconds: f32) {
    let Some((reach, half_angle, walls, requested, before)) =
        world.get::<InteractorComponent>(instance).map(|i| {
            (
                i.reach,
                i.half_angle_deg,
                i.blocked_by_walls,
                i.requested,
                i.focused,
            )
        })
    else {
        return;
    };
    let owner = cx.entity;
    let focus = focus_of(world, owner, reach, half_angle, walls);
    let now = focus.as_ref().map(|(target, _)| target.bits());
    // A write marks the component changed for everything that watches.
    if requested || now != before {
        if let Some(mut interactor) = world.get_mut::<InteractorComponent>(instance) {
            interactor.requested = false;
            interactor.focused = now;
        }
    }
    let entity = owner.bits();
    if now != before {
        let (target, prompt) = focus
            .as_ref()
            .map_or((Entity::DANGLING.bits(), String::new()), |(t, p)| {
                (t.bits(), p.clone())
            });
        INTERACTION_FOCUS_CHANGED.publish(cx.events, entity, true, || {
            vec![
                DynValue::U64(entity),
                DynValue::U64(target),
                DynValue::Str(prompt.clone()),
            ]
        });
        let widget = world
            .get::<InteractorComponent>(instance)
            .map(|i| i.prompt_widget.to_string())
            .unwrap_or_default();
        let prompt = now.map(|_| prompt.as_str());
        prompt::show(world, owner, instance, &widget, prompt);
    }
    if let (true, Some(target)) = (requested, now) {
        INTERACTED.publish(cx.events, target, true, || {
            vec![DynValue::U64(target), DynValue::U64(entity)]
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NORTH: [f64; 2] = [0.0, -1.0];

    #[test]
    fn reach_and_facing_decide_what_can_be_used() {
        let at = |offset, extra| reachable(offset, NORTH, 2.0, 60.0, extra);
        assert_eq!(at([0.0, 0.0, -1.0], 0.0), Some(1.0));
        assert_eq!(at([0.0, 0.0, -3.0], 0.0), None, "too far");
        assert_eq!(at([0.0, 0.0, -3.0], 1.5), Some(1.5), "a big object");
        assert_eq!(at([0.0, 0.0, 1.0], 0.0), None, "behind");
        assert_eq!(at([1.0, 0.0, -0.1], 0.0), None, "to the side");
        assert_eq!(at([0.0, -1.0, 0.0], 0.0), Some(1.0), "straight below");
        assert!(reachable([0.0, 0.0, 1.0], NORTH, 2.0, 180.0, 0.0).is_some());
        assert_eq!(at([f64::NAN, 0.0, 0.0], 0.0), None);
    }
}
