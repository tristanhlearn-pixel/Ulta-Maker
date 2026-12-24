# Animation

Skinned models have a `skeleton`; clips in `anims/` play on any skeleton with matching bone names.

## Skeletons
`skeleton = "humanoid"` or `"quadruped"` (from `library/lib/rigs.luau`), or a list of bones with joint positions in model space:
```lua file=models/worm_doc.luau
return {
	skeleton = {
		{ name = "a", pos = vec3(0, 0.1, 0), radius = 0.1 },
		{ name = "b", parent = "a", pos = vec3(0, 0.5, 0), radius = 0.1 },
		{ name = "c", parent = "b", pos = vec3(0, 0.9, 0), radius = 0.1, tip = vec3(0, 1.2, 0) },
	},
	build = function() return geo.capsule(0.1, 1, { rings = 6 }):move(vec3(0, 0.6, 0)):subdivideTo(0.08):mat("#c96f5a") end,
}
```
Geometry is weighted to the nearest bones automatically. `geo:bone("head")` pins a rigid piece such as a helmet to one bone.
Humanoid bones: `hips spine chest neck head shoulderL armL forearmL handL thighL shinL footL` and the same with `R`. Characters face -Z, so `L` is at -X.

## Clips
Rotations are degrees relative to the rest pose; positions are offsets. About X, positive swings a hanging limb forward (bend elbows with +X, knees with -X); lean a torso forward with -X.
```lua file=anims/sway_doc.luau
return { length = 1, loop = true,
	tracks = { ["b.rot"] = { { 0, vec3(0, 0, -20) }, { 0.5, vec3(0, 0, 20), "smooth" }, { 1, vec3(0, 0, -20) } } },
	pose = function(t, phase) return { c = vec3(math.sin(phase * math.pi * 2) * 30, 0, 0) } end,
	events = { { 0.5, "tick" } },
}
```
`tracks` keys are `"bone.rot"`, `"bone.pos"` or `"bone.scale"` with `{time, value, ease}`; eases are `linear smooth step in out back`. `pose` computes bones with code. `events` arrive at `onAnim(event)`; one-shot clips also send `end:<clip>`.
For a character use the library's `droid` (params `paint accent glow height bulk heavy`), or build one on the same skeleton. Library clips: `idle walk run sprint jump aim punch death`. View them with `look` asset `anims/run`, anim `droid`.

## Playing
```lua run
local e = world.spawn("droid", { name = "actor" })
e:play("idle")
e:play("run", { fade = 0.2, speed = 1.1 })
e:blend({ idle = 0.3, walk = 0.7 })                          -- weights; clips stay in step
e:play("aim", { layer = "arms", mask = "chest" })            -- upper body only, over the legs
e:play("punch", { layer = "hit", mask = { "chest" }, loop = false, restart = true })
e:stopAnim("arms", 0.2)
e:turnBone("head", vec3(0, 30, 0))                           -- added on top of clips; nil removes it
e:ik("handR", { target = vec3(0.4, 1.3, -0.5), pole = vec3(1, 1, 0) })
e:ik("head", { lookAt = vec3(3, 2, -5), limit = 60 })
local gun = world.spawn({ name = "gun", model = geo.box(0.05, 0.1, 0.4), parent = e:bone("handR") })
e:ik("head", nil)
e:ragdoll(vec3(0, 2, 4))                                     -- hands the body to physics, with a push
e:destroy()
```
`mask` is a bone (with everything below it) or a list. `additive = true` adds a clip on top. `e.animation` lists what is playing. Imported `.glb` clips keep their names; `world.modelInfo(id).clips` lists them.

## State machines
`animators/<name>.luau` says which clips play in which state and what leads from one to the next. `e:animator("name")` runs it; its fields are the parameters, so gameplay code only sets values.
```lua file=animators/walker_doc.luau
return {
	params = { speed = 0, grounded = true, hit = false },
	start = "move",
	states = {
		move = { blend = "speed", clips = { idle = 0, walk = 1.6, run = 5 } },     -- clips at values of a parameter; neighbours are mixed
		air = { clip = "jump", fade = 0.1 },
		hurt = { clip = "punch", loop = false, next = "move", enter = function(e, a) a.hit = false end },
	},
	rules = {                                                                      -- checked in order, every frame
		{ from = "move", to = "air", when = function(a) return not a.grounded end },
		{ from = "air", to = "move", when = function(a) return a.grounded end },
		{ to = "hurt", when = function(a, seconds) return a.hit end, fade = 0.05 }, -- without `from`: from any state
	},
}
```
```lua run
local d = world.spawn("droid", { name = "walker" })
local a = d:animator("walker_doc")
a.speed = 2.4
a.hit = true
world.after(0.1, function() assert(a:is("hurt") or a:is("move")) end)
```
`layer` and `mask` keep a second machine on part of the body: `d:animator({ layer = "arms", mask = "chest", states = ... })`. `a:go("state")` jumps, `a:is("state")` asks, `a:stop()` ends it.
