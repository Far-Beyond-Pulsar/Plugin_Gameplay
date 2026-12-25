//! Whether something solid stands between an interactor and what it would use
//! (`InteractorComponent::blocked_by_walls`), by asking the physics plugin's
//! simulated scene when there is one.

use engine_backend::scene::SceneWorldExt;
use physics_api::world::{DVec3, Filter, Ray};
use pulsar_scenedb::{Entity, World};

/// Hits this close to the far end are the target's own surroundings (a button
/// mounted flush in a wall), not something in the way.
const TOLERANCE: f64 = 0.1;

/// Whether `object` is `root` or anything beneath it.
fn is_part_of(world: &World, object: Entity, root: Entity) -> bool {
    let mut cursor = Some(object);
    while let Some(entity) = cursor {
        if entity == root {
            return true;
        }
        cursor = world.parent_of(entity);
    }
    false
}

/// Whether the straight line from `from` to `to` is free of solid colliders,
/// apart from those of `owner` and `target` and their children. Triggers never
/// block. With no simulated scene nothing blocks.
pub(crate) fn clear(
    world: &World,
    (owner, from): (Entity, [f64; 3]),
    (target, to): (Entity, [f64; 3]),
) -> bool {
    let Some(physics) = physics_api::world::of(world) else {
        return true;
    };
    let from = DVec3::from_array(from);
    let line = DVec3::from_array(to) - from;
    let length = line.length();
    if length.is_nan() || length <= TOLERANCE {
        return true;
    }
    let ray = Ray::new(from, (line / length).as_vec3(), (length - TOLERANCE) as f32);
    physics
        .raycast_all(&ray, &Filter::default())
        .iter()
        .all(|hit| {
            hit.object.is_some_and(|object| {
                is_part_of(world, object, owner) || is_part_of(world, object, target)
            })
        })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use engine_backend::scene::attachments::{self, NewInstance};
    use engine_backend::scene::{Transform, TransformValue};
    use physics_api::world::{
        Blast, Found, Hit, LayerMask, Physics, PhysicsHere, Placed, Push, Vec3,
    };

    use super::*;
    use crate::interaction::{focus_of, InteractableComponent, INTERACTABLE_CLASS_NAME};

    /// A scene that meets every ray with the objects given.
    struct Scene(Vec<Option<Entity>>);

    impl Physics for Scene {
        fn layers(&self, _names: &str) -> LayerMask {
            LayerMask::ALL
        }

        fn raycast(&self, ray: &Ray, filter: &Filter) -> Option<Hit> {
            self.raycast_all(ray, filter).into_iter().next()
        }

        fn raycast_all(&self, ray: &Ray, _filter: &Filter) -> Vec<Hit> {
            self.0
                .iter()
                .map(|object| Hit {
                    found: Found {
                        object: *object,
                        component: None,
                        layers: LayerMask::ALL,
                        surface: "default",
                    },
                    point: ray.origin,
                    normal: Vec3::Y,
                    distance: 0.5,
                })
                .collect()
        }

        fn sweep(&self, _: &Placed, _: Vec3, _: f32, _: &Filter) -> Option<Hit> {
            None
        }

        fn overlaps(&self, _: &Placed, _: &Filter) -> Vec<Found> {
            Vec::new()
        }

        fn push(&self, _: Push) {}

        fn blast(&self, _: Blast) {}
    }

    fn sees(hits: impl FnOnce(Entity, Entity, Entity) -> Vec<Option<Entity>>) -> bool {
        let mut world = World::new();
        let (owner, target, wall) = (world.spawn(), world.spawn(), world.spawn());
        let holder = world.spawn();
        let hits = hits(owner, target, wall);
        world.insert(holder, PhysicsHere(Arc::new(Scene(hits))));
        clear(&world, (owner, [0.0; 3]), (target, [0.0, 0.0, -2.0]))
    }

    #[test]
    fn only_what_is_neither_end_of_the_line_blocks_it() {
        assert!(sees(|_, _, _| Vec::new()));
        assert!(sees(|owner, target, _| vec![Some(owner), Some(target)]));
        assert!(!sees(|owner, target, wall| vec![
            Some(owner),
            Some(wall),
            Some(target)
        ]));
        assert!(!sees(|_, _, _| vec![None]), "level geometry");
    }

    #[test]
    fn a_wall_hides_an_interactable_only_when_walls_block() {
        let mut world = World::new();
        let (owner, door) = (world.spawn(), world.spawn());
        let (wall, holder) = (world.spawn(), world.spawn());
        let at = |z: f64| {
            Transform::new(TransformValue {
                position: [0.0, 0.0, z],
                rotation: [0.0; 3],
                scale: [1.0; 3],
            })
        };
        world.insert(owner, at(0.0));
        world.insert(door, at(-2.0));
        let usable = NewInstance::new(INTERACTABLE_CLASS_NAME);
        let instance = attachments::spawn_instance(&mut world, door, usable).expect("attaches");
        world.insert(instance, InteractableComponent::default());
        let focus = |world: &World, walls| {
            focus_of(world, owner, 2.5, 60.0, walls).map(|(object, _)| object)
        };
        assert_eq!(focus(&world, true), Some(door), "nothing between");
        world.insert(holder, PhysicsHere(Arc::new(Scene(vec![Some(wall)]))));
        assert_eq!(focus(&world, true), None, "the wall hides it");
        assert_eq!(
            focus(&world, false),
            Some(door),
            "walls are not asked about"
        );
    }

    #[test]
    fn nothing_blocks_without_a_simulation() {
        let mut world = World::new();
        let (owner, target) = (world.spawn(), world.spawn());
        assert!(clear(&world, (owner, [0.0; 3]), (target, [0.0, 0.0, -2.0])));
    }
}
