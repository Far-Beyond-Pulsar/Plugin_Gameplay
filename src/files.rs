//! The plugin's folder, `plugins/Gameplay/`: the default player character as a
//! `.class` folder, the input assets it uses (`input/`: the IA_ actions and the
//! IMC_Default mapping), its interaction prompt (`widgets/`) and its on-screen
//! controls for touch screens (`ui/`), served read-only from the files embedded here.
//!
//! A level selects it in World Settings > Player Character like any other
//! implementer of the role's trait; the roles system spawns it. Nothing is
//! spawned for a level that does not select a character: the free camera is
//! the only fallback.

use std::sync::Arc;

use engine_fs::{FolderSource, InGame, MemoryFolder, PluginFolder};

/// The default player character's class folder, embedded; each path is where
/// it sits in the plugin's folder.
pub const FILES: &[engine_fs::EmbeddedFile] = engine_fs::embedded_files!("assets":
    "classes/PlayerCharacter.class/class.json",
    "classes/PlayerCharacter.class/prefab.json",
    "classes/PlayerCharacter.class/graph_save.json",
    "input/actions/IA_Move.inputaction",
    "input/actions/IA_Look.inputaction",
    "input/actions/IA_Jump.inputaction",
    "input/actions/IA_Sprint.inputaction",
    "input/actions/IA_Crouch.inputaction",
    "input/actions/IA_Interact.inputaction",
    "input/mappings/IMC_Default.inputmap",
    "widgets/InteractPrompt.widget",
    "ui/TouchControls.widget",
);

/// Where the class's graph is in a project: what a level's World Settings
/// store for the role when this character is selected.
pub const PLAYER_CHARACTER_GRAPH: &str =
    "plugins/Gameplay/classes/PlayerCharacter.class/graph_save.json";

/// The mapping the character's Player Input component uses (IA_Move, IA_Look, IA_Jump,
/// IA_Sprint, IA_Crouch and IA_Interact, in the plugin's `input/` folder).
pub const DEFAULT_MAPPING: &str = "plugins/Gameplay/input/mappings/IMC_Default.inputmap";

/// The widget the character shows while something can be used.
pub const INTERACT_PROMPT: &str = "plugins/Gameplay/widgets/InteractPrompt.widget";

fn open(folder: PluginFolder) -> Arc<dyn FolderSource> {
    Arc::new(MemoryFolder::with_files(folder, FILES))
}

/// The plugin's one file provider.
pub(crate) fn provider(origin: &'static str) -> engine_fs::FileProvider {
    engine_fs::FileProvider {
        origin,
        open,
        // A game does not ask the plugin: it serves the packager's snapshot.
        in_game: InGame::Snapshot,
    }
}
