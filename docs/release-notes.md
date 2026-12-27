New in 1.0.5:

- **Vodka Continued** is on the host list, with VODKA. Its key settings file is accepted with section lines too. Keep its
  renderer on **Normal**: the experimental Native one doesn't load truekeys. Checked against the code of its version
  1.1.2, not tried in the game yet.

The controls are the same as in 1.0.4.

New in 1.0.4:

- **The fixes from truekeys 0.6.3** are in. Most are for hosts other than Darner, which has a truekeys of its own built
  in: VODKA started by another launcher, no more punches at bins and trunks, the knife and throwables, the map, stats
  and gym. See [its notes](https://github.com/FiveNine/truekeys/releases/tag/v0.6.3). Its translations aren't in.
- **G says yes in Company Cars.** It is still the horn.
- **Categories in shops and the wardrobe are on Q and E only.** Clicking them with the mouse is gone.
- **Safer updates:** your own key changes are kept in more cases.

New in 1.0.3: tidier wording in the key settings file. The controls are the same as in 1.0.2.

New in 1.0.2:

- **The mouse stays with the phone on a motorbike.** It could turn the camera instead, until the phone was put away.
- **Q goes to the previous tab on the phone**, as E goes to the next. So Q doesn't open the radio
  while you browse the phone.

New in 1.0.1:

- **Back is left Ctrl again** outside the phone, as in truekeys: hold it to leave the wardrobe, shops and the like.
  Backspace still goes back on the phone and in its camera.
- **The arrow keys work in the Game / Load list.**
- **Mouse pointer in shops and the wardrobe:** point, left click to select, right click to go back, wheel to scroll.
- **Space is the select key again**, and the prompts show it. Enter works too.
- **The phone's prompt shows the up arrow.** N works too.
- **No numpad needed:** in the air W / S tilt, Space goes up and left Shift down. The digger's arm and leaning on a
  motorbike are on left Shift / left Ctrl. The numpad still tilts, leans and moves the arm.
- **A cursor of its own** in menus. `cursor = off` in `radio-mouse.ini` brings back the Windows one.

**Updating:** run the new `truekeys.exe` and install again. Your own key changes are kept.

**Windows:** download the zip, extract all of it, run `truekeys.exe` and pick what you start the game with. If your host
isn't on the list, pick **Other**. **Linux:** the one file without an ending. What each host needs: the
[README](https://github.com/Pecunia201/TrueKeysReborn#install).

Made and played on Darner v2026.12.25.01. Other hosts, LMB, LarpCity, Tequila, VODKA and Vodka Continued among them, haven't been tried
yet: please open an issue and say how it went.

A fork of [truekeys](https://github.com/FiveNine/truekeys) by FiveNine and contributors, under the GPL-3.0. Checksums are
in `SHA256SUMS.txt`.
