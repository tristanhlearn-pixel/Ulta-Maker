-- Behaviour as states with rules between them, senses included, and a record of every decision, so that
-- "why does the guard just stand there?" has an answer. brains/<name>.luau:
-- { start = "patrol", params = {}, see = { tag = "player", range = 18, angle = 110 }, hear = true,
--   states = { patrol = { enter = fn(self), update = fn(self, dt), exit = fn(self) } },
--   rules = { { from = "patrol", to = "chase", when = fn(self, seconds), why = "sees the player" } } }
local I = ...
local E, Entity = I.E, I.Entity
local brains = {}
local Brain = {}
local keys = I.set("params", "start", "see", "hear", "states", "rules", "init", "always")
local seeKeys = I.set("tag", "range", "angle", "eyes", "memory", "near")

local function log(self, to, why)
	table.insert(self._log, { at = world.time, from = self.state, to = to, why = why })
	if #self._log > 24 then table.remove(self._log, 1) end
end
local function call(self, f, ...) if f then return I.guard(`brains/{self._name} in "{self.state}"`, f, self, ...) end return true end

-- Goes to a state now. `why` is for whoever watches.
function Brain:go(state, why)
	local d = self._def.states[state]
	if not d then local l = {} for k in self._def.states do table.insert(l, k) end error(E.unknown(`brains/{self._name} state`, state, l), 2) end
	local old = self._def.states[self.state]
	if old then call(self, old.exit) end
	log(self, state, why)
	self.state, self.time, self.goal = state, 0, nil
	call(self, d.enter)
end

-- Can it see this entity: near enough, in front of it, nothing in between.
function Brain:canSee(t)
	local s = self._see
	if not t.alive then return false end
	local e = self.entity
	local eye = e.worldPos + vec3(0, s.eyes, 0)
	local d = t.worldPos + vec3(0, 1, 0) - eye
	local l = vector.magnitude(d)
	if l > s.range then return false end
	if l > s.near and e.forward:angle(d) > s.angle * 0.5 then return false end
	local h = world.ray(eye, d, l, { ignore = e })
	return h == nil or h.entity == t or (h.entity ~= nil and h.entity.parent == t)
end

-- Walks to a place, around obstacles if the level has a map in world.grid. Returns true once there.
function Brain:walk(goal, speed, o)
	o = o or {}
	local e = self.entity
	self.goal = goal
	local dt = world.dt
	local flat = (goal - e.pos):flat()
	local near = o.near or 0.6
	if vector.magnitude(flat) <= near and math.abs(goal.y - e.pos.y) < 2.5 then e:walk(vec3(0, 0, 0)) self.moving = 0 return true end
	local grid = o.grid or world.grid
	local dir
	if grid then
		if not self._agent or self._agent.nav ~= grid then self._agent = grid:agent({ avoid = o.avoid, arrive = near }) end
		dir = self._agent:step(e, goal, dt)
	else dir = vector.normalize(flat) end
	speed = speed or 2
	if o.still ~= true then e:walk(dir * speed) end
	self.moving = if vector.magnitude(dir) > 0.1 then speed else 0
	if vector.magnitude(dir) > 0.1 then self:face(e.pos + dir) end
	return false
end
-- Turns toward a point or an entity; true once it nearly faces it.
function Brain:face(p, rate)
	if type(p) == "table" then p = p.worldPos end
	local e = self.entity
	local d = (p - e.worldPos):flat()
	if vector.magnitude(d) < 0.01 then return true end
	local to = d:yaw()
	e.rot = vec3(0, dampAngle(e.rot.y, to, rate or 8, world.dt), 0)
	return math.abs(angleDiff(e.rot.y, to)) < 12
end
-- Strolls about around the place it began. Returns true each time it arrives somewhere.
function Brain:wander(radius, speed)
	if not self.home then self.home = self.entity.pos end
	if not self._spot then
		local g = world.grid
		if g then self._spot = g:random(self.home, radius or 8) else local a = world.time * 7.3 + self.entity.id % 97 self._spot = self.home + vec3(math.cos(a), 0, math.sin(a)) * (radius or 8) * 0.7 end
	end
	if not self._spot or self:walk(self._spot, speed or 1.4) then self._spot = nil return true end
	return false
end
function Brain:stand() self.entity:walk(vec3(0, 0, 0)) self.moving = 0 end
Brain.__index = Brain

local function sense(self)
	local s = self._see
	if s then
		local best, far
		for _, t in world.all(s.tag) do if t ~= self.entity and self:canSee(t) then local d = self.entity:dist(t) if not far or d < far then best, far = t, d end end end
		self.sees = best ~= nil
		if best then self.target, self.lastSeen, self._seenAt = best, best.worldPos, world.time end
		self.lost = if self._seenAt then world.time - self._seenAt else math.huge
		-- What it has not seen for longer than its memory lasts is forgotten.
		if self.target and (not self.target.alive or self.lost > s.memory) then self.target = nil end
	end
