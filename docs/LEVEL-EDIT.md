# KJK-SDK's level editor (`kjk-sdk`, `level_edit`)

KJK-SDK is kjk's software development kit. It is one program, `kjk-sdk`,
for making content that kjk plays. This guide describes its level editor.

The level editor opens an area of KOTOR or The Sith Lords and lets you change
it in a window laid out like a scene editor's. You can move, turn,
copy and delete the area's creatures, placeables, doors,
waypoints, triggers, sounds, stores and encounters, and add new ones from
the install's templates. You can also place Jedi Academy props and
boxes of invisible collision, change what an object does, write scripts
and conversations, and light the level. The changes are saved into your own
project. `kjk play --project NAME` then plays the
changed area. Nothing is ever written into a game install.

This is a prototype. It changes areas that exist, and it creates new maps
from the games' rooms ("New maps", below). It cannot create a new
room, because kjk cannot write a room's model. "Limits of the
prototype" lists what else it does not do.

## The two halves

KJK-SDK is a separate program, `kjk-sdk`, built from
`crates/level_editor`. It stands on kjk's game crate for the scene, and on
`crates/level_edit` for the project's data. kjk itself carries only what
plays a project: the `--project` option, the project's folder in the
install's files, its boxes and props in the area's collision, and its
props in the area's scene. An editor that lives elsewhere could therefore
be moved out of kjk's repository without changing how kjk plays projects.

## Starting it

```bash
cargo build --release -p launcher --bin kjk -p level_editor --bin kjk-sdk
kjk-sdk                                 # lists the projects and the levels to pick from
kjk-sdk k1 ebo_m12aa --project hawk     # the Ebon Hawk, project "hawk"
kjk-sdk k1 my_map --new-map ebo_m12aa   # a new map, lit as the Ebon Hawk
kjk --project hawk play --stage ebo_m12aa --class jedi
kjk --project my_map play --stage my_map --class jedi
kjk --project hawk collision audit k1 ebo_m12aa
```

Started with no game and module, `kjk-sdk` lists what can be
opened (`picker`). On the left are the projects created so far, the most
recently changed first, each with its game and level. On the right are
every module of KOTOR 1 and of KOTOR 2 that is installed, with the in-game
name of its entry area (its `.are` file's `Name`, else the module's own).
The buttons above the list select the game, and a search box filters the
modules by name or by module. A click on a
project opens it. A click on a module selects it, and the project's name below
starts as the module's; Open (or a double-click on the module) opens it.
The names are read on a separate thread and fill in within a few
seconds. In the bottom bar, "New map…" opens a dialog that creates a new
map (below) whose light, fog and sound start as the selected level's.
Quit, in the top bar, closes the program (also Ctrl+Q). A project is opened once in a process, before any install is read,
so the picker starts the editor again as a separate program on what was
selected, and closes.

When Jedi Academy is installed, the picker has a third game button, Jedi Academy,
with every level of the game by its name (`t1_sour`, `mp/ffa3`). A level
selected there opens in the rooms tool, to be cut into rooms ("Jedi Academy
levels", below). Its project's name starts as the level's, with `-` where
the level's name has a `/`. Any project can keep a Jedi Academy level's
rooms, a project of KOTOR 1 or KOTOR 2 too. A project that keeps such
rooms is listed on the left once for each level, as "Jedi Academy" and the
level, beside its KOTOR level if it has one. A new map cannot start from a
Jedi Academy level.

Above the game tabs, Levels and Models switch what the picker lists. The
Models tab lists every model of the game in the selected tab, with its
kind and where it is found. The kinds are weapons, heads, bodies,
placeables, doors, rooms and other. A row of filters shows one kind, each
with how many models it holds, and the search box filters by name.

- A KOTOR model's kind comes from the game's tables. A room is a model
  that any level's layout (`.lyt`) places. A head is named in
  `heads.2da`. A body or a creature is named in `appearance.2da`, in the
  columns `modela` to `modelj` and `race`. A door is named in
  `genericdoors.2da` and a placeable in `placeables.2da`. A model that no
  table names is sorted by the start of its name: `w_` is a weapon,
  `plc_` a placeable and `dor_` a door. Every other model is listed as
  other.
- A KOTOR model is found in the base game, in one level's own archives
  ("Level" and the module), or in a mod in the game's `override/` folder
  ("From a mod").
- A Jedi Academy model is a `.glm` or `.md3` file under `models/`. Its
  kind comes from its folder: `models/weapons2/` holds weapons,
  `models/players/` characters (listed as bodies) and
  `models/map_objects/` props (listed as placeables).

The KOTOR models are read on the same thread as the module names. The list
of the shared data shows first. The models that only a level holds, and
the rooms of each level's layout, follow within about 20 seconds. A model
selected in the list is named in the bar at the bottom, with its kind and
where it is found. Open (or a double-click on the model) opens it in the
model viewer, as a separate program, and the picker closes.
`edit models`, `edit levels`, `edit tab GAME`, `edit kind KIND` (or
`edit kind all`), `edit search TEXT`, `edit model NAME` (a model of the
selected tab's game) and `edit view` (Open) drive the tab in a script, and
`dump` reports each game's count of models by kind.

### The model viewer

`kjk-sdk --models GAME MODEL` shows one model on its own. MODEL is
a KOTOR model's name, such as `w_blstrrfl_001`, or a Jedi Academy model's
path, such as `models/weapons2/blaster_r/blaster_w.glm`. A KOTOR model
that only one level's own files hold also needs `--level MODULE`. The
picker passes it for such a model.

`kjk-sdk --models fbx PATH` shows a model made in another
program, from an FBX file. The Models tab's Import FBX button chooses the
file in the system's dialog and opens it the same way (`edit import PATH`
in a script). The model is converted into the KOTOR games' space: meters,
with Z up. Each part's own place, turn and scale in the file is applied
to its mesh, and every face is split into triangles. The base color
texture of each material is read from inside the FBX file, or from the
file it names, where the FBX file says or beside it. kjk draws the games'
look, so a model's normal, roughness and metallic maps are not drawn. The
panel lists them with the material that names them, with which program
made the file and the file's own unit and up axis. A file from Blender,
in centimeters and Y up, comes in at its true size.

The model is drawn as `kjk view` draws a lone model. It stands above a grid
on the ground (Z = 0) with a line every meter, and a line every 10
centimeters when the model is smaller than 3 meters. Red, green and blue
lines run along the X, Y and Z axes from the model's origin. KOTOR, TSL
and Jedi Academy models are all shown in meters, Z up, so two models of
different games compare at their true sizes.

The viewer's window has five parts, laid out as Blender lays out its
window:

- The top bar holds Back to picker, the project's name and Save. It also
  holds the mode, Object or Edit mesh, and two view buttons. Wireframe
  draws the active model's triangles as lines over it. Bones draws the
  bones of each body shown.
- The tool strip along the view's left edge holds Select, Move, Rotate
  and Scale for the gizmo, then Snap and Undo.
- The timeline under the view holds the poses, the clip list, Play or
  Pause, Next frame and the time slider.
- The Outliner, at the top of the panel on the right, lists the models
  shown. A model hung on a body is indented under that body.
- The Properties, under the Outliner, have five tabs: Model, Transform,
  Mesh, Rig and Export. Transform, Mesh and Rig are shown only while the
  active model is from a file.

The first model in the Outliner is the active model, marked "active".
The tabs, the tool strip, the mesh editing, the rig and Save all work on
it. A click on another model in the Outliner makes that model the active
one. A right-click on a model offers Make active, Open project and Remove.
On a head it also offers Hang on, and on a body Hang here. Unhang is
offered for a model that hangs on a body. While the active model has changes not saved, no
other model can be made active, so save or undo the changes first. No
other model can be made active while the active model is being rigged
either. In a
script, `edit active MODEL` makes a model active, by its number in the
list (1 for the first) or by its name. `edit tab model`, `transform`,
`mesh`, `rig` or `export` shows that tab.

The Model tab gives the active model's width (X), depth (Y) and height
(Z) in meters, and its triangles, vertices and meshes. It lists the
textures the model names and marks a texture the game's files lack as
missing.

A drag with the left mouse button turns the camera around the model. A
drag with the right or middle button moves the point the camera turns
around. The wheel moves the camera closer or further. F frames the model
again. The point the camera turns around stands in the middle of the part
of the window the panel leaves free, not under the panel. In a script,
`edit frame` frames the model, and `edit orbit YAW PITCH [DISTANCE]`
places the camera: its angle around the model from the X axis and its
height angle, in degrees, and its distance in meters. `edit target X Y Z`
makes the camera turn around that point, in meters, so a script can look
closely at a hook or a grip.
`dump` reports the model's size, box, counts, textures and the camera
(`model_view`).

A model from a file can be fitted to the games with the tool strip and
the panel's Transform tab. They work while the active model is from a
file. It
changes how the model is shown, not the file.

- **Move**, **Rotate** and **Scale** in the tool strip put the level
  editor's handles on the model, at its origin. **Select** shows no
  handles. Move drags the model along an axis or across a
  plane, and the origin stays where it is, so a drag moves the grip along
  the model. Rotate turns the model about the origin around X, Y or Z, by
  any angle. Scale scales it evenly about the origin. Q, W, E and R pick
  Select, Move, Rotate and Scale, as in the level editor. With Snap on,
  a move goes in steps of 1 cm, a turn in steps of 15°, and a scale in
  steps of 10%. While a character holds the model, the handles stand in
  his hand. A drag elsewhere in the view still turns the camera. The
  model's adjustment is set, and its project saved, when the drag ends.
  The camera stays where it is.
- **Undo** (Ctrl+Z) takes back the last change of the scale, turn or
  origin, whether it came from the gizmo, a button or a command. It
  remembers the last 100 changes while the viewer is open.
- **Scale** multiplies the model's size, from ×0.001 to ×1000. Match
  scales the model so that its longest side is as long as the other
  model's longest side. It needs a second model shown.
- **Turn around X, Y or Z** turns the model a quarter turn (90°) either
  way around that axis, through the model's origin.
- **Origin** sets the point that the game holds and places the model by.
  For a weapon, that point is the grip. Center moves the origin to the
  middle of the model's box, and Bottom center to the middle of the
  box's bottom. Set origin moves it to the point now shown at the X, Y
  and Z typed beside it, in meters.
- **Pick** beside Origin waits for a click on the model, and sets the
  origin at the point clicked. The point is the middle of the part
  clicked, as seen from the camera: halfway between where the line from
  the camera enters the model and where it next leaves it. A click on a
  handle seen from the side therefore sets the origin in the middle of
  the handle. A drag still turns the camera, and Esc stops waiting. The
  panel says what the next click sets. A click works the same while a
  character holds the model.
- **Move origin along X, Y or Z** moves the origin by 1 cm or 1 mm either
  way along that axis. The model moves the other way. A move of the
  origin alone that moves the model 10 cm or less keeps the camera where
  it is, so the change can be watched from one place. While a character
  holds the model, the camera follows his hand.
- **Reset** shows the model as the file has it.
- **Hooks** are points the game finds by name. A gun needs a
  `bullethook`, where its shots leave it. Type the hook's name (lowercase
  letters, digits and underscores, at most 31 characters), then press
  Muzzle, Pick or Set hook. Pick waits for a click on the model, as the
  origin's Pick does, and sets the hook at the middle of the part
  clicked. Muzzle puts the hook at the middle of the far end of
  the model's longest side, the end further from the origin, which is
  where a gun's barrel ends once its grip is the origin. Set hook puts it
  at the X, Y and Z typed beside it, in meters. Each hook is listed with
  its place and a Remove button, and marked in the view by short orange
  lines with its name. A hook moves with the model when the scale, turn
  or origin changes.

