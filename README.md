# TrueKeysReborn

Native keyboard & mouse controls for one console build of a game that PC hosts can run, with a mouse that
also works the phone, the radio and the character switch.

A fork of [truekeys](https://github.com/FiveNine/truekeys) by FiveNine and contributors.

## Why a fork?

truekeys gives every key the game's own action, and does it well. But parts of the game were made for a
stick and a D-pad, and there you were left stepping through them one press at a time. The phone was the worst:

- **Picking an app** went one step per movement, and never diagonally. Here, the app you move towards is picked at once.
- **Messages lagged.** For every text on the screen, truekeys asked Windows a question that gets slower the more
  memory the game uses: about 85 ms each time the selection moved. Asked another way, it takes next to nothing.
- **Lists couldn't be scrolled with the mouse.** Now they scroll at an even pace, keep going at the edge, and
  show their heading again at the top. The game's own scrolling does the moving, so it looks like it belongs there.
- **Calls** are answered with a left click and declined with a right click.

The radio, the character switch and the weapon wheel got the same care.

Why not a pull request? Three reasons:

- **It is a second program.** Most of it is an add-on, `radio-mouse.dll`, which works inside the game's own menus.
  That is a lot to ask another project to take in and look after.
- **It needs other keys.** truekeys has a rule, *one function, one key*, and it is a good one for its defaults. This
  layout breaks it on purpose: Enter and Space both accept, the arrows work beside W A S D, Q does two things.
- **It is a matter of taste.** How fast a list scrolls, or a radio that is open only while you hold Q, is what we
  like, not what every truekeys player should get with an update.

The fork keeps truekeys' own code nearly as it is, so its updates can be merged. The messages fix is small and would
suit truekeys itself.

## Install

1. Download from [Releases](https://github.com/Pecunia201/TrueKeysReborn/releases):
   - **Windows:** `TrueKeysReborn-<version>-windows.zip`. **Extract all of it** to a folder: `truekeys.exe` needs
     the two DLLs next to it.
   - **Linux:** `TrueKeysReborn-<version>-linux` (make it executable first: `chmod +x`).
2. Run `truekeys`. On the **Install** tab, pick what you start the game with. Not on the list? Pick **Other**.
3. Do what it says there for your host ([the same, below](#your-host)).
4. For every host but Darner: press **Browse…** and pick the game folder (the one with the game's `.exe`). It checks
   that the game is the [supported build](#supported-build).
5. Press **Install**, then start the game the way you always do.

If you have truekeys already, install over it: your own key changes are kept, and your old file stays as
`truekeys.ini.before-<n>`. To update, run a newer version and press **Update**. **Uninstall** puts the game's files
back and removes everything that was added.

## Your host

### Darner

Darner has truekeys built in, so it only gets the add-on and its keys. No game folder is needed.

1. In Darner's settings, set **Keyboard and mouse controls** to **TrueKeys**, not Darner.
2. Start the game with Darner once, then close it.
3. Run `truekeys.exe`, pick **Darner**, and press **Install**.
4. Start the game with Darner.

Don't also install into the game folder you use with Darner: truekeys could then be there twice.

The add-on recognises the truekeys inside Darner by its code, so it isn't tied to one Darner version. If a new
version changes that code too much, the add-on says so in its log and switches off what it can't do safely.

<details>
<summary><b>By hand, without the app</b></summary>

&nbsp;

With the game closed, and `%LOCALAPPDATA%\darner` being Darner's folder:

1. Keep a copy of the `truekeys.ini` there, then replace it with [`addon/config/truekeys.ini`](addon/config/truekeys.ini).
2. Put `radio-mouse.dll` (from the zip) and [`addon/config/radio-mouse.ini`](addon/config/radio-mouse.ini) into the
   `mods` folder there. Make the folder if there is none.

</details>

### LarpMoreBetter (LMB)

Switch LMB's own **Keyboard and mouse** mode off in its launcher, which warns about the two together. Then pick
**LMB** and install into the game folder.

### LarpCity

In LarpCity's settings (F10, **Controls**), set **Input mode** to **Gamepad**, so that its own keyboard and mouse mode is
off. It counts from the next start. Then pick **LarpCity** and install into the game folder.

### Tequila

In Tequila's settings (F10), set **Input mode** to **Gamepad**, so that its own keyboard and mouse mode is off. It counts
from the next start. Then pick **Tequila** and install into the game folder.

### VODKA and Vodka Continued

Pick **VODKA / Vodka Continued** and install into the game folder. That also switches its own keyboard and mouse mode
off. If the game says so at the first start, restart it once.

In Vodka Continued, keep **Settings → Graphics → Renderer** on **Normal**. The experimental **Native** renderer doesn't
load truekeys, and with its own keyboard mode off no keys would work there. To play with Native, press **Uninstall** first.

### PengVIn (Linux)

Pick **PengVIn** and install into the game folder. The add-on can't run there, so you get truekeys as it is, with
its original keys.

### Another host

It should work with any host that loads the DLLs next to the game's exe, whether or not it is on this list.

1. If the host has a keyboard and mouse mode of its own, switch it off.
2. Pick **Other** and install into the game folder.
3. Start the game. If nothing has changed, the host doesn't load those DLLs. **Uninstall** puts everything back.

If the host has truekeys built in and a folder for mods, as Darner does, put `radio-mouse.dll` in that folder and use
[these keys](addon/config/truekeys.ini) as its `truekeys.ini`.

## Controls

These differ from truekeys. The rest is as in [its README](README-truekeys.md#using-it).

| | |
|---|---|
| **Phone** | Up arrow or N. Move the mouse to pick, left click / Enter / Space to open, right click / Backspace / left Ctrl to go back |
| **Phone call** | Left click answers, right click declines |
| **Phone camera** | Right click leaves it |
| **Radio** | Hold Q. Mouse left / right: station. Mouse up / down: tabs. Also on foot, with headphones |
| **Cover** | Tap Q |
| **Switch character** | Hold left Alt, mouse left / right |
| **Weapon wheel** | Hold Tab, point, let go: you have what you pointed at |
| **Minimap** | Tap left Alt, or down arrow |
| **Map** | W A S D, equally fast at any zoom |
| **Menus** | Arrow keys and Enter too. A cursor of its own |
| **Shops, wardrobe** | Point with the mouse. Left click selects, right click goes back, the wheel scrolls. Q / E: categories |
| **Leave a shop, wardrobe and the like** | Left Ctrl or right click, held where the game asks for it, as in truekeys |
| **Helicopter** | W / S: forward / back. A / D: turn. Space / left Shift: up / down. J / L: sideways |
| **Plane** | W / S: nose down / up. A / D: bank. Space / left Shift: faster / slower |
| **Digger arm** | Left Shift / left Ctrl: up / down |
| **Leaning** | Motorbike: left Shift / left Ctrl. Bicycle: I / K |
| **Trigger pressure** | Tap right Alt (truekeys: left Alt) |

### Changing keys and speeds

- **Keys:** the **Bindings** tab of the app, or `truekeys.ini` next to the game (with Darner: in
  `%LOCALAPPDATA%\darner`). Leave `log_reads = on`: the add-on needs it.
- **Mouse speeds:** `radio-mouse.ini`, next to `radio-mouse.dll`. Every line says what it does. A lower number is
  quicker, except for `map_speed`. Changes count the next time you open that menu.

## Supported build

| File | SHA-256 |
|---|---|
| `game.exe` | `e95020b2fa4a721db3df59fdecf75621730ac559d8835252f6c3b658d5a08993` |

The same one as truekeys. The installer refuses any other.

## What has been tried

| Host | |
|---|---|
| Darner v2026.12.25.01 | Made and played on it, up to add-on 0.18.1. Newer ones have passed their automatic tests |
| Other Darner versions | Not tried |
| LMB, LarpCity, Tequila | Not tried. The steps come from reading their code. LarpCity Neo is a different program and wasn't checked |
| Vodka Continued | Not tried in the game. Checked against the code of 1.1.2 |
| VODKA, PengVIn | Not tried. The steps are truekeys' own |
| Other hosts | Not tried |

If you try it on another host, please open an issue and say how it went.

## Troubleshooting

`radio-mouse.log`, next to `radio-mouse.dll`, says what the add-on found.

| What you see | What to do |
|---|---|
| Nothing changed in the game | Is there a `radio-mouse.log`? If not, the add-on wasn't loaded: install again, for the right host |
| Tab opens no weapon wheel | The add-on isn't running. These keys need it: install again, or go back to truekeys' own `truekeys.ini` |
| The log says it can't read this truekeys | Your Darner is too new for this version. Look for an update, or open an issue with the log |
| The mouse does nothing on the phone after a crash | Delete `radio-mouse-phone-trial.txt`, next to the DLL |
| Keys do two things at once | Your host's own keyboard mode is still on: see [Your host](#your-host) |
| Antivirus warning | See [truekeys' explanation](README-truekeys.md#antivirus-warnings). It holds for the add-on too: it changes the game's code in memory and reads the mouse and keyboard. You can [build it yourself](#build) |

More: [truekeys' troubleshooting](README-truekeys.md#troubleshooting).

## How it works

- **truekeys** (`crates/`) sends the game's own actions, never controller input. How: [its README](README-truekeys.md#how-it-works).
- **The add-on** (`addon/`) reads the mouse while a menu is open and moves the selection in the game's own lists.
  truekeys loads it from the game's folder and tells it where everything is. In a host with truekeys built in, it
  finds that by its code. More: [addon/README.md](addon/README.md).
- The game's functions are checked before anything is changed, and only in memory. No game file is included, and the
  game's exe isn't changed.

## Build

GitHub builds everything on each push ([build.yml](.github/workflows/build.yml)). On Windows, the add-on alone, tested
and with its settings, into `out\radio-mouse`:

```powershell
powershell -ExecutionPolicy Bypass -File addon\package.ps1
```

The rest is as in [truekeys' README](README-truekeys.md#build); the installer needs the add-on built first.

## License

[GNU General Public License v3.0](LICENSE), as truekeys, except the third-party content in
[THIRD-PARTY.md](THIRD-PARTY.md). truekeys is by FiveNine and its contributors; this fork isn't connected with them, so
please report problems with it here.