end

function Entity:brain(what, params)
	local def = if type(what) == "table" then what else E.load("brains", what)
	local name = if type(what) == "table" then "inline" else what
	I.check(`brains/{name}`, def, keys)
	if type(def.states) ~= "table" or not next(def.states) then error(`brains/{name}: \`states\` must list at least one state`, 2) end
	local old = rawget(self, "_brain")
	if old then old._off = true end
	local b = setmetatable({ entity = self, _name = name, _def = def, _log = {}, time = 0, sees = false, lost = math.huge, moving = 0 }, { __index = function(_, k) return Brain[k] end })
	for k, v in def.params or {} do b[k] = if type(v) == "table" then table.clone(v) else v end
	for k, v in params or {} do
		if (def.params or {})[k] == nil then local l = {} for p in def.params or {} do table.insert(l, p) end error(E.unknown(`brains/{name} params`, k, l), 2) end
		b[k] = v
	end
	if def.see then
		I.check(`brains/{name} see`, def.see, seeKeys)
		local s = def.see
		b._see = { tag = s.tag or "player", range = s.range or 18, angle = s.angle or 110, eyes = s.eyes or 1.6, memory = s.memory or 4, near = s.near or 1.5 }
	end
	for i, r in def.rules or {} do
		I.check(`brains/{name} rule {i}`, r, I.set("from", "to", "when", "why"))
		for _, s in { r.to, if type(r.from) == "string" then r.from else nil } do if s and not def.states[s] then error(`brains/{name} rule {i}: there is no state "{s}"`, 2) end end
	end
	rawset(self, "_brain", b)
	table.insert(brains, b)
	if def.init then call(b, def.init) end
	local first = def.start or error(`brains/{name}: \`start\` names the first state`, 2)
	b:go(first, "start")
	return b
end

-- Something was heard: brains with hear within the radius learn of the place. A shot reaches 40 m, a step 5.
function world.alert(pos, radius, source)
	for _, b in brains do
		if b._off or not b._def.hear or b.entity == source or not b.entity.alive then continue end
		local reach = radius * (if type(b._def.hear) == "number" then b._def.hear else 1)
		if vector.magnitude(b.entity.worldPos - pos) <= reach then b.heard, b.heardAt, b.heardFrom = pos, world.time, source end
	end
end

local function applies(from, state)
	if from == nil or from == "any" then return true end
	return if type(from) == "table" then table.find(from, state) ~= nil else from == state
end
local phase = 0
table.insert(I.after, function(dt)
	phase += 1
	for i = #brains, 1, -1 do if brains[i]._off or not brains[i].entity.alive then table.remove(brains, i) end end
	for i, b in table.clone(brains) do
		if b._off then continue end
		-- Looking around is the costly part, so each does it in a frame of its own.
		if (phase + i) % 6 == 0 or b.time == 0 then sense(b) end
		b.time += dt
		if b._def.always then call(b, b._def.always, dt) end
		for _, r in b._def.rules or {} do
			if r.to ~= b.state and applies(r.from, b.state) and r.when then
				local ok, yes = I.guard(`brains/{b._name} rule to "{r.to}"`, r.when, b, b.time)
				if not ok then b._off = true break end
				if yes then b:go(r.to, r.why or `rule to {r.to}`) break end
			end
		end
		if b._off then continue end
		local s = b._def.states[b.state]
		if s.update and not call(b, s.update, dt) then b._off = true end
		-- Heard things count for the frame they were noticed in and the rules after it.
		if b.heard and world.time - (b.heardAt or 0) > 0.5 then b.heard = nil end
	end
end)
table.insert(I.clear, function() table.clear(brains) end)