The table's sizes and the ratios are those of the model as adjusted. For
example, the Meshy rifle used to test this comes in 1.90 m long along X.
Turned −90° around Z and matched to K1's blaster rifle, it is 0.702 m
long along Y at a scale of ×0.3688, as K1's rifle is. In a script, `edit
scale FACTOR`, `edit scale match`, `edit scale length METERS` (the
longest side), `edit turn x|y|z DEGREES` (any angle), `edit origin
center`, `edit origin bottom`, `edit origin X Y Z`, `edit origin move x|y|z
METERS`, `edit pick origin ACROSS DOWN`, `edit pick hook NAME ACROSS
DOWN` (a pixel of the window, across and down), `edit undo` and `edit
reset` do
the same. `dump` gives each model's adjustment (`adjust`: its scale, its
turn as a quaternion, and the point of the file's model that is its
origin). The adjustment is kept when the model is a model project
("Model projects", below).

The timeline's In hand buttons put the model in a character's right hand,
so a weapon's grip can be checked before it is exported. The character
is Carth (`p_carthbb` with the head `p_carthh`). He holds the model at
its origin, as the game holds a weapon. He is posed by the same code that
poses a character holding a gun in play, so the hold matches the game.
That code needs Jedi Academy installed, as play does.

- **Off** shows the model alone.
- **Ready** shows Carth standing ready, the gun at his hip.
- **Aimed** shows him aiming, the gun raised before his eyes and its
  stock at his cheek.
- **Firing** shows him at the moment a shot's kick is at its peak.
- **Walking** shows him walking, the gun held ready.
- **Running** shows him running, the gun held ready.
- **Rifle** holds the gun in both hands, the left hand under the barrel.
  **Pistol** holds it in the right hand alone. A model at least 0.45 m
  long is held as a rifle at first, and a shorter one as a pistol.

The camera then turns around his right hand, 1.6 m from it. The model's
hooks are marked where they are in his hand. A change in the Transform
tab poses him again at once. While he holds the model, a compared
model is not shown. Breathing is not shown. In a script,
`edit hold ready`, `edit hold aimed`, `edit hold firing` and `edit hold
walking` pose him, with `rifle` or `pistol` after it for the grip,
and `edit hold off` lets go. `dump` gives the stance, the grip and where
his right hand is (`hold`).

When the active model is a body, the timeline says Pose instead. A
body here is a model with bones, a mesh bound to them, and a right hand
node (`rhand`), such as K1's Sith trooper or a body rigged on it in
Blender. Carth is then not shown. The body itself is posed by the game's
own code, with the same Off, Ready, Aimed, Firing, Walking and Running
buttons. Each body moves as play moves it, in a loop: a walk or a run
takes a whole stride, Ready stands for 2 seconds, Aimed raises the gun
from the hip and holds it, and Firing shows a shot and its kick. Play,
Pause, Next frame and the slider work on the motion as on a clip. A
motion's frames are 32 milliseconds apart. It holds
K1's blaster rifle (`w_blstrrfl_001`) or blaster pistol
(`w_blstrpstl_001`), as Rifle or Pistol says. A compared body is posed
the same way beside it, so a new body and the KOTOR body it was rigged on
can be checked side by side. A weight that is wrong shows as a stretched
or folded part, and a hand that misses the gun shows that the mesh's arm
does not lie along the arm bones. While a body is posed, its hooks are
not marked and the model cannot be picked on.

The Bones button in the top bar draws the bones of each body shown: a dot at each
joint and a line to the joint it hangs from, over the models. The first
model's bones are yellow, and a compared model's bones are cyan. The
bones follow the pose. In a script, `edit bones on` and `edit bones off`
show and hide them.

#### Editing the mesh

The Mesh tab edits the active model's mesh in the viewer, so a small fix
does not need Blender. The active model must be one from a file or a
model project.

The Wireframe button in the top bar draws the model's triangles as blue lines over
it. The wireframe is drawn only while the model stands at rest, with no
pose and no clip.

Edit mesh in the top bar turns editing on, and Object turns it off.
While editing is on, the model cannot be posed and plays no clip, and a
rig or Blender's file is refused until the mesh edits are saved or taken
back. With no vertex selected, Move, Rotate and Scale show no gizmo. Turning it on lets go of a pose
and a clip, and turns the wireframe on. While editing is on, the mouse
selects the model's vertices, which are drawn as orange dots:

- A click on a triangle selects its three corners. A click near one of
  its corners selects that vertex alone. Where triangles lie over each
  other, the one nearest the camera is picked. Shift+click adds to the
  selection, or takes away the vertices clicked if they are all selected
  already. A click where there is no triangle and no vertex lets go of
  the selection.
- A drag with the left button draws a box. Every vertex inside the box is
  selected, including those on the far side of the model. Shift+drag
  adds them to the selection.
- Alt with the left button turns the camera, since the left button alone
  selects. The right button and the mouse wheel work as they always do.
- All (A) selects every vertex, and None (Alt+A) selects none. Linked (L)
  grows the selection by one step. It adds every vertex that shares an
  edge with a selected vertex. Each press grows it one step more. Invert (I) selects what was not selected
  instead of what was.
- Delete faces (Delete or X) deletes every triangle whose three corners
  are all selected.

The tool strip's Move, Rotate and Scale, or W, E and R, put the gizmo on
the selection. The gizmo moves, turns and scales the selection about its
middle. The orange dots follow the drag, and the mesh changes when the
drag ends. The Soft selection slider makes an edit reach past the
selection, from 0 to 0.3 meters. A vertex that is not selected but lies
within that distance of a selected one moves part of the way: all of the
way next to the selection, and none at the slider's distance. At 0 only
the selection moves.

Ctrl+Z takes back the last move, turn, scale or delete. An edit counts as
a change not saved. Save in the top bar writes the edited model as the
project's new source. The old source is kept in the project's history,
and the project's scale, turn, hooks and joint fits stay as they are. A
rigged model keeps its skeleton and its weights, so it still poses and
plays its clips. A model from a file is made a model project with the
name in the top bar first. A model with every triangle deleted cannot be
saved.

The timeline's Clip list plays one of a body's own KOTOR clips, such as `walk`,
`run`, `pause1` or `die`, in a loop. The list holds the first body's
clips: its own, and those of its supermodels, which is where a KOTOR body
gets its clips. A body from a file reads its supermodels from the game
chosen in the Rig tab. Every body shown that has a clip of that name
plays it at the same time, so a new body and the KOTOR body it was rigged
on move side by side. Play plays the clip in a loop from where it is, and
Pause stops it there. Next frame stops it and shows its next frame, a
thirtieth of a second on. The slider stands the clip at a time. Choosing a clip lets go of
a pose, and choosing a pose stops the clip. The bones follow the clip,
and the hooks are not marked while it plays. In play, kjk moves a
humanoid with Jedi Academy's animations, and uses its KOTOR clips for its
fingers, for scripted animations and in conversations. A creature that is
not a humanoid, such as a droid, plays its KOTOR clips all the time. In a
script, `edit clip walk` plays a clip, `edit clip pause`, `edit clip play`
and `edit clip at 0.4` stop, start and stand it, and `edit clip off` stops
it.

A body from an FBX file brings its own clips: each animation in the file,
such as each action Blender exports, is a clip of its name, listed before
its supermodels' clips. A clip of the same name as a supermodel's takes
its place. So a clip made or changed in Blender plays in the viewer as the
game would play it. kjk reads each bone's place and turn at every key of
the animation, in its parent's space. A bone that stays at rest the whole
clip is left out of it. Blender puts the armature's name in front of each
action's name (`Armature|wave`), and kjk leaves that out. A clip's name has
no capitals, so two actions whose names differ only in capitals, such as
`Wave` and `wave`, are read as one clip. kjk keeps the one that moves more
bones, and the file section of the Model tab says so. Saving mesh edits
keeps the body's own clips. Export from
Blender with **Bake Animation** and **All Actions** ticked, so each action
is written. kjk takes the body's rest pose from its skin, which always keeps it, so
the frame Blender stands on when it exports does not move the rest pose.
It does matter for a bone that an action does not key. Blender poses such
a bone as it stood when the file was exported, and writes that pose into
the action. kjk's own FBX keys every bone in every clip, so its clips are
safe. In a new action, key every bone the clip should hold at rest, or
clear the pose (Pose, Clear Transform, All) with no action active before
exporting. A model project takes the clips in with Blender's file
(Import changes), as part of its source.

More models can be shown with the first to compare them, up to 8 models
in all. Add a model…, beside the Outliner's heading, opens a window that picks its game, KOTOR 1, KOTOR 2 or Jedi Academy, and
takes its name. As a name is typed, it suggests up to 12 models
of that game whose names hold what is typed. A click on a suggestion, or
Add, adds the model to those shown. The suggestions come from each game's shared data
and Jedi Academy's archives, read on a separate thread as the viewer
opens, so a model that only one level holds is not suggested. With File
picked in place of a game, it takes the path of an FBX file, and
Browse chooses one in the system's dialog. With Project picked, it lists
the model projects whose names hold what is typed, the latest first, so a
rigged body or head can be shown beside the others.

The models stand in a row along the X axis, each beside the one before
it (Side by side), or all at the same origin (Overlay). The table has a
column for each model. With two models, a Ratio column gives the second
model's width, depth, height and counts over the first's. A Ratio of
×0.37 under Depth means the second model is 37% as deep as the first.
With more models, each value gives its ratio to the first model's when
the pointer rests on it. The Outliner lists every model shown.
Remove, in a model's right-click menu, stops showing that model. Remove
all stops showing every model but the active one. A ninth model is refused until one is
removed. Each model is numbered in the list, the first as 1.

A head can be hung on a body, as the game hangs a head on a body with a
separate head model, such as Carth's head `p_carthh` on his body
`p_carthbb`. Right-click a head in the Outliner and choose a body under Hang on, or
right-click a body and choose a head under Hang here. Hang on lists every
body shown that has a `headhook` node. Hang here lists every model shown
that has none. A hung
head stands at that body's `headhook`, leaves the row, and the Outliner
shows it under the body, marked "hung". It follows the
body's pose and motion, and it plays the body's clip on its own neck and
face. So bodies and heads can be tried on each other: Carth's body with
Carth's head beside a new armor with a new head, or the new armor with
Carth's own head. A model from a file can be hung too, so a new head is
fitted on a game body, and its Transform tab still moves it, at the
`headhook`. A model with its own head, such as K1's Sith trooper, has a
`headhook` too, so a head hung on it shows on top of its own. Every body shown is posed, plays a clip and draws its bones, as
the first does. A model that fails to load leaves what is shown as it
was, and the panel says why. When both models name a texture of the same name but
come from different games or files, each is drawn with its own texture.
Each compared model's origin is marked by short cyan lines. For a KOTOR
weapon, whose origin is its grip, the mark is named "grip of" and the
weapon's name. With Overlay, a weapon's handle can then be moved onto the
compared weapon's grip with the Move origin buttons.

In a script, `edit compare GAME MODEL [LEVEL]` shows a second model
(`edit compare fbx PATH` for a file),
`edit uncompare` takes it away, and `edit layout side` or `edit layout
overlay` stands it beside the first or over it. `dump` lists both models,
each with where it stands, and how many models each game's suggestions
hold.

Back to picker closes the viewer and opens the picker again (`edit
picker` in a script, and `edit close` closes the viewer). The viewer and
the picker each have an Agent link box. With it ticked, an agent on the
same computer can read the window and send it commands, as it can with
the level editor (`docs/LEVEL-EDIT-AGENT.md`, "The picker and the model
viewer").

### Model projects

A model imported from a file is kept as a model project, a project of its
own apart from the level editor's projects. A level project can use it
later, for example to place a new prop in a KOTOR level.

The viewer's top bar shows the project's name as a field. For a model
from a file that is not kept yet, the name is first made from the file's
name, and Create project beside it makes the project with the model as it
is then. For a project, the button is Save, which writes the project's
changes: its adjustment, hooks, joint fits and export settings. Typed
over with another name, the button becomes Save as new. It keeps the
model, with its changes, as a new project of that name, and the viewer
then shows the new one. The project it came from stays as it was last
saved, so work can be saved as a second version. Beside the button the
bar says whether there are unsaved changes. A name is 1 to 64 lowercase
letters, digits, hyphens and underscores, and no other model project may
have it.

Changes are not saved until Save is pressed. Back to picker, Quit and
the window's close button ask first while there are unsaved changes:
Save, Don't save or Cancel. A rig and taking Blender's file write the
project themselves, as they give it a new source.

The picker's lists of level projects and model projects, and the
viewer's list of model projects in the Add a model window, open a menu on a
right click. Open opens the project. Delete removes the project's folder
after asking, and cannot be undone. In the viewer, Add shows the project
beside the others, and a project shown cannot be deleted.

The model projects are folders in `model-projects` in kjk's own folder
(Windows `%APPDATA%\kjk\model-projects`), beside the level editor's
`projects`. `KJK_MODEL_PROJECTS` names another folder. Each project's
folder holds:

- `model.toml`: the project's name, its source file inside the folder,
  its adjustment (its scale, its turn as a quaternion, and the point of
  the file's model that is its origin), and its hooks, each a `[[hook]]`
  with its name and its point of the file's model.
- `source/`: a copy of the FBX file, and of each texture file it named
  beside it. The project reads its copy, so it stays as it was when the
  original files move or change.

While the Models tab is shown, the picker's left panel lists the model
projects, the most recently changed first, each with its source file and
its scale. A click opens the project in the viewer.
`kjk-sdk --models project NAME` opens it too, and `edit compare
project NAME` shows a project beside another model. In a script, `edit
project create NAME` creates a project in the viewer, and `edit
model-project NAME` opens one from the picker.

### Exporting a model

A model project is exported from the viewer's Export tab. The export writes a model that kjk loads. The
original games cannot load it.

- **Model name** is the model's resource name, such as `w_blstrrfl_001`.
  **Texture name** is the color texture's. Each is 1 to 16 lowercase
  letters, digits and underscores. A model with several textures names
  the others with `_2`, `_3` and so on after the texture name.
- If the model name is a model of KOTOR 1 or KOTOR 2, the section says so.
  The export then replaces that model everywhere the game uses it. For
  example, exported as `w_blstrrfl_001`, a rifle replaces K1's standard
  blaster rifle on every character that carries one.
- **Also as** exports the same model under more names, typed with spaces
  between them. Each name gets its own copy of the model, drawn with the
  same textures. A game often has several variants of one weapon, and
  each variant is a model of its own. **Variants** fills in the games'
  models whose names differ from the model name only in their last
  digits. For `w_blstrrfl_001`, it fills in `w_blstrrfl_002` to
  `w_blstrrfl_006`, so the new rifle replaces every blaster rifle of K1.
  The list of the games' models takes about 20 seconds to read after the
  viewer opens.
- **Texture size** keeps the textures as they are, or makes their longest
  side 2048 or 1024 pixels.
- **Supermodel** is for a body: the model its animations come from, such
  as `s_female02` for K1's Sith trooper. Left empty, the export takes the
  one the source names. kjk's FBX export of a KOTOR body names its
  supermodel (`kjk_supermodel`) and the node it takes its clips from
  (`kjk_animation_root`), and a body rigged on it in Blender keeps both.
- As a name is typed in Model name, Texture name, Supermodel or Also as,
  a list under the field suggests up to 12 names of KOTOR 1's and KOTOR
  2's own that hold what is typed. Texture name suggests the games'
  textures. The other fields suggest the games' models, each with its
  kind, who wears it, and the games that have it. Supermodel lists the
  games' supermodels, whose names start with `s_`, first. Also as
  suggests for the last name typed in it. A click on a suggestion puts it
  in the field. The list is shown under the field last typed in or
  clicked, and it goes away once the field holds a whole name of the
  games.
- **KOTOR shine** makes metal shine in the original look, for players
  without PBR. The material's metallic map becomes the color texture's
  alpha, one minus it, and a TXI names the games' `cm_baremetal`
  environment map. The shine needs a metallic map.
- **Mod folder** writes the files into the folder's `override/` folder,
  with a readme beside it. A player installs the mod by copying that
  `override/` folder into the game's folder. The folder starts as
  `export` in the project's folder, and Browse chooses another. The
  export also writes `kjk-mod-<project>.toml` into `override/`: the mod's
  name and every file it brings, with each file's size and digest, as a
  level's mod lists its files ("Sharing a level", below). kjk reads it at
  its start, names the mod, and says when two mods bring the same file or
  a file of the mod is missing. When the folder holds an earlier export
  of the project, each file that the earlier list names and the new
  export does not bring is removed. A name taken out of Also as so
  leaves no model behind.
- **Level project** writes the files into a level project's folder. The
  level project then loads the model when it is played or edited, and its
  own mod brings the files. The export writes the same list of files,
  `kjk-mod-<project>.toml`, into the level project's folder, where the
  game does not read it. The next export removes each file that list
  names and the new export does not bring. A KOTOR shine turned off so
  leaves no TXI behind, and a name taken out of Also as leaves no model.

A model with a skeleton, rigged by hand in Blender on a KOTOR body
("Exporting to FBX"), is exported as a KOTOR body: its bones, weapon
nodes, hooks and dummies in their tree at their rest places, each mesh
bound to its bones with its weights, and the supermodel. The exported body
takes its supermodel's animations from its highest bone down
(`cutscenedummy` on K1's bodies), as the game's own bodies do. kjk poses
such a body by its bones' names, as it poses the game's own bodies. Exported as
`n_sithsoldier`, a body rigged on K1's Sith trooper replaces every Sith
trooper of K1.

#### Clips in the game

A body's own clips, the ones its FBX file brings ("The model viewer"),
are written into the exported model as well. The game looks for a clip in
the body first and in its supermodel second. So a clip of the body's own
plays instead of the supermodel's clip of the same name, and a clip of a
new name is added to the ones the body can play. A body with a wave made
in Blender keeps all its supermodel's clips and gains the wave. The Export
section says how many clips of its own the body has and names them.

The export leaves out each clip of the body's own that moves the body as
the supermodel's clip of the same name does. The body then plays the
supermodel's clip, as before. A clip counts as the same when its length is
within half a frame (1/48 of a second) of the other's, and each bone stays
within 5 mm and 1 degree of where the other clip puts it, at every key of
either clip. The clips compared are the ones the exported body would
play from its supermodel. A clip the source body had of its own is
written, because the exported body names only the supermodel. K1's Sith
trooper has 2 such clips of its own, `pause1` and `pause2`, which replace
`s_female02`'s. A Sith trooper brought back from Blender with all 267 of
its clips, of which the creator changed `bow` and added `wave`, writes 4
clips: `bow`, `wave`, `pause1` and `pause2`. It leaves out the other 264. A
written clip takes the supermodel's events (such as an attack's `hit`) and
its blend-in time, because FBX keeps neither. The events' times are
stretched to the new clip's length. When the export is done, its message
says how many clips it wrote and how many it left out. The supermodel's
clips are read from the game the body is for, because two games can have
a supermodel of one name with other clips. K1's and TSL's `s_female02`
differ in 55 clips. A rigged project is for the game its skeleton came
from, and its `model.toml` keeps it (`game`). kjk's FBX export of a game
body names its game (`kjk_game`), and Blender keeps that. Where neither
says, the supermodel is read from each of KOTOR 1 and KOTOR 2 that has it,
and a clip is left out only when it matches in each of them. Where no game
can be read, or none has the supermodel, every clip of the body's own is
written, and the message says why. The
keys are adjusted as the body is. A turn turns the keys of the bones
directly under the body's own node. A scale goes into the model's
animation scale, which the game multiplies every place key by, the
supermodel's clips' included. The exported model's animation scale is the
source body's (1.06 for K1's Sith trooper) times the project's scale. A
clip's name must have 1 to 31 letters, digits or signs, without accents.
The export refuses a body whose clip has a longer name, so the action must
be renamed in Blender.

**A new clip in scripts and conversations.** Scripts and conversation
lines name an animation by its number, and a clip of a new name, such as
`wave`, has none in the game. So the export gives each new clip a row in
`animations.2da` and one in `dialoganimations.2da`, labelled `kjk_` and the
clip's name (`kjk_wave`), and writes both tables with the model. A script
plays the new clip as 10000 and its `animations.2da` row
(`ActionPlayAnimation(10394, 1.0, 0.0)` for the first row added to K1's
table). A conversation line plays it as 10000 and its
`dialoganimations.2da` row. The export's message gives both numbers, and
the level editor's **Play animation** block and a conversation line's
**Animation** list the new clips by name, so the numbers need not be
typed. TSL plays every `animations.2da` row by number, as its own
executable does. K1's executable plays none, so kjk plays only the rows
labelled `kjk_` by number in K1, and K1's own scripts and conversations
play as before. A clip that replaces one of the game's, such as a changed
`bow`, needs no row: everything that plays `bow` plays the body's own.
The tables come from the export's folder when an earlier export put them
there, else from the game's own, of the game the body is for. Two mods
that each bring the tables cannot both be used, as the second's tables
replace the first's. Export the bodies of one adventure into one level
project or one mod folder, so their rows share the same tables.

The files are the model (`MODEL.mdl` and `MODEL.mdx`) with its hooks, the
color texture as a PNG (`TEXTURE.png`), and the material's normal,
roughness and metallic maps beside it (`TEXTURE_normal.png` and so on) for
a renderer that draws them later. kjk reads the PNG textures; the
original games do not ("PNG textures" in `docs/MODS.md`). The export's
settings are kept in the project's `model.toml`, under `[export]`.

The export runs while the window goes on drawing. The Export button reads
"Exporting…" until it is done, and the panel then says how many files it
wrote, and where.

In a script, `edit export name MODEL TEXTURE`, `edit export size
full|PIXELS`, `edit export shine on|off`, `edit export also NAME...`,
`edit export also variants` and `edit export also none` set the export,
and `edit export mod [FOLDER]` or `edit export level PROJECT` writes it.

### Exporting to FBX

The FBX part of the viewer's Export tab writes the active model as an FBX file, for
Blender or another 3D program. Export FBX writes it into the folder typed
in the section. With no folder typed, a model project's model goes into
`fbx/` in the project's folder, and a game's model into
`model-fbx/<model>/` in kjk's own folder (Windows
`%APPDATA%\kjk\model-fbx`). The export runs while the window goes on
drawing, and the panel then says what it wrote.

- **A model of KOTOR 1 or KOTOR 2** is written with its whole node tree.
  Each node keeps its place and turn, and a node without a mesh, such as
  a hook or a bone, becomes an empty object. Each texture the model's
  meshes name becomes a PNG file beside the FBX file. A mesh's second set
    of texture places, its lightmap's, is kept as a second UV map.
- **A KOTOR body's clips** are written too when **With the body's clips**
  is ticked. Each clip, the body's own and its supermodels', becomes an
  FBX animation, which Blender reads as an action of its own: 267 actions
  for K1's Sith trooper. The file asks for 30 frames a second, as KOTOR
  keys its clips. Every bone is keyed on every frame, with its place and
  turn in its parent's space as the game poses it then. So a creator
  starts from the game's own motion, and Blender has nothing to blend on
  its own. A clip opened in Blender and exported again unchanged stays
  within 3.5 mm and 0.72 degrees of the game's. A bone the clip leaves at
  rest is keyed at rest. Without those keys, Blender would pose it as it
  stood when the file was exported, which may be another clip's pose.
  Blender starts each action at frame 1. The FBX file of a
  body with all its clips is large, about 120 MB for the Sith trooper.
- **A model project** is written as the viewer shows it, with its scale,
  turn and origin in its vertices. In Blender the model stands at the
  origin the game holds it by. Its meshes hang under one empty object
  named after the project, and each hook is an empty object at its point.
  Its color texture and its normal, metallic and roughness maps become
  PNG files beside the FBX file, linked as Blender's own FBX export links
  them.
- **A Jedi Academy model** is written as the viewer shows it. A GLM is
  written in its base pose, and an MD3 as it is. A GLM's bones are left
  out: in the base pose they hold no place of their own. Its surfaces are
  meshes under one empty object. The FBX file is named after the model,
  such as `blaster_w.fbx`, and a player's `model.glm` after its folder,
  such as `kyle_model.fbx`. Each texture becomes a PNG file named after
  its path in the game, such as `models_players_kyle_body.png`.

FBX has no place for some of kjk's data, so the export writes it as
custom properties, which Blender shows in each object's Custom Properties
panel:

- A hook's empty object has `kjk_role` set to `hook`. A game model's
  empty object whose name ends in `hook`, such as `bullethook`, is marked
  the same way. Every other empty object of a game model, such as a
  weapon node (`rhand`) or a dummy (`impact`, `headconjure`), has
  `kjk_role` set to `node`.
- A mesh's object has its KOTOR settings: `kjk_self_illum` (its
  self-illumination color, three numbers from 0 to 1), `kjk_transparency_hint`,
  `kjk_shadow` (1 when it casts a shadow, 0 when not) and `kjk_alpha`.

When the viewer reads an FBX file, it reads these back. Each empty object
marked as a hook becomes a hook of the model, at its place, and each
mesh keeps its settings. A model project made from the file keeps the
hooks. Blender's FBX export leaves custom properties out unless
**Custom Properties** is ticked in its Include settings. Tick it when
exporting a model for kjk, or the hooks and settings are lost.

The file is binary FBX 7.4, in meters with Z up, as the KOTOR games are.
Blender shows the model at its true size and the right way up. Blender
5.3 reads it with both of its FBX importers.

A KOTOR body, such as K1's Sith trooper `n_sithsoldier`, is written with
its skeleton and its skin. The nodes that move its meshes, and every node
above them, are bones, and Blender makes them one armature. Each mesh is
bound to the armature with its weights, as the game binds it, so turning
a bone in Blender moves the vertices it moves in the game. That is how a
new body is rigged by hand on KOTOR's own skeleton:

1. Export the KOTOR body as FBX and import it into Blender.
2. Import the new body, turn and scale it to stand where the KOTOR body
   stands, and delete the KOTOR body's meshes.
3. Make the new body's arms lie along the armature's arm bones. Its hands
   must lie on the hand bones (`rhand_g` and `lhand_g`), because a
   character's weapon hangs on the hand bone. A body whose arms hang
   lower than the bones holds its gun in the air. One way is to turn the
   upper arm bones onto the new body's arms, bind the body there, then turn
   the bones back and apply the armature to the mesh. Do not move the
   bones themselves: the game's animations are made for them where they
   are.
4. Bind the new body to the armature, for example with Blender's
   automatic weights (Parent > With Automatic Weights), and fix the
   weights where they need it. An armor plate should follow one bone
   alone. Automatic weights blend a forearm plate between the forearm and
   the hand, and the plate then bulges at the wrist when the hand turns to
   hold a gun. Weight such a plate to the forearm alone, and leave the
   blending to the cloth and the glove.
5. Export with Custom Properties ticked, and open the file in the viewer.

When the viewer reads an FBX file with an armature, it keeps the bones
under their names, with their parents and places. It also keeps every
empty object under a bone, and every empty object kjk marked, each under
the nearest bone above it, or under the model's own node. A body rigged on
K1's Sith trooper so keeps the trooper's weapon nodes, hooks and dummies,
which the game needs. Each mesh keeps its weights for the bones: at most four bones for each vertex, their weights made
to add up to one. Bones named `..._end`, which Blender's FBX export adds
at the end of each chain, are left out. A scale on the armature, which
Blender's export adds for its centimeters, is taken out of the bones'
places, so they stay in meters. A model read from FBX keeps its skin in
the viewer, and a model project made from it exports as a KOTOR body
("Exporting a model").

A mesh whose texture is missing, because its material names none or the
file is not found, is drawn in plain light grey, so the model still
shows. The panel lists a missing file. An export writes such a mesh with
no texture. A game's
model in the FBX is the creator's own copy for their work: it must not be
shared. That holds for Jedi Academy's models too. In a script, `edit
export fbx [FOLDER]` writes the file.

### Rigging a body

The panel's Rig tab binds a model project's model to the skeleton of
a KOTOR body, so that the game moves the new body as it moves that one.
It is the same work as rigging by hand in Blender ("Exporting to FBX"),
done in one step. Pick the game, type the body's name, such as
`n_sithsoldier` for K1's Sith trooper, and press Rig. Turn the model to
face +Y first, as the KOTOR bodies face, with the Transform tab.

The rig goes in five steps:

1. The model is scaled to the body's height. It is placed so that its
   feet stand on the body's ground, and its middle stands over the
   body's middle.
2. Each upper arm bone (`rbicep_g` and `lbicep_g`) is turned about its
   shoulder, so that the arm points at the new model's hand. A new model's
   arms rarely hang as steeply as KOTOR's arm bones. Without this, the
   hands would miss the hand bones, and a gun would float beside them.
3. The model is weighted to the bones that the body's own meshes are
   weighted to. Where Blender is found (the Blender field in the Export tab),
   Blender is run with no window and binds the model with its automatic
   weights. Where it is not found, kjk weighs each vertex by its distance
   to the bones and smooths the weights over the surface. kjk's own
   weights are rougher than Blender's.
4. Metal stays rigid. The rig reads the material's metallic map. A metal
   vertex that mostly follows a forearm or a hand follows the forearm
   alone, so a forearm plate does not bulge at the wrist. A metal vertex
   that mostly follows the head follows the head alone, so a metal helmet
   does not bend with the neck.
5. The model is carried from the fitted arm bones back onto the body's own
   skeleton. The rigged model keeps the body's joints exactly where they
   are, because the game's animations are made for them there.

A body to rig on has its head in its own meshes, as most armored,
alien and named characters of the games have, or the game hangs a head
model on it. K1 has about 60 bodies of the first kind
and TSL about 80, among them K1's and TSL's Sith troopers (`n_sithsoldier`),
TSL's Sith commando (`n_sithcommando`), the Mandalorians
(`n_mandalorian`) and Malak (`n_darthmalak`). The player's bodies, the
party members' bodies and most common people's bodies have no head of
their own. The game hangs a separate head model on them, at their
`headhook` node: Carth's body `p_carthbb` takes the head `p_carthh`, and
the player's bodies, such as `pmbbm`, take the head the player chose. K1
has 107 such bodies and TSL has 123.

To rig on a body with a separate head, type the head it is worn with in
the Rig tab's Head field, such as `p_carthh` for Carth's body or
`pmhc01` for a player's body. As a name is typed in the Body or the Head
field, the section suggests up to 12 bodies or heads of the chosen game.
They are the ones whose model names hold what is typed, or whose wearers
do, as the game's `appearance.2da` names them. So "carth" suggests
Carth's head `p_carthh`, his bodies, and the armor bodies he can wear. A
click on a suggestion fills the field. The rig hangs that head on the body and
scales the model to the height of both together. Then it cuts the model
at the neck. The cut follows the plane of the game's head's neck ring,
the open edge at the bottom of the game's head where it meets the body.
Triangles that cross that plane are split along it, so the seam is a
clean line. The parts above the plane are joined where they touch. A joined piece
belongs to the head when it holds a point that follows the head's bone
most and also comes close to the neck. So the model's head goes whole,
with its helmet's rim and the neck under it. Any other piece stays on the
body, such as a shoulder pad that rises above the neck line, whichever
bones move it. Where the game's head is kept, a part above the plane that
stands close around the neck goes too, so the model's collar does not
stick up through the game's neck.

Where the game's head is kept, the body's own surface is bent so that
its edge at the cut meets the game head's neck ring. Each point of the
edge moves in toward the neck, by at most 4 cm, and the move is spread
smoothly over the body down to 15 cm below the cut. So the collar closes
in on the neck with its own texture and its own triangles. Only the collar's edge within 1.8 times the neck's reach
is bent, so an open edge farther out at the same height, such as a
shoulder pad's, stays where it is. A model whose
collar opens wider than that, such as a deep V-neck, would still leave a
gap between the collar and the
game's neck, through which the inside of the body shows. So the rig adds
a band that joins the body's edge at the cut to the game head's neck
ring. The band's inner edge follows the neck bone, as the game's head
does, so the two move together. A player's body has no neck bone, as its
head model brings it, so there the band follows the bone the head hangs
from. The band is split into rows across its width,
each row at most 1.2 cm wide, so its triangles are about as large as the
collar's. The band continues the collar's texture
inward: each of its corners on the collar takes the texture of its own
point, and each corner on the ring takes the texture of the nearest
collar point. Where two neighboring collar points lie on different
pieces of the texture, their triangle takes one point's texture, so the
texture is not smeared across the band. The band joins the collar's outer
face, where the cut runs through a collar of some thickness. Its shading
is smooth, leaning out from the neck and up.

The bend and the band are on unless the Rig tab's **Fit the collar to the
game's neck** is unticked. With it unticked, the rig only cuts the body
at the neck, so the collar can be fitted by hand in Edit mesh or in
Blender. The choice is kept in the project. In a script, `edit rig neck
off` and `edit rig neck on` set it.

**Restore the previous source**, in the Rig tab, goes back to the model as
it was before the last rig, Blender import or saved mesh edits, with the
scale, turn, origin, hooks, joint fits and rig settings it had then. The
source it replaces is kept in the project's history, so pressing it again
goes forward. Each change of source keeps the project's settings beside
the old source in the history for this. A source kept before this version
has no settings beside it, and cannot be restored here, though its files
are still in the history. In a script, `edit rig back` does the same.

A model whose head was cut off before, as by an earlier rig with a head,
has an open neck: a ring of open edges near its top, with nothing above
it. The rig finds that ring and matches it to the game head's neck,
instead of scaling the model's top to the top of the game's head. The rig's message then says that the model's neck was matched. With
Keep the game's head, such a model loses nothing at the cut. New head is
refused for it, as it has no head to make one from. Without this,
a body rigged a second time would be stretched by the height of a head,
and the cut would tear through its shoulders. Two choices follow:

- **Keep the game's head** leaves the model's head out. The game's own
  head, any player's head among them, sits on the new body.
- **New head** makes the model's head a head model of its own, rigged on
  the game's head. It is kept as a second model project, named after the
  first with `-head`, and shown hung on the rigged body. Export it under
  the head's name to replace that head.

A body whose own meshes include its head, such as K1's Sith trooper, is
refused when a head is typed: the game hangs no head on it, so leave the
Head field empty. A body with a separate head and no head typed is
refused, because a
model with its own head would show two heads on it, and it would be
scaled to the body's height without its head. In the Outliner,
hang the game's head or the new head on the rigged body to check the
seam.

A head can be rigged too. Rig it on one of the games' head models, such
as Carth's head `p_carthh` or a player's head (`pmhc01`). The new head is
scaled to that head's height, and placed so that its bottom stands where
the KOTOR head's bottom stands. It is bound to the head's own bones: the
neck, the head, and the face's bones for the brows, eyes, nose, mouth,
jaw and tongue, which the talking clips move. There are no arms to fit.
The rigged head takes the clips' keys from its neck down
(`kjk_animation_root`), as the games' heads do, since it hangs on a body
that moves already. To check it, hang it on a body in the Outliner,
beside the KOTOR head on the same body, and play a talking clip such as
`tlknorm` or `tlklaugh`. Exported under a head's name, such as
`p_carthh`, it replaces that head wherever the game hangs it.

After a rig, check the model with the timeline's poses, beside the body it was
rigged on, with the Bones shown:

- In Aimed and Firing, both hands should close around the rifle. A hand
  beside the gun means the arm does not lie along the arm bones. Fit the
  shoulder or the elbow joint by hand and rig again.
- In Aimed, the head should rest on the stock without bending. A helmet
  that bends is not metal in the material's metallic map, so it was not
  kept rigid. Fix its weights in Blender.
- In Walking, the knees and hips should bend where the model's own
  knees and hips are. A thigh plate that folds above the knee means the
  knee joint stands too high or too low. Fit it by hand and rig again.

The rigged model becomes the project's source, with its textures and its
normal, roughness and metallic maps. The old source is kept in the
project's history (`source/history/`), and the adjustment starts again
from none. The rigged model names the body's supermodel, and it has the
body's weapon nodes, hooks and dummies. The panel then says what the rig
did: the scale, how far each arm bone was turned, where the weights came
from, and how many metal vertices were made rigid. Check the result with
the timeline's poses, beside the KOTOR body, and fix the weights in Blender
where they need it. In a script, `edit rig k1 n_sithsoldier` rigs the
model, and `edit rig k1 n_sithsoldier own` asks for kjk's own weights
even where Blender is found.

#### Fitting joints by hand

After a rig, the skeleton's joints may not stand where the model's own
joints are. For example, the model's elbow may be a few centimeters below
the elbow joint, so the arm would bend in the wrong place. Such a joint
can be fitted by hand, and the next rig then binds the model to it:

1. Turn on Bones in the top bar, so the skeleton is drawn over the
   model.
2. Click a joint to pick it. The picked joint is drawn white, with its
   name beside it.
3. Turn, move or scale it with the gizmo (E, W and R), until it stands
   where the model's own joint is. Every joint under it moves with it.
   Ctrl+Z takes a change back.
4. Press Rig again.

The rig binds the model to the fitted joints, then carries the model back
onto the KOTOR skeleton, as it does with the fitted arm bones. The rigged
model keeps the KOTOR joints exactly where they are. A fitted joint then
only tells the rig where the model's own joint is.

The **Keep the fitted joints** check box keeps the joints where they are
fitted instead, so the body keeps the model's own proportions, such as
longer arms or longer legs. The rig still binds the model to the fitted
joints, but it writes each joint at its fitted place. Only where a joint
stands is kept. Each joint keeps the KOTOR body's turn, because the clips
set the joints' turns every frame. A taller body must stand on the floor
in its own file, with its hips raised as far as its legs are longer. Play
puts a body's root where the clips put the KOTOR body's, scaled by the
height of its hips, so a body with longer legs and hips at the KOTOR
height stands with its feet in the floor. A body worn with a separate head,
such as `p_carthbb`, keeps its fitted joints too. The cut at the neck then
builds the body's and the head's skeletons from the kept places. The check box is kept in the project. In a script, `edit rig keep on`
and `edit rig keep off` set it. The fits are kept in the project until the next rig
and are cleared by it, as they belong to the source it replaces. The Rig
tab shows the picked joint and how many joints are fitted. Reset
joint puts the picked joint back, and Reset all puts every joint back.

In a script, `edit joint rforearm_g` picks a joint and `edit joint off`
lets go of it. `edit joint rforearm_g move 0 0 0.02` moves it 2 cm up,
`edit joint rforearm_g turn y 10` turns it 10 degrees about Y, and `edit
joint rforearm_g scale 1.05` makes the bones under it 5% longer. `edit
joint rforearm_g reset` and `edit joint reset` take the fits away.

### Working on a model in Blender

The Export tab's **Open in Blender** writes the active model as FBX, as
Export FBX does, then starts Blender with the file imported into an empty
scene. The viewer finds Blender by itself: the program `KJK_BLENDER`
names, else the one set before, else the newest Blender in
`Program Files\Blender Foundation\` on Windows, in `/Applications` on a
Mac, or on the `PATH` elsewhere. When it is not found, type the path of
Blender's program in the section's Blender field, or choose it with
Browse. The viewer keeps that path for the next time.

The viewer then watches the FBX file. Work on the model in Blender, then
export it with File > Export > FBX over the same file, with **Custom
Properties** ticked. Once Blender has saved it, the section says so and
offers two buttons:

- **Import changes** takes Blender's file in. For a model project, the
  file becomes the project's new source, with the textures it names. The
  old source moves into `source/history/1/` (then `2/`, and so on), so
  nothing is lost. The file already holds the model as the project
  showed it, so the adjustment starts again from none. The hooks are the
  ones the file marks. A file that marks no hooks, because Custom
  Properties was not ticked, keeps the project's hooks where they were.
  The panel then says the size and the triangle count before and after.
    For a game's model, the viewer shows Blender's file in its place, to
  be kept as a new model project. The other models shown stay. Blender's
  file belongs to the model it was opened from. While another model is
  the active one, Import changes is refused, and the message names the
  model to make active again.
- **Ignore** leaves Blender's save alone. The next save is offered again.

The trip through Blender can also be checked without opening Blender's
window. `edit blender check` writes a model project's model as FBX, lets
Blender import it and export it again with custom properties ticked, as
a creator would, and compares what comes back with what went out. Each
triangle must come back with the same three corners in the same turning
order, each corner's place within 0.1 mm, its normal within 0.01 and its
texture place within 0.0001. The hooks must come back within 0.1 mm, and
each mesh's KOTOR settings unchanged. The panel then says whether the
model came back unchanged, and the largest differences. The Meshy rifle
comes back unchanged: all 24,925 triangles match, and the largest
difference is 0.0006 in a normal.

In a script, `edit blender open [FOLDER]`, `edit blender import`, `edit
blender ignore`, `edit blender check` and `edit blender path PATH` do the
same.

`kjk-sdk GAME MODULE` opens the module's entry area at once. `--project
NAME` names the project. Without it, the project is named after the
module. When the project does not exist yet, the editor creates it first: it
copies the area's `.git` file as the install has it, and the project
starts with no props and no boxes. Opening a project with another game is
refused. Opening a project of the install with another module adds that
level to the project (below, "Several levels in one project"). The editor also
takes `--cmds`, `--headless` and `--size`, as `kjk` does (`docs/RUN.md`).

The Play and Audit buttons start the `kjk` program that lies beside
`kjk-sdk`, so both are built into the same folder.

A release has KJK-SDK in its own package,
`kjk-sdk-<version>-<os>-<arch>` (`cargo xtask dist
--sdk`, `docs/RELEASE.md`). The player's package does not hold
KJK-SDK. The SDK's package holds `kjk-sdk` and a
`kjk` beside it for the editor to start. That `kjk` is a player's build,
without the verbs that check and measure, except the four the editor runs
(the `editor_tools` feature): `detail-bake` for its Bake buttons,
`collision audit` for its Audit button, and `try-script` and
`try-conversation` for its Try buttons. So the editor of a release does all
that the editor of a build from source does, Bake, Audit and Try
included. The package also holds the light rule data, `data/lights`,
beside the programs, which the bake reads. A bake made without a kjk
checkout goes to the `light-kinds` folder in kjk's own folder, beside the
projects (Windows `%APPDATA%\kjk\light-kinds`). The editor asks `kjk
--help` once as it starts, and grays out Bake and Audit only when the
`kjk` beside it lacks the two verbs.

`--project NAME` works with every `kjk` verb that loads a module: `kjk
play`, `kjk host`, the collision verbs and the scripted runs. It is one of
kjk's global options, so it may stand before or after the verb.

## New maps

A project can also hold a custom map: a new module, built from the
games' rooms. `kjk-sdk GAME NAME --new-map BASE` creates one, or
the picker's "New map…" dialog does. `--title` gives the name the game
shows; the module's name is used when it is left out. The name has
lowercase letters, digits and underscores, 12 at most, and no module of
the install may have it.

A new map can also be a further level of a project that exists. **File >
New map...** adds one to the project being edited, and
`kjk-sdk GAME NAME --project PROJECT --new-map BASE` does the
same. A project can hold several new maps beside levels of the game
("Several levels in one project").

A new map starts with no rooms, no objects and the entry at the origin.
Its area's light, fog and sound are the base level's (its `.are` file),
and so are its music and ambient sound (its GIT's area properties).

- **Rooms.** The asset picker's Rooms tab lists every room of the install:
  each room of every area's layout, its thumbnail seen from above. A room
  is placed by dragging or double-clicking it, with its floor's middle where
  the viewport meets the level, else a few meters ahead. Rooms are moved,
  turned, copied and deleted like objects, with undo. A room turns about
  Z by any angle, with the Rotate tool or its Facing field. The layout
  cannot turn a room, so the room's copy is turned instead. Each part of
  its model is turned round the model's origin, and its walkmesh is turned
  round the room's old place, then moved. The model's vertices, its MDX
  and its lightmaps stay as they are, so a turned room is lit as it was.
  `kjk-map.toml` keeps a turned room's `yaw` in degrees. KOTOR 2's rooms are listed the same way:
  its layouts and room models are in the game's shared data
  (`chitin.key`), as KOTOR 1's are, and a TSL new map of Peragus's rooms
  plays (checked on 2026-11-21).
- **Seams.** Two rooms are walked across where an edge of one's floor lies
  on an edge of the other's (`docs/NAV.md`, room seams). "Snap to seam"
  moves the selected room by the shortest way, 1.5 m at most, that puts an
  edge of its floor on an edge of the same length of another room's. With
  snapping on, a room placed or let go after a drag meets the nearest seam
  by itself.
- **The entry.** The outliner's Entry is where the player starts: a yellow
  map marker that moves and turns like an object.
- **Jedi Academy rooms.** The Rooms tab also lists every room cut from a
  Jedi Academy level, in this project or in any other ("Jedi Academy
  rooms in a new map" below). Each is shown as its level and its name,
  such as "t1_sour hangar (Jedi Academy)". It is placed, moved and turned
  as a KOTOR room is.

A room's walkmesh is in the coordinates of the area it was made for, so a
room placed anywhere else is copied: its model under the name
`<map>_<NN>` (`kjedemo_01`), and its walkmesh moved by how far the room
moved (`level_edit::map`). The editor makes the copies in memory as rooms
are placed, so the viewport and its collision show the map as it is.

A room placed more than once in a map gets its own lightmaps in each
copy after the first. Each such lightmap is a copy of the room's own,
named `lm` and 14 letters and digits. A bake writes one picture for each
lightmap, so without this every copy of the room showed the light baked
for one of them. The first copy keeps the room's own lightmaps, so a
bake kept before stays right for it.

Saving a new map writes, besides the files of every project, its
`kjk-map.toml` (its title, base, rooms and entry), its area's `.are`, and
its module, `modules/<name>.mod`: `module.ifo`, the area's layout and
visibility (every room sees every room), and the rooms' copies. While the
project is active, its modules are in the install's index (`vfs::project`),
so `kjk --project NAME play --stage NAME` plays the map like any module,
and the picker lists it.

## Lights

The fitted lights (`game::fitted_lights`, `docs/LIGHTING-PLAN.md`) put a
light at every lamp the level art shows, from the rule data of
`data/lights/`. The editor shows them live and edits the lights placed by
hand.

- **The Lighting menu** selects how the viewport lights the rooms: **Original** (the
  stored lightmaps), **Live lights** (half the stored light and the fitted
  lights, as `KJK_FITTED_LIGHTS=on` plays), **Lights only** (none of the
  stored light, so each light's pool shows on its own) and **Baked** (a
  bake of `kjk detail-bake`, selected from the bakes `tools/light-kinds`
  made of the area). The scene is drawn again in the mode selected.
- **Show lights** (F4) draws every light as a sun in its color: a large
  one for a light placed by hand, a small one for a light the game places
  at a fitting. The selected light shows its reach as three rings round
  it, one level and two upright, as wide as the light reaches. A light with
  a cone also shows a line the way it shines. The rings are drawn over the
  viewport, so selecting a light never draws the scene again. The outliner's Lights lists the lights placed by
  hand and the game's by where they come from: the glowing texture of
  their fitting, or `hidden lamp` for a room's hidden lamp.
- **A fitted light** is the game's and is not changed. Its details say
  where it comes from, its color, reach, cone and strip. "Duplicate as
  placed light" creates an editable copy of it.
- **A light placed by hand** is placed from the asset picker's Lights tab
  (a lamp that shines all ways, a spot straight down, a panel that shines
  one way, a strip), moved and turned with the gizmo (turning turns its
  aim about Z), copied and deleted, with undo. Its details set its color
  and strength, reach, cone, strip and the reason it is there.

- **A kind of fitting** is changed from one of its lights. A fitted
  light's details show its kind (its glowing texture, on rooms or on
  placeables): whether it is a lamp, its form, strength, reach, color
  and cone, and a reason. A change lights every lamp of the kind at once,
  in every level of the game, with undo. A room's hidden lamp has no kind.
- **Room brightness** (in the Lighting menu) is a window of the area's rooms
  with each room's level from its stored lightmaps, `Stored` (their mean)
  and `Lit` (the mean with each texel counted by its own level), about as
  `kjk detail-bake` measures them, and the level the bake aims the room at
  (`Target`). A target is set from the room's lit level, changed, or cleared, with
  undo. The window says how the module's bake is set in
  `bake.toml`.

### Whose the lights placed by hand are

A level's lights and lamps placed by hand belong to the project once the
project changes them.

- **Until then they are kjk's.** An installed level starts with the
  lights and lamps kjk's light data holds for it: the `[[placed]]` and
  `[[lamp]]` tables of `fittings.toml` whose `area` is its module. The
  light data is the folder `KJK_LIGHT_DATA` names, else the `data/lights`
  of the kjk checkout the editor was built in, else the copy built into
  kjk. The project's files hold none of them, so a later build of kjk
  with better lights for the level reaches the project.
- **A change makes them the project's.** A save at which the level's
  lights or lamps differ from the light data's writes all of them to the
  project's `kjk-area.toml`, as `[[light]]` and `[[lamp]]` tables under
  `own_lights = true`. They are then the level's whole list. `kjk play
  --project NAME` uses them in place of the light data's, and so does
  every editor, built from source or not. Changed back to what the light
  data holds, they are kjk's again and leave the file at the next save.
- **A new map's are always its own**, in its `kjk-area.toml`.

The Lighting menu says which of the two holds, and `lights_own` in the
agent link's `live.json` says it too.

### The project's kinds and room levels

The kinds of fitting and the rooms' bake levels follow the same rule as
the lights placed by hand. They are kjk's until the project changes
them, and the project's from then on.

- **A changed kind of fitting is the project's.** It applies to this
  project only. Every level the project plays takes it, and no other
  project or player does. Changed back to what the light data holds, it
  is kjk's again.
- **A level's changed room levels are the project's.** They are that
  level's whole list. A bake from the editor is then held to them, not
  to the light data's levels file or share.

A save writes both to `kjk-lighting.toml` in the project's folder. The
file has a `[[kind]]` table for each changed kind, in the layout of
`data/lights/<game>.toml` with the kind's reason, and a
`[levels.<module>]` table of each room's level. A project that changed
neither has no such file. `kjk play --project NAME` reads the project's
kinds in place of the light data's. The Lighting menu says what the
project keeps as its own, and `kinds_own` and `levels_own` in the agent
link's `live.json` say it too. An editor from a release package changes
and saves both, as an editor built from source does.

### Publishing to kjk's light data

**Publish to data/lights** (in the Lighting menu, `edit publish`)
is for whoever maintains kjk's own lighting of the games. It writes
everything of the project's lighting to the light data, where the
next build of kjk takes it for every player, and then saves the project
without it:

- the level's lights and lamps placed by hand, to `fittings.toml`. That
  area's tables are replaced and every other line of the file is left as
  it was.
- the kinds of fitting the project changed.
- the level's room levels.

Each change is a diff the lighting's maintainer reviews. Publishing needs
a light data folder: kjk built from source, or `KJK_LIGHT_DATA`. A save
alone never writes to the light data.

A published kind is written to the light data twice, so the two files agree:
its `[[kind]]` entry of `k1.toml` or `tsl.toml`, which the game reads, and
a `[[fitting]]` of `fittings.toml` with the same numbers and the reason,
which `tools/light-kinds/kinds.py` reads when it writes those entries
again. An existing `[[fitting]]` for the kind is changed in place, its
other fields kept. The published room levels are written to the module's levels
file (`levels/<module>.txt`), each line kept but the changed rooms'. A
module whose bake aimed at a share of each room's level is set to aim at
the file (`bake.toml`'s `levels`); a room the file has no line for keeps
the share's level in the bake.

### Lamps

A light placed by hand is invisible. A **lamp** is a light fitting that the
player sees: a model of the game drawn where the area had none. The fitted
lights light a lamp's glowing meshes as they light the area's own
fittings, by the kind its glowing texture names. A new lamp therefore
lights its surroundings as every other lamp of its kind does, and a change
to that kind changes the new lamp too.

Under Classic lighting the game does not draw the lamps that kjk's light
data holds for an installed level. Classic shows the level as the original
game draws it. A project's lamps are still drawn, because they are
part of the project's level. They give no light under Classic.

A lamp is one of two things:

- **A whole model.** A placeable's lamp model is drawn whole. Its glowing
  texture is read as a kind of fitting of placeables.
- **A light mesh.** One mesh of a room's model, such as a ceiling panel or
  a wall strip, is drawn alone. Its middle stands where the lamp is
  placed, and it keeps the way it faced in its room. Its glowing texture is
  read as a kind of fitting of rooms.

The asset picker's **Lamps** tab lists every lamp of the install. The
editor looks through every model that `placeables.2da` names and every
room of the install's layouts the first time the tab is shown, a few
models each frame. The tab says how far the look has got. A placeable model
is listed when one of its meshes glows with a texture that the light data
calls a lamp. A room's mesh is listed when it glows with a texture that the
light data calls a lamp on rooms. A room's row of equal panels is listed
once: a mesh with the same texture as one listed already, whose three
extents are the same to the nearest half meter, is left out. At most 4
meshes of one texture are listed. Each tile shows the lamp's texture and
the model it is from.

A lamp is placed by dragging it into the viewport or double-clicking it. It is
moved, turned, copied and deleted like an object, with undo. Its
details show its model and mesh, whether its texture is read as a room's
fitting or a placeable's (which can be changed), its pitch and roll, and
the reason it is there. The outliner lists the lamps under Lamps.

A lamp turns on every axis, unlike the games' objects. The area's
object list keeps a single facing for each of those, so the editor turns
them about Z alone. A lamp is kjk's own, so the Rotate tool shows three
rings for it, turning it about its own axes. A light mesh tipped against
a wall at an angle shows its lit face to the room, and its back, which
has no faces, lies against the wall. The **Pitch** and **Roll** fields set
the same turns by their numbers. Pitch tips the lamp's front down about
its own side. Roll turns it about its own front.

A lamp is drawn a little differently from the place it came from:

- A light mesh leaves behind the lightmap of the room it was taken from,
  which was baked for another place. It is lit at runtime as a placeable
  is.
- A light mesh that does not glow in its model's files glows fully, so it
  looks lit. Such a mesh was bright in its room only because of the
  room's lightmap.
- A lamp casts no shadow, so its own mesh never darkens its light.
- A lamp is not solid. Characters walk through it.

A level's lamps are kept as its lights placed by hand are ("Whose the
lights placed by hand are", above): kjk's until the project changes them,
then the project's `[[lamp]]` tables. The light data's lamps are
drawn in every scene of the module, including play without a project. A
project's are drawn in play with that project.

```toml
[[lamp]]
game = "k1"
area = "danm13"
model = "m13aa_01a"
mesh = "m13aa_01a_lamp2"
on = "room"
at = [102.5, 64.0, 4.2]
yaw = 90.0
pitch = 45.0
reason = "The corridor to the council chamber was dark."
```

`model` is the model's resref. `mesh` names the node of a light mesh and is
left out for a whole model. `on` says which kind of fitting the glowing
texture is read as (`room` or `placeable`). `yaw` is degrees from +X,
turning left. `pitch` and `roll` are degrees, and each is left out when it
is 0. The lamp is rolled about its own X first, then tipped about its own
Y, then turned by its yaw about Z.

### Bakes

**Bake lighting** (in the Lighting menu, `edit bake`) bakes the area's
lightmaps from its fitted lights as the editor has them, so lights can be
added, kinds and levels changed, and the area baked again until it looks
right. It does what `tools/light-kinds/bake.sh` does, with the editor's
own scene in place of a launch of the game:

1. The project is saved, so the project holds the editor's lights and
   lamps, and the light data its kinds and levels.
2. The scene's lights are written to a dump (`lights-<label>.txt`), as
   the game writes them for `KJK_FITTED_DUMP` under the live lights
   (`fitted_lights::dump_lights`).
3. `kjk detail-bake --gpu` runs on a separate thread, set as
   `bake.toml` sets the module (its sun, skylights and even light): a
   module with a levels file bakes once, held to it; a module with a
   share bakes twice, first to measure each room's level and then held
   to the share of it, at most its ceiling.

The editor keeps working while it bakes; the toolbar says how far the bake
is. A bake of the Dantooine enclave takes about 11 seconds, the Ebon
Hawk's two passes about 13. The bake lands where the scripts put theirs,
`target/light-kinds/game/bake-<module>/bake/<label>` in the kjk checkout
(the label is the date and time, ending in `ed`), with its dump, levels
and logs beside it. When it is done, the viewport shows it (Baked) and the
Lighting menu lists it first. **Toggle previous bake** (`edit bake
compare`) shows the newest bake and the one before it in turn. Walk takes
the bake shown.

### The project's bake

A bake from the editor is a trial: it lands in the kjk checkout, and the
next bake stands beside it. **Save active bake to project** (in the
Lighting menu, `edit bake keep`) makes the bake the Baked view shows the
project's. It copies the bake's lightmaps into the project's folder,
into `kjk-bake/<module>/`, in place of the bake kept before. A lightmap
is a `.klm` file, which holds linear light. A bake made before the baker
wrote `.klm` holds `.png` files, and kjk still shows it. The list of the
props the bake lit (`props.txt`) and the bake's light probes
(`probes-hybrid.bin`) are copied with the lightmaps.
The Dantooine enclave's bake is 110 lightmaps, about 3 MB.

**Play without a bake.** A level whose project keeps no bake of it is
still lit in play when its lights or lamps placed by hand are the
project's. That is every new map with lights, and a level of the game
once the project changed its lights. kjk then lights the rooms live from
those lights, as the editor's Live view does, and says so in its log. A
bake looks better and costs less to draw, so a finished level should
keep one. A level of the game whose lights the project did not change is
lit as the game stores it. `KJK_FITTED_LIGHTS` still chooses the lighting
when it is set.

**Shadows under a bake.** The characters' shadows are not baked. They
are drawn every frame and move with the characters, as they are under
Enhanced Lightmaps in the games' levels. Under a character's shadow,
a baked room keeps between 30% and 100% of its light. The share depends
on how much of the lamps' light the character blocks at that place. A
placeable does not shadow a light that stands inside it. In a bake, a
Jedi Academy prop does not shadow a light that stands on it or within
half a meter of it, such as a lamp set on a heater or in a brazier.

A kept bake does not follow the lights. A bake the editor makes notes
what it was made from: the level's lights and lamps placed by hand, its
sun, the kinds of fitting and room levels the project changed, and a new
map's rooms. Once any of these differs from the kept bake's note, the
Lighting menu says **The project's bake is older than the level's
lights**. **Re-bake & save** (`edit bake renew`) saves, bakes the
level as it is now, and keeps the new bake in place of the old one. A
bake kept before this version has no note and is never marked.

- **Play is lit with it.** `kjk play --project NAME` draws the level's
  rooms with the project's bake, as the editor's Baked view does. Every
  other level is lit as the game stores it. `KJK_FITTED_LIGHTS` still
  chooses the lighting when it is set, and a bake `KJK_DETAIL_BAKE` names
  is still used in place of the project's.
- **Classic lighting shows no bake.** With the options' Lighting at
  Classic, or with `kjk --lighting classic`, a project's bake and its
  live lights are not shown. The level is then lit as the game stores it.
  A bake and the live lights are made for Enhanced lighting, and under
  Classic the rooms showed half of their light or a bake that was too
  dark.
- **It travels with the project.** A copy of the project's folder has
  the bake, so a player with a release package sees it. A player with the
  SDK's package can also make a bake, because that package's
  `kjk` has `detail-bake`.
- **It is kept at once**, not at the next save, as a bake itself is made
  at once. It is not part of undo.
- **The editor offers it first.** The Baked view of a level whose project
  keeps a bake shows that bake when the editor opens.

**Remove project bake** (`edit bake drop`) removes it. The level
is then lit as the game stores it in play. `bake_kept` in the agent
link's `live.json` is the kept bake's folder, or null.

A kept bake is not made again when the lights change. After a change to
a light, a lamp, a kind or a room's level, bake again and keep the new
bake.

**Walk** (F7, in the Lighting menu) saves, then starts play's walk mode
(`kjk play --walk`) on the level, lit as the viewport is: with
`KJK_FITTED_LIGHTS` and `KJK_DETAIL_BAKE` set from the viewport, and
`KJK_LIGHT_DATA` set to the folder the lights were saved to.

What the editor needs of the game for this: the lighting mode can change
while a program runs (`fitted_lights::set_mode`, and
`KJK_FITTED_LIGHTS=lamps` for Lamps only), the bake shown can too
(`viewer::set_bake_folder`), the rule data is read from `KJK_LIGHT_DATA`
when it names a folder, and a program can set an area's lights placed by
hand (`fitted_lights::set_placed`) and a game's kinds
(`fitted_lights::set_kinds`). Lights placed by hand are matched to
the module play's scene is named for (`play pmbal in danm13`).

## The navigation mesh

The game's characters find their way over the navigation mesh, which play
bakes from the area's walkable faces (`docs/NAV.md`). The player walks on
the collision whatever the mesh holds. The toolbar's Nav switch (F3) draws
the mesh the way play bakes it, with the project's changes: each island in
its own color, a face under furniture in red, a face under a door or a
placeable in purple. The details panel then says how many faces, islands
and portals the mesh has, and how many faces are not reached from the
entry of a new map (else from the largest island). A character cannot get
to those.

A box's role (`level_edit::area::BoxRole`), selected in the details panel or
with `edit role`, says what it does:

| Role | Solid | The navigation mesh |
|---|---|---|
| Solid | yes | unchanged |
| Solid, walked on (`walkable`) | yes | its top joins the mesh, so characters walk over a platform, a step or a bridge |
| Nav blocker (`block`) | no | the mesh under it is cut away, so characters go round it |
| Nav floor (`floor`) | no | its top joins the mesh, as floor where the walkmeshes leave a gap |

The Collision shapes tab has a platform and a step that are walked on, a
nav blocker and a nav floor. A blocker cuts the faces along its outline,
seen from above (`collision_odyssey::footprints::cut`), and leaves out the
pieces within its height. `kjk-area.toml` writes a box's role as `role`;
a solid box has none, as before boxes had roles. Play, `kjk collision nav`
and the containment audit bake the mesh with the active project's changes
(`level_edit::nav`). An installed module without a project bakes as
before.

### Links between floors

The mesh joins two floors only where they share an edge. A ledge or a
platform a meter up is its own island, and the game's characters
have no way onto it. A **link** gives them one. A link is a pair of
points, where a character leaves the floor and where it lands, and it is
one of two kinds:

- A **jump** is crossed either way: up onto the ledge and back down, or
  across a gap.
- A **drop** is crossed downward only: the character steps off the edge
  and falls to where it lands.

With the Nav switch on, the details panel lists the project's links under
**Nav links**. **Add jump** and **Add drop** each take two
clicks on the floor in the viewport: where characters leave, then where they
land. Each link is drawn in the viewport as an arc from a ring where
characters leave to a dot where they land.

Each link is checked the way the containment audit moves a player
(`collision::jumps::link_lands`). A jump goes up as high as it needs to,
across, then down. It must reach no higher than a plain jump reaches,
1.68 m, and no farther than a plain jump carries, about 3.6 m. A drop
rises a step over the edge's lip, goes across, then falls. Both must meet
nothing on the way and land on floor a character can stand on, within
0.5 m of the link's end. A link that passes is drawn green and marked
"Valid". One that fails is drawn red and marked "Blocked", with the
reason under it. The mesh also leaves out a link with an end over no
floor, and a link whose ends are on one island already. The Navigation
facts then say how many of the faces not reached on foot the links lead
to.

A character takes a link only where no way leads on foot, so every walk
that works today is the same with links. It walks to where the link
leaves, then jumps toward where it lands (a drop's walker walks off the
edge), and plans on from where it lands (`sim::walk`). The project keeps
its links in `kjk-area.toml` as `[[link]]` tables, each with its `kind`
(`jump` or `drop`), `from` and `to`. Play, scripted moves, followers and
fighters chasing a foe all use them. `kjk --project NAME collision walk
GAME MODULE --from X,Y,Z --to X,Y,Z` walks one character between two
points for real, across the links, and says where it arrived.

## Many objects at once

Several things can be selected at once: objects, Jedi Academy props,
collision boxes, lamps and lights.

- **Ctrl+click** in the viewport or in the outliner adds an object to the selection, or removes a selected one from
  it. The last one added is the
  one whose details show.
- **A drag from an empty part of the viewport** selects everything whose
  marker lies in the box it draws. With Ctrl held, the box adds to the
  selection.
- The outliner marks every selected row, and the details panel says how
  many things are selected.

With several selected, the gizmo stands in their middle. The Move tool
moves them all by the same amount. The Rotate tool turns them all round
their middle: each one moves round it and turns as much, but a trigger's
or an encounter's outline only moves. Ctrl+D copies them all in place,
and the copies are then selected. Delete deletes them all. Each of these
is one edit, and one undo reverts all of it.

**Ctrl+C** copies what is selected to the clipboard, and **Ctrl+V** in
another editor, or in the same one, pastes it with its middle where the
viewport looks at the level. A copy holds each object's entry as the level
has it, the templates the objects use (the project's and the game's),
and the props, boxes, lamps and lights. A paste is one edit, and what it
pastes is selected. A template the level being pasted into reads the same
already stays out of the project. A template whose name the level uses
for something else is pasted under a new name, `kje`, a number and the
name, and its objects point to it. A copy from KOTOR 1 is not pasted into
a TSL project, or the other way round.

A copy does not carry the scripts and conversations its templates name.
A creature copied out of a module whose own archive holds its
conversation or its own script has none of them in another module.
Its fields then show those names in orange, and the project can be given
its own scripts and conversations of those names.

## The sun

Many areas have a sun: a light in one of the rooms' models that reaches
100 m or more, far over the level. The Dantooine courtyard's stands about
416 m from the level's middle and reaches 2000 m. kjk casts daylight's
shadows from it.

**Sun** at the top of the outliner selects it, and so does its marker, a
sun drawn 40 m from the level's middle the way the sun stands from it.
Its details show where it stands, seen from the level's middle:

- its **bearing**, degrees from east turning left;
- its **height**, degrees over the horizon;
- its **color**, its **brightness** (its color times this) and its
  **reach** (100 m or more).

The Rotate tool turns it round the level's middle, its height kept. It is
not moved, copied or deleted. A change makes it the project's sun, which
play uses in place of the game's. **Reset to default sun** gives the game's
back. A level with no sun can be given one with **Add sun**, which
starts 500 m over the level's middle. The project keeps it in
`kjk-area.toml` as a `[sun]` table: `at` (where it stands, meters),
`colour`, `multiplier` and `radius`.

The sun lights the characters, placeables and doors, and casts their
shadows. The rooms keep the light stored in their lightmaps, so the
ground and the walls do not change with it until the area is baked again
(`kjk detail-bake`).

**Bake lighting** bakes with the project's sun when the module's entry in
`bake.toml` sets none, which is so for every new map. The bake takes the
way to the sun from the middle of the level's floors. A surface that
faces the sun takes the light the sun gives a character there: its
color times its brightness, falling off over the distance as a lamp of
the game does. A surface that sees the whole sky takes half of that. The
sun's shadows are as sharp as those of most of the games' suns in
`bake.toml` (0.01 radians across half the sun). Before, a new map's bake
had no sun at all, and a snowfield came out of it an even gray. A weak
sun gives a bake with soft shadows. A stronger one gives the rocks a lit
side and a shaded side, and long shadows on the snow.

## How props are lit

A KOTOR room is lit by its lightmaps, which a Jedi Academy prop does not
have, and the area's ambient light alone leaves a prop nearly black. So a
prop is lit by the room's light where it stands.

- **Under Classic lighting**, a prop glows with the light from above that
  the area's light probes read off the lightmap of the floor round it, in
  the room whose floor lies under it. The probes are the ones the game
  makes when an area loads to light characters and placeables. A prop on
  a dark ship's deck therefore stays dim, and one in a bright courtyard is
  lit as the courtyard is. In the Ebon Hawk a crate glows with 0.20 of
  its texture's color, and on the open ground of Dantooine's courtyard
  with 0.30. Before, every prop glowed with a fixed 0.45.
- **With the live fitted lights**, the glow is half of that, as the rooms
  keep half of their stored light, and the fitted lights light the prop
  too. With the lamps alone it has no glow at all.
- **Under Enhanced lighting**, the probes light a prop as they light a
  placeable, from each side, and the prop does not glow, so the room's
  light is not counted twice.

A prop where no probe with light is near, such as one in an area whose
rooms have no lightmaps, keeps the old fixed glow of 0.45 of its
texture's color.

The light is read a meter over the floor under the prop, where the
probes stand, however high the prop is. A prop with no floor within 3
meters under it, such as a rock on an outcrop whose top is not walkable,
reads the light of the floor straight under it, however far down, and
else that of the nearest floor round it. A rock stacked on others used to
be read at its own height, found no probe that high, and glowed with the
fixed 0.45, much brighter than the rocks round it.

**A prop in a room cut from a Jedi Academy level** is lit as Jedi Academy
lights it, by that level's light grid. Every Jedi Academy level stores a
grid of light through its space: at each place an ambient light, a
directed light and the way the directed light comes from. kjk reads the
grid where the prop stands in the level, and shades each corner of the
prop with the ambient light and the directed light by how much the
corner faces it. The light is kept as a small lightmap of the prop's
own, as the level's own models are kept in its rooms. Such a prop does
not glow. So a rock in a shadowed hollow of Hoth is dark, a rock in the
open is bright, and each side of a rock is lit by the way it faces. The
probes' glow above is for props in KOTOR rooms, and for a prop whose Jedi
Academy level was not built.

**Under a bake** (the Baked view, and play with a kept bake) the rooms
show the bake's light, which replaces Jedi Academy's own. The bake lights
the props too. Each prop is part of the bake's scene: it casts shadows on
the rooms and on the other props, from the sun and from every light, and
the bake lights it as it lights a room, with bounced light. Each prop
gets its own lightmap, and the viewport shows it as it shows the rooms'
bake. So a rock is as light as the snow beside it, its side away from the
sun is in shade, and the snow behind it lies in its shadow. The bake
lists the props it lit, with where each stood, in `props.txt` beside its
lightmaps.

A prop added, moved, turned, scaled or given another model since the bake
is not in it. Until the next bake such a prop takes its light from the
light probes, which read the baked lightmaps. Each corner of the prop
reads the probes at its own place, seen from above, and takes the light
of the probe's side it faces: east, west, north, south, up or down,
weighed by how much it faces it. A corner whose reading is less than 35%
as bright from above as the prop's other corners read a pocket under an
overhang or between rocks, and takes the reading at the prop's own place
instead. A prop read at one place took one reading for all of it, and
four rocks within 5 meters of each other read 0.81, 0.14, 0.82 and 0.27.

A bake with light probes of its own (`probes-hybrid.bin`) lights such a
prop another way. Those probes hold the bounced light alone. kjk adds
the direct light of the lamps and the suns live, as it does for a
character or a placeable. So the prop gets no lightmap from the probes,
and kjk lights it as it lights a placeable that the bake did not light.

A prop whose lightmap stands for the room's light, from the bake, the
probes or a Jedi Academy level's light grid, takes the light a room's
surface takes and no more. The lamps of the area's light list and its sun
are not added on top, under either lighting option, and under a bake the
fitted lights are not added either, because the bake holds them. A
lightsaber's, a blaster bolt's and Force lightning's light still light
it.

In a room cut from a Jedi Academy level, the probes read the room's
lightmap at its full size. That lightmap is one atlas of the level, and
much of Hoth's snow has a block of only a few texels in it. Read smaller,
as a KOTOR room's lightmap is read, the blocks blurred together, and
rocks on snow lit at 0.8 to 1.0 read about 0.1 and looked black. A prop
can still be dark where the level itself is: the snow under a large rock
may hold a corner that Jedi Academy lit in shadow.

**Light on a Jedi Academy room's vertex-lit surfaces.** Jedi Academy
lights much of its ground, Hoth's snow among it, by the corners of its
triangles and not by a lightmap. kjk gives each such triangle a square
block of the room's lightmap, about one texel for every 2 meters of its
longest side, from 2 to 32 texels a side. The block holds the corners'
light spread across it, so the room looks as it did. A bake then has a
texel about every half meter on that ground, 4 to each stored texel.
Before, every such triangle had 2 by 2 texels whatever its size, and a
lamp's pool in a bake broke at the edge of each triangle of the snow.
The live view did not show it, because it works the fitted lights out at
every point of the screen. The room's lightmap stays within 2048 rows,
so its bake stays within 8192, the most many graphics cards take. Once
the blocks reach that, each further triangle gets 2 by 2 texels. Hoth's
first room takes 903 rows, and its bake about a minute where it took 16
seconds. The lightmap's name changes with its layout, so a bake made
before this change no longer applies to the room. Bake the level again.

## Several levels in one project

Every module of KOTOR holds one area, so a level is a module and its area.
A project of the install can edit several levels, such as the Jedi
enclave on Dantooine (`danm13`) and the courtyard outside it
(`danm14aa`). Each level keeps its own objects, Jedi Academy props,
collision boxes and settings. The templates, scripts and conversations
are the project's, shared by all its levels. Play applies every level's
changes wherever that level is loaded: its objects, its props, its boxes
in the collision, and its boxes' changes to the navigation mesh.

The editor edits one level at a time. **File > Project levels**
lists the project's levels. A click on one first asks whether to save the
changes not saved yet, then opens the project on that level. **Add level** lists the
install's modules, with a filter. A click on one adds it to the project,
made from the install's area, and opens it. A level whose doors and
triggers the project had already changed (`others`, in "Doors and the
ways between levels") keeps those changes when it becomes a level.
`kjk-sdk GAME MODULE --project NAME` does the same: it opens the
project on that level, and adds the level first when the project does not
have it.

**An adventure of several maps.** A project can hold several new maps and
levels of the game together. This is how an adventure is built: a few new
maps that lead to each other, and a level of the game with the way in.

- **File > New map...** adds a new map to the project and opens it. The
  home level's map file is `kjk-map.toml`. A further map's is
  `kjk-map-<area>.toml`. Each map's module is written to
  `modules/<module>.mod` in the project's folder.
- **Add level** adds a level of the game to a project of new maps, as it
  does to any project. The way in is then placed in that level itself,
  with the level in view: a door or a trigger whose link names the new
  map.
- **A link names any level of the project.** `edit link MODULE [TAG]` on a
  door or a trigger takes a new map of the project as it takes a level of
  the game. The map must be in the project first, so the ways between
  maps are made once every map exists.

The benchmark `tools/level-editor/three-maps/build.py` builds such an
adventure: a hub and two wings as new maps, and Dreshdae with the way in.

## Where projects live

A project is a folder in `projects` in kjk's own folder, beside the saves:
`%APPDATA%\kjk\projects\NAME` on Windows, `~/Library/Application
Support/kjk/projects/NAME` on macOS and `~/.config/kjk/projects/NAME` on
Linux. `KJK_HOME` moves kjk's folder, and `KJK_PROJECTS` names another
folder for the projects alone. A name is 1 to 64 letters, digits, `-` and
`_`.

The folder holds these files.

- `project.toml` names the game, the first level's module and area, and
  the kjk that wrote it. `levels` lists the project's further levels, each
  as `[module, area]`.
- `AREA.git` is the area's object list as the editor changed it. It is a
  KOTOR file, and the original games could read it.
- `kjk-area.toml` holds what only kjk understands: the Jedi Academy props
  and the collision boxes. The original games never read it. Each further
  level's is `kjk-area-AREA.toml`.
- `kje1_metalbox001.utp` and the like are templates of the project's
  (below, "An object's behavior"). They are KOTOR files too.
- `NAME.nss` files are the project's scripts, and `NAME.ncs` each one
  compiled (below, "The project's scripts").
- `AREA.are`, for an installed area whose settings the project changes:
  its fog, ambient light and scripts (below, "This level's settings"). A
  new map's is always there.
- `OTHER.git` for each area of another module whose doors or triggers the
  project leads elsewhere, listed in `project.toml` as `others` (below,
  "Doors and the ways between levels").

A prop is stored as the path of its model inside Jedi Academy's archives.
The project never holds a copy of a Jedi Academy file, so anyone who plays
an area with props needs Jedi Academy installed.

## How a project reaches play

When a run starts with `--project`, kjk opens the project before it reads
any install (`level_edit::active`).

- The project's folder becomes the highest layer of the install's files
  (`vfs::project`). It sits over `override/` and over every Steam Workshop
  item. So the project's `.git` file replaces the module's own, as a mod's
  file in `override/` would. Only the folder's top level is read, and only
  files named as a KOTOR resource type.
- The collision boxes and the solid props join the area's collision
  (`collision::clip_file::Added`). They are added to the module's clip file
  (`docs/COLLISION.md`) as solid brushes of material 0. A box is one convex
  brush. A prop adds each triangle of its model as a slab, as a room's
  triangle is. Both are solid for every body and every shot.
- The props are drawn in the area's scene (`game::project_props`).
- The area's baked collision in the store is keyed by the project's
  digest, so a project's area is never taken for the module's own.

Without `--project` none of this happens, and kjk reads, builds and plays
every module as before. The sim's hash does not move, and no format
changes.

## An object's behavior

The games make the objects of an area in two ways.

- **Most kinds are made from a template**: placeables (`.utp`), creatures
  (`.utc`), triggers (`.utt`), sounds (`.uts`), encounters (`.ute`) and
  stores (`.utm`). The area's object list gives such an object a place and
  names its template, and the games read nothing else from the list for it
  (`asset_odyssey::module`, `as_placed`). A trigger's and an encounter's
  outline, and an encounter's spawn points, are the list's too. A
  trigger's own tag, where the list gives one, is kept.
- **Doors and waypoints are read whole from the area's object list.** A
  waypoint's tag, name and map note, and a door's tag and scripts, are the
  list's own.

The template, or for a door or a waypoint the list's entry, says what the
object does:

- its tag, which scripts find it by: a companion arrives at the waypoint
  of a tag, a script opens the door of a tag;
- the scripts it runs on each event: a placeable's `OnOpen`, `OnUsed`,
  `OnHeartbeat` and the rest, a creature's `ScriptHeartbeat`,
  `ScriptOnNotice`, `ScriptDeath` and the rest, a KOTOR 1 trigger's
  `ScriptOnEnter` and `ScriptOnExit`;
- for a placeable, whether the player can use it (`Useable`) and whether
  it is a container (`HasInventory`);
- for a placeable, the items it starts with (`ItemList`).

This is why a container the game placed opens and one placed from a
generic template may not. The Ebon Hawk's metal boxes are made from the
module's own `metalbox001`, which can be used and holds items. The
install's `plc_footlker` is a footlocker for decoration: it cannot be used
and holds nothing.

The details panel's Behavior section shows the selected object's template,
its tag, its scripts, and a placeable's two flags and items. Each can be
changed there.

- The tag is typed into its field.
- A script's name is typed into its event's field. The fields are the
  events the template or the entry names; the games' templates name every
  event of their kind, empty or not. An event they do not name is one the
  games never read, and is refused. While a field is
  typed in, the install's compiled scripts that match are listed under the
  section, to click. A name the install has no compiled script of is shown
  in orange; it is kept, for a script that comes later.
- "Usable" and "Container" set the placeable's `Useable` and
  `HasInventory`.
- An item is added by its template's name (`.uti`), with matches listed as
  for scripts, and removed with its Remove button.

A door's and a waypoint's tag and scripts, and a trigger's tag, are
changed in the area's object list itself. Any other change to an object made
from a template copies the template into the project first, under a new
name: `kje`, a number, and the template's name, cut to 16 characters
(`kje88_metalbox00`). The numbers are the project's. The editor makes
a series from 1 to 250 out of the project's name, and gives the project's
copies only the numbers that leave that series when divided by 251: 88,
339, 590 and on for the series 88. Two mods then bring no file of the
same name, which matters because the games read one file of a name. The
scripts of logic blocks (`kjb_N`) are numbered the same way. A project
made before this keeps the names it has. The object is pointed at the
copy, and the copy is
changed. Later changes change the same copy. Duplicates of an object share
its copy. A change to one object whose copy other objects share gives it its own copy
first. A copy no object uses any more (an edit undone)
leaves the project, and leaves the folder at the next save. Every change is
one edit, undone and redone as the others are.

Play makes the object from the copy, which the project's folder holds over
the install's files. Nothing else in kjk changes for this.

A companion's place is an example. In the Ebon Hawk, each companion stands
at a waypoint whose tag names them (`pebn_carth`, `pebn_bastila`). A third
place is made by copying a waypoint (Ctrl+D), moving the copy, and typing
its new tag, or by placing a waypoint from the asset picker's Waypoints tab
and typing its tag.

### What a script does

Each script in the Behavior section has a View button. It opens the script
viewer at the bottom of the details panel, which has three tabs.

- **Source** shows the script's source (`.nss`), colored, where the
  install has it. KOTOR 1's install holds the source of most of its
  scripts in `chitin.key`. A script the install has compiled only (most
  of a module's own) is read back into source by kjk's decompiler
  (`script_ncs::decompile`). The viewer shows that source only when it
  compiles back to the script's own bytes. A compiled script keeps no
  names or comments, so its functions, variables and constants are named
  by their type and order (`sub1`, `nLocal1`), and a comment at its top
  says so. **Edit copy in project** works on it as on any source.
- **Summary** reads the compiled script (`.ncs`). It lists the engine
  routines the script calls, each with its prototype from the game's
  `nwscript.nss` and how many times it is called, and the strings the
  script uses: tags, templates and the names of globals. A module's own
  scripts are often shipped compiled only, and the summary tells what such
  a script does at a glance.
- **Listing** is the compiled script's whole listing, from kjk's
  disassembler (`script_ncs::disasm`).

The viewer says which layer each file came from: the project, a module or
the install. A script with no source opens on its summary. The viewer
reads a script once and keeps it while the editor runs, and reads it again
after the project's scripts are compiled. The project's script is read
from its folder each time, so one written since the editor opened shows.

### The project's scripts

A project can bring its own scripts. Each is a `NAME.nss` file at the
top of the project's folder, its name 1 to 16 lowercase letters, digits
and `_`, written in the script viewer or in any text editor. Every save
compiles each one that has a
`main` or a `StartingConditional` to `NAME.ncs` beside it, with kjk's
compiler (`script_ncs::compile`, `docs/SCRIPTS.md`). Play and Walk save
first, so they always run what the source says. A file of functions alone
is an include: the scripts that `#include` it are compiled with it, and so
are the install's includes (`k_inc_generic`, `k_inc_debug`). The routines
are the game's, from its `nwscript.nss`.

