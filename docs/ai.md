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

## Behaviour
Write states as functions in a script. Sight is a distance check, a facing check and a ray:
```lua file=scripts/guard_doc.luau
return {
	params = { speed = 2.5, sight = 18, view = 60 },
	start = function(self) self.state = "patrol" self.agent = world.grid and world.grid:agent({ avoid = "enemy" }) end,
	sees = function(self, t)
		local e = self.entity
		local eye = e.pos + vec3(0, 1.6, 0)
		local d = t.pos + vec3(0, 1.2, 0) - eye
		if d:length() > self.sight or e.forward:angle(d) > self.view then return false end
		local h = world.ray(eye, d, d:length(), { ignore = e })
		return h == nil or h.entity == t
	end,
	update = function(self, dt)
		local e, p = self.entity, world.all("player")[1]
		if not p or not self.agent then return end
		if self:sees(p) then self.state, self.last = "chase", p.pos elseif self.state == "chase" and self.agent:arrived(e) then self.state = "patrol" end
		if self.state == "patrol" and (not self.goal or self.agent:arrived(e)) then self.goal = world.grid:random(e.pos, 12) end
		local dir = self.agent:step(e, if self.state == "chase" then self.last else self.goal or e.pos, dt)
		e:walk(dir * self.speed * (if self.state == "chase" then 1.8 else 1))
		if dir:length() > 0.1 then e.rot = vec3(0, dampAngle(e.rot.y, dir:yaw(), 8, dt), 0) end
	end,
}
```
Good opponents telegraph: turn, pause and play a sound before attacking; miss the first shots; lose track of the player after a few seconds.
