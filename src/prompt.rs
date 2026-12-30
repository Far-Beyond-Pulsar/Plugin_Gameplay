//! The prompt a player sees while something can be used ("E  Open"): the widget
//! an interactor names in `prompt_widget`, shown while it has a focus.
//!
//! The plugin links no widget code. It gives the interactor's object a
//! `WidgetComponent` by class name, nested under the interactor, and writes its
//! `Prompt` text parameter. Without the UI plugin that class does not exist and
//! nothing is shown; the events are raised all the same.
//!
//! Only the player at this machine sees the prompt of their own character.

use engine_backend::scene::attachments::{self, NewInstance};
use pulsar_class::replication;
use pulsar_scenedb::{Entity, World};
use pulsar_world_registry::{attach_component, set_component_property, ComponentPayload};
use serde_json::json;

pulsar_world_registry::asset_path_type! {
    /// The widget an interactor shows. It has a text parameter named `Prompt`.
    pub PromptWidgetPath, editor = elsewhere, extensions = ["widget"]
}

const WIDGET_CLASS_NAME: &str = "WidgetComponent";

/// The widget instance made for `interactor` earlier.
fn shown(world: &World, owner: Entity, interactor: Entity) -> Option<Entity> {
    let id = attachments::meta(world, interactor)?.id;
    attachments::instances(world, owner)
        .into_iter()
        .find(|instance| {
            attachments::meta(world, *instance)
                .is_some_and(|meta| meta.class_name == WIDGET_CLASS_NAME && meta.parent == Some(id))
        })
}

/// Show `prompt` for `interactor` of `owner`, or nothing (`None`).
pub(crate) fn show(
    world: &mut World,
    owner: Entity,
    interactor: Entity,
    widget: &str,
    prompt: Option<&str>,
) {
    let widget = widget.trim();
    let mine = replication::owner_of(world, owner)
        .is_none_or(|player| player == replication::local_player(world));
    let prompt = prompt.filter(|_| mine && !widget.is_empty());
    let existing = shown(world, owner, interactor);
    let result = match (existing, prompt) {
        (None, None) => return,
        (Some(instance), prompt) => write(world, instance, prompt),
        (None, Some(prompt)) => {
            if !pulsar_world_registry::registered_world_component_classes()
                .any(|class| class == WIDGET_CLASS_NAME)
            {
                return;
            }
            let mut spec = NewInstance::new(WIDGET_CLASS_NAME);
            spec.parent = attachments::meta(world, interactor).map(|meta| meta.id);
            let data = json!({
                "enabled": true,
                "widget_asset": widget,
                "parameters": { "Prompt": prompt },
            });
            attach_component(world, owner, spec, ComponentPayload::Json(data))
                .map(drop)
                .map_err(|error| error.to_string())
        }
    };
    if let Err(error) = result {
        tracing::warn!("The interaction prompt is not shown: {error}");
    }
}

fn write(world: &mut World, instance: Entity, prompt: Option<&str>) -> Result<(), String> {
    let mut set = |property: &str, value| {
        set_component_property(world, instance, WIDGET_CLASS_NAME, 0, property, value)
            .map_err(|error| error.to_string())
    };
    if let Some(prompt) = prompt {
        set("parameters", json!({ "Prompt": prompt }))?;
    }
    set("enabled", json!(prompt.is_some()))
}

/// Remove what [`show`] made.
pub(crate) fn remove(world: &mut World, owner: Entity, interactor: Entity) {
    if let Some(instance) = shown(world, owner, interactor) {
        attachments::detach(world, instance);
    }
}
