# Gameplay

The parts most games start with: a default player character, the roles of a game (Game Mode, Game State, Player Controller, Player Character), health, score, interaction with objects and on-screen controls.

## Getting started

1. Open **World Settings** and set **Player Character** to the `PlayerCharacter` class of the plugin.
2. Press **Play**. Move with WASD or the left stick, look with the mouse or right stick, jump with Space.

A level with no player character has a free camera.

## What you need

Pulsar. The plugin comes with the engine and is on by default, so there is nothing to install. A project can turn it off in its `Pulsar.toml`:

```toml
[plugins]
"pulsar.gameplay" = false
```

- The Input and Character plugins, which also come with Pulsar.
- For interaction blocked by walls, the Physics plugin. For the interaction prompt on screen, the UI plugin.

## What is in it

- **The four roles** (Game Mode, Game State, Player Controller, Player
  Character) are registered here, not in the engine. The traits and ids stay
  the engine's (`pulsar_traits::builtin`); disabling the plugin removes the
  roles and their World Settings pickers.
- **A default player character, as a class.** The plugin's folder,
  `plugins/Gameplay/` (read-only, in the file drawer), holds
  `classes/PlayerCharacter.class`: a Blueprint that implements the Player
  Character trait. A level selects it in World Settings > Player Character and
  the roles system spawns it like any other class. A level that selects no
  character spawns none: the free camera is the only fallback.
- **Health.** `HealthComponent` hears `Damage` (`game::apply_damage`) on its
  object and raises `HealthChanged` and `Died` events. The match rules around it
  (respawn, End Match, Restart Level) are engine script nodes
  (`.agents/GAMEPLAY_FRAMEWORK_PLAN.md` in Pulsar-Native). `spawn_protection`
  (seconds, 0 is off) keeps damage out for that long after play begins and
  after `revive`; `protect` and `is_protected` are its script methods (new, not
  yet verified by a build or run).
- **Score.** `ScoreComponent` holds points that other objects can read, and
  raises `ScoreChanged` on every change.
- **Interaction.** `InteractableComponent` (with its prompt) marks what can be
  used; `InteractorComponent` reports what is in reach and in front
  (`InteractionFocusChanged`) and, on `interact`, the object hears
  `Interacted`. With `blocked_by_walls` on (off by default) a solid collider
  between the two hides the object; this needs the physics plugin
  (`pulsar.physics.api`, an optional dependency) and hides nothing without it
  (new, not yet verified by a build or run).
- **On-screen controls.** `ui/TouchControls.widget` is a move stick with Jump,
  Crouch, Sprint and Use buttons; looking is a drag anywhere else. The character shows
  it on Android and iOS only (`touch_only` on its Widget component). To try it
  with a mouse on a desktop, clear `touch_only` in a copy of the class (new, not
  yet verified by a build or run).
- **Interaction prompt.** The interactor's `prompt_widget` is shown on screen
  while something is focused, with the object's prompt in its text parameter
  `Prompt`. The default character shows `widgets/InteractPrompt.widget` (the
  key and the prompt). The widget is reached by class name
  (`pulsar.ui.classes`, optional): without the UI plugin nothing is shown and
  the events are raised all the same. The key it names is text (`Key`), so it
  does not follow the mapping or a gamepad.
- **An input-action setup.** `input/` holds the actions `IA_Move`,
  `IA_Look`, `IA_Jump`, `IA_Sprint`, `IA_Crouch` and `IA_Interact` and the mapping `IMC_Default`
  (WASD or the left stick, mouse or right stick, Space or the bottom face button,
  Shift or the left stick click, C or the right face button, E or the left face button, and the on-screen
  stick and buttons of a touch screen). The character's Player Input component uses that
  mapping, and the character's own Blueprint handles the actions in seven
  commented sections: the trait, Move, Jump, Sprint, Look, Crouch and Interact. It drives its
  `CharacterComponent` (`set_move`, `request_jump`, `sprint`, `crouch`) and turns its
  transform for Look.

The level's World Settings has a Player Start field; without it the pawn spawns
at the origin (the field is new, not yet verified by a run).

Not here yet: looking up and
down (it needs a camera rig), and a way to copy the class into a project
with one click.

## For developers

`pulsar.gameplay` ("Gameplay") is a plugin of Pulsar-Native. Its one job is to
register the gameplay roles as scene defaults.

The Blueprint is written by `plugins/installed/tests/plugin_contracts/regenerate_player_character_graph.rs`
(run with `REGENERATE_PLAYER_CHARACTER=1`), which keeps the layout on a grid and
every wire consistent; a test fails when the checked-in file is stale.

The plugin requires the input and character `class` contracts and links neither
crate.