A script is given to an object as any other, by typing its name into an
event's field. The project's folder is the highest layer of the install's
files, so a script named as one of the game's runs in its place.

A script with a mistake is not compiled. The save says so with its file
and line (for a `;` left out, `kje_broken.nss line 4` and the word it
is missing before), the script viewer shows it in red with its line's
number, and the `.ncs` it had stays as it was. `level_edit::scripts` does
the work.

### Writing a script in the editor

The script viewer is also where a script is written, so that the loop of
writing it, giving it to an object, compiling it and trying it stays in
the editor.

- **Scripts** in the toolbar lists the project's scripts, each opened
  in the viewer, and creates a new one from the name typed: **New** creates a
  `main`, run on an event, and **New condition** a `StartingConditional`,
  which answers `TRUE` to show a conversation's line. A new script starts
  from a few lines that tell the player it ran.
- A script of the install opens read only, with **Edit copy in
  project**. The copy is the project's from then on, and once saved it
  runs in the place of the install's script of that name.
- The Source tab of a script being written is an editor: colored as the
  viewer colors source, its lines numbered, a mistake's line in red.
  Ctrl+S saves the scripts while it has the keys, and the editor's own
  keys are off meanwhile. A script changed and not saved counts as a
  change, so leaving asks first.
- **Save** writes the scripts changed to the project's folder, and
  **Compile** writes and compiles them all.
