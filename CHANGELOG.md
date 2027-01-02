# Changelog

Each version's section is the text of its release page.

## 2.0.14

- **Eating and drinking: hold left click, also beside a trash can.** There it only threw the item away. Tap to throw it away.
- **Eating and drinking in a vehicle is on `1`**, so `Q` is only the radio there. With a weapon in the other hand it's `1` too.
- **`R` goes through the radio menu's rows** (vehicle, radio, on demand), and the menu shows it. Quieter, which was on `R`, is on `T`.
- **The mouse pointer stays steady over the map's category buttons.** It flashed as one list made way for the next.
- **Switching characters: your hand springing back after a flick no longer switches back.**

To update, close the game and replace `native_input.dll`; your keys stay, and the menu asks you once about the new radio keys.
In CNF, if you come from 2.0.11 or older, copy `wevtapi.dll` into `bin` too and delete our old `avrt.dll` there. New to CNF? The
[README](https://github.com/Pecunia201/EasyKeys#cnf-20) has the steps.

## 2.0.13

- **CNF 2.0: the mouse no longer goes dead for a moment**, mostly after `Alt+Tab` back into the game or a short stutter.
- **Restart and Quit in the pause menu work with the mouse.** They are on the right side during a mission: point at one and click.
- **`S` moves down in the pause menu again.** Only the down arrow did.

To update, close the game and replace `native_input.dll`; your keys stay. In CNF, if you come from 2.0.11 or older, copy
`wevtapi.dll` into `bin` too and delete our old `avrt.dll` there. New to CNF? The
[README](https://github.com/Pecunia201/EasyKeys#cnf-20) has the steps.

## 2.0.12

- **CNF 2.0: EasyKeys no longer replaces another mod's `avrt.dll`.** Our file in CNF's `bin` folder is called `wevtapi.dll` now.

To update, close the game and replace `native_input.dll`; your keys stay. In CNF, copy `wevtapi.dll` into `bin` too, and delete our
old `avrt.dll` there. If it had replaced another mod's file of that name, put that one back. New to CNF? The
[README](https://github.com/Pecunia201/EasyKeys#cnf-20) has the steps.

## 2.0.11

- **On the map, point at an icon on the left and its list opens**, no click needed. Move to another icon and that one opens
  instead. Move the mouse off the list and it closes, along with any list inside it. Clicking, the arrow keys and right click
  still work.

To update, close the game and replace `native_input.dll`; your keys stay. New to CNF? The
[README](https://github.com/Pecunia201/EasyKeys#cnf-20) has the steps.

## 2.0.10

- **The phone's photo app no longer skips a post:** one move of the mouse is one post. Keep moving and it scrolls on.
- **Quick-use items are on `1` and `2`.** The first had no key of its own, and the second was on `F`. Each has its own row in the
  menu now.
- **In vehicles the camera stays where you leave it.** It no longer swings back behind you by itself. This is for new installs:
  if you have the mod already, your setting stays, and you can change it for each vehicle in the menu.
- **The prompt for grabbing someone from behind shows its key**, `T`.

To update, close the game and replace `native_input.dll`; your keys stay. The menu asks once whether you want `2` for the second
quick-use item. New to CNF? The [README](https://github.com/Pecunia201/EasyKeys#cnf-20) has the steps.

## 2.0.9

**TrueKeysReborn is called EasyKeys now.** It is the same project; old links still work.

- **The car scanner app works again:** hold `Q` to scan a car. With headphones on, only a short tap of it got through.
  ([#1](https://github.com/Pecunia201/EasyKeys/issues/1))

To update, close the game and replace `native_input.dll`; your keys stay. New to CNF? The
[README](https://github.com/Pecunia201/EasyKeys#cnf-20) has the steps.

## 2.0.8

- **No more crash in CNF 2.0 without a controller plugged in.**
- **Cash machines: keep scrolling and the amount goes faster and faster**, as with an arrow key held. One scroll is still one step.
  Typing the amount is gone.
- **Hitting is on `R` only**: tap for a light punch, hold for a heavy one. A left click with empty hands doesn't punch any more, as
  it got in the way of too many other things.
- **At a bed, one scroll is one step of the alarm**, back and forth. It could skip a time of day.
- **The wardrobe's and shops' prompts show the mouse buttons**: left to take or wear something, right (held) to leave.
- **Prompts for going back show the right mouse button** instead of `Ctrl`, and in bed the prompt for the phone shows the middle
  one instead of the up arrow. `Ctrl` and the arrow still work. Minigames that use the right button for something else keep `Ctrl`.

To update, close the game and replace `native_input.dll`; your keys stay. New to CNF? The
[README](https://github.com/Pecunia201/EasyKeys#cnf-20) has the steps.

## 2.0.7

**Works with CNF 2.0 now.** CNF has no `mods` folder, so the zip has a `CNF` folder for it: copy what is in it into CNF's `bin`
folder. The [README](https://github.com/Pecunia201/EasyKeys#cnf-20) has the steps. The mouse works in CNF's own menu too.

- **Cash machines work with the mouse**, as the phone does: moving it goes over the buttons, a left click or `Enter` selects
  beside `Space`, and the mouse wheel goes from one button to the next. Where an amount is chosen the wheel changes it. The
  zoom there is the middle mouse button.
- **Type an amount at a cash machine.** On its Withdraw and Deposit pages, type a number such as 500 and it goes there, up to
  the most the machine allows.
- **A left click uses a trash can** when its prompt shows, also with something in your hand, and doesn't punch.
- **With food or a drink in your hand, `Q` opens the radio.** Eating and drinking is the left mouse button only, except with a
  weapon in the other hand: there the click shoots, and `Q` is still the bite or sip.
- **The mouse picture on the radio's list** is as big as the others, without a black circle around it.
- **Choose the button pictures in the `F2` menu**, on its Settings tab: automatic, keyboard, Xbox or PlayStation. The game changes
  at once. An Xbox or PlayStation choice now counts with the keyboard in use too.
- **A left click starts the game** on the start screen, as its prompt shows.

To update, close the game and replace `native_input.dll`; your keys stay. From 2.0.4 or older, see the
[notes of 2.0.5](https://github.com/Pecunia201/EasyKeys/releases/tag/v2.0.5) too: that one has the big changes.

## 2.0.6

- **Prompts show the left mouse button where a left click selects**: lists, beds, shops, the menus, the weapon wheel, the vehicle
  menu and keypads. `Space` still works everywhere it did. With only food or a drink in your hand, its prompt shows the left
  mouse button too.
- **At a bed, the mouse wheel changes the alarm** and a left click chooses, beside the arrow keys and `Space`.
- **The pictures of the mouse buttons have a dark outline**, so they stay clear on something white, such as the dots of a
  fridge's list.

Tequila's launcher shows this mod as "JF PC Native Controls", the project it is built on, because the file has the same name. It's
the right one.

To update, close the game and replace `native_input.dll`; your keys stay. From 2.0.4 or older, see the
[notes of 2.0.5](https://github.com/Pecunia201/EasyKeys/releases/tag/v2.0.5) too: that one has the big changes.

## 2.0.5

**Left click now does what you'd expect in many more places, and the weapon wheel has new keys.** `Space` still works everywhere
it did.

**Weapon wheel** (hold `Tab`)

- **`R` or the mouse wheel switches between Weapons and Items**, `Q` and `E` go through the items in a slot. Rather have the
  old way? Pick it under "Weapon wheel items" in the menu.
- **Take an item with a left click, or by letting go of `Tab` on it.**
- **With the wheel closed, scroll up to take out your last weapon and scroll down to put it away.**

**On foot**

- **Left click punches** when your hands are empty: tap for a light punch, hold for a heavy one. `R` still does it too.
- **Hold `Q` or left click to eat or drink to the end.** A tap is one bite or sip. With headphones on, holding `Q` opened the
  radio instead. With a weapon in your hand, left click still shoots.
- **`Space` opens the parachute too.**

**Lists, shops and menus**

- **Lists in the world, such as a fridge's, take the mouse wheel and a left click.** So do other choices, such as on a phone
  that lies on a table.
- **The mouse pointer works in vehicle shops**, and our own arrow shows in the pause menu.
- **`Enter` selects** beside `Space`.
- **Left click selects in the vehicle menu** (hold `Q`).
- **Keypads:** just type the number. Or use the mouse or the arrow keys, and right click to leave.
- **On the map, `F` is its extra action**, such as inviting someone to a place.

**Vehicles**

- **`Shift` is nitrous and `E` only honks**, in a car that has nitrous.

**Phone**

- The mouse goes over the gaps between buttons in one move, however wide they are.

To update, close the game and replace `native_input.dll`; your keys stay. The menu asks once whether you want the new weapon
wheel keys.

## 2.0.4

- **The phone has no dot any more.** The mouse is a pointer you don't see, as free as the one on your desktop: what it
  is nearest to lights up, on the home screen and in the apps. At the very top or bottom a page scrolls that way. In the apps
  with big posts a move down or up is the next one.
  Updating from 2.0? Your setting stays, so pick **Glide** under "Phone by mouse" in the menu. The dot is still there, as
  **Touch**.
- **Your mouse's back and forward buttons work on the phone.** Back is the same as a right click, and so is
  `Backspace`. Forward, on the home screen, opens the app you were last in again (with Glide).
- **On the phone, the wheel scrolls as on a web page:** at once and smoothly, and far when you turn it quickly. Big posts,
  one under the other, stop at the next one instead of somewhere between two. On the home screen a notch is a row of apps. The camera
  no longer moves with the wheel in the apps.
- **With Touch, the dot goes further when you move the mouse quickly**; moved slowly it is as exact as before. "Phone step
  distance" in the menu still sets its speed.

To update, close the game and replace `native_input.dll`; your keys stay.

## 2.0.3

- **The top of a long list in the wardrobe no longer goes missing.** When it opened further down, scrolling up with the wheel
  left a gap where the first row (saved outfits) belongs, until you changed the category. The same at the end of a list.

To update, close the game and replace `native_input.dll`; your keys stay.

## 2.0.2

- **Works in Tequila's native version.** In 2.0.1 the mouse pointer and the menu had no way into the game there. Put
  `native_input.dll` in a `mods` folder beside `tequila.exe`. The menu is on `F5` there, as Tequila uses `F2`.

Nothing else changed: with another host you can stay on 2.0.1.

To update, close the game and replace `native_input.dll`; your keys stay. From 2.0.0, see the
[notes of 2.0.1](https://github.com/Pecunia201/EasyKeys/releases/tag/v2.0.1). Coming
from 1.0.5 or older? See the [notes of 2.0.0](https://github.com/Pecunia201/EasyKeys/releases/tag/v2.0.0).

## 2.0.1

- **A tap of left `Alt` shows the minimap again**, as in 1.0.5. Holding it is still the character switch, which now opens a
  moment later, so that a tap doesn't flash it.
- **`E` is interact again**, as in 1.0.5: wardrobes, doors, dropped weapons, talking to people and other prompts. `F` is for
  getting in and out of vehicles. A yes in a scene is `Space`.
- **The mouse pointer in shops and the wardrobe is back**: click an item, scroll with the wheel, right click to go back. Hold
  the middle button to turn the camera.
- **The Up arrow opens the phone again**, beside the middle mouse button.
- **Markers on the map land where you click**, also when the mouse is already moving on.

To update from 2.0.0, close the game, replace `native_input.dll` and delete `mods\native-input\native-bindings.ini`, which
brings the new keys (any you changed there are then the default ones again). Coming from 1.0.5 or older? See the
[notes of 2.0.0](https://github.com/Pecunia201/EasyKeys/releases/tag/v2.0.0).

## 2.0.0

**A new base.** EasyKeys is now built on [JF PC Native Controls](https://git.gtahub.st/jfmmm/jf-pc-native-controls) 1.5.2
by **jfmmm**. Nearly everything in this version is their work. Thank you!

New for you if you used 1.0.5:

- **One file, no installer.** Put `native_input.dll` in your host's `mods` folder.
- **A menu beside the game** to change the keys, the mouse and more while you play: `F5` in Darner, `F2` elsewhere.
- **The phone is a touchscreen.** The mouse moves a dot on it: click to tap, drag or use the wheel to scroll, right click to
  go back. The middle mouse button takes the phone out.
- **The mouse works in the pause menu**, its pages and the settings.
- **Minigames by mouse:** gym, pool, mini golf, fishing, lock picking and more.
- **Steer with the mouse**, turn signals, keys for single weapons and items, and a controller still works beside it all.

What we added to it:

- **Radio:** hold `Q`, in a vehicle and also on foot with headphones on. Mouse left / right changes the station. A tap of `Q`
  is still cover. Radio volume down is on `R`.
- **Characters:** hold left `Alt` and flick the mouse to a side for the next character.
- **Another way to use the phone**, "Glide" in the menu: the mouse goes from item to item, without the dot.

**Before you install:** take the old version out. Close the game, open the old `truekeys.exe`, pick your host and press
**Uninstall**. Your old key changes don't carry over, as this version has a keys file of its own.

**Your host needs a `mods` folder that it loads DLLs from.** For one without, and for Linux,
[1.0.5](https://github.com/Pecunia201/EasyKeys/releases/tag/v1.0.5) stays available.

Played on Darner v2026.12.26.01. How to install: [README](https://github.com/Pecunia201/EasyKeys#install).
