# Navigation and AI

`world.nav({center, size, cell, radius, height, step, slope, ignore})` maps where a character can walk, from static colliders in that box. It handles several floors. Build it after physics has seen the level, and again if the level changes.

```lua run
world.spawn({ name = "floor", model = geo.box(30, 1, 30), pos = vec3(0, 49.5, 0), body = "static" })
world.after(0.1, function()
	world.grid = world.nav({ center = vec3(0, 52, 0), size = vec3(30, 8, 30), cell = 0.5 })
	local path = world.grid:path(vec3(-10, 50, 0), vec3(10, 50, 5))     -- list of points or nil
	local spot = world.grid:random(vec3(0, 50, 0), 10)                  -- always reachable from the first point
	local near = world.grid:snap(vec3(9, 50, 9), 3, vec3(0, 50, 0))     -- nearest walkable spot; the last argument asks for one reachable from there
end)
```
A moving agent: `local agent = grid:agent({ avoid = "enemy", arrive = 1.5 })`, then each frame `local dir = agent:step(e, goal, dt)` returns a direction for `e:walk(dir * speed)`; `agent:arrived(e)`.

## Brains
`brains/<name>.luau` is behaviour as states with rules between them. Give one with `brain = "name"` in `spawn`, or `e:brain("name", params)`. Every decision is recorded with its reason, so `inspect {logic: true}`, `look {names: true}` and the editor's *Logic* page show what everybody is doing and why: look there first when somebody "just stands there".
```lua file=brains/guard_doc.luau
return {
	params = { speed = 2.2 }, start = "patrol",
	see = { tag = "player", range = 16, angle = 110, memory = 3 },                 -- looks for the nearest entity with the tag
	hear = true,                                                                  -- world.alert(pos, radius) reaches it
	states = {
		patrol = { update = function(self) self:wander(8, 1.4) end },
		look = { enter = function(self) self.spot = self.heard end, update = function(self) self:walk(self.spot, self.speed) end },
		chase = {
			enter = function(self) world.say(nil, "[shouting]") end,
			update = function(self) self:walk(self.lastSeen, self.speed * 1.7, { near = 1.6 }) end,
		},
		strike = {                                                                  -- telegraph, then hit: fair and readable
			enter = function(self) self:stand() self.entity:play("punch", { layer = "arm", mask = "chest", loop = false, restart = true }) end,
			update = function(self) if self.target then self:face(self.target) end end,
		},
	},
	rules = {                                                                      -- checked in order, every frame
		{ from = { "patrol", "look" }, to = "chase", when = function(self) return self.sees end, why = "sees the player" },
		{ from = "patrol", to = "look", when = function(self) return self.heard ~= nil end, why = "heard something" },
		{ from = "chase", to = "strike", when = function(self) return self.target and self.entity:dist(self.target) < 1.8 end, why = "close enough" },
		{ from = "strike", to = "chase", when = function(self, seconds) return seconds > 1 end, why = "blow is over" },
		{ from = "chase", to = "patrol", when = function(self) return not self.target end, why = "lost the player" },
		{ from = "look", to = "patrol", when = function(self, seconds) return seconds > 6 end, why = "found nothing" },
	},
}
```
```lua run
world.spawn({ name = "floor", model = geo.box(30, 1, 30), pos = vec3(0, -0.5, 0), body = "static" })
local g = world.spawn("droid", { name = "guard", pos = vec3(0, 0.05, 0), body = "character", brain = "guard_doc" })
world.after(0.2, function() world.alert(vec3(4, 0, 4), 20) end)
world.after(0.6, function() assert(rawget(g, "_brain").state == "look") end)
```
In a state, `self` has `entity state time` (seconds in it) and the params; from the senses `sees`, `target` (until `memory` seconds after it was last seen), `lastSeen`, `lost` (seconds since), `heard`. It can `self:walk(goal, speed, { near, avoid })` (true once there; around obstacles when `world.grid` holds a map), `self:face(point or entity)`, `self:wander(radius, speed)`, `self:stand()`, `self:canSee(entity)` and `self:go("state", "why")`. `rules` without `from` apply in every state. `init(self)` runs once, `always(self, dt)` every frame. Shots, steps and doors should call `world.alert(pos, radius, source)`.
Good opponents telegraph: turn, pause and play a sound before attacking; miss the first shots; lose track of the player after a few seconds.