- **Try for** saves the project, compiles, and runs the script once in the
  module installed without a window (`kjk try-script`, in the `kjk` of
  the SDK's package and in a build from source), for the
  selected object (as `OBJECT_SELF`, by its tag) or, with
  nothing selected, for the player. It then steps on 3 s, for what the
  script delays. The Try tab shows what the script did from the run on:
  each routine called with its arguments and what it gave, what was said
  to the player, faults, and scripts named that the module does not have.
  The script's own run and the code it deferred are in bold. A script it
  started with `ExecuteScript` is faint. The module's other scripts go on
  running meanwhile, and one line says how many lines of theirs were left
  out. A try takes a few seconds, most of them the module's install. A
  script that does not fit the games' code page is written with `?` in
  place of each character it lacks, and the editor says how many.
- **Assign to** lists the selected object's events. One clicked gives it the
  script, as typing its name into the event's field does.
- **Undock** opens the viewer in its own window over the viewport, with
  room to write, and **Dock** puts it back under the details.
- While writing, the routine or constant the cursor stands in is looked
  up under the text: its prototype, and what `nwscript.nss` says of it
  (the comment over its prototype, `script_ncs::catalog::notes`). The
  routines and constants that begin the name being typed are listed
  there too, and Tab takes the first.

### Debugging a script

**Debug for** tries the script as Try does, and records the run line by
line: a stop at each source line the script starts, with the functions
called to get there, the locals living there and the script's globals
(`kjk try-script --debug`). The Debug tab steps through the stops,
forward and back, and **Continue** goes on to the next stop at a
breakpoint. A click on a line's number in the gutter sets or clears a
breakpoint (a red dot), and the stop shown is marked there with an arrow.
The run is over before it is read, so stepping back is as cheap as
stepping on; locals of deferred code (`DelayCommand`'s) are not shown.
The compiler writes the notes a run is read with (`NAME.ndb`, beside the
`.ncs`).

### Logic blocks

An object's behavior on one event can be selected from a list rather than
written. **Blocks** beside an event's script field shows its blocks, run
in order from the top: open, close, lock or unlock a door, start a
conversation, tell the player something, set a global number or boolean,
give the player an item, credits or experience, add a journal entry,
turn a creature hostile, remove an object, take the party to a module,
make a creature play an animation, and guards that stop the rest: only the first time, only if a global
number or boolean is a value, only if the party carries an item of a
tag. A door that a key opens is made with the last one: the door is
locked and takes a key (`Locked` and `KeyRequired` set to 1), and its
`OnFailToOpen` event has three blocks: `if_has_item` with the key's tag,
`unlock` with the door's tag, and `open_door` with the door's tag. A global is selected from `globalcat.2da`'s:
a global the table does not declare is not kept by the games or by kjk.

**Play animation** makes the creature of a tag (or the object running the
script, left empty) play an animation, as a script's
`ActionPlayAnimation`. The animation is picked from a list: a body's new
clips first, such as a wave made in Blender ("Clips in the game"), then
each of the scripts' animations, such as Bow or Looping talk normal. The
seconds are how long a looping animation plays, in whole seconds. An
animation that plays once plays to its end.

The blocks are written as a script of the project (`kjb_N.nss`) whose
header lists them, compiled when the project is saved and tried as any
script; the header is what the editor reads them back from, so the
script holds them and nothing else does. An event that runs another
script offers to replace it with blocks, leaving the old script as it
is. Editing a script of blocks by hand drops its header, and the editor
then shows it as a script written by hand. `level_edit::blocks` does the
work.

### What an object's scripts name

An object acts on another object through a script. A terminal's
conversation runs a script, and the script finds the turrets by their
tag. Nothing else ties the terminal to the turrets: the level's object
list does not say that the one acts on the others. The editor reads the
links out of the compiled scripts and shows them.

A link runs from an object that runs a script to an object that the
script names by its tag. The editor looks through every script an object
runs: the script of each of its events, and the scripts of its
conversation. A conversation's scripts are the script of each line and
each reply, each condition, and the two scripts run as it ends. The
editor takes every text a compiled script holds, and finds the objects of
the level that carry that text as their tag. Tags are compared without
case, as the games compare them.

The links show in four places.

- **The details panel.** Under the selected object's behavior, **Linked
  objects** lists the objects its scripts name, and the objects whose
  scripts name it. Each row gives the other object's tag, its kind and
  its number, and then where the script hangs and the script's name, such
  as "the conversation kjd1_infoterm, reply 0 runs kjk_hoth_turrets". A
  click on a row selects that object. Each list shows 12 rows at most and
  says how many more there are.
- **The viewport.** A line joins the selected object to each linked object,
  and a ring stands round the other object's marker. A blue line with an
  arrow at the far end leads to an object that the selected object's
  scripts name. An orange line with an arrow at the selected object comes
  from an object whose scripts name it. The lines are drawn as far as the
  level reaches, also to an object too far away for its marker to show.
- **The conversation window.** A row whose script names objects of the
  level says so after the script: "runs kjk_hoth_turrets, which names
  G_TURRETBL005, G_TURRETBL006".
- **The agent link.** An object's details hold the same lists under
  `links` (`docs/LEVEL-EDIT-AGENT.md`).

The links are found again after every change of the project and after
every compiling of its scripts. They are read from the compiled scripts,
so a script that was written and not compiled yet shows the links of its
last compiling.

Three kinds of script show no link.

- A script that finds its objects without a tag, such as one that goes
  through every creature of the area.
- A script that puts a tag together from parts as it runs.
- A script that another script starts. Only the scripts an object runs
  itself are read.

A script that names its own object's tag makes no link from the object
to itself. `level_edit::links` finds the links, and the editor's `links`
shows them.

## Doors and the ways between levels

The asset picker's Doors tab places doors from the install's door
templates (`.utd`), each drawn with its model. A door is read whole from
the area's object list, so its tag, lock and scripts are its entry's.

A door or a trigger can lead somewhere. The details panel's **Leads to**
sets the level (any installed module, or this one) and where to arrive in
it: a door or a waypoint of that level's entry area by its tag, or the
module's entry. It writes the entry's `LinkedToModule`, `LinkedTo` and
`LinkedToFlags`. kjk takes any door or trigger whose link names a module
for a way out: a door when it is used, a trigger when the party walks into
it. A trigger needs no transition template for kjk.

**Entrances from other levels**, shown when nothing is selected, lead a door
or a trigger of another module's entry area here: select the level, the door
or waypoint of this level to arrive at, and Lead here on one of its doors
or triggers. The project keeps a copy of that area's object list with the
change (`Project::others`, saved as `OTHER.git`), and the project's folder
being the highest layer of the install's files, kjk plays it wherever that
area is loaded while the project is played. So one project carries a new
map and the way into it from the story: the Ebon Hawk's exit trigger
(`ebn12_ebonexit`) led into a new map takes the party there from the Hawk.
Give back drops the copy, and that area's doors lead where the game has
them again. The project's area is changed in its own list instead.

## Creatures, stores and encounters

A creature, a store and an encounter have more in their templates than
scripts. The Behavior section shows these fields under the scripts. A
change to one of them copies the template into the project first, as any
other change to a template does. Each field here is one kjk reads when it
makes the object, so every change shows in play.

A creature's fields:

- **First name** and **Last name**. The game's names come from its talk
  table. A name typed here is kept in the template itself, with no
  talk-table line, and kjk shows it as it shows the game's names.
- **Statistics**: its appearance (its model, size and speed), its faction,
  its race, its six ability scores, its hit points, its Force points, its
  natural defense, its challenge rating, its speed, how far it sees and
  hears, and its alignment. Four check boxes make it a plot creature that
  takes no damage, stop damage at 1 hit point, let its weapons be knocked
  away, and keep its body where it fell. The appearance, faction and race
  are selected from a list of the game's rows (`appearance.2da`,
  `repute.2da`, `racialtypes.2da`), with a filter.
- **Classes and Force powers**: up to three classes, each with its levels,
  and the Force powers each class knows. A class is selected from
  `classes.2da` and a power from `spells.2da`. A power's button takes it
  away.
- **Feats**, selected from `feat.2da`. A feat's button removes it.
- **Skills**: the rank of each of the 8 skills.
- **Equipment**: the item in each slot (head, body, hands, both hands, both
  arms, implant, belt, and a creature's own claws, bite and hide). An item
  is typed by its template's name, and the install's items that match are
  listed to click. An empty field leaves the slot empty.
- **Inventory**, added and removed as a placeable's are. **Droppable**
  makes an item drop when the creature dies.

A store's fields:

- its **Name**;
- **Prices**: what it charges for an item and what it pays, each as a
  share of the item's value (100 is the value), and whether it sells,
  buys, or both;
- **Store stock**, added and removed as a placeable's are. **Never runs
  out** keeps an item in stock however many are bought.

An encounter's fields:

- its **Name**;
- **Spawning**: whether it is active, its difficulty, the most and the
  fewest creatures it spawns, whether only the player's party sets it
  off, whether it resets and after how many seconds, how many times it
  spawns again, and its faction. An encounter resets only when both
  **Resets** and **Repeatable** are on.
- **Creatures it spawns**: each creature's template, the challenge it
  counts for, and **Unique** for a creature it spawns once at most. A
  creature added takes its template's challenge rating.
- **Spawn points**: the places its creatures appear, and the way each
  faces. With none, they appear where the party walks in. Each point is
  set by its numbers or removed. **Place spawn points** adds a point at
  each click on the floor in the viewport, until Enter or Escape. A selected
  encounter shows its spawn points in the viewport as pink rings, each with a
  line the way it faces.

New encounters are placed from the asset picker's Encounters tab. A new
encounter gets a square outline 2 meters wide and no spawn points.

## Templates of the game's other levels

A level reads the game's shared templates and the templates in its own
files. Many creatures, sounds and stores are in one level's files only.
The creatures of Korriban's tombs are an example. A new map has no files
of its own, so it reads only the shared templates.

The editor looks through every level of the game the first time it is
asked for such a template. This takes a few seconds. After that,
`edit add KIND NAME` takes a template that only another level has, and
copies it into the project. The copy brings what the template names and
the edited level does not have:

- the items the creature, the placeable or the store carries,
- its conversation,
- the creatures of an encounter,
- the compiled scripts of all of these.

The template, the items and the conversation become the project's,
and one undo removes them again with the object. The compiled scripts
are written to the project's folder as the game has them, and an undo
leaves them there. The editor says what it copied and from which level.

In the window, the asset picker's **Other levels** check box adds these
templates to the list, each with its level after its name. Over the
agent link, `catalog.json` lists them with the name the game shows and
the level they are in.

A door and a waypoint are read whole into the level, so no template is
copied for them. Models and textures that only another level's files
hold are not copied.

`edit item new NAME BASE` also takes a base item that only another level
has.

**A creature made tougher.** `edit fights like TEMPLATE` makes the
selected creature fight as the creature of that template does. It takes
that creature's classes with their levels and Force powers, its feats,
skills and special abilities, its six attributes, its hit points and
Force points, its saves, its natural armor and its challenge rating.
It keeps its own name, look, faction, scripts and equipment. `TEMPLATE`
may be a creature of any level of the game. The message says the level
and the hit points the creature now has.

## A door's lock

A selected door shows its lock and its toughness in the details panel,
and `edit number LABEL VALUE` sets them. They are the door's own, kept in
its entry of the area's object list.

- `Locked` and `Lockable`: whether the door is locked, and whether it can
  be locked again.
- `KeyRequired`: Security cannot open it. Only its key or a script does.
- `OpenLockDC`: how hard the lock is to open with Security, from 0 to 255.
- `Plot`: the door takes no damage, so it cannot be bashed open.
- `Min1HP`: it is hurt down to 1 hit point and no further.
- `Hardness`, `HP` and `CurrentHP`: its toughness.

A door that only a puzzle opens has `Locked`, `KeyRequired` and `Plot`
all set to 1. A script then opens it, or the logic block that unlocks a
door.

## A project's items and quests

**Items.** A project creates a custom item as a copy of one of the
game's. `edit item new NAME BASE` copies the game's item `BASE` under the
name `NAME`. The copy keeps that item's kind, look and properties.

- `edit item name NAME TEXT` sets the name the games show.
- `edit item text NAME TEXT` sets its description. A datapad's text is
  its description.
- `edit item tag NAME TAG` sets the tag scripts find it by.
- `edit item number NAME LABEL VALUE` sets its worth (`Cost`), how many
  stack (`StackSize`), whether it can be sold or dropped (`Plot`), and
  whether it is known when found (`Identified`).
- `edit item drop NAME` removes it from the project.

A placeable, a creature or a store takes the item by its name, as it
takes any item (`edit item add NAME`). `edit item give NAME` gives the
item to the selected creature, store or placeable. A placeable that does
not hold items yet is made a container first. The item is saved in the
project's folder as `NAME.uti`.

`edit item find TEXT` lists the ten items whose name holds `TEXT`, the
best match first. It finds an item by its name as the game shows it,
such as "Energy Shield", as well as by its file name. It lists the
project's items too.

**What an item does.** An item's properties say what it does when it is
worn, wielded or used. A new item starts with its base item's properties.
Each property is a row of the game's table `itempropdef.2da`, such as an
attribute bonus or a limit to one alignment. Most properties have a
subtype, which says which attribute or which alignment. Most have a
value, which says how much. A few take a parameter as well.

- `edit item properties NAME` lists the item's properties among the
  messages, each after its place in the list, from 0.
- `edit item property NAME add ROW SUBTYPE VALUE [PARAM]` adds a
  property. `ROW` is the property's row of `itempropdef.2da`. `SUBTYPE`,
  `VALUE` and `PARAM` are rows of the tables that property names. A
  property without subtypes or without values takes 0 there. An item
  holds a property of one row and subtype once, so adding it again
  changes its value.
- `edit item property NAME remove N` removes the property at place `N`.
- `edit item property NAME clear` removes every property.

The editor checks each row against the game's tables and refuses one the
game does not have. Over the agent link, `properties` writes every
property with the rows of its tables (`docs/LEVEL-EDIT-AGENT.md`).

For example, a robe that only a dark side character wears, and that adds
3 to Wisdom:

    edit item new kje_shroud g_a_mstrrobe07
    edit item property kje_shroud clear
    edit item property kje_shroud add 43 3 0
    edit item property kje_shroud add 0 4 3

**The window.** The **Items & quests** button of the top bar opens a
window that lists the project's items and its own quests. An item's
name, description, worth and properties are changed there, and a
property is added with pickers that list the game's tables by name. A
quest's entries are changed and added there too. Every change in the
window is one of the commands of this section.

A new item is created at the foot of the window. Its **Base item** field
finds the game's item to copy by its name or its file name, as the other
search fields do ("Search-and-select fields", below). Once the item is
selected, the **Template ID** field is filled with a free name, `p_` and the base
item's file name, which can be changed. The window says what is still
missing before **Create item** can be pressed: an item to copy, a name, or a
name that no other item has. Each of the project's items then has a
**Give it to** button. It gives the item to the creature, the store or
the placeable selected in the level (`edit item give`).

**Quests.** The games keep every quest in one journal file. A project
that adds a quest keeps a copy of that file, `global.jrl`, with its quest
added.

- `edit quest new TAG NAME` adds a quest. The journal shows `NAME`.
- `edit quest entry TAG N TEXT` sets the quest's entry number `N`.
- `edit quest end TAG N TEXT` sets an entry that closes the quest.
- `edit quest show TAG` lists a quest's entries among the messages.
- `edit quest drop TAG` removes a quest.

A conversation's line, a logic block or a script then adds an entry by
the quest's tag and the entry's number.

**What adds an entry.** The window lists, under each of a quest's
entries, what in the project adds that entry to the player's journal.

- A script of the project adds an entry when it calls
  `AddJournalQuestEntry` with the quest's tag and the entry's number
  written out, such as `AddJournalQuestEntry("kje_vessk", 30)`. The
  window names the script and what runs it: one of the level's events,
  one of a new map's module events, an event of one of the level's
  objects, or a line of one of the project's conversations. The
  project's other levels are read too, and what one of them runs is
  named with its level, such as "the OnEnter event of the level
  danm14aa". An installed level's own events are read only where the
  project changed that level's settings. A script that nothing runs
  never adds its entry, and the window says so. The **Open** button
  opens the script in the script viewer.
- Logic blocks are listed as the script they are written to, with the
  object event that runs them.
- A line or a reply of one of the project's conversations adds an entry
  when it is spoken, if its quest is set to that entry. The **Open**
  button opens the conversation with that line selected.

The window reads a script as the editor holds it, so a script being
written counts as it is typed. A script that takes the quest's tag or the
entry's number from a variable is not found, and neither are the game's
own scripts.

An entry that nothing adds has a **New script** button. It creates a
script of the project that adds the entry, and opens it in the script
viewer. The script is named after the quest's tag and the entry's number,
such as `kje_vessk_30`, with the tag cut short to fit KOTOR's 16
characters. The script does nothing until an event runs it. Give it to
an object's event in the details panel, such as a creature's OnDeath, a
placeable's OnUsed or a trigger's OnEnter. Or give it to one of the
level's scripts, OnEnter or OnHeartbeat, in the level panel. The next
save writes and compiles it.

`edit quest script TAG N` creates that script for the entry `N` of the
quest `TAG`. `edit quest show TAG` lists what adds each entry among the
messages.

The journal is one file for the whole game. Two mods that each brought a
copy of it would take each other's place. So an exported mod does not
bring `global.jrl`. It brings only the project's quests, in
`kjk-journal-<project>.jrl`, and kjk adds the quests of every mod to the
game's journal when it loads. The original game does not read that file,
so it does not show a mod's quests ("Sharing a level").

## Trigger outlines

A selected trigger or encounter shows its outline over the viewport, its
corners as rings. A corner dragged moves along the floor under the
pointer. The details panel's **Outline** lists the corners, each set by
its numbers or removed (three are the fewest), adds a corner halfway along
the longest side, and **Redraw outline**: each click on the floor is
the next corner, in order round it, and Enter or Done ends it (Escape
leaves the outline as it was).

## This level's settings

With nothing selected, **Level settings** sets the area's own settings:

- its music by day, by night and in battle (`ambientmusic.2da` rows), and
  its ambient sound by day and by night (`ambientsound.2da`) with their
  volumes: the object list's `AreaProperties`;
- its fog (on, where it starts and where it is thick, its color) and its
  ambient light: the area's `.are`;
- its weather (below, "Weather"): the area's `.are` too;
- its scripts (`OnEnter`, `OnExit`, `OnHeartbeat`, `OnUserDefined`): the
  `.are` too;
- for a new map, the module's scripts (`Mod_OnModLoad`,
  `Mod_OnClientEntr` and the rest): its own `module.ifo`, kept in
  `kjk-map.toml`. An installed module's stay the game's: every module's
  `module.ifo` has one name, so a copy in the project's folder would stand
  in for every module's.

An installed area's `.are` is copied into the project at the first change
(`Project::are`); a new map's is its own. `level_edit::settings` does the
work.

### Hearing the level's sound

The editor plays sound for you to hear before you play the level.
One sound plays at a time, and playing another stops the first.

- **Music and ambient sound.** Each music and ambient sound setting of
  **Level settings** has a **Play** button beside it. The music plays through
  once, at the level the game plays music at. The ambient sound loops at
  the volume the level sets for it. Choosing another row, or another
  volume, while one plays plays the new one. **Stop** stops it.
- **Sound objects.** A selected sound object's details have a **Play its
  sounds** button. It plays the sounds of the object's template, the
  project's copy if it has one, at the level the game plays them next to
  the player. A looping object with one sound loops it. Any other object
  plays its sounds in turn, in order, with the pause its template sets
  between two, and the details count the seconds to the next sound. A
  continuous or looping object starts again after its last sound, and any
  other stops. In play the game selects the sounds at random where the
  template says so, and varies the pause, the pitch and the volume. The
  editor's preview does not.
- **The Sounds tab.** A right-click on a sound template in the assets
  panel plays it in the same way, before it is placed.

The preview plays through kjk's own mixer, at the volumes set in kjk's
options.

KOTOR 1 keeps every sound object template in the module of the level that
uses it, so a new map has none of its own. Ticking **Other levels** in the
assets panel lists the sound templates of every other level, each with
its level's name. A right-click plays one from its level. Placing one
copies the template into the project, and the object then plays its
sounds as any other does. The sound files themselves are shared by the
whole game, so nothing else needs copying. The first list of the other
levels takes a few seconds to gather.

### Weather

kjk plays TSL's weather: rain, snow and lightning. **Level settings** sets it
for the area:

- **Indoors.** An area marked as indoors has no weather at all. The mark
  is the first bit of the area's `Flags`.
- **Chance of rain**, **chance of snow** and **chance of lightning**, each
  from 0 to 100%. Every 5 minutes of play the area rolls again for its
  weather. Rain wins over snow when an area has a chance of both.
  Lightning flashes light everything near the player for a moment, and
  thunder follows.
- **Wind**, from 0 (still) to 2. The wind blows the rain, the snow and the
  area's grass along one way.
- **Rooms that keep the weather out.** A room ticked here stays dry, and
  the rain or snow stops while the player stands in it. A new map keeps
  each room's tick when its rooms change.

KOTOR 1 has no weather of its own: its files hold no rain, snow or
lightning models, and no thunder. A KOTOR 1 level with a chance of weather
takes these from the player's own KOTOR 2, which kjk always needs. Nothing
of KOTOR 2's is copied into the project or into an exported mod.

The weather shows in the editor's viewport as it does in play. A snowstorm
heavier than TSL's snow is not made yet: TSL's snow falls at one pace.

## Jedi Academy ambient effects

**Jedi Academy effects**, a tab of the assets panel, lists every effect
file of the player's own Jedi Academy (`effects/**/*.efx`): fire, smoke,
steam, sparks, dust and the like. One is placed as anything else is, by
dragging it into the viewport or by a double-click. Its marker is a flame, and
the outliner lists the level's effects under **Jedi Academy effects**.

A placed effect plays again and again where it stands, as Jedi Academy's
`fx_runner` entity plays one. Its details set:

- **Pitch**, the way it points over the level: 90 degrees points straight
  up, 0 along its facing, and -90 straight down. Jedi Academy's ambient
  effects are made to point up, so a new one starts at 90. The Rotate tool
  turns its facing.
- **Interval**, the seconds between two plays, from 0.05 to 60. A new
  one plays every 0.2 seconds, as Jedi Academy's `fx_runner` does when its
  map sets no other pace.

The editor's viewport plays the effects round a loop of 4 seconds, without
their sounds. In play each effect is drawn and heard as Jedi Academy's own
effects are, and an effect farther than 60 meters from the camera waits
until the camera comes near. The project keeps each one in
`kjk-area.toml` as an `[[effect]]` table: its `name`, its `effect` file,
`at` (meters), `yaw`, `pitch` and `every`. The project names the effect
file and never holds a copy of it, so a player without Jedi Academy sees
none.

An effect placed with its middle under the floor shows little: the floor
hides it. **Drop to floor** sets it on the floor.

## Play from the camera

**Play here** (Shift+F5) saves and starts `kjk play` with the player where
the viewport's center meets the floor, facing as the camera faces (`kjk play
--at`), to test one corner of a level without walking there. `edit walk
here` does the same for walk mode.

## Play's lighting

The list beside **Play here** chooses the Lighting that Play, Play here
and walk mode start kjk with. **Game default** lights play as the game's options
say. **Classic** lights it as the original games were lit. **Enhanced** lights
it with kjk's own lighting, which a project's bake and its fitted lights are
made for. **Enhanced Lightmaps** adds the lighting download's baked
lightmaps, where the download is installed. A level the project keeps a
bake of shows that bake under each of them.

The editor passes the choice as `kjk --lighting`, which lights that one run
and leaves the game's options as they are. The editor keeps the choice for
the next time it opens, in `editor-play.toml` in kjk's own folder (or the
file `KJK_EDITOR_PLAY` names). `edit play lighting options`, `classic`,
`enhanced` or `baked` chooses it from a command.

## Conversations

A project can bring its own conversations, and copies of the game's.
Each is a `NAME.dlg` in the project's folder, which kjk plays in place of
the game's conversation of that name. `level_edit::dialog` does the work,
on the file itself, so every field the editor does not touch stays as it
was.

- **Conversations** in the toolbar lists the project's conversations and
  opens one. **New** creates a conversation with no lines. **Open the
  game's** opens the game's conversation of the name typed, to be read,
  and **Copy to project** copies it into the project.
- An object's **Conversation** in its behavior (a creature, a placeable
  or a door) names the conversation it speaks. **Open** opens it: the
  project's to be changed, or the game's to be read. **Edit copy**
  copies the game's into the project, and **New** creates one for the
  object and gives it to it.

A conversation of the game opens to be read, and reading it does not
change the project. Its window shows the tree and each line as it does
for the project's, but its fields cannot be changed. **Edit copy**
at the top of the window copies it into the project, and the window then
changes the copy. **Try** works on the game's conversation too.

The conversation window shows the conversation as a tree, one opening at
a time. A conversation opens with the first of its starting lines whose
condition holds, tried from the top, so the openings are listed and
numbered in that order. Each opening's header gives its condition, what
that condition reads (the globals and tags its compiled script names,
such as `DAN_JUHANI_PLOT`), and the opening's first words. **Up** and
**Down** on an opening's first line change the order. Under each opening,
each line the other side says (orange) leads to the replies the player
may select (blue), and each reply leads to the next line. Every line with
lines under it can be folded. A line shown already above is not opened
again; the tree says where it goes on instead. A reply with no text is
shown as Continue, as the games show it. Each row shows the line's
condition and the script it runs. A script that names objects of the
level is followed by their tags ("What an object's scripts name"). Lines
no opening reaches are listed at the end.

The tree takes the window's left side, and the line clicked in it the
right side. The edge between them can be dragged. The tree scrolls
sideways for a row longer than its side, so a long row never runs under
the line's fields.

A line clicked in the tree is changed on the right:

- its text. A line the editor writes keeps its text in the conversation
  itself, with no talk-table line, and kjk shows it as it shows the
  game's lines. A line of the game shows its talk-table text, and **Write
  its own text** gives it its own, starting from the game's. New lines
  are text only; they have no voice. A line just added takes the keys at
  once, so its text can be typed without a click.
- for a line the other side says, its speaker (an object's tag; empty
  for the conversation's owner) and its listener (empty for the player);
- the script it runs as it shows, and **Edit** opens that script in
  the script window;
- its condition: the script that decides whether the line is said, or
  the reply offered, where it is reached from here. **Edit** opens it,
  or creates a new `StartingConditional` that answers `TRUE`;
- the journal entry it adds: a quest's tag and the entry's number;
- its **Animation**: what the line's speaker plays while the line shows.
  That is a line's speaker (the conversation's owner when it names
  none), or the player for a reply. The list holds the rows of
  `dialoganimations.2da`, such as Talk Normal, Victory or Bow. A body's new
  clip, such as a wave made in Blender, comes first, marked as a new
  clip. The list comes from the level project's own table, where the
  model workbench's export put the new clip's row ("Clips in the game"),
  else from the game's. It is read again each time it is opened. **None**
  plays nothing;
- **Add reply** under a line, or **Add line** under a reply; **Go on
  at** links it to a line or reply shown elsewhere; **Up** and **Down**
  move it among its siblings (the order replies are offered in); **Remove
  this link**; and **Delete**, which removes it with every link to it.

**Skill checks.** A line or a reply can be offered only to a character
with enough skill, without writing a script. Its **Skill check** row,
under its condition, selects the check from lists:

- the skill: Computer Use, Repair, Security, Persuade, Awareness,
  Demolitions, Stealth or Treat Injury, or None for no check;
- the score the skill must reach. This is the skill's total, as the
  character sheet shows it: its ranks, the key ability's modifier, and
  what feats, items and effects add. The character tested is the one in
  the conversation;
- for Computer Use, Repair and Security, the cost: how many items the
  party must carry. Computer Use spends computer spikes, Repair spends
  repair parts, and Security spends security spikes (the +5 kind). The
  items are spent when the line or reply is used. A cost of 0 spends
  nothing.

A reply whose check fails is not offered, as in KOTOR. A line whose check
fails is not said, and the next line whose condition holds is said
instead. The row says what the check asks, for example "Needs a Computer
Use of 6, and 2 computer spikes, which are spent."

The editor writes the check as scripts of the project, as it writes
logic blocks. The check itself is the link's condition, `kjc_N`. A check
that costs items also gives the line or reply a script, `kjp_N`, that
spends the items and then runs the script the line or reply ran before.
The **Action script** field still shows and changes that script, and a note under
it says what is spent first. Changing the check rewrites the same
scripts. Setting the skill to None removes the check, clears the link's condition, and restores the line's or reply's own
script. A check
replaces a condition written by hand. Editing a check's script by hand
ends the check, and the editor then treats it as any other script.

The cost belongs to the line or reply, not to the link. If two links
lead to the same reply, the reply spends the items whichever way the
conversation reaches it.

**Writing lines one after another.** While a line's text is typed, two
keys add the next line and move the typing to it. Ctrl+Enter adds a line
under the one being typed: a reply under a line the other side says, or
the other side's answer under a reply. Ctrl+Shift+Enter adds another line
beside it, under the same line as this one: another reply the player may
select, or another opening. So a question with three answers is typed as
the question, Ctrl+Enter, the first answer, Ctrl+Shift+Enter, the second
answer, Ctrl+Shift+Enter and the third answer. The two keys can be
changed in the Keys window ("Keys and the mouse").

The speaker and the listener are search-and-select fields that list the
tags of the level's objects. The scripts a line runs and its condition
list the project's scripts and the game's. The journal's quest lists the
quests of the journal, the project's and the game's, by their names.
The tag a try talks to lists the level's tags too. The Conversations
menu's name field lists the game's conversations, to find one to copy.

Typing in the window changes the project at each key, but the level is
not drawn again for it, so the typing does not stall. The same holds for
the Items & quests window. A creature's marker still shows, a moment
after the typing stops, whether its conversation updates the journal.

The window also sets the scripts run when the conversation ends and when
it is cut short. **Try** saves, then plays the conversation in the level
without a window (`kjk try-conversation`): the player talks to the object
of the tag given and takes the replies by their place (1 the first; the
first when the list runs out). What was said, offered and selected shows
in the window. Below it the trial lists what the conversation's own
scripts called, under "what the conversation's scripts called". A door
that a line's script unlocks shows there as `SetLocked`, since the lines
themselves do not say it.

**A conversation in few commands.** Three commands build a conversation
without counting nodes by hand. Each answers the numbers of what it made.

- `edit conversation NAME say start TEXT` adds a line the conversation
  starts with. `say reply N TEXT` adds the line that answers reply N.
  `say line N TEXT` adds a reply to line N.
- `edit conversation NAME replies line N TEXT TEXT ...` adds several
  replies to line N at once, each text in double quotes: the choices of a
  question.
- `edit conversation NAME lead line TO from N N ...` leads each of those
  replies to line TO, which is shown elsewhere: the wrong answers of a
  quiz, which all get the same line.

A quiz of three questions with four choices each takes 14 commands this
way (`tools/level-editor/tomb-replay/commands.txt`).

## Working with an agent

An agent, such as Claude, can help with a level in two ways.

**Copy context** in the toolbar (Ctrl+Shift+C) copies the selected object as
text, to paste to an agent. The text names the project and the level, the
object's kind, and the command that selects it again (`edit select
MetalBox`). It holds everything the details panel knows of the object:
its template, tag, position, facing, scripts and the rest. It ends with
the camera, as a `camera` command. With nothing selected, it copies the
level and the camera.

**Agent link** in the toolbar lets an agent on the same computer see what
is selected and change the level while you watch. It is off until it is
ticked, or until the editor starts with `KJK_EDITOR_LINK=1`. While it is
on, the editor uses the folder `editor-link` in kjk's own folder
(`%APPDATA%\kjk\editor-link` on Windows). An editor started with
`KJK_EDITOR_LINK=NAME` uses `editor-link-NAME`, so two editors open at
once each have their own:

- It writes `live.json` there four times a second, when anything in it
  changed. The file holds the project and the level, whether there are
  changes not saved, the selected object with its details and the command
  that selects it, everything else selected with it, the camera, the editor's last messages, the answers to
  the agent's last 20 commands, each with its number, the scripts that
  did not compile, what the last script tried in the editor printed, and
  whether an audit or a bake runs.
- It runs each line an agent writes to `inbox.txt` there as a command, in
  order, and then deletes the file. A line is one of the editor's own
  commands (the table below), with or without its `edit`, or one of
  the link's own. `camera X Y Z YAW PITCH` moves the viewport. `frame` looks
  at the selection. `list` writes everything the level holds to
  `objects.json`, each thing with the command that selects it. `shot`
  writes a picture of the window to `view.png`. `ground X Y` answers how
  high the level's surfaces are at that place. `catalog` writes every
  name a command can add to `catalog.json`. `level` writes what a dump
  says of the editor to `level.json`. `begin` and `end` make the edits
  between them one undo step. A value between double quotes can have a
  space in it. Each command's answer is
  `ok` or the reason it failed, and the editor's messages show it too.
- It writes a `README.md` there for agents: the guide in
  `docs/LEVEL-EDIT-AGENT.md`, followed by this document's list of
  commands, as the editor was built with them.

Nothing listens on the network: only a program that can write to your own
folder can send the editor commands. The editor saves only on
`save`, and every change an agent makes can be undone as any other.
`level_editor::agent` does the work.

## The editor's window

- **The menu bar**, along the top, has the File, Edit, View, Lighting,
  Markers, Scripts and Conversations menus. Edit has Undo, Redo and Copy
  context. View has the Collision and Nav overlays and the Items & quests
  window. On the right, the menu bar names the project and its level, says
  "Unsaved" when the project has changes that are not saved, and has the
  Agent link box.
- **The toolbar**, under the menu bar, selects the tool (Select, Move,
  Rotate, Scale, Measure), turns snapping on and sets its steps, and has
  Undo and Redo. On the right it has Save, Audit, the lighting that Play
  uses, Play here and Play. It also says how far a bake or an audit is.
- **The File menu** opens another level without starting the editor by
  hand. "Back to picker" shows the picker, "Open recent" lists the other
  projects, newest first, and "New map..." asks for a name and creates a new map
  whose light, fog and sound are this level's (a new map's own base, for a
  new map). It also saves and quits. A project is opened once in a
  process, so the editor starts again on what was selected and this window
  closes.
- **Leaving with changes not saved** asks first: Save, Don't save or
  Cancel. Opening another level, Quit and closing the window all ask.
  Nothing is saved without asking; Save, Ctrl+S, Play and Audit save.
- **The outliner**, on the left, lists every object the area places,
  grouped by kind, then the props and the collision boxes. A search box
  filters it by tag and template. A click selects an object, and a
  double-click also moves the camera to it.
- **The details panel**, on the right, shows the selected object's kind,
  template, tag or name, and its position and facing as numbers that can be
  typed or dragged. A prop also has its scale, and a box its size. An
  object of the area has its Behavior section (above). Below are
  Duplicate, Delete and Frame, the editor's last messages, and the
  containment audit's result. The panel scrolls. The script viewer, when it
  is open, keeps the panel's lower part, and its top edge can be dragged.
- **The asset picker**, along the bottom, has eight tabs: the install's
  placeable templates, its creature templates, Jedi Academy's map objects
  (`models/map_objects/`), collision shapes (a ledge, a platform, a wall, a
  pillar, a step, a nav blocker and a nav floor), and the install's
  waypoint, trigger, sound and store
  templates. A search box filters the tab. Each asset is a tile with a
  thumbnail; an object with no model of its own (a waypoint, a trigger, a
  sound, a store) has its marker's icon instead. An asset dragged into the viewport is placed where the
  pointer meets the level. A double-click places it where the center of the
  viewport meets the level.
- **The viewport**, in the middle, draws the area as `kjk module` does. Every
  object has a marker: an icon on a dark disc, in its kind's color, drawn
  over the viewport. Creatures are red, doors purple, placeables orange,
  triggers light blue, waypoints green, sounds pink, encounters white and
  stores yellow. Props are pale blue and lamps warm yellow. The icon says
  what the thing is:

  | Icon | Marks |
  |---|---|
  | a filled square | a placeable, or a Jedi Academy prop |
  | a speaker | a sound |
  | an arrow down | a waypoint |
  | a map marker | a place a character is put, and a new map's entry. A waypoint is such a place when a word of its tag (between `_`s, with its trailing digits left off) names a party member of either game, the player (`pc`, `party`) or a post (`post`). `dan13_wp_carth_halk` and `POST_dan13_zzshari` are such places |
  | a person | a creature with a conversation |
  | a person with an alert | a creature whose conversation updates the journal: one of its lines has a quest |
  | an alert circle | a trigger, or an encounter |
  | a sun | a light, or a lamp |
  | a dot | a creature with no conversation, a door, or a store |

  A marker stands over a creature's head, at a light's or a lamp's own
  place, and a little above any other thing's place. A marker grows the
  nearer it is and fades the farther it is. Markers more than 80 m away
  are not drawn, but for the selected one and the sun's, which are drawn
  at any distance. The selected one is ringed in yellow and drawn over the
  rest. A click on a marker selects its thing before any model under the
  pointer. A box is drawn see-through in its role's color: a solid box
  cyan, a walked-on box green-blue, a nav blocker red and a nav floor
  green. A trigger's or an encounter's outline is drawn as a see-through
  floor of its shape, light blue or white. The 24
  objects nearest the camera are labeled with their tag, the selected one
  in yellow. The selection has a gizmo for the tool: arrows and planes to
  move it, a ring to turn it about Z, and handles to scale a prop or to
  size a box.

**Search-and-select fields.** A field that names an item, a creature, a
script, a conversation, a quest or an object's tag lists, under itself,
the things that hold what is typed in it. An item or a creature is found
by its name as the game shows it, such as "Energy Shield", or by its file
name, such as `g_i_frarmbnds01`. Each row shows the name, the file name,
and the kind of item. Among rows that match equally well, the project's
own things come first. A click on a
row puts it in the field. The Up and Down keys highlight a row, and Enter
then puts that row in the field. Enter with no row highlighted keeps the
text as it was typed, so a new name can be typed even when an older name
holds it. An item selected in a creature's, a
placeable's or a store's item list is added at once, and so is a creature
selected in an encounter's list. These fields are the event scripts, the
object's conversation, a creature's equipment, the items an object
carries, an encounter's creatures, a new item's base, and the
conversation window's speaker, listener, scripts, quest and try.

The editor runs the scene under Enhanced lighting. egui, which draws the
panels, draws on the scene camera, and only that camera's HDR texture is
one egui's pipeline takes (`ui::attach_egui`).

### Thumbnails

Each tile's thumbnail is drawn on the CPU the first time it is shown: the
model's triangles with their textures, from in front, to one side and a
little above, with one light (`thumbs`). A frame spends at most 12 ms on
them, so a tab fills in over a few frames. Each thumbnail is kept in kjk's
store (`editor/thumbnails`), keyed by the template's or the model's bytes,
so later runs show it at once and a changed file is drawn again.

### Keys and the mouse

The default keys follow Unreal Engine 5's level editor wherever it has
the same action. W, E and R select the Move, Rotate and Scale tools, F
frames the selection, End drops it to the floor, Ctrl+D duplicates it,
and the right mouse button held with W, A, S and D flies the camera. The
editor's older keys stay beside Unreal Engine 5's where the two differ:
F5 and Alt+P both play, F2 and Alt+C both show the collision, and F3 and P
both show the navigation mesh.

These are the default keys:

| key | what it does |
|---|---|
| right mouse button held, mouse | look around |
| right mouse button held, W, A, S, D, Q, E | fly forward, left, back, right, down and up |
| Shift, while flying | fly faster |
| left mouse button | select the object, prop or box under the pointer (its marker, else its model); drag a gizmo's handle |
| Ctrl + left mouse button | add the thing under the pointer to the selection, or remove it |
| left mouse button dragged over an empty part of the viewport | select everything in the box (with Ctrl, add it to the selection) |
| mouse wheel, while the move gizmo's middle is dragged | take the selection farther from the camera (wheel forward) or nearer to it (wheel back) |
| Ctrl+C, Ctrl+V | copy the selection to the clipboard; paste a copy where the viewport looks |
| Q, W, E, R | the Select, Move, Rotate and Scale tools |
| F | move the camera to the selection |
| Ctrl+A | select every object, prop, collision box and lamp of the level, and every room of a new map |
| Ctrl+D | copy everything selected, in the same place |
| Delete | delete everything selected |
| End | put everything selected on the walkable floor under it |
| Ctrl+Z, Ctrl+Y | undo, redo |
| Ctrl+S | save the project |
| Ctrl+Shift+C | copy the selected object, or the level, as text for an agent |
| Enter | place the asset selected in the picker where the viewport's center meets the level |
| Alt+C or F2 | show or hide the collision: walkable walkmesh in green, other solid surfaces in orange, the walls along the walkmesh's open edges in blue |
| P or F3 | show or hide the navigation mesh |
| F4 | show or hide the lights |
| F7 | save, then walk the level in play's walk mode, lit as the viewport is |
| Alt+P or F5 | save, then start `kjk play` on the project in its own window, as a level 6 Jedi |
| Shift+F5 | the same, the player starting where the viewport looks at the floor |
| Enter, Escape | while drawing an outline: end it, or leave the outline as it was |
| F6 | save, then run the containment audit on the project and list its result |
| Escape | select nothing |
| Ctrl+Enter, while a conversation's line is typed | add the next line under it, and type that one |
| Ctrl+Shift+Enter, while a conversation's line is typed | add another line beside it, and type that one |

While a text field has the keyboard, the keys go to the field. While the
right mouse button is held, they fly the camera.

**Changing the keys.** Every key of the table can be changed, except the
mouse's buttons, Ctrl+V and the keys that draw an outline. File, Keys...
opens the Keys window. It lists every action with its keys. A key's
button, clicked, waits for the next key or combination pressed, and that
takes its place. The `+` button adds one more key to an action, and the
`x` button removes a key. A key that another action of the same place
also has is shown in orange. **Reset to UE5 defaults** gives every
action its default keys again.

The keys are kept in a file, `editor-keys.toml` in kjk's own folder
(Windows `%APPDATA%\kjk\editor-keys.toml`). The environment variable
`KJK_EDITOR_KEYS` names another file, for a test. The editor writes the
file with every action and its default keys when there is none. The file
can be edited in a text editor while the editor runs. The editor reads it
again within a second of a change, and says so among its messages. Each
action takes one key, such as `frame = "F"`, or a list of keys, such as
`play = ["Alt+P", "F5"]`. An empty list leaves the action without keys.
An action the file leaves out keeps its default keys, and so does an
action whose keys the file gets wrong, which the messages name. The
Jedi Academy rooms tool flies with the same keys.

On a Mac, Ctrl in a combination is the Command key. Ctrl+S is pressed as
Cmd+S, and the Keys window and the file write it as `Cmd+S`. The file
reads `Ctrl` and `Cmd` as the same on every system, so one keys file
works on Windows, Linux and a Mac. No key of the editor acts while the
Windows key is held, or the Control key on a Mac.

A fly key is one key that is held down, without Ctrl, Shift or Alt before
it. Shift, Ctrl or Alt alone can be a fly key, and each stands for its
left and its right key. No other action takes one of the three alone. The
Keys window, `edit keys set` and the keys file refuse a key that breaks
these rules and say why.

**Moving a thing nearer or farther.** The move gizmo's middle, a small
circle, moves the selection across the viewport, at the distance it had from
the camera. While that middle is dragged, the mouse wheel moves the
selection along the line from the camera through it. One step of the
wheel forward takes it 15% farther, and one step back takes it 15%
nearer. The selection stays under the pointer while it moves. It comes
no nearer to the camera than half a meter. The whole drag, with its
wheel steps, is one edit for undo. `edit push METRES` does the same from
a command: it moves the selection that many meters farther from the
camera, or nearer with a negative number.

One drag of a gizmo, or of a number in the details panel, is one edit: one
undo reverts all of it. The editor keeps the last 200 edits for undo
and forgets the older ones. Every kind can be moved, copied and deleted,
and every kind but triggers and encounters turned. A door's walkmesh moves
with it; an installed door moved out of its doorway leaves the doorway
open. A trigger's or an encounter's outline moves with it but does not
turn, and an encounter's spawn points move with it. New objects can be
creatures, placeables, doors, waypoints, triggers, sounds, stores and encounters, made
from the install's templates. A new door or waypoint takes its template's
own fields (its tag, name, look, lock and scripts) into its entry. A new
trigger gets a square outline 2 m on a side round where it is placed.

### Commands

The editor's actions are also commands, and `--cmds` runs them as the
window does, so the editor can be checked without a window
(`docs/RUN.md`). Each `edit` command is handed over at once. A redraw of
the scene follows a few frames after the last edit, so a script waits
about 20 frames (`wait 20f`) before a screenshot of the result.

| command | what it does |
|---|---|
| `edit select TAG` | selects the first object with that tag (its own, else its template's) |
| `edit select more TAG` | adds the first object with that tag to the selection |
| `edit select KIND N`, `edit select more KIND N` | selects, or adds to the selection, the Nth object of a kind (`creature`, `placeable`, `door`, `waypoint`, `trigger`, `sound`, `store`, `encounter`), from 0 |
| `edit select sun` | selects the area's sun |
| `edit sun bearing DEGREES`, `edit sun height DEGREES`, `edit sun colour R G B`, `edit sun multiplier M`, `edit sun radius METRES` | sets the area's sun, which becomes the project's |
| `edit sun add`, `edit sun game` | adds a sun to a level with none; restores the game's sun |
| `edit move by DX DY DZ`, `edit turn by DEGREES` | moves everything selected by an amount, or turns it round its middle, as one edit |
| `edit duplicate`, `edit delete` | copies, or deletes, everything selected, as one edit |
| `edit copy`, `edit copy to FILE`, `edit paste from FILE` | copies what is selected to the clipboard or a file; pastes a copy from a file where the viewport looks |
| `edit select prop N`, `edit select box N` | selects the Nth prop or box, from 0 |
| `edit select none` | selects nothing |
| `edit pick X Y` | selects what a click at that point of the window (pixels) would |
| `edit move X Y Z`, `edit nudge DX DY DZ` | moves the selection to a point, or by an amount, in meters |
| `edit turn DEGREES` | turns the selection to face that many degrees from +X, turning left |
| `edit scale S` | draws the selected prop at that scale, from 0.05 to 20 |
| `edit size X Y Z` | gives the selected box that size, in meters |
| `edit undo`, `edit redo` | undoes the last edit, or redoes it |
| `edit add KIND TEMPLATE [X Y Z]` | adds a `placeable`, `creature`, `door`, `waypoint`, `trigger`, `sound`, `store` or `encounter` made from the template, at the point or where the viewport's center meets the level |
| `edit link MODULE [TAG]`, `edit link none` | leads the selected door or trigger to the module, arriving at the door or waypoint of that tag (the module's entry without one), or nowhere |
| `edit entrance MODULE door\|trigger N [TAG]` | leads door or trigger N of the module's entry area here, arriving at the door or waypoint of that tag (this level's entry without one) |
| `edit entrance drop AREA` | restores that area's object list from the install |
| `edit entrance add MODULE TEMPLATE X Y Z [TAG [ARRIVAL]]` | adds a new trigger to the module's entry area, made from the install's trigger template, at that point of that area. It leads here, to the door or waypoint tagged `ARRIVAL`, or to this level's entry |
| `edit item new NAME BASE`, `edit item name\|text NAME TEXT`, `edit item tag NAME TAG`, `edit item number NAME LABEL VALUE`, `edit item drop NAME` | creates a project item as a copy of the game's item `BASE`; sets its name, its description, its tag or a number; removes it |
| `edit item properties NAME`, `edit item property NAME add ROW SUBTYPE VALUE [PARAM]`, `edit item property NAME remove N`, `edit item property NAME clear` | lists the properties of one of the project's items; adds one by its rows of the game's tables; takes out the one at place `N`; takes out all of them |
| `edit fights like TEMPLATE` | makes the selected creature fight as the creature of that template does, with its classes, feats, attributes and hit points |
| `edit ui adventure`, `edit ui adventure off` | opens or closes the window of the project's items and quests |
| `edit item find TEXT` | lists the ten items whose name as the game shows it, or whose file name, holds TEXT, the best match first, the project's among them |
| `edit item give NAME` | gives the item to the selected creature, store or placeable, and makes a placeable a container first |
| `edit keys` | answers every action of the keys with its keys (a dump lists them too, under `keys`) |
| `edit keys set ACTION KEY ...`, `edit keys clear ACTION`, `edit keys reset [ACTION]` | gives an action its keys, such as `edit keys set frame G F`; leaves it without keys; gives every action, or one, its default keys. Each writes the keys file |
| `edit ui keys`, `edit ui keys off` | opens or closes the Keys window |
| `edit push METRES` | moves the selection along the line from the camera through its middle: farther by METRES, nearer by a negative number |
| `edit ui elsewhere on`, `edit ui elsewhere off` | whether the asset picker also lists the templates only other levels have |
| `edit quest new TAG NAME`, `edit quest entry\|end TAG N TEXT`, `edit quest show TAG`, `edit quest drop TAG` | adds a quest to the project's journal; sets one of its entries, or one that closes it; lists it; removes it |
| `edit quest script TAG N` | creates a new project script that adds the entry `N` of the quest `TAG`, and opens it; `edit quest show TAG` also lists what adds each entry |
| `edit conversation NAME screen talk\|computer\|rakatan` | shows the conversation as speech between characters, on a computer's screen, or on a Rakatan computer's |
| `edit outline X1 Y1 X2 Y2 X3 Y3 ...` | sets the selected trigger's or encounter's outline: three corners or more, in meters, at its height |
| `edit area music day\|night\|battle ROW`, `edit area ambience day\|night ROW`, `edit area volume day\|night N` | the area's music and ambient sound (2DA rows) and the sound's volume (0 to 127) |
| `edit listen music day\|night\|battle`, `edit listen ambience day\|night` | plays the area's music or ambient sound in the editor |
| `edit listen sound TEMPLATE`, `edit listen selected` | plays a sound object template, or the selected sound object's, as it sounds next to the player |
| `edit listen status`, `edit listen stop` | says what plays, or stops it |
| `edit area fog on\|off`, `edit area fog NEAR FAR`, `edit area fog colour R G B`, `edit area ambient R G B` | the area's fog and ambient light (colors from 0 to 1) |
| `edit area weather rain\|snow\|lightning N`, `edit area wind N`, `edit area indoors on\|off`, `edit area dry ROOM on\|off` | the area's weather: a chance from 0 to 100, a wind from 0 to 2, whether it is indoors, and whether a room keeps the weather out |
| `edit area script LABEL SCRIPT`, `edit area module script LABEL SCRIPT` | an area script (`OnEnter`), or a new map's module script (`Mod_OnModLoad`); `-` for none |
| `edit tag TAG` | sets the selected object's tag |
| `edit prop MODEL [X Y Z [SCALE]]` | places a Jedi Academy model (`models/map_objects/...md3`), solid |
| `edit box [CX CY CZ SX SY SZ [YAW]]` | places a collision box: its center, its size and its yaw |
| `edit script LABEL SCRIPT` | sets the selected object's event script (`OnUsed`, `ScriptHeartbeat`); `-` for none |
| `edit script new NAME`, `edit script new NAME conditional` | creates a project script, a `main` or a `StartingConditional`, and opens it in the viewer |
| `edit script edit NAME` | opens a script to be written: the project's, else a copy of the install's |
| `edit script text NAME FILE` | gives the script the text of a file, creating the script when the project has none of that name, and opens it in the viewer |
| `edit script write`, `edit script compile` | writes the scripts changed in the viewer; compile also compiles the project's scripts |
| `edit script debug NAME`, `edit script debug NAME TAG` | tries the script as `edit script try` does and records it line by line; the stops are under the viewer's Debug tab |
| `edit talk NAME`, `edit talk -` | gives the selected object the conversation, or none |
| `edit conversation new NAME`, `edit conversation copy NAME`, `edit conversation drop NAME` | creates a project conversation, copies the game's, or removes one from the project |
| `edit conversation NAME add`, `edit conversation NAME add line\|reply N` | adds a starting line, or a node under line or reply N (a reply under a line, a line under a reply) |
| `edit conversation NAME text line\|reply N TEXT ...` | sets a node's own text (the words to the end of the command) |
| `edit conversation NAME say start TEXT`, `say line\|reply N TEXT` | adds a starting line, or a node under line or reply N, with its text in one step |
| `edit conversation NAME replies line N TEXT TEXT ...` | adds several replies to line N, each text in double quotes |
| `edit conversation NAME lead line TO from N N ...` | leads each of those replies to line TO, shown elsewhere |
| `edit conversation NAME speaker line N TAG`, `listener line N TAG` | sets a line's speaker or listener; `-` for the owner or the player |
| `edit conversation NAME script line\|reply N SCRIPT`, `quest line\|reply N TAG ENTRY` | sets the script a node runs (`-` for none), or the journal entry it adds |
| `edit conversation NAME animation line\|reply N TAG NUMBER` | sets the animation the participant tagged TAG plays while the node shows: `-` for the owner, `PLAYER` for the player. NUMBER is the `dialoganimations.2da` row and 10000, or `-` for none |
| `edit conversation NAME condition start I SCRIPT`, `condition line\|reply N I SCRIPT` | sets the condition of the starting list's link I, or of node N's link I; `-` for none |
| `edit conversation NAME check start I SKILL SCORE [COST]`, `check line\|reply N I SKILL SCORE [COST]`, `check ... none` | sets a skill check on the link (`computer`, `repair`, `security`, `persuade`, `awareness`, `demolitions`, `stealth`, `treat`): offered only from that score, spending COST spikes or parts when used; `none` removes it |
| `edit conversation NAME link start TO`, `link line\|reply N TO` | links to a line or reply shown elsewhere |
| `edit conversation NAME unlink ...`, `up ...`, `down ...` | removes a link, or moves it, named as `condition` names it |
| `edit conversation NAME delete line\|reply N`, `end SCRIPT`, `abort SCRIPT` | deletes a node; sets the scripts run as it ends or is cut short |
| `edit conversation try NAME TAG [PICK ...]` | saves, then plays the conversation for the player talking to the object tagged TAG, answering by the selects |
| `edit ui conversation NAME`, `edit ui conversation`, `edit ui conversation select line\|reply N` | opens or closes the conversation window, on the project's conversation or, to be read, on the game's; selects a node in it |
| `edit blocks EVENT add KEY [VALUE ...]`, `edit blocks EVENT remove N`, `edit blocks EVENT clear` | the selected object's logic blocks on the event (`OnUsed`): a block of the kind (`open_door`, `give_item`, `once`; `level_edit::blocks::KINDS`) added with its values, block N removed, or none left |
| `edit script try NAME`, `edit script try NAME TAG` | saves, compiles, then runs the script for the player or the object tagged TAG in the module, headless; its trace is under the viewer's Try tab |
| `edit flag useable on`, `edit flag inventory off` | sets the selected placeable's `Useable` or `HasInventory` |
| `edit item add ITEM`, `edit item remove N` | adds an item template to the selected placeable's, creature's or store's items, or removes its Nth, from 0 |
| `edit item N drops on\|off`, `edit item N infinite on\|off` | sets whether a creature's Nth item drops when it dies, or a store's Nth item never runs out |
| `edit number LABEL VALUE` | sets a number of the selected creature, store or encounter by its template field (`Str`, `Appearance_Type`, `MarkUp`, `MaxCreatures`), or of the selected door (`Locked`, `Plot`, `OpenLockDC`); a check box is 0 or 1 |
| `edit name LABEL TEXT ...` | sets a name (`FirstName`, `LastName`, a store's `LocName`, an encounter's `LocalizedName`) to its own text |
| `edit class N ROW LEVELS`, `edit class N -` | sets the creature's Nth class (from 0) to a `classes.2da` row and its levels, adds one at the end, or removes it |
| `edit feat ROW on\|off`, `edit power N ROW on\|off` | gives or takes a feat, or a Force power of the Nth class (`feat.2da`, `spells.2da` rows) |
| `edit skill N RANK` | sets the rank of the creature's Nth skill (0 to 7) |
| `edit equip SLOT ITEM\|-` | puts an item in a slot, by its number or its name (`right_hand`), or empties it |
| `edit spawn N TEMPLATE CR [single]`, `edit spawn N -` | sets the encounter's Nth creature, adds one at the end, or removes it |
| `edit spawnpoint add X Y Z [FACING]`, `edit spawnpoint remove N` | adds a spawn point to the selected encounter (facing in radians), or removes its Nth |
| `edit collision on`, `edit collision off` | shows or hides the collision |
| `edit nav on`, `edit nav off` | shows or hides the navigation mesh |
| `edit role solid`, `walkable`, `block`, `floor` | gives the selected box a role |
| `edit navlink jump X1 Y1 Z1 X2 Y2 Z2`, `edit navlink drop ...` | adds a link between floors, from where characters leave to where they land |
| `edit navlink remove N` | removes the Nth link, from 0 |
| `edit light view game`, `live`, `lamps`, `baked [FOLDER]` | lights the viewport's rooms so |
| `edit lights on`, `edit lights off` | shows or hides the lights |
| `edit add light point`, `spot`, `panel`, `strip` `[X Y Z]` | places a light by hand |
| `edit select light N`, `edit select fitted N` | selects a light placed by hand, or the game's (from 0) |
| `edit light colour R G B`, `radius R`, `cone C`, `strip HALF`, `reason TEXT` | changes the selected light placed by hand |
| `edit light copy` | copies the selected fitted light as a light placed by hand |
| `edit add lamp MODEL [MESH] [X Y Z]` | places a lamp: the whole model, or (with `MESH`, a node's name) that one mesh of it. `-` in place of `MESH` names the whole model |
| `edit select lamp N` | selects the Nth lamp, from 0 |
| `edit add effect PATH [X Y Z]` | places a Jedi Academy ambient effect (`env/fire` or `effects/env/fire.efx`) at the place, or where the viewport looks |
| `edit select effect N` | selects the Nth ambient effect, from 0 |
| `edit effect pitch DEGREES`, `edit effect every SECONDS`, `edit effect file PATH` | changes the selected ambient effect |
| `edit effects list [TEXT]` | lists Jedi Academy's effect files whose path holds the text |
| `edit lamp kind room\|placeable`, `edit lamp pitch DEGREES`, `edit lamp roll DEGREES`, `edit lamp reason TEXT` | changes the selected lamp |
| `edit lamps list` | looks through the install at once and lists every lamp the Lamps tab offers |
| `edit ui tab lamps` | shows the Lamps tab |
| `edit walk` | saves, then starts play's walk mode lit as the viewport is |
| `edit kind strength S`, `reach R`, `colour R G B`, `cone C`, `lamp on`, `lamp off`, `reason TEXT` | changes the kind of the selected fitted light |
| `edit level ROOM LEVEL`, `edit level ROOM none` | sets or clears the level a room of the bake aims at |
| `edit ui levels on`, `edit ui levels off` | opens or closes the Room levels window |
| `edit bake` | saves, then bakes the area's lightmaps from its lights and shows the bake when it is done |
| `edit bake compare` | shows the newest bake and the one before it in turn |
| `edit bake keep`, `edit bake drop` | keeps the bake the Baked view shows in the project, where play with the project is lit with it; removes the project's bake |
| `edit bake renew` | saves, bakes, and keeps the new bake in the project when it is done |
| `edit snap door` | puts the selected door in the nearest doorway of the level's layout, facing as the doorway does |
| `edit align` | lines the selected thing up with the nearest thing within 1 meter along X and along Y |
| `edit measure A to B` | says how far apart two things or places are; each is a thing as `select` names it, or X Y Z |
| `edit save` | saves the project |
| `edit play` | saves, then starts `kjk play` on the project |
| `edit play here`, `edit walk here` | the same, the player starting where the viewport looks at the floor |
| `edit play lighting options`, `classic`, `enhanced`, `baked` | the Lighting that Play starts kjk with, kept for the next time ("Play's lighting") |
| `edit audit` | saves, then runs `kjk collision audit` on the project. The audit runs beside the editor, which says its result among the messages when it ends |
| `edit ui tool select`, `move`, `rotate`, `scale`, `measure` | selects the tool |
| `edit ui tab placeables`, `creatures`, `props`, `shapes`, `waypoints`, `triggers`, `sounds`, `stores`, `encounters`, `lights`, `effects` | shows a tab of the asset picker |
| `edit ui search TEXT`, `edit ui find TEXT` | sets the asset picker's or the outliner's search |
| `edit ui snap on`, `edit ui snap off` | turns snapping on or off |
| `edit ui view SCRIPT`, `edit ui view` | opens the script viewer on the script, or closes it |
| `edit ui blocks EVENT`, `edit ui blocks` | shows the selected object's blocks on the event, or none |
| `edit ui link on`, `edit ui link off` | turns the agent link on or off |
| `edit ui debug N`, `edit ui break SCRIPT LINE` | the Debug tab's stop N (from 1); sets or clears a breakpoint |
| `edit ui tab doors`, `edit ui way_in MODULE [TAG]` | the asset picker's Doors tab; the level and arrival Ways in shows |
| `edit ui view window on`, `edit ui view window off` | the viewer in its own window, or under the details |
| `edit ui view tab source`, `summary`, `listing`, `try`, `debug` | selects the viewer's tab |
| `edit ui file open [PROJECT]` | opens the picker, or the project, in a new editor (a headless run names it instead) |
| `edit ui file level MODULE` | opens the project on its level MODULE in a new editor, adding the level first when the project does not have it |
| `edit ui file new NAME` | adds the new map NAME to the project, its light, fog and sound from this level, and opens it in a new editor |
| `edit mod version [TEXT]` | says the version an exported mod has, or sets it and saves the project |
| `edit ui quit` | closes the editor |
| `edit ui confirm save`, `discard`, `cancel` | answers the question asked before leaving with changes not saved |
| `edit add room MODEL [X Y Z]` | adds the install's room to a new map, its floor's middle at the point or where the viewport's center meets the level |
| `edit add room MODEL home` | adds the room at the place its own level gives it, so rooms of one level fit together as they do there |
| `edit select room N`, `edit select entry` | selects a new map's room (from 0) or its entry |
| `edit seam` | moves the selected room to meet the nearest seam |
| `edit drop` | puts everything selected on the walkable floor under it, as one edit |
| `edit markers KIND on`, `edit markers KIND off`, `edit markers all on` | shows or hides the markers and labels of a kind of object (`creature`, `placeable`, `door`, `waypoint`, `trigger`, `sound`, `store`, `encounter`), or of every kind |
| `edit publish` | writes the project's lights, lamps, kinds of fitting and room levels to kjk's light data, then saves the project without them |
| `edit export [FOLDER]` | saves, then writes the project as a mod of the game to the folder, or to `exports/<project>` in kjk's own folder |
| `edit recover`, `edit recover discard` | takes the work an editor that did not close left, as one edit, or removes it |
| `edit recover write` | writes the recovery copy now, not at its next turn |
| `edit entry [X Y Z]` | moves a new map's entry to the point or where the viewport's center meets the level |
| `edit ui tab rooms` | shows the Rooms tab of a new map |

The picker takes `edit open GAME MODULE [PROJECT]`, `edit new GAME BASE
NAME` (a new map), `edit search TEXT`, `edit tab k1`, `tsl` or `ja`, and
`edit close`, which closes the picker.
`edit open ja t1_sour` opens a Jedi Academy level in the rooms tool.

A dump (`dump NAME`) has an `editor` fact: the project, the counts of each
kind of object, every object with its template, tag, position and facing,
the selection (a placeable's or a creature's with its behavior), the props
(with their bounds) and boxes, the sun, the depths of undo and redo, the last
messages and the audit's result. In play, a dump has a `project` fact
instead: the project's name, where each player stands, and each of the
area's objects with where it stands, whether it can be used, whether it is
a container, how many items it holds and its scripts.

## The containment audit

Audit (or F6, or `edit audit`) saves the project and runs `kjk collision
audit` on it, the audit `docs/COLLISION.md` describes. The audit floods the
area from where the game puts players, walking and jumping at each Force
jump level. It lists each region a body reaches off the walkmesh, as a
perch inside the level or as an escape out of it. The details panel shows
the summary line of each reach, and the whole output is in the dump. A
project's boxes and props are in the level the audit floods, so a box that
closes a gap removes the escape, and a box that makes a new ledge shows as
a new perch.

## Work that is not saved

The editor keeps a recovery copy of work that is not saved, so a crash or
a power cut does not lose it. While the project has changes that are not
saved, the editor writes the copy once a minute to `recovery/<project>`
in kjk's own folder. The copy holds the project as a save would write it,
the level's lights and lamps placed by hand, and each script changed in
the script window. The project's folder is not touched.

A save removes the copy. So does leaving the level by choice, with or
without saving. A copy is left only when the editor did not close.

When the editor opens a project that has a copy, a window says so, with
the level the copy is of and how long ago it was written.

- **Recover** takes the copy into the level as one edit. The level then
  has changes that are not saved, and nothing is written to the project
  until a save. Undo restores the saved level.
- **Discard** removes the copy.

Until one of the two is chosen, the editor writes no new copy, so the
old one is not lost. Two editors open on one project at once share one
copy, and the second one offers the first one's work as if it had been
left behind.

## Placing things

**Drop to floor** (the End key, the details panel's button, or `edit
drop`) puts everything selected on the walkable floor under it. Each
thing goes straight down to the highest floor at or under it. A thing
with no floor under it goes up to the lowest floor above it. A collision
box rests its underside on the floor. The floor is the rooms' walkable
walkmesh and the tops of the project's boxes that are walked on, so
furniture, walls and roofs do not catch a dropped thing. The sun, the
game's lights and a new map's rooms are not dropped.

The toolbar's **Markers** menu hides the markers and labels of a kind of
object, such as every waypoint, so a crowded level can be read. A hidden
kind still shows what is selected of it, and its models stay drawn.

With several things selected, the details panel says how far their
places span along X, along Y and in height. With two selected it also
says how far apart they are.

**Doors and doorways.** A level's layout says where each of its doors
hangs and which way it faces. A door added within 1.5 meters of such a
doorway stands in it, at the doorway's place and facing. The message says
so. With **Snap** ticked, a door let go within 1.5 meters of a doorway
does the same. The details panel's **Snap to doorway** button, or
`edit snap door`, puts the selected door in the nearest doorway however
far away it is. A new map's rooms bring the doorways of the areas they
come from, moved and turned with the rooms. A room joined to another
where its own level had a wall has no doorway there, and a door at such a
place is turned by hand.

**Lining things up.** With **Snap** ticked and the Move tool, a thing let
go lines up with what stands near it. It takes the X of the nearest thing
whose X is within 0.25 meters of its own, and the Y likewise. `edit align`
does it for the selected thing at any time, within 1 meter. Only things
on the same floor and within 30 meters count.

**Measuring.** The toolbar's **Measure** tool measures between two
places. Click one place of the level, then another. The viewport draws a line
between them and says how far apart they are, how far along the floor,
and how far up. A third click starts again. `edit measure A to B` says
the same among the messages. `A` and `B` are each a thing as `select`
names it, or a place as three numbers.

An edit or a command that does nothing says why in a red notice at the
top of the viewport for five seconds, as well as among the messages.

## Sharing a level

A project is shared as a mod of the game. **Export mod** (in the File
menu, `edit export`) saves the project and writes it to a folder, as
files to copy into the game's folder. A player needs the game to use
it, as for any mod of KOTOR.

The folder is `exports/<project>` in kjk's own folder, or the one `edit
export FOLDER` names. An export replaces the one made there before. It
removes only the files that the last export's `kjk-mod-<project>.toml`
lists, then that list and the readme. Any other file in the folder is
left as it is, and the editor says how many there are. A folder that
holds files and no export is refused. The export has two parts.

- **Files the games read.** `override/` holds each level's object list
  (`<area>.git`), the templates, conversations and scripts the project
  brings, and an area file the project changed. A new map's module is in
  `modules/`. The original game and kjk both read these, as they read any
  mod.
- **Files only kjk reads.** The original game ignores them. They are
  named so that two mods in one `override/` do not take each other's
  place.
  - `kjk-area-<area>.toml` for each level: its collision boxes, Jedi
    Academy props, lights and lamps placed by hand, links between floors
    and sun, with the level's module and area named at its top.
  - `kjk-lighting-<project>.toml`: the kinds of fitting and room levels
    the project changed.
  - `kjk-bake/<module>/`: the bake the project keeps of a level.
  - `kjk-journal-<project>.jrl`: the project's quests. kjk adds them
    to the game's journal when it loads.
  - `kjk-mod-<project>.toml`: the mod's name, its version, its levels, its
    quests, and every file it brings with its size and its digest. It
    also lists the files of other mods the project was built on (see
    "A project built on another mod" below).
  - `kjk-ja/<map>/` for each new map that places rooms cut from Jedi
    Academy levels. `rooms.toml` says which rooms the map places and
    where. Beside it is a copy of each level's cuts, such as
    `t1_sour.toml`, which names the level's file by its digest. See
    "A map with Jedi Academy rooms" below.

`kjk-mod-readme.txt` beside the two folders says how to install the mod,
and how many of its files the original game reads.

**A mod's version.** `edit mod version TEXT` sets the version the mod says
it is, and saves the project. It is 1 until it is set. `edit mod version`
says it. The version is kept in `project.toml`.

**A project built on another mod.** The editor reads the game as kjk
does, with the mods installed in it. A mod's loose file in the game's
override folder wins over the game's file. A module's mod file
(`modules/<module>.mod`) wins over the module's own archives. A community
patch and a restored content mod install both kinds of file. So the
levels, templates, conversations and scripts the editor shows are the
installed mods' versions.

The asset picker tags what another mod brings. A tile with the tag
**override** is read from the override folder. A tile with the tag **mod**
is read from the level's mod file. The game's files and the project's
own files have no tag. In `catalog.json` the same templates have the field
`from`, which is `override` or `mod`. A template of another level (the
**Other levels** check box) has no tag.

When a project is exported, the editor looks through every level of the
project. A level names its templates, and a template names its items, its
conversations and its scripts. Each of these files that the game reads
from the override folder or from a mod file, and that the project does not
bring itself, is listed in `kjk-mod-<project>.toml` under `[[needs]]`,
with its size and its digest. A file larger than 1 MB is listed with its
size alone. The answer to `export` says how many files are listed.

The listed files are not copied into the mod. A player installs the other
mod first. kjk reads the list at its start. It says when a listed file is
missing, and when a listed file differs from the one the project was
built on, which means the other mod is installed in another version. The
original game gives no such warning.

Two things are not looked for. A mod's models and textures are not listed,
because a level names them through the game's tables. A line of text that
only a mod's `dialog.tlk` has is not listed either.

**A map with Jedi Academy rooms.** The mod holds none of Jedi Academy's
files. It holds only where the map places each room, and the shapes the
rooms were cut with. When kjk starts without `--project`, it reads these
files and builds each room from the player's own Jedi Academy install,
as the editor does. Building t1_sour's hangar took 0.6 seconds.

- A player needs Jedi Academy installed to play such a map in kjk. The
  original game cannot play it at all, because its rooms are not in the
  module.
- The cuts name the level's file by its digest. A player whose file of
  the level is different gets no rooms from it. kjk then says so at its
  start: "the map kjk_jka_test has rooms of Jedi Academy's
  maps/t1_sour.bsp, which kjk could not build. The installed
  maps/t1_sour.bsp is not the file its rooms were cut from."
- The readme beside the mod says that it needs Jedi Academy.

**Removing a mod.** A mod is removed by deleting the files that its
`kjk-mod-<project>.toml` lists, and then that file.

**Two mods together.** kjk reads the list of every mod at its start, and
says what follows. The commands that need no mod skip this, so they start
at once: `kjk installs`, `kjk games`, `kjk store`, `kjk report show`, and
every `kjk movie` and `kjk lighting` command.

- which mods it found, each with its version and how many files and
  quests it brings;
- when two mods list a file of the same name. The game reads the copy
  that was installed last, so one of the two mods is not whole;
- when a file of a mod is missing, or is not the one the mod brought;
- when a file of another mod that a mod was built on is missing, or is
  not the one it was built on;
- when two mods bring a quest of the same tag. The first one read is
  kept.

**Co-op.** Two machines that play together compare their game data. The
comparison now covers what the mods change beyond the game's files:
every `kjk-area-*.toml` and every `kjk-journal-*.jrl`. A guest whose mods
differ from the host's there is refused, and the refusal names the group
`kjk mods`.

**Saves.** A save made in a level that a mod added does not load once the
mod is removed. kjk then says that the save's level is not in the game's
folder, and that a mod which added the level must be installed again. A
damaged install can lack one of the game's levels, so the message
also says that the game's files may be incomplete.

**kjk reads a mod's own files from `override/` when it runs without
`--project`.** It takes every `kjk-area-*.toml` and `kjk-lighting-*.toml`
at the top of each game's `override/`, and every bake under `kjk-bake/`.
The levels they name then get their boxes, props, lights, lamps and bake,
as a project's levels do. kjk says at its start which levels it found.
With `--project`, kjk plays that project and reads no mod's own files.

kjk looks for these files in the game's `override/` alone. It does not
look in the items of the Steam Workshop. A mod for kjk that is installed
as a Workshop item plays with its ordinary game files, and without its
boxes, props, lights, lamps, bake and quests.

What to know:

- **A mod holds changed copies of the game's files**, as mods of this
  game do: the object lists, the templates and conversations the project
  changed, a new map's rooms, and a kept bake.
- **Two mods that change the same area take each other's place.** Their
  `<area>.git` files have the same name, and so do their kjk files. Two
  adventures whose ways in are in the same level of the game are such a
  pair. kjk says so at its start.
- **A mod's quests show in kjk only.** The original game reads its own
  journal and nothing else.
- **In the original game, a level's object list from `override/` shows
  on a first visit.** Once a save holds the area, the game takes the
  list from the save.
- **What only kjk reads does not exist in the original game.** A level
  that needs its collision boxes or props to be passable is a level for
  kjk.
- **The project's folder is not the mod.** It also holds the project's
  own notes, which the export leaves out.

## Jedi Academy levels

A KOTOR area is made of rooms. A Jedi Academy level is one piece. Before a
Jedi Academy level can be used as rooms of a map, it has to be cut into
rooms. `kjk-sdk ja LEVEL` opens a level for that, and so does
picking the level in the Jedi Academy tab of the editor's start screen.

```bash
kjk-sdk                               # pick a level in the Jedi Academy tab
kjk-sdk ja t1_sour                    # the project is named after the level
kjk-sdk ja mp/ffa3 --project town     # the rooms are kept in the project "town"
```

The level opens as one room, called the rest of the level. It is shown lit
by its own stored light. The rest of the level is gray, and every room cut
from it has its own color. The panel on the left has the tool and
lists the rooms, each with the triangles drawn in it.

**Cutting a room.**

1. Click the viewport. Each click places a point where it meets the level. A
   shape takes up to 32 points.
2. The points make a shape, drawn in the viewport in yellow as they are
   placed. The shape is the smallest solid without a dent that holds every
   point.
3. **Cut new room** gives everything inside the shape to a new room.
   **Add to room** gives it to the room selected in the list.

A shape has no dent, so a room with a bend is made of two shapes: cut the
first, then add the second to it.

**Adjusting a shape.** Until a shape is cut, its points can be moved and
added to. The point or the line under the pointer is drawn stronger.

- **Drag a point** to move it. The point stays at its own height and
  follows the pointer over that height.
- **With Shift held**, the drag moves the point up and down. A point can
  so be put in the air, where no click lands.
- **With Alt held**, the dragged point sticks to the level: it goes where
  the pointer meets a surface, as a click does.
- **Click a line of the shape** to place a new point on it. A drag that
  starts on a line places the point and moves it at once. The new point
  lies between the two points the line joins, so the shape stays as it is
  until the point is moved. A line of a shape that reaches up or down
  joins the raised or lowered copies of two points, and the new point is
  placed between those two points themselves. A line that stands on one
  point, from its lowered to its raised copy, takes no new point.

Points placed at different heights give a shape whose top and bottom are
not flat. They are made of triangles, and the lines between those
triangles are drawn faintly. Such a line is one where the two faces it
joins lie within 25 degrees of one plane. It is part of the shape like any
other line, but it takes no new point.

**How far a shape reaches.** A click lands on a surface. Points clicked on
a floor lie in one plane and have no inside, and a hall under an open sky
has no ceiling to click. So the shape also reaches from each point.

- **Extrude up** is how far the shape reaches above each point. It starts
  at 8 meters.
- **Extrude down** is how far it reaches below each point. It starts at 1
  meter.
- **Margin** moves every face of the shape out. It starts at 10
  centimeters, so that a wall the points were clicked on is inside.

With all three at 0 the shape is exactly the points, in any direction.

**What a cut takes.** A triangle that a shape's face crosses is cut there,
and each part goes to its own side. A hangar's floor may be one triangle
50 meters long, so without this a room's edge would follow the level's
triangles and not the shape. A static model is cut the same way.

**Later cuts take from earlier ones.** The cuts are kept in the order they
were made. A place belongs to the room of the last cut that holds it, and
to the rest of the level when no cut holds it. A small room can therefore
be cut out of the middle of a large one.

**The other buttons.**

- **Undo point** and **Clear points** change the shape
  being placed.
- **Delete room** deletes the selected room. Its space goes back to
  what it was cut from.
- The **Name** field names the selected room. Enter sets the name.
- **Undo** reverts the last change.
- A click on a row of the list selects a room, and the other rooms are
  dimmed. Ctrl and a click on the viewport selects the room there.

**Adjusting a room after it is cut.** The selected room lists its shapes,
in the order they were made, each with two buttons.

- **Edit** places the shape's points again, with its reach, to be
  dragged and added to as before it was cut. The room keeps its old shape
  until **Apply** gives it the new one. **Cancel** leaves the
  shape as it was. While a shape is adjusted, no new room can be cut.
- **Remove** removes the shape. What it held goes back to what it was
  cut from. The room stays, with its other shapes.

**Seeing the level's textures.** The **Show** switch under the list selects
how the level is drawn. **Room colors** colors everything by its room,
as above. **Textures** draws the level as the game draws it, with its
textures, its own light, its sky and its doors. Every room's shapes are
then drawn as outlines in the room's color, the selected room's stronger.

**Where the rooms are kept.** Every change is saved at once, as
`ja-rooms/<level>.toml` in the project's folder. The file holds the rooms'
names, each cut's points and reach, the level's path, and the digest of
the level's file. It holds nothing of the level itself, which stays in
Jedi Academy's install. A point is a place in the file it was placed in,
so rooms made for another file of the same name are refused.

**Commands.** `edit point X Y Z` (meters), `edit move POINT X Y Z`,
`edit edge POINT POINT [SHARE]` (a new point between two, half way
unless a share from 0 to 1 is given), `edit points undo`,
`edit points clear`, `edit up METRES`, `edit down METRES`,
`edit margin METRES`, `edit cut [NAME]`, `edit add ROOM`,
`edit delete ROOM`, `edit rename ROOM NAME`, `edit select [ROOM]`,
`edit adjust ROOM N` (the room's Nth shape), `edit apply`, `edit cancel`,
`edit unshape ROOM N`, `edit view textures` or `edit view rooms`, and
`edit undo`. A room is named by its number in the list or by its name. A
point is named by its number, from 1, in the order the points were
placed. A number is finite: `nan` and `inf` are refused. `edit cut` ends
an adjusting, and the adjusted shape stays as it was. `dump` writes the
rooms as the fact `ja_rooms`.

### Jedi Academy rooms in a new map

A room cut from a Jedi Academy level can be placed in any new map. When
a map is opened, the Rooms tab lists every room of every level that any
project keeps rooms of, the rest of each level among them.

- A level the map's own project keeps rooms of is listed from that
  project alone.
- A level that only other projects keep is listed from the project whose
  rooms of it changed last. Its rooms show that project's name, such as
  "t1_sour hangar (Jedi Academy, project t1_sour)".

Saving a map that places a room cut in another project copies that
level's cuts file (`ja-rooms/<level>.toml`) into the map's project. The
file holds only the shapes and the rooms' names. The map's project then
keeps everything it needs, and plays without the other project. Later
changes to the other project's cuts do not reach the map. To change the
map's rooms, open the level with the map's project named:
`kjk-sdk ja t1_sour --project my_map`.

**What the map keeps.** The map keeps a Jedi Academy room as the level's
path and the room's name (`ja_level` and `ja_room` in `kjk-map.toml`). It
keeps none of the room's geometry, textures or light. The module that
saving writes (`modules/<name>.mod`) leaves the room out too. So a map
holds nothing of Jedi Academy's files, and a player needs their own copy
of Jedi Academy to play it.

**How kjk builds the room.** Each time the editor or the game opens the
project, kjk reads the level from the Jedi Academy install and builds
each room the map needs as a KOTOR room, in memory. No file of it is
written. The room is built as follows.

- Its model holds the room's part of the level, as the rooms tool's
  **Textures** view draws it, with the level's textures and its own stored
  light. A surface the level draws from both sides is drawn from both
  sides. An animated texture shows its first picture.
- Its collision is every drawn triangle of the room, as for a KOTOR room. A
  surface that a body passes through in Jedi Academy, such as water or a
  hanging cloth, is left out of the collision.
- Its walkmesh is the level's floor inside the room. The level's floor is
  every surface that faces up and stops a body (`docs/COLLISION.md`). All
  of it is walkable. Footsteps sound as the level's own material for each
  surface says: snow on Hoth's snow, metal on its walkways. Each face of
  the walkmesh takes the KOTOR material closest to that ground. KOTOR has
  no snow, sand or gravel, so the texture's name carries the word KOTOR's
  ground rule listens for, such as `jsnw` for snow.
- Its navigation mesh joins its floors as the level's own navigation mesh
  does. Floors whose edges meet within a step's height are joined, and so
  are floors that a gap of 30 centimeters or less parts. An area holding
  any Jedi Academy room joins all of its floors this way, its KOTOR rooms'
  too.

Building t1_sour's two rooms takes under a second. The rooms' names,
such as `ja8c722675cf2396`, are made from the level's path and the
room's name. Renaming a room in the rooms tool therefore removes it from every map that placed
it.

A room is built in the level's own coordinates. The map keeps the place
in the level that it moves the room from (`from` in `kjk-map.toml`), and
moves both the room's model and its walkmesh from that same place. So a
room placed in a map stays on its walkmesh when its cuts change later.
Before this was so, the model was built round the middle of the room's
floor, which moves when the cuts or the floor change. A room placed away
from its home place then drew apart from its walkmesh and its navigation
mesh.

**Seams.** A Jedi Academy room meets another room as a KOTOR room does.
Two rooms cut from one level and both placed at their home places
(`edit add room MODEL home`) meet along their cut, and a character walks
from one into the other. t1_sour's hangar and the rest of the level so
placed give the same navigation mesh as the whole level: 482 pieces, and
the hangar's piece is the largest. A Jedi Academy room also meets a
KOTOR room where an edge of one's floor lies on an edge of the other's,
which "Snap to seam" finds. A Jedi Academy room's floor has many short
edges, so "Snap to seam" can find an edge nearer than the one meant. In a
test, the hangar moved 67 centimeters off its home place met a seam 44
centimeters from home. Rooms of one level are therefore best placed at
their home places.

**A Jedi Academy sky.** A new map can show one of Jedi Academy's sky
boxes round it. **Sky** in the details panel's "Level settings" lists every
sky box whose six pictures Jedi Academy's archives hold, and **none**.
The base game has 17 such boxes. Some boxes that Jedi Academy's shaders
name have no pictures, such as `textures/skies/hoth`, and are not
listed. Hoth's siege level uses `textures/skies/hevil`, a gray sky over
snow and sea.

- The map keeps the box's name (`ja_sky` in `kjk-map.toml`), and none of
  its pictures. kjk reads the six pictures from the player's own Jedi
  Academy install when the map is drawn.
- The box is drawn 2 kilometers from the viewer, round the camera, as
  the Jedi Academy viewer draws a level's sky. It is not a room. It has
  no floor, nothing collides with it, and a click into the sky selects
  nothing.
- `edit area sky NAME` gives the map that box, and `edit area sky none` removes
  it. The agent link's `catalog.json` lists the boxes as
  `ja_skies`.
- An exported mod carries the box's name in `kjk-ja/<map>/rooms.toml`.

**Sharing the map.** **Export mod** takes the map's Jedi Academy
rooms and sky with it, as their places, their cuts and the sky's name,
and none of Jedi Academy's files ("Sharing a level", "A map with Jedi
Academy rooms").

**What a Jedi Academy room does not have yet.** Its doors and lifts are
drawn shut and do not move, and they block the way. Its level's own sky is not taken with it, but a map can show any of Jedi
Academy's sky boxes ("A Jedi Academy sky" above).
Its walkmesh's outline gets KOTOR's walls, so a character cannot jump
onto a ledge higher than a step, except onto furniture under a roof
(`collision_odyssey::edges`). Its light is Jedi Academy's own and does not
match the KOTOR rooms' light yet.

## Limits of the prototype

- **A new map's rooms are the games'.** There is no new geometry
  yet, and a room is not resized. Rooms from different
  areas carry their own baked light, so a mixed map shows seams in its
  lighting.
- **A new map is played in kjk only.** Its module has no AI paths (PTH),
  no map picture, and walkmeshes whose edges name no neighboring room,
  which the original game needs. Every room sees every room.
- **Lights without a bake are live.** A level whose project has its own
  lights or lamps but keeps no bake is lit by them live in play. The live
  fitted lights are still a trial, and a bake is what the level looks like
  once it is done.
- **Props are not in the navigation mesh.** A solid prop is solid for
  every body, but the game's characters do not path onto it or around it.
  A walkable box or a nav blocker placed with it does that.
- **Props are lit by the floor under them, not by their lamps.** A KOTOR
  room is lit by its lightmaps, which a Jedi Academy prop does not have
  (below, "How props are lit"). Without a bake, a prop takes the room's
  light where it stands as a whole, so a prop beside a lamp is not
  brighter on the side that faces it, except from the live fitted
  lights. A bake lights each prop texel by texel.
- **Everything but a lamp turns about Z only.** A box has a yaw but no
  pitch or roll, so a ramp is built from boxes laid as steps. A Jedi
  Academy prop has a yaw alone too.
- **Co-op compares a project by its digest.** The fingerprint of the
  game's data does not cover a project's folder. A host and a guest that
  both play with `--project` compare the project instead: its levels'
  object lists and kjk-only content, its templates, items, quests,
  conversations, new maps and compiled scripts. A guest whose project
  differs is refused, and the refusal names the group `kjk mods`. The
  project's kept bake and lighting rules are not compared. They change
  only what is drawn.
- **Saves made in an edited area** hold the edited area's objects. Loading
  such a save without the project, or with a changed project, may move or
  lose objects. kjk does not warn about this yet.
- **One level at a time.** A project's levels are edited one by one, and
  the editor starts again to move between them. A level cannot be taken
  out of a project yet.
- **An exported new map is for kjk.** Export writes a new map's `.mod`
  beside the files for `override/`, but the module lacks what the
  original game needs to play it, as the limit on new maps above says.
- **The viewport is drawn under the panels.** The scene's camera fills the
  window, and the panels cover its edges.

## Future work

These come after the prototype: navigation that includes the added
props, export of a new map for the original game (its walkmeshes'
neighbors, AI paths and a map picture),
rooms made in Blender, markers for vehicle
routes and spawn points for vehicles and jetpacks, and editing an area
together in co-op.

## Checks

- The approved test `level_edit_round_trip` (`docs/TESTS.md`) edits a GIT
  made by the test, saves the project to a temporary folder and reads it
  back. It needs no install.
- `level_edit_project_scripts` compiles a project's scripts in a folder the
  test makes, and `script_vm` runs scripts compiled from source.
- `level_edit_sun` turns and raises the area's sun round the level's
  middle, keeps it in the area file, and restores the game's with undo.
- `level_edit_selection` selects three objects and a prop, moves, turns,
  copies and deletes them each as one undo step, and copies a chair with
  its template into another project, where the template takes a new name.
- `level_edit_nav_links` adds links between two made-up floors, finds the
  first link of a way, keeps routes on foot as they were, writes a mesh
  without links as before, and checks jumps and drops on boxes.
- `level_edit_turned_rooms` turns a made-up room's walkmesh and model,
  finds a point on the same face before and after, and has the map keep
  the room's yaw.
- `level_edit_levels` adds levels to a project, keeps each level's
  objects and kjk-only content apart, saves and reopens them, and refuses
  a level for a new map.
- `level_edit_templates` changes a creature's, a store's and an
  encounter's template beyond its scripts, places a new encounter with
  spawn points, reads the encounter as kjk's module reader reads it, and
  has a project keep the templates.
- `level_edit_conversations` builds and changes a conversation, reads
  it as the walk reads it, and has a project keep it.
- `level_edit_logic_blocks` writes blocks as a script, reads them back,
  and compiles every kind; `script_vm` checks the debug notes and a
  watched run.
- `level_edit_ways_and_settings` places a door, leads doors and a
  trigger's outline, leads another area's door into a new map, changes the
  area's settings, and saves and reads it all back.
- `level_edit_light_rules` changes a kind of fitting and a room's level
  in rule files the test makes, and undoes both in the editor. `level_edit_fitted_lights` places,
  changes and saves lights placed by hand.
- `level_edit_nav_edits` checks what walkable boxes, nav blockers and nav
  floors do to the navigation mesh. `level_edit_new_map` creates a new map,
  adds and moves its rooms, and saves its module.
- `tools/level-editor/tomb-replay/replay.py` is a benchmark, not an
  approved test. It needs KOTOR 1 installed. It rebuilds a whole level, the
  Tomb of Vessk Tarn, through the agent link from about 220 commands: 17
  rooms, a quest, two items, a sealed door, a terminal's quiz, a guardian
  and seven lights. It passes when every command is answered ok, the
  level's facts are the expected ones, a trial of the quiz opens the seal,
  and the level exports as a mod. A run takes about 35 seconds.
- `tools/level-editor/big-level/measure.py` measures how the editor
  holds a big level. It fills a new map with 1,000 objects, 200 lights and
  50 conversations through the agent link, then reads the editor's own
  timings. It passes when the editor draws 60 frames a second while idle,
  a save takes under 2 seconds, and the scene is drawn again after an
  edit in under 1 second. It needs a window.
- `tools/level-editor/tomb-speedrun/run.py` plays the tomb with no
  person at the controls. `kjk playthrough` walks `tomb.route`: into the
  tomb from the Valley of the Dark Lords, the datapad, the carvings, the
  terminal's quiz, the guardian and the reward. It passes when every goal
  is met, the tomb's quest is closed, and the party carries the reward.
- `tools/level-editor/three-maps/build.py` is a benchmark too. It builds
  the Three Halls: three new maps and a level of the game in one project.
  With `--play` it installs the exported mod into a stand-in for the
  game's folder, and `kjk playthrough` walks from Dreshdae into the hub,
  to each wing and back, and out again.
- `tools/level-editor/two-mods/check.py` installs the tomb and the Three
  Halls side by side in a stand-in for the game's folder. It passes when
  the journal has both mods' quests, both mods play, kjk names a replaced
  file, and the Three Halls still plays after the tomb is removed by its
  own list of files. A run takes about two minutes.
- The demo (`LEVEL-EDIT-DEMO.md`) shows every behavior on the Ebon Hawk,
  by hand in a window and as headless runs whose dumps say what changed.
