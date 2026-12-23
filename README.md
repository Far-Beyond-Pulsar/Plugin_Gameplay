# Plugin_Gameplay

`pulsar.gameplay` ("Gameplay") is a plugin of Pulsar-Native. Its one job is to
register the gameplay roles as scene defaults.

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
  (`.agents/GAMEPLAY_FRAMEWORK_PLAN.md` in Pulsar-Native).
- **Score.** `ScoreComponent` holds points that other objects can read, and
  raises `ScoreChanged` on every change.
- **Interaction.** `InteractableComponent` (with its prompt) marks what can be
  used; `InteractorComponent` reports what is in reach and in front
  (`InteractionFocusChanged`) and, on `interact`, the object hears
  `Interacted`.
- **An input-action setup.** `input/` holds the actions `IA_Move`,
  `IA_Look`, `IA_Jump`, `IA_Sprint` and `IA_Crouch` and the mapping `IMC_Default`
  (WASD or the left stick, mouse or right stick, Space or the bottom face button,
  Shift or the left stick click, C or the right face button). The character's Player Input component uses that
  mapping, and the character's own Blueprint handles the actions in six
  commented sections: the trait, Move, Jump, Sprint, Look and Crouch. It drives its
  `CharacterComponent` (`set_move`, `request_jump`, `walk_speed`, `crouch`) and turns its
  transform for Look.

The Blueprint is written by `plugins/installed/tests/regenerate_player_character_graph.rs`
(run with `REGENERATE_PLAYER_CHARACTER=1`), which keeps the layout on a grid and
every wire consistent; a test fails when the checked-in file is stale.

The plugin requires the input and character `class` contracts and links neither
crate.

Not here yet: a player start (the pawn spawns at the origin), looking up and
down (it needs a camera rig), and a way to copy the class into a project
with one click.
