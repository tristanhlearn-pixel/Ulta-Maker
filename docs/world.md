# World and entities

Everything in a scene is an entity. `world` creates and finds them; an entity object reads and changes one.

## Scenes
A scene returns a function `(world)` or a table: `env` (see environment), `terrain` (name), `entities` (list of spawn tables, each may have `prefab`), `build = function(world)`. `world.load("name")` switches scene; `world.scene()` is the current name.

Changes made by hand in the editor are saved beside the scene in `scenes/<name>.edits.luau` and applied while it spawns. You can edit that file too, or fold its values into the scene and delete it:
```lua
return {
	change = { ["crate#3"] = { was = vec3(4, 0, 0), pos = vec3(1, 0, 2) }, ["lamp#1"] = { was = vec3(0, 3, 0), gone = true } },
	add = { { prefab = "crate", name = "crate", pos = vec3(4, 0, 0) } },
	env = { exposure = 0.5 },
}
```
`was` is where the scene itself puts the thing; by it the change finds the same thing again after you have rewritten the scene, or the nearest of that name. So feel free to regenerate a scene: what the user moved by hand stays moved. `prefabs/<name>.edits.luau` holds changes the user gave to all of a kind.

## Spawning
`world.spawn("name", {...})` uses `prefabs/name`, else `models/name`. `world.spawn({...})` describes one inline. It returns the entity.

| Key | Meaning |
|---|---|
| `name`, `tags`, `data` | identity; `data` copies fields onto the entity |
| `pos`, `rot`, `scale`, `parent` | placement, relative to the parent |
| `model`, `params`, `material`, `shadows`, `cull` | looks; `model` is an id, a Geo or a model table; `material` is a name, a colour such as `"#8a8d90 metal=1"`, a definition in place such as `{ base = "lava", uniforms = { crust = 0.3 } }`, or `{ wood = ... }` with one of those per material of the model |
| `set` | values for this object's material: `{ tint = "#ff0000", rust = 0.2 }` |
| `body` | see physics: `"static"`, `"dynamic"`, `"character"`, `"kinematic"`, `"sensor"` or a table |
| `light` | `{type="point"/"spot"/"rect", color, intensity, range, angle, softness, size, shadows}`; intensity 1 lights a surface 1 m away like full sun |
| `script`, `scripts` | `"name"`, or `{ "a", b = {param = 1} }` |
| `play`, `fx`, `sound` | start a clip, effect or sound attached to it |
| `brain` | behaviour with senses, see ai |
| `movable` | `true` keeps it out of baked light |
| `floating` | `true`: belongs in the air, so the placement check says nothing |
| `children` | list of spawn tables, each may name a `prefab` |
| `onHit(e, other, speed)`, `onTrigger(e, other)`, `onTriggerEnd`, `onAnim(e, event)`, `onDestroy(e)` | inline callbacks |

A prefab file returns the same table (or a function of `params` returning it). Options given to `spawn` override it; tags and body settings are merged.

```lua run
local e = world.spawn({ name = "lamp", model = geo.sphere(0.2), material = "#ffd9a0 glow=3", pos = vec3(0, 3, 0), light = { color = "#ffd9a0", intensity = 4, range = 12 } })
e.hp = 20                                   -- any field you like
e.pos += vec3(0, 1, 0)
e:tag("light"):lookAt(vec3(5, 0, 0))
assert(world.find("lamp") == e and #world.all("light") == 1)
e:destroy()
```

## Entity
Read and write: `pos rot quat scale vel spin visible parent`. Read: `worldPos worldQuat forward right up alive name id animation`.
Methods: `destroy() tag(...) untag(t) has(t) lookAt(p) dist(entity or point) toWorld(p) toLocal(p) attach(parent, keepPlace) detach() part("name") bone("name") model(id, params) material(name) set(uniform, value) light(t) body(t) script(name, params) getScript(name) send("method", ...) play blend ik ragdoll impulse walk` (see the animation and physics pages).
`e:set("emissive", vec3(3,0,0))` changes one entity only: `color alpha rough metal emissive wind` or any uniform of its material.

## Finding things
`world.find(name)`, `world.all(tag)`, `world.count(tag)`, `world.near(pos, radius, tag)` (nearest first), `world.ray(...)`, `world.overlap(...)` (see physics).

## Scripts
`scripts/x.luau` returns a table of functions; `self.entity` is the owner and each of `params` is copied to `self`.
```lua file=scripts/spinner_doc.luau
return {
	params = { speed = 90 },
	start = function(self) self.home = self.entity.pos end,
	update = function(self, dt)
		self.entity.rot += vec3(0, self.speed * dt, 0)
		self.entity.pos = self.home + vec3(0, math.sin(world.time * 2) * 0.2, 0)
	end,
	onHit = function(self, other, speed) end,
	hurt = function(self, amount) self.entity:destroy() end,   -- other code calls e:send("hurt", 5)
}
```
`limits = { speed = { 0, 360 }, mode = { "slow", "fast" } }` beside `params` gives those values sliders and lists in the editor.
Hooks: `start`, `update(dt)` every frame, `fixed(dt)` at 60 Hz with physics, `stop`, `onHit(other, speed)`, `onTrigger(other)`, `onTriggerEnd(other)`, `onAnim(event)`, `onExplosion(pos, power)`. A script that errors is reported once and stopped.

## Time and events
```lua run
world.after(0.5, function() end)
local t = world.every(1, function() return false end)   -- return false to stop
world.cancel(t)
local v = { x = 0 }
world.tween(v, { x = 10 }, 0.4, "out", function() end)  -- linear smooth in out back bounce elastic
world.run(function() wait(0.2) waitUntil(function() return v.x >= 10 end) end)
world.on("score", function(n) world.lastScore = n end)
world.emit("score", 5)
assert(world.lastScore == 5)
```
`world.dt`, `world.time`, `world.timeScale(0.3)`, `world.onUpdate(fn)`.

## Saving
```lua run
world.save("doc", { pos = vec3(1, 2, 3), coins = 12, bag = { "key", "rope" }, story = world.story() })
local d = world.loadSave("doc")                                -- nil if there is none
assert(d.pos == vec3(1, 2, 3) and world.saves()[1].name == "doc")
world.deleteSave("doc")
```
Values, vectors and tables of them can be saved; save an entity as its name and values. The save before is kept and used if the newer one is damaged. For slots in the pause menu see ui.

## Maths
`vec3(x,y,z)` supports `+ - * /`, `.x .y .z`, and `:length() :unit() :dot(b) :cross(b) :dist(b) :lerp(b,t) :flat() :withY(y) :yaw() :angle(b)`. `quat(vec3 degrees)` multiplies with quats and vectors; it has `.forward .right .up .euler`, `:slerp(q,t)`, `:inverse()`. `lookRotation(dir)`.
`lerp clamp remap(x,a,b,c,d) smoothstep(a,b,x) approach(x,to,step) damp(a,b,rate,dt) dampAngle angleDiff`. `rng(seed)` gives `:range(a,b) :int(a,b) :pick(t) :chance(p) :dir() :inCircle(r) :shuffle(t)`; use it instead of `math.random` so runs repeat.
