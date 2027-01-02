# EasyKeys

Native keyboard and mouse controls for one console build of a game that PC hosts can run. One file for your host's
`mods` folder, two for CNF.

**Works with** [CNF 2.0](#cnf-20), [Darner](#darner), [Tequila](#tequila), [VODKA](#vodka),
[LarpMoreBetter](#larpmorebetter-lmb) and [VIctory Bogdy](#victory-bogdy).

> **Built on [JF PC Native Controls](https://git.gtahub.st/jfmmm/jf-pc-native-controls) by jfmmm.** Since 2.0.0, nearly
> everything here is their work, and it is excellent. We added the radio and character switch by mouse and another way to
> use the phone. This is a separate project: please report problems with it here, not to them.
> It was called TrueKeysReborn up to 2.0.8.
> [Everyone else whose work is in it](#credits).

- **Keys and mouse go to the game's own actions**, not to a pretend controller. The prompts show your keys.
- **Change keys while you play**, in a menu beside the game.
- **The phone goes with the mouse:** what you move towards is picked at once. Click to open it, scroll from post to post.
- **Radio:** hold `Q` and move the mouse. **Characters:** hold left `Alt` and flick the mouse.
- **Steer with the mouse** in any vehicle.
- **Minigames made for the mouse:** gym, pool, mini golf, fishing, lock picking and more.
- **A controller still works** next to it.

[Install](#install) · [Keys](#keys) · [Minigames](#minigames) · [Change the keys](#change-the-keys) · [Known issues](#known-issues) · [Build](#build) · [Credits](#credits)

## Install

**Had version 1.0.5 or older?** Take it out first: close the game, open the old `truekeys.exe`, pick your host and
press **Uninstall**. By hand in Darner: delete `radio-mouse.dll` from the `mods` folder.

1. Download `EasyKeys-<version>.zip` from [Releases](https://github.com/Pecunia201/EasyKeys/releases).
2. With the game closed, copy `native_input.dll` from the zip's `mods` folder into your host's `mods` folder (below). **CNF is
   different:** see [CNF 2.0](#cnf-20).
3. Start the game as usual.

To update, replace the file; your keys stay. To take it out, delete it.

### CNF 2.0

CNF has no `mods` folder of its own, so it needs a second small file that loads the mod.

1. Close the game.
2. Open the `CNF` folder in the zip and copy everything in it, `wevtapi.dll` and the `mods` folder, into CNF's `bin` folder. That
   is the one with `cnf.exe` in it.
3. Start the game with `launch.cmd` as usual.

It should look like this:

```text
bin\cnf.exe
bin\wevtapi.dll
bin\mods\native_input.dll
```

The mod's menu is on **F2**. CNF's own are on F10 and F11, and the mouse works there too. None of CNF's files is changed.

To take it out, delete `wevtapi.dll` and `mods\native_input.dll`, both in CNF's `bin` folder. If the mod doesn't start, `bin\EasyKeys-cnf.log`
(`TrueKeysReborn-cnf.log` in 2.0.8 and older) says why.

**Had 2.0.11 or older?** Our file was called `avrt.dll` then. Delete it, or put back the `avrt.dll` of another mod if ours replaced
it. The two no longer share a name.

Made for CNF's build `ee424ca0e9`, which is in the name of its folder. A newer one may need an update of the mod.

### Darner

The folder is `%LOCALAPPDATA%\darner\mods`. Paste that into the address bar of a File Explorer window. If there is no `mods`
folder, make one in `%LOCALAPPDATA%\darner`.

That's all. Darner's own keyboard and mouse mode is switched off by itself, and the menu is on **F5**, as Darner uses F2.

### Tequila

The `mods` folder is beside `tequila.exe`; make it if there is none. That's all. Tequila's own keyboard and mouse is
switched off by itself, and the menu is on **F5**, as Tequila uses F2.

Tequila's launcher shows it as "JF PC Native Controls", the project this one is built on: it goes by the file's name, which is the
same. It's the right mod.

### VODKA

From the Americas Launcher, the folder is `%LOCALAPPDATA%\AmericasLauncher\sources\vodka\target\release\mods`. VODKA's own
keyboard options (F10) can stay off.

### LarpMoreBetter (LMB)

The `mods` folder is beside `larp-launcher.exe`; make it if there is none. LMB's own keyboard and mouse has to be off: close the
launcher, open `lmb.toml` in the same folder and add this at the end. If the file has an `[overrides]` line already, put the
other lines under that one.

For 0.9:

```toml
[overrides]
LARP_CONTROLS = "pad"
LARP_NATIVE_KBM_PASSTHROUGH = "1"
LARP_PROMPTS = "xbox"
```

For 0.8:

```toml
[overrides]
LARP_CONTROLS = "pad"
LARP_MAP_MOUSE = 0
LARP_MOUSE_CAMERA = "off"
LARP_PROMPTS = "xbox"
LARP_VEHICLE_AUTO_CENTER = "on"
```

For 0.5 to 0.7, the `mods` folder goes beside `launcher.cmd`, and these go in `env.ini` beside `options.ini`:

```ini
LARP_CONTROLS = pad
LARP_MAP_MOUSE = 0
LARP_PROMPTS = xbox
LARP_VEHICLE_AUTO_CENTER = on
```

### VIctory Bogdy

The `mods` folder is beside `victory-amd.exe`. Its Bogdy Menu is on F2 too, so give one of the two
[another key](#another-key-for-the-menu).

### Another host

Apart from CNF, it works only with a host that loads DLLs from a `mods` folder. Switch the host's own keyboard and mouse mode off. If your
host has no such folder, or you are on Linux, use
[1.0.5](https://github.com/Pecunia201/EasyKeys/releases/tag/v1.0.5).

### What has been tried

| Host | |
|---|---|
| CNF 2.0, build `ee424ca0e9` | Played with this version |
| Darner v2026.12.26.01 | Played with 2.0.1 |
| Tequila v0.7.1, native version | Played with 2.0.6 |
| VODKA, LMB 0.5.1 and 0.8.0, VIctory Bogdy V2.5, LARP | Tested by the makers of JF PC Native Controls with theirs, not with this version |
| Other hosts | Not tried |

If you try it on another host, please open an issue and say how it went.

## Keys

These are a US keyboard's. On other layouts you start with the keys in the same places. The complete list is in
[`docs/native-input-defaults.md`](docs/native-input-defaults.md).

### On foot

| Key | What it does |
|---|---|
| `W` `A` `S` `D` | Move |
| `Shift` / `Space` / `Ctrl` | Sprint / jump / crouch (dive while swimming) |
| `E` / `F` | Interact / enter or leave a vehicle |
| `Q` | Tap: cover. Hold with headphones on: [radio](#radio). Food or a drink in your hand is the left mouse button's: hold it to eat or drink. At a trash can, tap it to throw it away. In a vehicle, or with a weapon in the other hand, it's `1` |
| Left `Alt` | Tap: minimap. Hold: character switch, flick the mouse to a side, or click the middle button, for the next one |
| `C` / `V` | Look behind / first or third person |
| `Z` | Tap: minimap. Hold: camera menu |
| `M` / `Esc` | Map / pause |
| Middle mouse / Up arrow | [Phone](#phone) |
| `Tab` (hold) | Weapon wheel. `Q` / `E` go through a slot, `R` or the mouse wheel switches weapons / items, left click, `Space` or `Enter` takes one, and so does letting go of `Tab` |
| Mouse wheel up | With empty hands: take out your last weapon |
| Mouse wheel down | Put your weapon away |
| `1` / `2` / `3` / `4` | Sidearms / long guns / melee / explosives |
| `1` / `2`, with the wheel open | First / second quick-use item |
| `5` / `H` | Binoculars, flashlight, fishing rod / flashlight in the hand |
| Key left of `1` | Healing pills; with `Shift`, an adrenaline shot |
| `Shift`+`1` to `8` | Smoke / mask / body armor / glasses / hat / drop the bag / bike helmet / headphones |
| `Caps Lock` | Special ability |

### Shops, vehicle shops and the wardrobe

| | |
|---|---|
| Mouse / left click | Point at an item / take it (`Space` and `Enter` take it too) |
| Wheel | Scroll the list |
| Right click | Back; hold it to leave the wardrobe |
| `Q` / `E` | Tabs |
| Middle mouse (hold) | Turn the camera with the mouse, zoom with its buttons |

### Radio

Hold `Q`, in a vehicle or on foot with headphones on, and keep it held.

| | |
|---|---|
| Mouse left / right, or the wheel | Station |
| `R`, or mouse up / down | The menu's rows: vehicle, radio, on demand |
| `T` / `E` | Quieter / louder |

### Phone

| | |
|---|---|
| Middle mouse | Takes the phone out |
| Move the mouse | An unseen pointer, what it is nearest to lights up |
| Move it to the top or bottom edge | Scrolls that way |
| Left click (or `Enter`) | Open |
| Wheel | Scrolls, big posts one at a time |
| Right click, or the mouse's back button (or `Backspace`) | Back; on the home screen it closes the phone. Also hangs up |
| The mouse's forward button | On the home screen: opens the last app again |
| Hold middle and move | Look around |

"Phone by mouse" in the menu has two other ways. **Touch**: the mouse is your finger, shown as a dot. Tap, drag and scroll. **Trackball**: hold the
middle button and move to step through the items. The dot's speed, color and opacity are there too.

In the phone's camera and photo mode the mouse turns the camera, the wheel zooms and left / right arrow change the filter.

### Combat

| Key | What it does |
|---|---|
| Right / left mouse | Aim / fire |
| `R` / `X` / `G` | Reload / switch shoulder / detonate |
| Middle mouse, wheel while aiming | Look through the sights, zoom |
| `Shift` while zoomed in | Steady aim |
| `R` / `T` / `Space` in a fist fight | Attack (tap light, hold heavy) / grab / block |

### Vehicles

| Key | What it does |
|---|---|
| `W` / `S` / `Space` | Gas / brake and reverse / handbrake |
| Hold left mouse and move | Steer with the mouse; lean a bike; pitch and roll in the air |
| `Shift` / `Ctrl` | Lean on a bike; an excavator's arm. `Shift` is also nitrous |
| `E` / `H` | Horn / headlights |
| `,` / `.` | Turn signals; both together: hazard lights |
| `Q` (hold) | Radio and vehicle settings (left click or `Space` selects) |
| `W` / `S`, `A` / `D` in the air | Throttle, yaw |
| Numpad `8` `5` `4` `6` in the air | Pitch, roll. No numpad? Hold left mouse, or pick other keys in the menu |
| `Space` in the air | Fire |

### Menus

Point with the mouse, left click selects, right click goes back, the wheel scrolls. `Q` / `E` change the tab. On the map, put the
mouse on an icon at the left to open its list; it closes once the mouse has left it.

## Minigames

While a minigame uses the mouse, the camera stays still.

- **Gym:** hold right mouse to hold the weight, mouse up lifts, mouse down lowers. Lower it slowly. `E` is the tap.
- **Pool:** hold right mouse to aim. Hold left mouse and let go at the power you want; or, with it held, draw the mouse back and
  push it forward fast. `Space` is spin, `C` the camera from above.
- **Mini golf:** hold right mouse to aim, hold left mouse and let go at the power you want.
- **Fishing:** hold right mouse and move the mouse in small circles.
- **Lock pick, hotwire and the like:** the mouse is the right stick. For the hotwire, `W` `A` `S` `D` turn the left ring.
- **Lists on things (a fridge, a shelf, a phone, a bed's alarm):** the mouse wheel goes through them, left click or `Space` takes.
- Where a left click selects as `Space` does, the prompt shows the left mouse button. Where a right click goes back as `Ctrl`
  does, it shows the right one. `Space` and `Ctrl` still work.
- **Keypads:** type the numbers. Or the mouse, the arrow keys or `W` `A` `S` `D` move; left click, `Space`, `Enter` or `E` presses; right click or
  `Ctrl` leaves.
- **Something that wants a controller's triggers:** `Shift` and the menu's key open the Trigger Simulator, which works them with
  your mouse buttons. Its **?** explains it.

## Change the keys

The menu is on **F5** in Darner and Tequila, and **F2** elsewhere. Click a key, then press the new one. Right click removes a key. The + adds a
second one. There are tabs for the mouse, for steering and for the menu's language.

**Button pictures**, on the Settings tab, sets what the game's prompts show: your keys, Xbox or PlayStation buttons, or
automatically those of what you used last.

### Another key for the menu

Start the game once and close it. In the `mods` folder, open `native-input\native-input.ini` and change `MenuKey`, `F1` to `F24`.

### The files

They are in `mods\native-input`: `native-bindings.ini` has the keys, `bindings.ini` the mouse. An update never replaces them.

## Good to know

- Leave the game's **Aiming** and **Interact** settings on **Hold**. For press once to aim, use **Toggle aim** in the menu.
- Don't combine it with another keyboard and mouse mod.

## Known issues

- It hasn't been played to the end of the game. A later minigame may not work with the mouse yet: keep a controller nearby.
- In the game's menus, buttons at the bottom that show two keys, a stick or a trigger can't be clicked.
- A controller connected while playing does nothing until you pause and unpause with it.
- The back button drawn on the phone's screen does nothing; use right click.

**Reporting a problem:** put `Log = 1` in `native-input.ini`, play until it happens, and send `native-input.log` with your issue.

## Build

On Windows, with [Rust](https://rustup.rs), the Visual Studio C++ build tools and Python 3.8+:

```powershell
cargo test --locked --lib -p native-mod -p larp-hle
cargo build --locked --release -p native-mod -p cnf-starter
python scripts/package.py
```

The packages are then in `dist`. GitHub does the same on each push ([build.yml](.github/workflows/build.yml)).

## Credits

- **jfmmm**, for [JF PC Native Controls](https://git.gtahub.st/jfmmm/jf-pc-native-controls): this project is version 1.5.2 of it,
  with our changes. Ours are in `apps/native-mod/src/reborn`, and the places that call it.

And, as JF PC Native Controls credits them (cnf-truekeys is our own addition):

- **[VODKA](https://github.com/skuza-oss/vodka)** (a fork of `larp`): the crates under `crates`.
- **Night6767**: the input engine, from NativeKeyboardandMouse build 22p, and its
  [research](https://rentry.co/native-keymouse).
- **FiveNine**, for [truekeys](https://github.com/FiveNine/truekeys): how the number keys equip a weapon. This project was a fork
  of truekeys up to 1.0.5, and the phone's Glide mode began with its menu hover.
- **meonline42**: the mouse in the menus ([VODKA PR 3860](https://github.com/skuza-oss/vodka/pull/3860)).
- **TrustNo1**, for Darner: the hover that sets the focus at once.
- **nevardasilva**, for [cnf-truekeys](https://github.com/nevardasilva/cnf-truekeys): the way into CNF.
- **nicolasferreiraxn**: the prompt key icons and the minigames' action list.
- **[Kenney](https://kenney.nl/assets/input-prompts)**: the keyboard and mouse pictures.

No game files, game code or game assets are included.

## License

[GNU General Public License v3.0](LICENSE) or later, as the code it is built from.
