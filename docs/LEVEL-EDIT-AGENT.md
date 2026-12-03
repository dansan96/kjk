# The level editor's agent link

This guide is for an agent, such as Claude, that helps someone build a level
in KJK-SDK's level editor (`kjk-sdk`). With the editor's agent link on,
the agent can see what the person has selected and change the level while
the person watches. The editor writes this guide into the link's folder each
time the link is turned on, with the full list of the editor's commands
after it. `docs/LEVEL-EDIT.md` describes the editor itself.

## Turning the link on

The link is off until the person ticks **Agent link** in the editor's
toolbar, or starts the editor with `KJK_EDITOR_LINK=1`. While it is on, the
editor uses a folder named `editor-link` in kjk's own folder:

- `%APPDATA%\kjk\editor-link` on Windows,
- `~/Library/Application Support/kjk/editor-link` on macOS,
- `~/.config/kjk/editor-link` on Linux.

Two editors open at once would share that folder and take each other's
commands. An editor started with `KJK_EDITOR_LINK=NAME` uses a folder of
its own, `editor-link-NAME`. `NAME` is any word of letters, digits, `-`
and `_` but `1`. An editor that starts again to open another level keeps
its link and its folder. This holds whether the link was turned on by
the toolbar or by `KJK_EDITOR_LINK`.

`KJK_HOME` moves kjk's folder, and the link's folder with it. If `live.json`
is not in the folder, or has not changed for a while as the person works,
the link is off. Ask the person to tick Agent link.

Nothing listens on the network. Only a program that can write to the
person's own folder can send the editor commands.

## Reading what the person has selected

The editor writes `live.json` four times a second, whenever anything in it
changed. It holds these fields:

- `project`, `folder`, `game`, `module` and `area` name the project and
  the level open. `new_map` is true when the level open is a new map of
  the project rather than an installed area. A project can hold several
  levels, new maps and installed areas together. To open another one,
  send `save` and then `ui file level MODULE`. To add a new map to the
  project and open it, send `save` and then `ui file new NAME`. The
  editor starts again on that level, so wait until `module` in
  `live.json` names it before sending the next command.
- `unsaved` is true when the project has changes that are not saved.
- `selected` names the selection the way the editor names its targets,
  such as `Object(Placeable, 3)`, `Prop(0)`, `Box(2)`, `Room(1)` or
  `Light(0)`. It is null when nothing is selected.
- `selection` names everything selected, the same way, with `selected`
  first. It is empty when nothing is selected. Moving, turning, copying
  and deleting act on all of it.
- `select_command` is the command that selects the same thing again,
  such as `edit select MetalBox`. An object whose tag has a space in it,
  or whose tag another object has first, is named by its kind and its
  place in that kind's list, such as `edit select placeable 3`.
