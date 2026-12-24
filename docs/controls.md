# Input and cameras

## Input
Actions are named in `game.luau`: `input = { dash = { "Q", "PadB" } }`. List them for players in `controls` (see ui, the pause menu). Built in: `jump fire aim reload use sprint crouch pause`.
`input.down(n)`, `input.pressed(n)`, `input.released(n)` take an action or a key. Keys: letters, digits, `Space Shift Ctrl Alt Tab Enter Escape Up Down Left Right F1`..`F12`, `Mouse1 Mouse2 Mouse3`, `PadA PadB PadX PadY PadLB PadRB PadLT PadRT PadStart PadUp`...
`input.move()` is WASD, arrows or left stick as `vec3(right, 0, back)`. `input.look()` is mouse or right stick in degrees. `input.wheel()`. `input.grab(true)` locks the mouse for first and third person. `input.cursorOn(y)` is where the cursor points on the ground plane, `input.cursorRay()` gives origin and direction.

## Cameras
Set `world.camera.rig` to a ready-made rig or your own `function(cam, dt)`; it runs after all scripts.
```lua run
local e = world.spawn({ name = "t", model = geo.box(1, 1, 1) })
world.camera.rig = world.rigs.first(e, { height = 1.65 })             -- also turns the entity
world.camera.rig = world.rigs.third(e, { distance = 5, height = 1.6, shoulder = 0.5, pitch = -12 })
world.camera.rig = world.rigs.top(e, { distance = 18, angle = 60, yaw = 0, look = 0.3 })   -- look: lean toward the cursor
world.camera.rig = world.rigs.side(e, { distance = 14 })
world.camera.rig = world.rigs.orbit(vec3(0, 1, 0), { distance = 9, speed = 15 })
world.camera.rig = world.rigs.path({ { pos = vec3(0, 2, 9), look = vec3(0, 1, 0) }, { pos = vec3(9, 3, 0), look = vec3(0, 1, 0), time = 3 } }, function() end)
world.camera.fov = 75                    -- or world.camera.ortho = 20 (metres tall); near, far
world.camera.shake(0.4)
```
First and third rigs store `world.camera.yaw` and `.pitch`; turn movement with `quat(vec3(0, world.camera.yaw, 0)) * input.move()`. `world.camera.toScreen(p)` gives pixels or nil.
First-person weapons: `world.spawn({..., parent = world.camera, pos = vec3(0.2, -0.2, -0.5), shadows = false})`.

## Cutscenes and other sequences
`sequences/<name>.luau` puts camera shots, movements, clips, effects, sounds and words on one timeline; `world.sequence("name")` plays it. See the whole thing at once with `look` asset `sequences/<name>`.
```lua file=sequences/arrival_doc.luau
return {
	length = 7, bars = true, fade = { 0.5, 0.5 }, skip = true,                      -- black bars, fade in and out, Space skips
	camera = {                                                                      -- each key starts with its time
		{ 0, pos = vec3(6, 1.2, 8), look = "hero", fov = 35 },                         -- look at a point or an entity
		{ 3.5, pos = vec3(2, 1.8, 5), look = "hero", fov = 28 },
		{ 3.5, cut = true, pos = vec3(-3, 4, 6), look = vec3(0, 1, 0), fov = 55 },     -- a cut; keys after it glide again
		{ 7, pos = vec3(-3, 2, 4), look = vec3(0, 1, 0), shake = 0.3 },
	},
	tracks = { hero = { { 0, pos = vec3(0, 0, -6), rot = vec3(0, 180, 0), play = "walk" }, { 3.5, pos = vec3(0, 0, 0), ease = "linear", play = "idle" } } },
	text = { { 0.8, 3, "They said nobody was left." } },
	events = { { 3.6, "alarm" }, { 5, function(world, seq) world.env({ exposure = -0.5 }) end } },
}
```
```lua run
local hero = world.spawn("droid", { name = "hero" })
local s = world.sequence("arrival_doc", { actors = { hero = hero }, onDone = function() end })
assert(s.length == 7 and world.playing == s)
s:stop()                                                                          -- the camera goes back to its rig
```
Also `sounds` and `fx` (`{ time, "name", pos = point or "entity" }`), `loop`; camera keys take `roll ease follow` (`follow = "car", pos = vec3(0, 3, 8)` rides along). `s:seek(t)`, `s.speed`. Without `camera`, a sequence just runs beside the game: lifts, patrols, machinery. While one with a camera plays, `world.playing` is set; let player scripts wait for it.
