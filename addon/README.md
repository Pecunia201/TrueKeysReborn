# radio-mouse

The add-on. What it does and how to install it: [the README](../README.md).

| File | |
|---|---|
| `src/lib.rs` | start-up, the raw mouse, the thread that watches the keys, the settings file |
| `src/hover.rs` | the phone: picking items and scrolling, in the game's own menus |
| `src/panel.rs`, `cursor.rs` | shops and the wardrobe: the pointer there, and the cursor's picture |
| `src/truekeys.rs`, `find.rs` | truekeys' variables, and how they are found |
| `src/steps.rs`, `phone.rs`, `wheel.rs`, `call.rs`, `camera.rs`, `map.rs`, `keys.rs`, `pointer.rs` | the rules for each menu, without Windows: most tests are here |
| `config/` | `radio-mouse.ini` and the `truekeys.ini` that goes with it |

## How it finds truekeys

- **Handed over:** a truekeys built from this repository loads `radio-mouse.dll` from the game's folder and calls
  `radio_mouse_attach` with the places (`crates/controls/src/addon_api.rs`). Raise `VERSION` there with every change to
  the structure.
- **By its code:** in a host with truekeys built in (Darner loads the add-on from its `mods` folder), `src/find.rs` looks
  for the few instructions around each variable. They hold the variable's place, so it doesn't matter where a new version
  puts things, only that these instructions came out the same. Every pattern has to lead to one single place, inside
  the module's variables. Otherwise truekeys counts as not found, and only the radio (by how long Q is held) and Tab are left.

If a new host version isn't recognised, compare the patterns at the top of `find.rs` with its code, starting from
truekeys' source: `learn::read` and `learn::set_tracking` in `crates/controls/src/hooks.rs`, `drag_cursor` and the camera
fetch in `worldmap.rs`, `readable` in `crates/host/src/sys.rs` (as upstream has it). To try a DLL without starting the host:

```powershell
$env:DARNER_NATIVE = "C:\path\to\darner_native.dll"; powershell -ExecutionPolicy Bypass -File addon\package.ps1
```

## A new game exe

The addresses at the top of `src/hover.rs`, with the first bytes of each function in `PROLOGUES`. Many are also in
truekeys' `crates/controls/src/menu.rs`; a truekeys for the new exe has those. With an exe it doesn't know, the add-on
leaves the game's code alone, and the phone goes by key steps.

Passing tests don't show that a control feels right. That takes a try in the game.