- `details` is what the editor knows of the selection: its kind,
  template, tag, position and facing. For an object, `behaviour` holds
  the scripts it runs, every event it has (`events`, set or not), the
  numbers the editor changes of it (`numbers`: a door's lock, a
  creature's faction and attributes), and for a placeable whether it can
  be used and the items it holds. `links` holds the objects of the level
  that the object's scripts act on, and the objects whose scripts act on
  it. `links.names` lists each object that a script of this object names
  by its tag. `links.named_by` lists each object that has a script naming
  this object. Each entry gives the other `object` as `select` takes it
  (`creature 10`), its `tag`, where the script hangs (`at`: an event, or
  a line or reply of the object's conversation) and the `script`. The
  links are read from the compiled scripts, so send `script compile` or
  `save` after `script text` before reading them. A script that finds
  its objects without a tag shows no link.
- `camera` is where the viewport stands in the game's space (`at`, in
  meters), the way it looks (`yaw` and `pitch`, in degrees), and the
  `camera` command that puts it back there.
- `messages` are the editor's last messages, the newest last.
- `answers` are the agent's last 200 commands, each with its answer and
  its number `n`. The link numbers every command it answers, from 1,
  since it was turned on. `answered` is the number of the last one. Note
  `answered` before sending a batch of N lines. The batch's answers are
  the ones numbered from that value plus 1 to that value plus N.
- `script_errors` names each of the project's scripts that did not compile
  at the last save or compile, with the reason and the line.
- `last_try` is the last script tried or debugged in the editor, when
  there is one: the script's name, whether it ran without a fault, the
  first 200 lines of what the run printed, and how many debug stops it
  recorded.
- `trying` names the script being tried while a try runs, and is null
  otherwise. A try takes a few seconds, most of them to load the level.
- `recovery_found` is true while the editor offers work that an editor
  that did not close left. `recover` takes it and `recover discard`
  removes it. Leave that choice to the person.
- `lights_own` is true when the level's lights and lamps placed by hand
  are the project's, and false while they are the ones kjk's light
  data holds. `kinds_own` names each kind of fitting the project
  changed, and `levels_own` is true when the level's room levels are the
  project's. A save keeps all of these in the project. `publish`
  writes them into kjk's own light data for every player. The link does
  not run `publish`: it answers with a refusal. The person publishes in
  the editor's window.
- `markers_hidden` names the kinds of object whose markers the person has
  hidden. They are still in the level and in `objects.json`.
- `auditing` is true while a containment audit runs. `audit` holds the
  lines of the last audit's result.
- `baking` holds a running bake's label and what it is doing now, and is
  null otherwise. `bake_shown` is the folder of the bake the viewport shows,
  `bake_kept` is the folder of the bake the project keeps for play
  (`bake keep` keeps the bake shown, `bake drop` takes it out),
  `bake_stale` is true when the kept bake was made before the level's
  lights were changed (`bake renew` bakes again and keeps the new bake),
  `timings` says how long the editor's work takes in milliseconds: a
  frame (`frame_ms`, smoothed over about a second), the longest frame of
  the last 120 (`frame_worst_ms`), the last building of the scene
  (`redraw_ms`) and the last save (`save_ms`),
  and `light_view` is how the viewport lights the rooms (`Off`, `Live`,
  `LampsOnly` or `Baked`).

The game's space has Z up. Positions are in meters. A facing is in degrees
from +X, turning left.

## Changing the level

Write commands to `inbox.txt` in the link's folder, one a line. The editor
takes the file within a quarter of a second, deletes it, and runs the lines
in order. Lines written while it runs wait for its next turn. Each command
gets an answer in `answers` in `live.json`. The answer is `ok`, or the
reason the command failed. A command that makes something may say what it
made after `ok`: a conversation's `say` answers `ok: line 3`, the number
of the line it added. The person sees each answer among the editor's
messages too. A `ui` command is answered the same way: `ok` when the
window took it, and the reason when its words are none of the window's.

A line is one of these.

- One of the editor's own commands, listed below, with or without its
  `edit` in front. For example `select MetalBox`, `nudge 0 0.5 0`,
  `turn 90` or `script OnUsed kje_open_door`.
- `camera X Y Z YAW PITCH` moves the viewport to that place, looking that way.
- `list` writes `objects.json` into the link's folder. The file lists
  every object, prop, collision box, lamp and light placed by hand of the
  level, and a new map's rooms and entry. Each has its target, its name,
  its position, its facing and the command that selects it. The answer
  says how many things the file lists. Send `list` again after the level
  changed, because the editor does not keep the file up to date.
- `shot` writes `view.png` into the link's folder: a picture of the
  editor's window as the person sees it, with its panels and markers. The
  editor deletes the old picture first and writes the new one after the
  next frame is drawn, so wait until the file is there again, then read
  it. Send `camera` or `frame` in an earlier batch, so the viewport has
  moved before the picture is taken.
- `ground X Y` answers how high the level's surfaces are at that place,
  in meters, from the top down. Under a roof the first number is the
  roof and the next is the floor under it. The answer is `ok: 8.76` for
  one floor, or `ok: 14.20 8.76` for a roof over a floor. Use it to find
  the Z of a place before `add`, `move` or `box`.
- `floor X Y` answers how high the walkable floor is at that place, from
  the top down, without the furniture, walls and roofs that `ground`
  also finds. It answers `ok: 8.76` where one floor is. Prefer it to
  `ground` for the Z of a thing that stands on the floor. `drop` puts
  what is selected on that floor without a Z at all.
- `frame` moves the viewport to look at the selection. Its answer is `nothing
  is selected` when there is none.

A `ui` command changes the window on the editor's next frame, so its answer
is `ok` as soon as it is handed over. If the window does not know the
words, it says so among `messages`.

- `catalog` writes `catalog.json`: every name a command can add or set.
  It lists the game's placeable, creature, door, waypoint, trigger,
  sound, store and encounter templates, its items, scripts and modules,
  the rooms a new map can place, Jedi Academy's models for props, and
  the lamps found so far. Each template and each item is an object with
  `name`, which a command takes, and `shown`, the name the game shows
  for it. A creature also has `creature_level`, the sum of its class
  levels. A template with `from` is another installed mod's: `override`
  when the game reads it from its override folder, `mod` when it reads
  it from the level's mod file. A project that uses it needs that mod
  (`docs/LEVEL-EDIT.md`, "A project built on another mod"). A template
  with `level` is in that level's files only. Adding
  it copies it into the project (`docs/LEVEL-EDIT.md`, "Templates of the
  game's other levels"). The first `catalog` of a session looks through
  every level of the game and takes a few seconds.
- `floormap [METRES]` writes `floor.json`: the walkable floor as places a
  thing can stand on, `METRES` apart (2 when it is left out, from 0.25 to
  20). Each place is `[X, Y, Z]`. The file also has the floor's least and
  most corner, and for a new map each room with the corners of its
  walkmesh's box, and the level's doorways: where its layout hangs a
  door, and the way that door faces. A door added within 1.5 meters of a
  doorway stands in it. One `floormap` replaces the many `floor X Y` questions
  that finding a level's floor took. Send it a few seconds after adding
  rooms, once they are solid.
- `details NAME` writes `details.json`: the details of one thing, without
  selecting it. `NAME` is what `select` takes: a tag, or a kind and a
  number such as `door 0` or `room 2`.
- `conversation NAME show` writes `conversation.json`: the project's
  conversation as its lines and replies, each with its number, its text,
  its script, its journal entry and where it leads.
- `shot view` writes `view.png` as `shot` does, but of the viewport alone. The
  panels are left out for a few frames, so nothing covers the viewport's
  edges.
- `properties` writes `properties.json`: every kind of item property the
  game has. Each has its `row`, its `name`, the tables its subtype, its
  value and its parameter are rows of, and the `add_command` that adds
  it. `tables` lists each of those tables' rows by number and name.
- `level` writes `level.json`: what a dump says of the editor. It holds
  every object with its template, tag, position and facing, the props
  and boxes, the lights, lamps and sun, the navigation mesh's facts and
  links, the project's scripts and conversations, the scripts that did
  not compile, and the project's problems.
- `begin` and `end` make the edits between them one undo step, so one
  undo by the person takes the whole change back. A batch left open ends
  with its file. A batch stops at the first edit that is refused. The
  commands after it are answered `skipped` and do not run, because they
  were written for a level in which that edit was made: a `tag` after an
  `add` that failed would tag whatever was selected before. `end` then
  says where the batch stopped. Read the answers, fix the refused line,
  and send the rest again.

The commands act on the selection, so a change usually starts with a
`select` line. A word is ended by a space. Put a value that has a space
in it between double quotes, as in `tag "Metal Box"`. An object is always
selected by the command `objects.json` gives for it.

Write the whole batch into the file at once, and read `answers` after it
was taken. Outside `begin` and `end`, the lines after a line that failed
still ran. Between `begin` and `end` they did not, as said above.

A command that lists something gives the listing in its answer, after
`ok:`. `quest show`, `item properties`, `mod version` and `export` do.
The same text is among `messages`, which keeps only the last few lines.

## Building a level from an empty map

A new map starts with no rooms and no objects. This is the order that
works, with what the commands do not say by themselves.

**Rooms.** `catalog.json` lists every room by its model and the area it
is from. Rooms of one area fit together where that area joins them, so
take rooms of the same area and add each with `add room MODEL home`. Wait
a few seconds, then send `floormap`. Two rooms are joined when
`floor.json` lists a doorway between them and the floor's places run
from one into the other. A doorway at the map's edge that leads to no
room needs nothing: the floor ends there, and the player cannot walk off
it.

**The start.** `entry X Y Z` puts the place the player starts at. Use a
place from `floor.json`.

**Names.** A template's name, an item's name and a conversation's name
have 1 to 16 lowercase letters, digits and `_`. A tag has up to 32
characters. Start your own names with a short mark of your own, such as
`kje_`, so they are not names of the game's.

**A container.** A placeable is a container once it can be used and
holds items: `flag useable on` and `flag inventory on` on the selected
placeable. Some templates are that already and some are not, so send
`details` after adding one and read `useable` and `holds_items`. A
template that holds items brings them along: take out what you do not
want with `item remove N`.

**An item of the project.** `item new NAME BASE` makes an item as a copy
of the game's item `BASE`. Any item serves as a key or a quest item,
because scripts and blocks know it by its tag alone. `item add NAME` puts
it into the selected container or creature, as it puts any item of the
game. `item give NAME` does the same, and first makes a selected
placeable a container if it is not one. `item find TEXT` answers the ten
items whose name as the game shows it, or whose file name, holds `TEXT`,
such as `item find energy shield`. Use it to find the `BASE` of a new
item.

**Text in a command.** A name or a text that ends its command runs to
the end of the line, spaces and all, with or without double quotes:
`item name`, `item text`, `quest new`, `quest entry` and `quest end` take
their text this way. Double quotes are needed only where several texts
stand in one command, as in a conversation's `replies`.

**Events and blocks.** An object runs a script on each of its events.
`details NAME` lists an object's events under `behaviour.events`, set or
not. A placeable has `OnUsed`, `OnInvDisturbed` (an item was put in or
taken out) and `OnDeath`. A door has `OnOpen`, `OnFailToOpen` (it was
tried while locked) and `OnClick`. A creature has `ScriptDeath`,
`ScriptSpawn` and `ScriptHeartbeat`. A trigger has `ScriptOnEnter`.
`blocks EVENT add KIND VALUE ...` gives an event a logic block, so most
behavior needs no script. `catalog.json` lists every kind of block
under `blocks`, with the values it takes in order. A refused kind is
answered with the list of kinds.

**A door a key opens.** kjk does not read a door's key from the door.
Make the door locked, and open it by blocks for whoever carries the key:

    select kje_door
    number Locked 1
    number KeyRequired 1
    blocks OnFailToOpen add if_has_item kje_key
    blocks OnFailToOpen add unlock kje_door
    blocks OnFailToOpen add open_door kje_door

`if_has_item` takes the item's tag, which is the item's name unless
`item tag` changed it. The player uses the door once, and it opens.
`Lockable` says whether the door can be locked again by hand, and may
stay 0. A door added at a doorway's place from `floor.json` stands in it
already, so `snap door` is not needed after it. A doorway's facing is the
way the door's panel is hung, as the game's doors are, not the way
one walks through it.

**A quest.** `quest new`, `quest entry` and `quest end` make the quest
and its entries. An entry is added in play by the block
`journal QUEST NUMBER` on some event, or by a conversation's line (`quest
line N QUEST NUMBER`). To start a quest when an item is taken from a
container, put on the container's `OnInvDisturbed`: `if_has_item ITEM`,
`once`, `journal QUEST NUMBER`. To close it when a creature dies, put
`journal QUEST NUMBER` on the creature's `ScriptDeath`. An entry's
number is a whole number. A quest moves on only to a higher
number, so number the entries in the order they happen, such as 10, 20
and 30. `level.json` lists the project's quests with their entries
under `project_quests`, and its items under `project_items`.

Blocks on an event take the place of the script that event ran. An event
that ran one of the game's scripts loses it. `details` shows what each
event runs before you change it.

**A hostile creature.** A creature fights the player when its faction is
hostile: `number FactionID 1`. `details` shows the creature's numbers
under `behaviour.numbers`.

**Checking without a window.** `script try SCRIPT TAG` and
`conversation try NAME TAG PICKS` answer `ok` at once and run for a few
seconds. Wait until `trying` in `live.json` is null again, then read
`last_try`. An event's blocks are a script the editor names itself, such
as `kjb_339`: `details` gives the name under `behaviour.scripts`, and
`script try` takes it. A trial's player carries nothing, so a block that
begins with `if_has_item` shows only what happens without the item.

## The picker and the model viewer

The picker (the editor started with no level) and the model viewer
(`kjk-sdk --models GAME MODEL`) have the link too. It is on when
the program starts with `KJK_EDITOR_LINK` set, or when the person ticks
**Agent link** in the window. Each uses the same folder, `inbox.txt` and
`answers` as the level editor. When one of them starts another (the
picker opens a level or a model, or the viewer goes back to the picker),
the link stays on with the same folder. Only one of them runs at a time.

`live.json` says which window it is in `window`: `picker` or
`model_viewer`. The level editor's `live.json` has no `window`. Wait until
`window` names the window you expect before sending its commands. Both
windows take `shot`, which writes `view.png` as the level editor's does,
and a run without a window answers that it has nothing to picture.

**The picker** writes these fields:

- `showing` is `levels` or `models`, the list the picker shows.
- `tab` is the game whose list is shown: `k1`, `tsl` or `ja`.
- `kind` is the kind of model shown (`weapons`, `heads`, `bodies`,
  `placeables`, `doors`, `rooms` or `other`), or null for every kind.
  `search` is the text in the search box.
- `model` is the model selected, with its `game`, `name`, `kind`, the
  `level` whose files alone hold it (null for most models) and
  `from_mod`. `level` is the level selected in the Levels list.
- `models` gives, for each game, how many models are read (`count`) and
  whether all of them are (`done`). The KOTOR games' models take about 20
  seconds to read after the picker opens.
- `projects` lists the projects, and `message` is the picker's last
  message.

The picker takes `models` and `levels` (the list to show), `tab GAME`,
`kind KIND` or `kind all`, `search TEXT`, `model NAME` (selects a model of
the tab's game), `view` (opens the selected model in the viewer), and the
level commands `open GAME MODULE [PROJECT]` and `new GAME BASE NAME`.
`import PATH` opens the FBX file at `PATH` in the viewer, and
`model-project NAME` opens a model project. `model_projects` in
`live.json` lists the model projects, each with its `name`, `folder` and
`source`. It
also takes `list [GAME]`, which writes `models.json`: every model of that
game, or of the tab's game, with its `name`, `kind`, `level` and
`from_mod`, its `label` (who wears it, from `appearance.2da`, for a body or a head), and `done` saying whether the list is whole. Send `list` again
once `done` is true in `live.json`. `close` closes the picker.

**The model viewer** writes `models`: the model opened first, then the
model it is compared with, if any. Each has its `game`, `name` and
`level`, where it stands (`at`, in meters), its `size` and its box (`min`
and `max`, in meters, Z up), its `triangles`, `vertices` and `meshes`,
its `textures`, and the textures the game's files lack (`missing`). A
model from a file has `fbx` as its `game` and its path as its `name`, and
`file` holds what the file says about itself: the program that made it
(`creator`), its unit in meters (`unit_meters`), its up axis (`up`), and
each material with every map it names and the texture it draws
(`drawn`). `file` is null for a game's model. `adjust` is how a model
from a file is fitted: its `scale`, its `turn` as a quaternion (x, y, z,
w), and the point of the file's model, in meters, that is its `origin`.
The sizes and boxes are of the model as adjusted. `hooks` lists a model
from a file's hooks, each with its `name` and its `point` as the model is
shown.
Each model in `models` gives the body it hangs on (`hung_on`), or null.
`layout` is `side` or `overlay`. `grips` lists each compared game
model's origin, with its `name` (`grip of` and the model's name for a
KOTOR weapon, `origin of` for any other) and where it is shown (`at`, in
meters). It is empty while a character holds the model. `hold` is null, or says how a character
holds the first model: its `stance` (`ready`, `aimed`, `firing`, `walking` or `running`), its
`grip` (`rifle` or `pistol`), the `body` model, and where the right hand
is (`hand`, in meters). While the first model is a body, `body` is
`shown`, `gun` names the K1 gun each body holds, and `posed` is how many
bodies are posed. `bones` says whether the bones are drawn (`shown`), and
lists each body shown (`models`): its `model` name, whether it is the
first model (`first`), and its `joints`. Each joint has its `name`, its
place (`at`, in meters, as it is shown now) and the joint it hangs from
(`parent`). The first model's joints stand where their fits put them,
and every body's joints stand where a clip puts them while it plays.
`clip` gives the chosen clip's `name`, whether it is `playing`, where it
is (`at`, seconds) and its `length`, and lists the first body's `clips`,
each with its `name` and `length`.
`bones` also names the picked joint (`joint`), and lists the project's
fits (`fits`), each with its `joint`, its `turn` (a quaternion, x y z w),
its `offset` (meters) and its `scale`. `rig` says whether a rig is
running (`running`), and the
Rig tab's `game` and `body`. `shown` is the box of everything shown.
`orbit` is the camera: the point it turns around (`target`), its angle
around that point from the X axis (`yaw`) and its height angle (`pitch`),
both in degrees, and its distance in meters. `catalog` counts the models
of each game that the Compare field can suggest. `message` is the
viewer's last message.

The viewer takes `compare GAME MODEL [LEVEL]` (adds a model to those
shown, up to 8 models in all; `compare fbx PATH` for a file),
`uncompare NAME` (removes the last compared model of that name, or the
model of that number in the list, the first as 1),
`hang MODEL on BODY` (hangs a model at a body's `headhook`, as the game
hangs a head; each named by its number in the list or by its name, the
last of that name), `unhang MODEL` (stands it on its own again),
`uncompare` (removes every model but the first), `layout side` or `layout
overlay`, `frame` (the camera frames everything shown), `orbit YAW PITCH
[DISTANCE]`, `target X Y Z` (the camera turns around that point, in
meters, without moving its angles or distance), `picker` (closes the
viewer and opens the picker) and `close` (closes the viewer). The point
the camera turns around is drawn in the middle of the part of the window
the panel leaves free, not in the middle of the window. In a window of
1920 by 1080 pixels with the panel at its default width, that middle is
about pixel (728, 540) of `view.png`. A `pick` there picks the point the
camera turns around. A model that fails to load answers why and leaves
what is shown as it was. A change of models or of layout frames the
camera again, so send `orbit` after it.

A model from a file is fitted with `scale FACTOR`, `scale match` (its
longest side as long as the other model's), `scale length METERS` (its
longest side that long), `turn x|y|z DEGREES` (around the origin, any
angle), `origin center`, `origin bottom` (the middle of its box's
bottom), `origin X Y Z` (the point now shown there becomes the origin),
`origin move x|y|z METERS` (the origin moves that far along that axis,
and the model the other way), `undo` (takes back the last change of the
scale, turn or origin) and `reset`. The gizmo is for the person's mouse.
`gizmo off|move|rotate|scale` and `gizmo snap on|off` set what it shows,
and `gizmo` in `live.json` gives its `tool` and `snap`. `undo` there
counts the changes that can be taken back. To move, turn or scale the
model, use the commands above. `pick origin ACROSS DOWN` sets the origin at the model's
point under that pixel of `view.png` (across from the left, down from the
top), and `pick hook NAME ACROSS DOWN` sets a hook there. The point is
the middle of the part under the pixel, as seen from the camera. Take a
`shot` first and choose the pixel from it. The answer gives the point, or
says that the pixel missed the model. `pick origin` and `pick hook NAME`
without a pixel wait for the person's click, `pick off` stops waiting,
and `picking` in `live.json` says what the next click sets. A pick works
while a character holds the model too: with the camera framed on his
hand, the middle of the free part of the window picks the point he
holds. A move of the origin alone
that moves the model 10 cm or less keeps the camera's angles and
distance. `hook NAME muzzle` sets a hook at the far end of the
model's longest side, `hook NAME X Y Z` at a point as the model is
shown, and `unhook NAME` removes one. For a gun, send `hook bullethook
muzzle` after its grip is the origin. A model project is exported with
`export name MODEL TEXTURE`, `export size full|PIXELS`, `export shine
on|off`, `export supermodel NAME|source` (a body's supermodel, or the one
its source names) and `export also NAME...` (more names the model is exported
under) set the export. A body's own clips, read from its FBX file, are
written into the exported model, where the game plays each one instead of
the supermodel's clip of the same name. A clip that moves the body as the
supermodel's clip of its name does is left out, and the export's message
says how many clips it wrote and how many it left out. A clip of a new
name, such as `wave`, gets a row labelled `kjk_wave` in `animations.2da`
and in `dialoganimations.2da`, written with the model, and the message
gives the numbers a script and a conversation line play it by. In a level
project, `edit blocks EVENT add play_animation TAG NUMBER SECONDS` makes
the creature tagged TAG play animation NUMBER on the event (`ScriptHeartbeat`
on a creature), and `edit conversation NAME animation line N TAG NUMBER`
gives a line's participant its animation (`docs/LEVEL-EDIT.md`, "Clips in
the game"). `export also variants` fills in the games' models
of the same name with other digits at its end, and says which. It needs
the games' model lists, which take about 20 seconds to read after the
viewer opens. `export also none` clears the names. `export suggest
model|texture|supermodel|also` shows the names suggested under that
field, as typing in it does, for a `shot`. `textures` in `live.json`
gives how many textures of each game the suggestions know. Then `export mod
[FOLDER]` or `export level PROJECT` starts the export on a thread of its
own (`docs/LEVEL-EDIT.md`, "Exporting a model"). `exporting` in
`live.json` is true until it ends. Then `message` says how many files it
wrote, and where, or why it failed. A model's `export` in `live.json`
gives the project's export settings, with `also`.

`export fbx clips on` makes `export fbx` and `blender open` write a KOTOR
body's clips into the FBX file as animations, one for each clip, and
`export fbx clips off` leaves them out. Reading a body from FBX reads its
animations back as clips, named as the animations are (without a
`Armature|` in front). They head the `clip` entry's `clips` in
`live.json`, and `clip NAME` plays one. An agent makes a clip in
Blender through Blender's own MCP server, as "A clip made by an agent in
Blender" says below.
**A clip made by an agent in Blender.** kjk has no Blender add-on, as
kjk is MIT and Blender's add-ons are GPL. An agent drives Blender through
Blender's own MCP server, and kjk through the agent link. Blender's MCP
server needs one of two things. Its tools such as `execute_blender_code`
talk to a Blender that runs with the MCP add-on started (port 9876). Its
tools that end in `_for_cli`, such as `execute_blender_code_for_cli`, start
a Blender of their own with no window, and need `BLENDER_PATH` set to
Blender's program in the server's settings. Each `_for_cli` call is a new
Blender, so the steps go in one call, or the agent saves the `.blend` file
at the end of each call and opens it in the next.

1. In kjk, write the body as FBX: `export fbx clips off` and `export fbx
   FOLDER` for a body of the games, or `export fbx` for a model project.
   `export fbx clips on` writes the body's clips too, for an agent that
   changes one of them. kjk's FBX asks for 30 frames a second, as KOTOR
   keys its clips, and names the body's game and animation scale.
2. In Blender, run the steps below. They import the body, stand every bone
   at rest, make an action named as the clip, key it, and export every
   action baked. A bone the action does not key is written as it stands
   when the file is exported, so the steps stand every bone at rest with
   no action first. The keys here raise the right arm out to the side
   and bend the forearm up, turned about the world's Y axis.
3. In kjk, open Blender's file (`--models fbx FILE`, or `import FILE` in the picker),
   play the clip (`clip NAME`), and keep it as a model project (`project
   create NAME`), or take it into one with `blender import`. Then export
   it (`export name MODEL TEXTURE`, `export level PROJECT`). The export
   writes the clip into the model, and gives a new clip's name its rows
   (`docs/LEVEL-EDIT.md`, "Clips in the game"). A clip of a name the game
   has, such as `salute` or `bow`, needs no row: everything that plays it
   plays the body's own.

```python
import bpy
from mathutils import Matrix

SOURCE = r"C:/path/to/n_sithsoldier.fbx"   # kjk's FBX of the body
OUT = r"C:/path/to/out/n_sithsoldier.fbx"  # what kjk reads back
CLIP = "salute"

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.wm.fbx_import(filepath=SOURCE)
scene = bpy.context.scene
armature = next(o for o in scene.objects if o.type == 'ARMATURE')

# Every bone at rest, with no action.
armature.animation_data_create()
armature.animation_data.action = None
for bone in armature.pose.bones:
    bone.matrix_basis = Matrix()
    bone.rotation_mode = 'QUATERNION'

# A new action named as the clip.
action = bpy.data.actions.new(CLIP)
armature.animation_data.action = action
if hasattr(action, 'slots'):
    armature.animation_data.action_slot = action.slots.new('OBJECT', armature.name)

# Turns about the world's axes, made into each bone's own.
to_world = armature.matrix_world.to_3x3().normalized()
def world_turn(angle, axis):
    return to_world.inverted() @ Matrix.Rotation(angle, 3, axis) @ to_world
def basis(bone, turn, parent_turn=None):
    rest = bone.bone.matrix_local.to_3x3()
    if parent_turn is None:
        return (rest.inverted() @ turn @ rest).to_quaternion()
    return (rest.inverted() @ parent_turn.inverted() @ turn @ parent_turn @ rest).to_quaternion()

# Keys at 30 frames a second from frame 1: (seconds, arm lift, forearm bend).
bicep = armature.pose.bones['rbicep_g']
forearm = armature.pose.bones['rforearm_g']
for seconds, lift, bend in [(0.0, 0.0, 0.0), (0.4, -1.3, -1.6), (1.2, -1.3, -1.6), (1.6, 0.0, 0.0)]:
    frame = 1 + seconds * scene.render.fps
    lift_turn = world_turn(lift, 'Y')
    bicep.rotation_quaternion = basis(bicep, lift_turn)
    forearm.rotation_quaternion = basis(forearm, world_turn(bend, 'Y'), lift_turn)
    bicep.keyframe_insert('rotation_quaternion', frame=frame)
    forearm.keyframe_insert('rotation_quaternion', frame=frame)

# Back at rest with no action, then every action exported, baked.
armature.animation_data.action = None
for bone in armature.pose.bones:
    bone.matrix_basis = Matrix()
scene.frame_set(1)
bpy.ops.export_scene.fbx(filepath=OUT, use_custom_props=True, bake_anim=True,
                         bake_anim_use_all_actions=True, bake_anim_use_nla_strips=False)
result = {"actions": sorted(a.name for a in bpy.data.actions)}
```

A negative turn about Y lifts the right arm, and a positive one the left.
KOTOR's bones are named as the game's bodies name them: `rbicep_g`,
`rforearm_g` and `rhand_g` for the right arm, `lbicep_g` and the others for
the left, `head_g`, `neck_g`, `pelvis_g`, `lthigh_g` and so on. The clip's
name has 1 to 31 letters, digits or signs, without accents.

`export fbx [FOLDER]` writes the first model as FBX with its textures as
PNG files, into FOLDER or the default folder (`docs/LEVEL-EDIT.md`,
"Exporting to FBX"). It works for a game's model of KOTOR 1, KOTOR 2 or
Jedi Academy (a GLM in its base pose, or an MD3) and for a model project, and runs in the background as `export mod`
does: wait until `exporting` is false, then read `message`. Hooks and
KOTOR's mesh settings travel as custom properties (`kjk_role`,
`kjk_self_illum`, `kjk_transparency_hint`, `kjk_shadow`, `kjk_alpha`).
An FBX file opened with `--models fbx PATH` or `import PATH` has the
hooks it marks in `hooks` at once.

`blender open [FOLDER]` writes the FBX as `export fbx` does, then starts
Blender with it (`docs/LEVEL-EDIT.md`, "Working on a model in Blender").
That opens a window on the person's screen, so send it only when the
person wants Blender open. `blender` in `live.json` gives Blender's
`program` (null when none is found), the file it `watching`, whether
Blender has `changed` it, and the command line it was `started` with.
When `changed` is true, `blender import` takes the file in and answers
with the size and triangles before and after, and `blender ignore` leaves
it. `blender path PATH` sets Blender's program and keeps it. `blender
check` takes a model project's model through Blender with no window and
back, and compares it with itself. It runs in the background: when
`exporting` is false, `message` says whether the model came back
unchanged, with the triangles matched and the largest differences. `project create NAME` keeps the model from a file as a model
project (`docs/LEVEL-EDIT.md`, "Model projects"). Later changes
(adjustment, hooks, joint fits, export settings) are held until `save`,
and `unsaved` in `live.json` says whether some are. `save NAME` with
another name keeps the model as a new project of that name, and the
viewer then shows it. `open project NAME` shows a project in the place of
every model shown, and is refused while there are unsaved changes. A
`rig` and taking Blender's file write the project themselves. `close`
and `picker` from the agent link do not ask, and unsaved changes are
lost. A model's `project` in `live.json`
gives the project's `name` and `folder`, or is null. `compare project
NAME` and `--models project NAME` show a project. Each frames the camera
again, as a change of models does.

`hold ready`, `hold aimed`, `hold firing` and `hold walking` put the
first model in Carth's right hand, posed as the game poses a character
holding a gun: standing ready, aiming, at a shot's kick, or walking or
running with the gun ready (`hold walking`, `hold running`). Add `rifle` or `pistol` for
the grip. Without it, a model at least 0.45 m long is held as a rifle.
`hold off` shows the model alone again. While he holds it, the camera
turns around his right hand, and the hooks' markers are drawn where the
hooks are in his hand. Check a gun's grip this way after setting its
origin. From the side (`orbit 0 0`), the hand should close round the
handle with the gun's body above it. The first `hold` reads Jedi
Academy's skeleton and takes a few seconds.

When the first model is a body (it has bones, a mesh bound to them and
an `rhand` node), `hold` poses the body itself instead of Carth. Each
body shown, the first and a compared one, is posed the same way and holds
K1's blaster rifle (`w_blstrrfl_001`) or blaster pistol
(`w_blstrpstl_001`). Compare a body rigged in Blender with the KOTOR body
it was rigged on this way. A stretched or folded part shows a wrong
weight. While a body is posed, `pick` is refused and `hooks` is empty.
A posed body moves as play moves it, in a loop: a whole stride for
walking and running, the raise for `aimed`, a shot and its kick for
`firing`, 2 seconds of standing for `ready`. `clip pause`, `clip play`
and `clip at SECONDS` stop, start and stand that motion too, and the
`clip` entry of `live.json` gives its time and `length`.

`active MODEL` makes a model the active one, by its number in the list
(1 for the first) or by its name. The active model moves to the front of
the list, so it is model 1 from then on, and the others keep their order
after it. The panel's tabs, the gizmo, `mesh`, `rig`, `save` and the
adjustment commands all work on the active model. The adjustment
commands need it to be a model from a file. `active` is refused while the
active model has changes not saved. `tab model`, `tab transform`, `tab
mesh`, `tab rig` and `tab export` show that tab of the panel, for a
`shot`.

`bones on` draws the bones of each body shown, and `bones off` hides
them. The first model's bones are yellow, a compared model's cyan, and
they follow the pose.

`wireframe on` draws the first model's triangles as lines over it, and
`wireframe off` hides them. The wireframe is drawn only while the model
stands at rest, with no pose and no clip.

The `mesh` commands edit the first model's mesh. The first model must be
one from a file or a model project. `mesh edit on` turns editing on. It
lets go of a pose and a clip, and turns the wireframe on. `mesh edit off`
turns editing off and lets go of the selection. Every other `mesh`
command, except `mesh soft`, is refused while editing is off. While editing is
on, `hold` and `clip` are refused, except `hold off`, `clip off` and
`clip pause`. `rig` and taking Blender's file are refused while the mesh
has edits not saved. The
commands are named `mesh`, not `edit`, because the kjk console puts
`edit` in front of every command it sends to the editor.

- `mesh select all` selects every vertex, `mesh select none` selects
  none, and `mesh select invert` selects every vertex that was not
  selected instead of those that were.
- `mesh select linked` grows the selection by one step. It adds every
  vertex that shares a triangle's edge with a selected vertex. Vertices
  at the same place count as one, so a seam in the texture does not stop
  it. Each call grows the selection one step more.
- `mesh select at X Y` adds what a click at that place in the window
  picks, in the window's logical pixels. On a triangle, that is the
  triangle nearest the camera. A place near one of its corners picks that
  vertex alone, and any other place in it picks its three corners. Off
  every triangle, it picks the vertex within 8 pixels, if there is one.
- `mesh select near X Y Z RADIUS` adds every vertex within `RADIUS`
  meters of the point (`X`, `Y`, `Z`), in the scene's meters with Z up.
- `mesh select box X0 Y0 X1 Y1` adds every vertex whose place in the
  window is inside that box, in the window's logical pixels, through the
  model as the camera sees it.
- `mesh move X Y Z` moves the selection by that many meters.
  `mesh turn x|y|z DEGREES` turns it about its middle around that axis.
  `mesh scale FACTOR` scales it about its middle, from 0.01 to 100.
- `mesh soft RADIUS` sets the soft selection, from 0 to 1 meter. A
  vertex that is not selected but lies within that distance of a
  selected one moves part of the way with each move, turn or scale: all
  of the way next to the selection, and none at the radius. 0 turns the
  soft selection off.
- `mesh delete` deletes every triangle whose three corners are all
  selected, and lets go of the selection.

Each `mesh select` answers with how many vertices are selected. `undo`
takes back a move, turn, scale or delete. The `mesh` entry of
`live.json` gives `wireframe`, `editing`, `selected` (the number of
vertices selected), `soft` (the soft selection's radius), `middle` (the
selection's middle in the scene, or null) and `edited` (whether the mesh
has edits not saved). An edit counts as a change not saved. `save` then
writes the edited model as the project's new source. The old source is
kept in the project's history, and the project's adjustment, hooks and
joint fits stay as they are. A rigged model keeps its skeleton and its
weights. A model from a file is made a model project first, as `save
NAME` does for any change. A model with every triangle deleted is not
saved.

`clip NAME` plays the KOTOR clip of that name in a loop, on every body
shown that has it (its own clips and its supermodels'). It lets go of a
pose, and `hold` stops the clip. `clip pause` and `clip play` stop and
start it where it is, `clip next` stops it and shows its next frame (a
thirtieth of a second on for a clip, 32 milliseconds for a posed body's
motion), `clip at SECONDS` stands it at that time, and `clip off` stops
it. The bones follow the clip.

`rig [k1|tsl] BODY [with HEAD keep|new] [own]` binds the first model, a
model project's, to the skeleton of the KOTOR body `BODY`, such as `rig
k1 n_sithsoldier`. For a body with a separate head model, name the head
it is worn with: `rig k1 p_carthbb with p_carthh keep` cuts the model at
the game's head's neck line and leaves the model's head out, and `... new`
also keeps the model's head as the model project `NAME-head`, rigged on
the game's head. The
game defaults to KOTOR 1. Turn the model to face +Y first (`turn z 180`
for a model that faces −Y). The rig scales the model to the body's
height, fits the upper arm bones to its arms, weights it, keeps metal
forearm plates and a metal helmet rigid, and carries it back onto the
body's own skeleton, whose joints stay where they are. The weights are
Blender's automatic weights where Blender is found, else kjk's own, which
are rougher. `own` asks for kjk's own weights. The rig runs in the
background, as an export does. Wait until `exporting` is false in
`live.json`. The rigged model then becomes the project's source, the old
one is kept in `source/history/`, and `message` says what the rig did.
Check the result with `hold aimed` beside the KOTOR body (`compare k1
n_sithsoldier`).

Before a rig, a joint of the first model's skeleton can be fitted by hand
to where the model's own joint is. `joint NAME` picks the joint, and the
gizmo then moves it instead of the model. `joint off` lets go of it.
`joint NAME move X Y Z` moves it (meters), `joint NAME turn x|y|z
DEGREES` turns it, and `joint NAME scale FACTOR` scales it (0.1 to 10),
each about where it stands, with every joint under it carried along.
`joint NAME reset` takes the joint's fit away, and `joint reset` takes
every fit away. `undo` takes the last change back. The fits are kept in
the project's `model.toml` once it is saved. The next `rig` binds the model to
the fitted joints, carries it back onto the KOTOR skeleton, says how many
joints were fitted by hand, and clears the fits. `rig keep on` makes the
rigs of the first model's project keep the fitted joints where they are
fitted instead, so the body keeps the model's proportions, and `rig keep
off` turns that off. Only the joints' places are kept, and their turns stay
the KOTOR body's.  A rig `with HEAD` keeps them too, on the body and on the
head. `rig neck off` makes a rig with the game's head kept only cut the
body at the neck, with no bend of the collar and no band, and `rig neck
on` turns the fit on again. `fit_neck` in a model's `project` entry of
`live.json` gives it. `rig back` goes back to the source before the last
rig, Blender import or saved mesh edits, with the settings it had then.
It is refused while the project has changes not saved or a rig runs. The setting is kept in `model.toml` as `keep_joints`, and
`keep_joints` in a model's `project` entry of `live.json` gives it. Only a model project's
joints can be fitted, and not while a body is posed.

A command that would leave no model from a file to fit, a scale of 0 or
less or past 1000, and an axis that is not x, y or z are refused. For a
weapon, the origin is the grip, as the games hold their weapons by it.
To fit a rifle that lies along X to K1's rifle, which lies along Y with
its grip at the origin, send `turn z -90`, then `scale match`, then read
both models' `min` and move the origin so that the boxes meet.

For example, to compare K1's blaster rifle with Jedi Academy's E-11,
start the viewer with `KJK_EDITOR_LINK=1 kjk-sdk --models k1
w_blstrrfl_001`, and send:

```
compare ja models/weapons2/blaster_r/blaster_w.glm
layout side
orbit 0 10
```

Then read `models` in `live.json`. The first model's `size` is K1's
rifle, and the second's is Jedi Academy's E-11.

## What to be careful with

- The editor saves only on `save`, or when the person saves. Leave saving
  to the person unless they asked for it.
- Every change can be undone in the editor, as the person's own can. The
  `undo` command takes back the last change, whoever made it.
- While the editor is open, change the level through the inbox, not by
  editing the project's files. The editor writes its own state over the
  files on its next save.
- `ui quit` closes the editor, and `ui link off` ends the link. Do not
  send either unless the person asks.
- `export` saves, then writes the project as a mod of the game to a
  folder. It replaces the export made there before. Send it when the
  person asks for the mod.
- A command sent through the link reads and writes files only in two
  places: kjk's own folder, which holds this link's folder, the projects
  and the exports, and the project's folder. `copy to FILE`,
  `paste from FILE`, `script text NAME FILE`, `export FOLDER` and
  `light view baked FOLDER` answer with a refusal for a path anywhere
  else. A way out through `..` or a link is refused too. Use this link's
  folder for files of your own.
- `play`, `walk`, `audit` and `bake` save first, then start another
  program. `script try` and `script debug` save first too. A bake, an
  audit or a try still running when the editor closes is stopped with
  it. A play or walk window stays open.
- To give a script text of your own, write the text to a file in this
  link's folder, then send `script text NAME FILE`. The editor takes the file's text as
  the script's, makes the script when the project has none of that name,
  and opens it in its script window. `save` or `script compile` then
  writes and compiles it, and `script_errors` names it if it does not
  compile. Do not write into the project's folder yourself.

## Examples

Place two crates as one change the person can undo at once:

    begin
    add placeable plc_crate 53.1 61.6 8.76
    add placeable plc_crate 54.1 61.6 8.76
    end

Find a template's name before adding it, then read `catalog.json`:

    catalog

Put a footlocker on the floor at a place, then look at it and take a
picture to check it:

    ground 53.1 61.6
    add placeable footlker001 53.1 61.6 8.76
    frame

Then, in a batch of its own once those are answered:

    shot

Find what the level holds before selecting anything, then read
`objects.json`:

    list

Move the selected object half a meter along +Y, turn it to face +Y, and look
at it:

    nudge 0 0.5 0
    turn 90
    frame

Give the metal box a script that runs when it is used, then try that script
for the box in the level without a window, and read the run in `last_try`:

    select MetalBox
    script OnUsed kje_box_used
    script try kje_box_used MetalBox

Let the box give the player 50 credits the first time it is used, without
writing a script:

    select MetalBox
    blocks OnUsed add once
    blocks OnUsed add give_credits 50
    save

Lead a door of this level to another module, arriving at a waypoint there:

    select kje_door
    link end_m01aa end_wp_start
