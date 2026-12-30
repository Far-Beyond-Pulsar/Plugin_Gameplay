//! Gameplay (`pulsar.gameplay`): the gameplay roles as scene defaults.
//!
//! It registers `HealthComponent` (`health`) and the four roles a level assigns classes to (Game
//! Mode, Game State, Player Controller, Player Character: `roles`) and ships
//! the default player character as a class (`files`): `PlayerCharacter.class`,
//! mounted read-only at `plugins/Gameplay/classes/`, an implementer of the
//! Player Character trait that a level selects in World Settings like any
//! other. The roles system spawns it; nothing is spawned for a level that
//! selects no character (the free camera is the only fallback).
//!
//! The character moves itself: its Blueprint hears the input plugin's actions
//! (IA_Move, IA_Look, IA_Jump, IA_Sprint, IA_Crouch, IA_Interact from the shipped IMC_Default mapping) on its
//! own Player Input component and drives its `CharacterComponent` and transform.
//! On a touch screen its Widget component shows the stick and buttons that
//! drive the same actions.
//!
//! The plugin links no other plugin's crate: it
//! requires the input and character `class` contracts (`pulsar-plugin.toml`),
//! and the UI one if it is there, and reaches their classes by name. The role ids, trait ids and the
//! possession that routes the mapping to the pawn are the engine's
//! (`pulsar_traits::builtin`, `pulsar_game`, the input plugin's session hook).
//!
//! With the plugin disabled there are no roles: World Settings lists no role
//! pickers and nothing is spawned.
//!
//! This crate is the plugin's root: [`build`] registers everything.

pub mod events;
pub mod files;
pub mod health;
pub mod interaction;
pub mod prompt;
pub mod roles;
pub mod score;
mod sight;

pulsar_plugins::installed!("pulsar-plugin.toml", build);

/// Everything the plugin registers: the four roles, the health component, its folder with the default
/// player character class, and the bridge from input actions to the pawn.
pub fn build(p: &mut pulsar_plugins::PluginBuilder) {
    // The icon the editor shows beside this plugin (Extensions window).
    #[cfg(feature = "editor")]
    p.add(pulsar_plugins::PluginIcon {
        origin: p.origin(),
        format: pulsar_plugins::IconFormat::Png,
        bytes: include_bytes!("../icon.png"),
    });
    roles::build(p);
    health::build(p);
    score::build(p);
    interaction::build(p);
    p.add(files::provider(p.origin()));
}

#[cfg(test)]
mod tests {
    use pulsar_traits::roles::RoleRegistration;

    /// Every registration of the plugin names this root, so it resolves to
    /// the plugin's id.
    #[test]
    fn every_registration_resolves_to_the_plugin() {
        // Not `roles()`: that keeps one role per id, and a workspace test
        // build gives the engine its own four (`pulsar_traits/test-roles`).
        let roles: Vec<_> = pulsar_plugins::registered::<RoleRegistration>()
            .filter(|role| role.origin == pulsar_plugins::origin!())
            .map(|role| role.id)
            .collect();
        assert_eq!(roles.len(), 4, "{roles:?}");
        for summary in pulsar_plugins::contributions()
            .into_iter()
            .filter(|summary| summary.origin == pulsar_plugins::origin!())
        {
            assert_eq!(
                pulsar_plugins::plugin_of(summary.origin).map(|plugin| plugin.id.as_str()),
                Some("pulsar.gameplay"),
                "{summary:?}"
            );
        }
    }
}

// The plugin as a library of its own, loaded by the editor from `plugins/editor`
// (`cargo build -p <this package> --release --features dll`).
#[cfg(feature = "dll")]
plugin_editor_api::export_library_plugin!();