---------------------------------------------------------------- watching
-- Scripts of any kind that keep a text field called `state` are recorded as well.
local watched = setmetatable({}, { __mode = "k" })
table.insert(I.after, function()
	if phase % 6 ~= 0 then return end
	for _, e in I.byId do for _, s in rawget(e, "_scripts") or {} do
		local now = rawget(s, "state")
		if type(now) ~= "string" then continue end
		local w = watched[s]
		if not w then w = { state = now, since = world.time, log = {} } watched[s] = w
		elseif w.state ~= now then table.insert(w.log, { at = world.time, from = w.state, to = now }) if #w.log > 24 then table.remove(w.log, 1) end w.state, w.since = now, world.time end
	end end
end)
local function plain(v) return type(v) == "number" or type(v) == "string" or type(v) == "boolean" or type(v) == "vector" end
local function short(v) return if type(v) == "number" then (if v == math.huge then "never" else string.format("%.4g", v)) elseif type(v) == "vector" then string.format("(%.1f, %.1f, %.1f)", v.x, v.y, v.z) elseif type(v) == "table" and v.name then tostring(v.name) else tostring(v) end
-- Everything that decides, as data: for the editor and for `inspect`.
function world._logic(only)
	local out = {}
	for id, e in I.byId do
		if only and id ~= only then continue end
		local key = rawget(e, "_key") or e.name or "?"
		local function put(kind, name, state, since, history, states, rules, values, extra)
			local r = { id = string.format("%.0f", id), key = key, kind = kind, name = name, state = state, since = since, log = {}, states = states, rules = rules, values = values }
			for k, v in extra or {} do r[k] = v end
			for i = math.max(1, #history - 7), #history do local h = history[i] table.insert(r.log, { ago = world.time - h.at, from = h.from or "", to = h.to, why = h.why or "" }) end
			table.insert(out, r)
		end
		local function names(t) local l = {} for k in t do table.insert(l, k) end table.sort(l) return l end
		local function arrows(t) local l = {} for _, r in t or {} do table.insert(l, { from = if type(r.from) == "table" then table.concat(r.from, ",") else r.from or "*", to = r.to, why = r.why or "" }) end return l end
		local function values(t) local l = {} for k, v in t do if type(k) == "string" and string.sub(k, 1, 1) ~= "_" and k ~= "state" and k ~= "time" and (plain(v) or (type(v) == "table" and rawget(v, "id") and k ~= "entity")) then table.insert(l, { k, short(v) }) end end table.sort(l, function(a, b) return a[1] < b[1] end) return l end
		local b = rawget(e, "_brain")
		if b and not b._off then put("brain", b._name, b.state, b.time, b._log, names(b._def.states), arrows(b._def.rules), values(b), { goal = b.goal, target = b.target and b.target.alive and b.target.worldPos or nil, sees = b.sees, see = b._see and { range = b._see.range, angle = b._see.angle, eyes = b._see.eyes } or nil }) end
		for _, a in I.animators do if a._entity == e and not a._off then put("animator", string.gsub(a._label, "^animators/", ""), a._state, world.time - a._since, a._log or {}, names(a._def.states), arrows(a._def.rules), values(a)) end end
		for _, s in rawget(e, "_scripts") or {} do
			local w = watched[s]
			put("script", s._name, w and w.state or "", w and world.time - w.since or 0, w and w.log or {}, {}, {}, values(s))
		end
	end
	table.sort(out, function(a, b) return a.key < b.key or (a.key == b.key and a.kind < b.kind) end)
	return out
end
-- One line per thinking thing for the marks on pictures: id, state, where it goes, what it sees.
function world._logicMarks()
	local out = {}
	local function at(v) return if v then string.format("%.2f,%.2f,%.2f", v.x, v.y, v.z) else "" end
	for _, r in world._logic() do if r.state ~= "" and (r.kind ~= "animator") then table.insert(out, `{r.id}||{r.state}||{at(r.goal)}||{at(r.target)}||{if r.sees then 1 else 0}`) end end
	return table.concat(out, ";;")
end
function world._logicText(name)
	local out = {}
	for _, r in world._logic() do
		if name and r.key ~= name and not string.find(r.key, name .. "#", 1, true) then continue end
		if r.state == "" and not name then continue end
		local line = `{r.key} {r.kind} {r.name}`
		if r.state ~= "" then line ..= string.format(": %s for %.1f s", r.state, r.since) end
		local last = r.log[#r.log]
		if last and last.why ~= "" then line ..= ` (because: {last.why})` end
		if r.kind == "brain" then line ..= if r.sees then ", sees its target" elseif r.target then ", remembers its target" else ", sees nobody" end
		if r.goal then line ..= `, walking to {short(r.goal)}` end
		table.insert(out, line)
		if #r.log > 1 then
			local t = {}
			for _, h in r.log do table.insert(t, string.format("%.1f s ago %s > %s%s", h.ago, if h.from == "" then "-" else h.from, h.to, if h.why ~= "" then ` ({h.why})` else "")) end
			table.insert(out, "  " .. table.concat(t, "; "))
		end
		if name then
			local v = {}
			for _, x in r.values do table.insert(v, `{x[1]} = {x[2]}`) end
			if #v > 0 then table.insert(out, "  " .. table.concat(v, ", ")) end
			if r.kind ~= "script" then
				local next = {}
				for _, x in r.rules do if x.from == "*" or string.find("," .. x.from .. ",", "," .. r.state .. ",", 1, true) then table.insert(next, `{x.to}{if x.why ~= "" then " when " .. x.why else ""}`) end end
				if #next > 0 then table.insert(out, "  can go to: " .. table.concat(next, "; ")) end
			end
		end
	end
	return if #out > 0 then table.concat(out, "\n") else "nothing here has states. Brains (docs ai), animators and scripts with a `state` field show up here"
end
