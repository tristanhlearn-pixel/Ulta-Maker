--!nocheck
-- Defines the objects games are written against. Engine primitives live in E.
local E = __engine
local world = {}
local Entity = {}
local byId = {}
local tags = {}
local scripts = {}      -- running behaviour instances, in start order
local events = {}
local timers = {}
local tweens = {}
local updates = {}
local now = 0
local frame = 0

---------------------------------------------------------------- vectors
local V = vector
local zero = vec3(0, 0, 0)
E.setVectorMethods({
	length = V.magnitude,
	unit = function(a) local m = V.magnitude(a) return if m > 1e-9 then a / m else zero end,
	dot = V.dot,
	cross = V.cross,
	dist = function(a, b) return V.magnitude(a - b) end,
	lerp = function(a, b, t) return a + (b - a) * t end,
	flat = function(a) return vec3(a.x, 0, a.z) end,
	withX = function(a, v) return vec3(v, a.y, a.z) end,
	withY = function(a, v) return vec3(a.x, v, a.z) end,
	withZ = function(a, v) return vec3(a.x, a.y, v) end,
	abs = V.abs, floor = V.floor, min = V.min, max = V.max,
	angle = function(a, b) return math.deg(V.angle(a, b)) end,
	-- Yaw in degrees that makes an entity face along this direction.
	yaw = function(a) return math.deg(math.atan2(-a.x, -a.z)) end,
})
function vec2(x, y) return vec3(x, y or x, 0) end

function lerp(a, b, t) return a + (b - a) * t end
function clamp(x, a, b) return math.max(a, math.min(b, x)) end
function remap(x, a, b, c, d) return c + (d - c) * clamp((x - a) / (b - a), 0, 1) end
function smoothstep(a, b, x) local t = clamp((x - a) / (b - a), 0, 1) return t * t * (3 - 2 * t) end
function approach(x, to, step) if x < to then return math.min(x + step, to) end return math.max(x - step, to) end
-- Framerate-independent smoothing: `rate` is roughly "how many times per second it closes most of the gap".
function damp(a, b, rate, dt) return a + (b - a) * (1 - math.exp(-rate * dt)) end
function angleDiff(a, b) return (b - a + 180) % 360 - 180 end
function dampAngle(a, b, rate, dt) return a + angleDiff(a, b) * (1 - math.exp(-rate * dt)) end

local Rng = {}
Rng.__index = Rng
function rng(seed) return setmetatable({ r = Random and Random.new(seed) or nil, s = (seed or 1) * 2654435761 % 4294967296 }, Rng) end
function Rng:next()
	-- 32-bit xorshift-multiply; identical everywhere, unlike math.random.
	local s = (self.s + 0x9E3779B9) % 4294967296
	self.s = s
	local z = bit32.bxor(s, bit32.rshift(s, 16))
	z = (z * 0x21F0AAAD) % 4294967296
	z = bit32.bxor(z, bit32.rshift(z, 15))
	z = (z * 0x735A2D97) % 4294967296
	return bit32.bxor(z, bit32.rshift(z, 15)) / 4294967296
end
function Rng:range(a, b) return a + (b - a) * self:next() end
function Rng:int(a, b) return math.floor(a + (b - a + 1) * self:next()) end
function Rng:pick(t) return t[self:int(1, #t)] end
function Rng:chance(p) return self:next() < p end
function Rng:inCircle(r) local a, d = self:next() * math.pi * 2, math.sqrt(self:next()) * r return vec3(math.cos(a) * d, 0, math.sin(a) * d) end
function Rng:dir() local z, a = self:range(-1, 1), self:next() * math.pi * 2 local r = math.sqrt(1 - z * z) return vec3(r * math.cos(a), z, r * math.sin(a)) end
function Rng:shuffle(t) for i = #t, 2, -1 do local j = self:int(1, i) t[i], t[j] = t[j], t[i] end return t end

---------------------------------------------------------------- errors
local function fail(ctx, err) E.log("error", ctx .. ": " .. E.errorText(err)) end
local function guard(ctx, f, ...)
	local ok, r = pcall(f, ...)
	if not ok then fail(ctx, r) end
	return ok, r
end
local function check(what, t, valid)
	for k in t do
		if type(k) == "string" and not valid[k] then
			local list = {}
			for v in valid do table.insert(list, v) end
			error(E.unknown(what, k, list), 3)
		end
	end
end
local function set(...) local s = {} for _, k in { ... } do s[k] = true end return s end

---------------------------------------------------------------- entities
local getters = {
	pos = function(e) return E.getPos(e.id) end,
	rot = function(e) return E.getRot(e.id) end,
	quat = function(e) return E.getQuat(e.id) end,
	scale = function(e) return E.getScale(e.id) end,
	worldPos = function(e) return (E.worldTf(e.id)) end,
	worldQuat = function(e) return select(2, E.worldTf(e.id)) end,
	forward = function(e) return select(2, E.worldTf(e.id)).forward end,
	right = function(e) return select(2, E.worldTf(e.id)).right end,
	up = function(e) return select(2, E.worldTf(e.id)).up end,
	vel = function(e) return E.getVel(e.id) end,
	spin = function(e) return E.getSpin(e.id) end,
	alive = function(e) return byId[e.id] == e and E.alive(e.id) end,
	parent = function(e) return rawget(e, "_parent") end,
	visible = function(e) return rawget(e, "_visible") ~= false end,
	animation = function(e) return E.playing(e.id) end,
}
local setters = {
	pos = function(e, v) E.setPos(e.id, v) end,
	rot = function(e, v) E.setRot(e.id, v) end,
	quat = function(e, v) E.setRot(e.id, v) end,
	scale = function(e, v) E.setScale(e.id, v) end,
	vel = function(e, v) E.setVel(e.id, v) end,
	spin = function(e, v) E.setSpin(e.id, v) end,
	visible = function(e, v) rawset(e, "_visible", v) E.setVisible(e.id, v) end,
	parent = function(e, v) e:attach(v) end,
	worldPos = function() error("worldPos is read-only; set pos (relative to the parent) instead", 3) end,
	alive = function() error("alive is read-only; call :destroy()", 3) end,
	-- These are methods, but writing them as fields means the same.
	material = function(e, v) e:material(v) end,
	model = function(e, v) e:model(v) end,
	light = function(e, v) e:light(v) end,
	body = function(e, v) e:body(v) end,
}
-- The camera's lens reads and writes like any other field.
for _, k in { "fov", "ortho", "near", "far" } do
	getters[k] = function(e) if e == world.camera then return world._lens[k] end return rawget(e, k) end
	setters[k] = function(e, v) if e == world.camera then e.lens({ [k] = v }) else rawset(e, k, v) end end
end
Entity.__index = function(e, k)
	local g = getters[k]
	if g then return g(e) end
	return Entity[k]
end
Entity.__newindex = function(e, k, v)
	local s = setters[k]
	if s then return s(e, v) end
	if type(Entity[k]) == "function" and type(v) ~= "function" then error(`{k} is a method; call e:{k}(...)`, 2) end
	rawset(e, k, v)
end
Entity.__tostring = function(e) return `Entity({e.name or "?"} #{e.id})` end

local function wrap(id, name)
	local e = byId[id]
	if e then return e end
	e = setmetatable({ id = id, name = name, tags = {} }, Entity)
	byId[id] = e
	return e
end

function Entity:destroy()
	-- "Clear everything" loops meet the camera too; without it nothing could be drawn again.
	if byId[self.id] ~= self or self == world.camera then return end
	for _, c in rawget(self, "_children") or {} do c:destroy() end
	for _, s in rawget(self, "_scripts") or {} do
		s._dead = true
		if s.stop then guard(s._name .. " stop", s.stop, s) end
	end
	if self.onDestroy then guard("onDestroy", self.onDestroy, self) end
	for t in self.tags do if tags[t] then tags[t][self] = nil end end
	byId[self.id] = nil
	E.despawn(self.id)
end
function Entity:tag(...) for _, t in { ... } do self.tags[t] = true tags[t] = tags[t] or {} tags[t][self] = true end return self end
function Entity:untag(t) self.tags[t] = nil if tags[t] then tags[t][self] = nil end return self end
function Entity:has(t) return self.tags[t] == true end
function Entity:lookAt(p, up) local d = p - self.worldPos if V.magnitude(d) > 1e-6 then self.quat = lookRotation(d, up) end return self end
function Entity:toWorld(p) return E.toWorld(self.id, p) end
function Entity:toLocal(p) return E.toLocal(self.id, p) end
function Entity:dist(o) return V.magnitude(self.worldPos - (if type(o) == "vector" then o else o.worldPos)) end
function Entity:attach(p, keep)
	local old = rawget(self, "_parent")
	if old and rawget(old, "_children") then local i = table.find(old._children, self) if i then table.remove(old._children, i) end end
	rawset(self, "_parent", p)
	if p then
		if not rawget(p, "_children") then rawset(p, "_children", {}) end
		table.insert(p._children, self)
	end
	E.setParent(self.id, p and p.id, keep)
	return self
end
function Entity:detach() return self:attach(nil) end
-- A named part of the model or a child entity.
function Entity:part(n)
	local id = E.child(self.id, n)
	if not id then error(`{self} has no part or child named "{n}"`, 2) end
	return wrap(id, n)
end
function Entity:bone(n) return wrap(E.bone(self.id, n), n) end
function Entity:model(m, params, opts) opts = opts or {} E.setModel(self.id, m, params, opts.material, opts.shadows, opts.cull) return self end
function Entity:material(m) E.setMaterial(self.id, m) return self end
-- Changes a material value on this entity only: color, alpha, rough, metal, emissive, wind or any custom uniform.
function Entity:set(name, v) if type(name) == "table" then for k, x in name do E.setUniform(self.id, k, x) end else E.setUniform(self.id, name, v) end return self end
function Entity:light(t) E.light(self.id, t) return self end
function Entity:body(t) if t == false then E.removeBody(self.id) else E.body(self.id, if type(t) == "string" then { type = t } else t) end return self end
function Entity:impulse(v, at) E.impulse(self.id, v, at) return self end
function Entity:force(v) E.force(self.id, v) return self end
-- Character movement. Returns grounded, ground normal, vertical speed.
function Entity:walk(vel, opts) return E.walk(self.id, vel, world.dt, opts) end
function Entity:play(clip, opts) E.play(self.id, clip, opts) return self end
function Entity:stopAnim(layer, fade) E.stopAnim(self.id, layer, fade) return self end
-- Weighted mix of clips that stay in step, e.g. e:blend({idle=0.2, walk=0.8}).
function Entity:blend(weights, opts)
	opts = opts or {}
	for clip, w in weights do
		E.play(self.id, clip, { layer = opts.layer, fade = opts.fade or 0.12, speed = opts.speed, weight = w, blend = true })
	end
	return self
end
function Entity:animSpeed(s) E.animSpeed(self.id, s) return self end
function Entity:turnBone(n, r) E.turnBone(self.id, n, r) return self end
function Entity:ik(n, t) E.ik(self.id, n, t) return self end
function Entity:ragdoll(push) E.ragdoll(self.id, push) return self end
function Entity:shadow(cast, receive) E.setShadow(self.id, cast ~= false, receive ~= false) return self end
function Entity:script(name, params) return world._addScript(self, name, params) end
function Entity:send(msg, ...)
	for _, s in rawget(self, "_scripts") or {} do
		local f = s[msg]
		if f then guard(`{s._name}.{msg}`, f, s, ...) end
	end
	local f = rawget(self, msg)
	if type(f) == "function" then guard(msg, f, self, ...) end
end
function Entity:getScript(name) for _, s in rawget(self, "_scripts") or {} do if s._name == name then return s end end return nil end

---------------------------------------------------------------- behaviours
-- scripts/<name>.luau returns { params = {...}, start = fn(self), update = fn(self, dt), ... }.
-- `self.entity` is the owner; params are copied onto self.
function world._addScript(e, name, params)
	local def = if type(name) == "table" then name else E.load("scripts", name)
	local label = if type(name) == "table" then "inline script" else "scripts/" .. name
	local s = setmetatable({ entity = e, _name = if type(name) == "table" then "inline" else name, _def = def }, { __index = def })
	for k, v in def.params or {} do s[k] = if type(v) == "table" then table.clone(v) else v end
	for k, v in params or {} do
		if def.params and def.params[k] == nil then
			local list = {}
			for p in def.params do table.insert(list, p) end
			error(E.unknown(label .. " params", k, list), 2)
		end
		s[k] = v
	end
	if not rawget(e, "_scripts") then rawset(e, "_scripts", {}) end
	table.insert(e._scripts, s)
	table.insert(scripts, s)
	if s.start then
		local ok, r = pcall(s.start, s)
		if not ok then s._dead = true error(`{label} start: {E.errorText(r)}`, 0) end
	end
	return s
end

---------------------------------------------------------------- spawning
local spawnKeys = set("name", "tags", "model", "params", "material", "pos", "rot", "scale", "parent", "body", "light", "script", "scripts", "children", "play", "shadows", "cull", "visible", "data", "fx", "sound", "onHit", "onTrigger", "onTriggerEnd", "onDestroy", "onAnim", "prefab", "movable", "set")

-- world.spawn("tree", {pos=...}) uses a prefab or model by that name; world.spawn({...}) describes one inline.
-- Hand edits from the editor live beside a scene in scenes/<name>.edits.luau:
-- { change = { ["crate#3"] = { pos = vec3(1, 0, 2) }, ["lamp#1"] = false }, add = { { prefab = "crate", pos = ... } }, env = { exposure = 0.5 } }
-- "crate#3" is the third top-level entity called crate that the scene spawns; false removes it.
local edits, order, building = nil, {}, false
local plainEdit = set("pos", "rot", "scale", "material", "params", "light", "tags", "data", "shadows", "visible", "model", "body", "cull", "name")
local function edited(def)
	if not building or def.parent then return def, nil end
	local n = def.name or "unnamed"
	order[n] = (order[n] or 0) + 1
	local key = `{n}#{order[n]}`
	local c = edits and edits.change and edits.change[key]
	if type(c) == "table" then
		def = table.clone(def)
		for k, v in c do if plainEdit[k] then
			if (k == "params" or k == "light" or k == "data") and type(v) == "table" and type(def[k]) == "table" then def[k] = table.clone(def[k]) for a, b in v do def[k][a] = b end else def[k] = v end
		end end
	end
	return def, key
end
function world.spawn(what, opts)
	if type(what) == "table" then opts, what = what, nil end
	opts = opts or {}
	local def = opts
	if what then
		if E.exists("prefabs", what) then
			local p = E.load("prefabs", what)
			if type(p) == "function" then p = p(opts.params or {}) end
			def = table.clone(p)
			for k, v in opts do def[k] = v end
			-- Tags and body settings add to the prefab's instead of replacing them.
			if p.body and opts.body and type(p.body) == "table" and type(opts.body) == "table" then def.body = table.clone(p.body) for k, v in opts.body do def.body[k] = v end end
			if p.tags and opts.tags then def.tags = table.clone(p.tags) for _, t in opts.tags do table.insert(def.tags, t) end end
			if type(p.params) == "table" and opts.params then def.params = table.clone(p.params) for k, v in opts.params do def.params[k] = v end end
		else
			def = table.clone(opts)
			def.model = what
		end
		def.name = opts.name or def.name or what
	end
	check(if what then `spawn "{what}"` else "spawn", def, spawnKeys)
	local key
	def, key = edited(def)
	local parent = def.parent
	local e = wrap(E.spawn(def.name, parent and parent.id, def.pos or zero, def.rot or zero, def.scale or vec3(1, 1, 1)), def.name)
	rawset(e, "_key", key)
	rawset(e, "_from", { what = what, def = def })
	if parent then
		rawset(e, "_parent", parent)
		if not rawget(parent, "_children") then rawset(parent, "_children", {}) end
		table.insert(parent._children, e)
	end
	local ok, err = pcall(function()
		for _, t in def.tags or {} do e:tag(t) end
		for k, v in def.data or {} do e[k] = v end
		for _, k in { "onHit", "onTrigger", "onTriggerEnd", "onDestroy", "onAnim" } do if def[k] then e[k] = def[k] end end
		if def.model then E.setModel(e.id, def.model, def.params, def.material, def.shadows, def.cull) end
		if def.set then e:set(def.set) end
		if def.body then e:body(def.body) end
		if def.movable then E.movable(e.id) end
		if def.light then e:light(def.light) end
		if def.visible == false then e.visible = false end
		if def.play then if type(def.play) == "table" then e:play(def.play[1], def.play[2]) else e:play(def.play) end end
		for _, c in def.children or {} do
			c = table.clone(c)
			local n = c.prefab
			c.prefab = nil
			c.parent = e
			if n then world.spawn(n, c) else world.spawn(c) end
		end
		if def.fx then for _, f in if type(def.fx) == "table" then def.fx else { def.fx } do world.fx(f, { parent = e }) end end
		if def.sound then world.sound(def.sound, { parent = e }) end
		if def.script then world._addScript(e, def.script) end
		for k, v in def.scripts or {} do
			if type(k) == "number" then world._addScript(e, v) else world._addScript(e, k, v) end
		end
		local c = key and edits and edits.change and edits.change[key]
		for k, v in type(c) == "table" and c.set or {} do e:set(k, v) end
	end)
	if not ok then e:destroy() error(err, 0) end
	return e
end

function world.byId(id) return byId[id] end
function world.find(name) for _, e in byId do if e.name == name then return e end end return nil end
function world.all(tag)
	local out = {}
	if tag then for e in tags[tag] or {} do table.insert(out, e) end else for _, e in byId do table.insert(out, e) end end
	table.sort(out, function(a, b) return a.id < b.id end)
	return out
end
function world.count(tag) local n = 0 for _ in tags[tag] or {} do n += 1 end return n end
-- Entities with a tag within a radius, nearest first.
function world.near(pos, radius, tag)
	local out = {}
	for _, e in world.all(tag) do
		local d = V.magnitude(e.worldPos - pos)
		if d <= radius then table.insert(out, { e, d }) end
	end
	table.sort(out, function(a, b) return a[2] < b[2] end)
	for i, p in out do out[i] = p[1] end
	return out
end
-- First thing hit: {entity, pos, normal, dist} or nil. opts: mask, radius (thick ray), ignore = entity or list.
function world.ray(from, dir, max, opts)
	local o = table.clone(opts or {})
	local ig = o.ignore
	if ig then
		o.ignoreIds = {}
		for _, e in if getmetatable(ig) == Entity then { ig } else ig do table.insert(o.ignoreIds, e.id) end
		o.ignore = nil
	end
	local h = E.ray(from, dir, max or 1000, o)
	if h then h.entity = byId[h.id] end
	return h
end
-- Entities whose colliders touch a sphere.
function world.overlap(pos, radius, mask)
	local out = {}
	for _, id in E.overlap(pos, radius, mask) do if byId[id] then table.insert(out, byId[id]) end end
	return out
end
function world.joint(t) t = table.clone(t) t.a = t.a.id t.b = t.b.id return wrap(E.joint(t), "joint") end
function world.explode(pos, radius, power)
	for _, e in world.overlap(pos, radius) do
		local d = e.worldPos - pos
		local k = 1 - clamp(V.magnitude(d) / radius, 0, 1)
		pcall(E.impulse, e.id, (d:unit() + vec3(0, 0.4, 0)) * power * k, nil)
		e:send("onExplosion", pos, power * k)
	end
end
function world.gravity(v) E.gravity(if type(v) == "number" then vec3(0, -v, 0) else v) end

---------------------------------------------------------------- time
function world.after(t, f) local x = { at = now + t, f = f } table.insert(timers, x) return x end
function world.every(t, f) local x = { at = now + t, every = t, f = f } table.insert(timers, x) return x end
function world.cancel(x) x.dead = true end
function world.onUpdate(f) local x = { f = f } table.insert(updates, x) return x end
-- Runs a function that may call wait(seconds) or waitUntil(cond) without blocking the game.
function world.run(f, ...)
	local co = coroutine.create(f)
	local function resume(...)
		local ok, r = coroutine.resume(co, ...)
		if not ok then fail("world.run", debug.traceback(co, E.errorText(r))) return end
		if coroutine.status(co) == "dead" then return end
		if type(r) == "function" then
			local x
			x = world.onUpdate(function() if r() then x.dead = true resume() end end)
		else
			world.after(r or 0, resume)
		end
	end
	resume(...)
	return co
end
function wait(t) return coroutine.yield(t or 0) end
function waitUntil(f) return coroutine.yield(f) end

local eases = {
	linear = function(t) return t end,
	smooth = function(t) return t * t * (3 - 2 * t) end,
	["in"] = function(t) return t * t * t end,
	out = function(t) return 1 - (1 - t) ^ 3 end,
	back = function(t) local c = 1.70158 return 1 + (c + 1) * (t - 1) ^ 3 + c * (t - 1) ^ 2 end,
	bounce = function(t)
		if t < 1 / 2.75 then return 7.5625 * t * t elseif t < 2 / 2.75 then t -= 1.5 / 2.75 return 7.5625 * t * t + 0.75
		elseif t < 2.5 / 2.75 then t -= 2.25 / 2.75 return 7.5625 * t * t + 0.9375 end
		t -= 2.625 / 2.75 return 7.5625 * t * t + 0.984375
	end,
	elastic = function(t) return if t <= 0 then 0 elseif t >= 1 then 1 else 2 ^ (-10 * t) * math.sin((t * 10 - 0.75) * 2.0944) + 1 end,
}
-- world.tween(entity, {pos=..., scale=...}, 0.5, "out", function() end). Works on any table of numbers or vectors.
function world.tween(target, to, dur, ease, done)
	local f = eases[ease or "smooth"]
	if not f then local l = {} for k in eases do table.insert(l, k) end error(E.unknown("tween easing", ease, l), 2) end
	local from = {}
	for k in to do from[k] = target[k] end
	local x = { target = target, from = from, to = to, t = 0, dur = math.max(dur, 1e-4), ease = f, done = done }
	table.insert(tweens, x)
	return x
end

---------------------------------------------------------------- events
function world.on(name, f) events[name] = events[name] or {} table.insert(events[name], f) return f end
function world.off(name, f) local l = events[name] local i = l and table.find(l, f) if i then table.remove(l, i) end end
function world.emit(name, ...) for _, f in table.clone(events[name] or {}) do guard(`event "{name}"`, f, ...) end end

---------------------------------------------------------------- input
local input = { actions = {} }
world.input = input
local defaults = {
	jump = { "Space", "PadA" }, fire = { "Mouse1", "PadRT" }, aim = { "Mouse2", "PadLT" }, reload = { "R", "PadX" }, use = { "E", "PadY" },
	sprint = { "Shift", "PadL3" }, crouch = { "Ctrl", "C", "PadB" }, pause = { "Escape", "PadStart" },
}
local function any(name, how)
	local list = input.actions[name] or defaults[name]
	if not list then return E.key(name, how) end
	for _, k in if type(list) == "string" then { list } else list do if E.key(k, how) then return true end end
	return false
end
-- Names are actions from game.luau or plain keys.
function input.down(n) return any(n, 0) end
function input.pressed(n) return any(n, 1) end
function input.released(n) return any(n, 2) end
-- WASD, arrows or left stick as vec3(right, 0, back), at most length 1.
function input.move()
	local x = (if E.key("D", 0) or E.key("Right", 0) then 1 else 0) - (if E.key("A", 0) or E.key("Left", 0) then 1 else 0)
	local z = (if E.key("S", 0) or E.key("Down", 0) then 1 else 0) - (if E.key("W", 0) or E.key("Up", 0) then 1 else 0)
	local l = E.sticks()
	local v = vec3(x + l.x, 0, z - l.y)
	local m = V.magnitude(v)
	return if m > 1 then v / m else v
end
-- Look movement this frame in degrees: vec3(yaw, pitch, 0).
input.sensitivity = 0.12
function input.look()
	local d = E.mouse()
	local _, r = E.sticks()
	local k = world.settings.sensitivity
	return vec3((-d.x * input.sensitivity - r.x * 160 * world.dt) * k, (-d.y * input.sensitivity + r.y * 120 * world.dt) * k, 0)
end
function input.wheel() return select(2, E.mouse()) end
input._grabbed = false
function input.grab(on) input._grabbed = on ~= false E.grabMouse(input._grabbed) end
-- Ray from the camera through the cursor: origin, direction.
function input.cursorRay() return E.cursorRay() end
-- Where the cursor points on a horizontal plane.
function input.cursorOn(y)
	local o, d = E.cursorRay()
	if math.abs(d.y) < 1e-5 then return nil end
	local t = ((y or 0) - o.y) / d.y
	return if t > 0 then o + d * t else nil
end

---------------------------------------------------------------- camera
local cam = wrap(E.camera(), "Camera")
world.camera = cam
local lens = { fov = 60 }
world._lens = lens
rawset(cam, "_shake", 0)
function cam.lens(t) for k, v in t do lens[k] = v end if t.fov then lens.ortho = nil end E.setLens(t) end
function cam.shake(amount) rawset(cam, "_shake", math.min(cam._shake + amount, 2)) end
function cam.toScreen(p) return E.project(p) end
-- Rigs run after everything else each frame. Set world.camera.rig to a function(cam, dt) for full control.
world.rigs = {}
function world.rigs.first(target, o)
	o = o or {}
	local yaw, pitch = target.rot.y, 0
	return function(c, dt)
		local l = input.look()
		yaw += l.x
		pitch = clamp(pitch + l.y, -88, 88)
		c.yaw, c.pitch = yaw, pitch
		target.rot = vec3(0, yaw, 0)
		c.pos = target.worldPos + vec3(0, o.height or 1.65, 0)
		c.rot = vec3(pitch, yaw, 0)
	end
end
function world.rigs.third(target, o)
	o = o or {}
	local yaw, pitch, dist = o.yaw or target.rot.y, o.pitch or -15, o.distance or 4.5
	local at = target.worldPos
	return function(c, dt)
		local l = input.look()
		yaw += l.x
		pitch = clamp(pitch + l.y, o.minPitch or -70, o.maxPitch or 60)
		c.yaw, c.pitch = yaw, pitch
		at = at + (target.worldPos - at) * (1 - math.exp(-(o.smooth or 18) * dt))
		local q = quat(vec3(pitch, yaw, 0))
		local pivot = at + vec3(0, o.height or 1.5, 0) + q.right * (o.shoulder or 0)
		local want = o.distance or 4.5
		local h = world.ray(pivot, -q.forward, want, { radius = 0.2, ignore = target, mask = o.mask })
		local d = if h then math.max(h.dist - 0.05, 0.3) else want
		dist = if d < dist then d else damp(dist, d, 6, dt)
		c.pos = pivot - q.forward * dist
		c.rot = vec3(pitch, yaw, 0)
	end
end
function world.rigs.top(target, o)
	o = o or {}
	local at = target.worldPos
	return function(c, dt)
		local want = target.worldPos + (o.lead or zero)
		-- `look` shifts the view toward the cursor, showing more of what is being aimed at.
		if o.look then local p = input.cursorOn(target.worldPos.y) if p then local d = (p - target.worldPos):flat() local far = o.lookMax or 6 want += d:unit() * math.min(d:length() * o.look, far) end end
		at = at + (want - at) * (1 - math.exp(-(o.smooth or 8) * dt))
		local q = quat(vec3(-(o.angle or 60), o.yaw or 0, 0))
		c.pos = at - q.forward * (o.distance or 16)
		c.quat = q
	end
end
function world.rigs.side(target, o)
	o = o or {}
	local at = target.worldPos
	return function(c, dt)
		at = at + (target.worldPos - at) * (1 - math.exp(-(o.smooth or 6) * dt))
		c.pos = at + vec3(0, o.height or 2, o.distance or 12)
		c.rot = vec3(o.pitch or -5, 0, 0)
	end
end
function world.rigs.orbit(center, o)
	o = o or {}
	local a = o.yaw or 0
	return function(c, dt)
		a += (o.speed or 20) * dt
		local q = quat(vec3(-(o.angle or 20), a, 0))
		local p = if type(center) == "vector" then center else center.worldPos
		c.pos = p - q.forward * (o.distance or 8)
		c.quat = q
	end
end
-- Flies through {pos=, look=, time=} shots with smooth motion.
function world.rigs.path(shots, done)
	local pts, looks, total = {}, {}, 0
	for i, s in shots do pts[i], looks[i] = s.pos, s.look if i > 1 then total += s.time or 3 end end
	local p, l, t = geo.spline(pts, 200), geo.spline(looks, 200), 0
	return function(c, dt)
		t = math.min(t + dt, total)
		local x = smoothstep(0, total, t) * 199 + 1
		local i = math.min(math.floor(x), 199)
		c.pos = p[i]:lerp(p[i + 1], x - i)
		c:lookAt(l[i]:lerp(l[i + 1], x - i))
		if t >= total and done then local d = done done = nil d() end
	end
end

---------------------------------------------------------------- environment, assets, saving
local envNow = {}
-- world.env({sunElevation=20, fog=0.01}) changes only what is given.
function world.env(t)
	if t.preset then
		local presets = require("env")
		local p = presets[t.preset]
		if not p then local l = {} for k in presets do table.insert(l, k) end error(E.unknown("env preset", t.preset, l), 2) end
		local m = table.clone(p)
		for k, v in t do if k ~= "preset" then m[k] = v end end
		t = m
	end
	for k, v in t do envNow[k] = v end
	E.env(t)
end
-- Fullscreen effects: world.post("name", {code=..., uniforms=...}) adds one, world.post("name", nil) removes it.
-- A plain name loads post/<name>.luau.
function world.post(name, t)
	if t == nil and E.exists("post", name) and select("#", name) == 1 and not world._fx[name] then t = E.load("post", name) end
	world._fx[name] = t ~= nil or nil
	E.post(name, t)
end
world._fx = {}
function world.postSet(name, k, v) E.postSet(name, k, v) end
function world.getEnv() return table.clone(envNow) end
function world.sunDir() return E.sunDir() end
function world.material(name, t) E.defineMaterial(name, t) return name end
function world.texture(name, t) E.defineTexture(name, t) return name end
function world.modelInfo(id, params) return E.modelInfo(id, params) end
-- The geometry of a model as an editable Geo, e.g. for fracturing.
function world.modelGeo(id, params) return E.modelGeo(id, params) end
function world.save(name, data) E.save(name, data) end
function world.loadSave(name) return E.loadSave(name) end
function world.timeScale(s) E.timeScale(s) end
function world.screen() return E.screenSize() end

---------------------------------------------------------------- sound
local Sound = {}
Sound.__index = Sound
function Sound:stop(fade) E.soundCtl(self.id, fade or 0.05) end
function Sound:volume(v) E.soundCtl(self.id, nil, v) return self end
function Sound:pitch(p) E.soundCtl(self.id, nil, nil, p) return self end
-- world.sound("shot", {pos=, parent=, volume=1, pitch=1, loop=, fade=}). Without pos or parent it plays flat, for UI and music.
function world.sound(what, o)
	o = o or {}
	check("sound options", o, set("pos", "parent", "volume", "pitch", "loop", "fade", "vary"))
	local pitch = o.pitch or 1
	if o.vary then pitch *= 1 + (noise.perlin(vec3(now * 91.7, frame * 0.37, 1)) * o.vary) end
	return setmetatable({ id = E.sound(what, o.pos, o.parent and o.parent.id, o.volume or 1, pitch, o.loop, o.fade or 0) }, Sound)
end
local gameVolume = 1
function world.volume(v) gameVolume = v E.masterVolume(v * world.settings.volume) end

---------------------------------------------------------------- interface
world.ui = {}
-- Shows a screen from a table of elements; ui.set(name, nil) removes it.
function world.ui.set(name, t) E.ui(name, t) end
-- Changes one element by id, e.g. ui.update("hud", "ammo", {text = "12"}).
function world.ui.update(name, id, t) E.uiUpdate(name, id, t) end

---------------------------------------------------------------- navigation
local Nav = {}
Nav.__index = Nav
-- Builds a walkable map from the static colliders in a box: {center=, size=, cell=, radius=, height=, step=, slope=, ignore=layers}.
-- Physics needs a step after spawning, so inside a scene use world.after(0, ...).
function world.nav(o) local id, n = E.nav(o or {}) return setmetatable({ id = id, cells = n }, Nav) end
function Nav:path(a, b) return E.navPath(self.id, a, b) end
function Nav:snap(p, reach, from) return E.navSnap(self.id, p, reach or 5, from) end
local navRng = rng(99)
function Nav:random(p, r) return E.navRandom(self.id, p, r, function() return navRng:next() end) end
-- Follows a path to a moving target. Call :step(entity, goal, dt) each frame; it returns a flat direction to walk.
local Agent = {}
Agent.__index = Agent
function Nav:agent(o) o = o or {} return setmetatable({ nav = self, every = o.repath or 0.4, near = o.arrive or 0.4, apart = o.separation or 0.9, tag = o.avoid, at = -10, i = 2 }, Agent) end
function Agent:step(e, goal, dt)
	local p = e.pos
	if now - self.at > self.every and (not self.goal or V.magnitude(goal - self.goal) > 0.5 or not self.path) then
		self.at = now + noise.perlin(vec3(e.id % 977, 0.5, 0.5)) * 0.1
		self.goal, self.path, self.i = goal, self.nav:path(p, goal), 2
	end
	local dir = zero
	local path = self.path
	if path and path[self.i] then
		while path[self.i + 1] and V.magnitude((path[self.i] - p):flat()) < 0.45 do self.i += 1 end
		local d = (path[self.i] - p):flat()
		if V.magnitude(d) > (if path[self.i + 1] then 0.1 else self.near) then dir = d:unit() end
	end
	if self.tag then
		for _, o in world.near(p, self.apart, self.tag) do
			if o ~= e then local d = (p - o.pos):flat() local m = V.magnitude(d) dir += (if m > 0.01 then d / m else vec3(1, 0, 0)) * (1 - m / self.apart) * 1.2 end
		end
	end
	return if V.magnitude(dir) > 1 then dir:unit() else dir
end
function Agent:arrived(e) return self.goal ~= nil and V.magnitude((e.pos - self.goal):flat()) <= self.near + 0.2 end

---------------------------------------------------------------- terrain
local Terrain = {}
Terrain.__index = Terrain
-- Ground height at a point.
function Terrain:height(x, z) if type(x) == "vector" then return E.ground(x.x, x.z) end return E.ground(x, z) end
function Terrain:normal(x, z, e)
	if type(x) == "vector" then x, z = x.x, x.z end
	e = e or 0.5
	return vec3(E.ground(x - e, z) - E.ground(x + e, z), 2 * e, E.ground(x, z - e) - E.ground(x, z + e)):unit()
end
-- The point on the ground below (or above) p, lifted by `up`.
function Terrain:snap(p, up) return vec3(p.x, E.ground(p.x, p.z) + (up or 0), p.z) end
function Terrain:crater(p, radius, depth) E.stamp(p, p, radius, radius * 0.5, depth or radius * 0.4) end
-- Levels a round pad at p.y (or the current ground height when p.y is 0 and `keep` is not set).
function Terrain:flatten(p, radius, soft, keep) if p.y == 0 and not keep then p = self:snap(p) end E.stamp(p, p, radius, soft or radius * 0.6) E.clearScatter(p, p, radius, 0) end
-- Removes scatter around a point. `taller` spares anything lower, such as grass under felled trees.
function Terrain:clear(p, radius, taller) E.clearScatter(p, p, radius, taller or 0) end
-- Grades a road through points; heights follow the ground, smoothed. Returns the centre line.
function Terrain:road(points, width, soft)
	local line = geo.spline(points, math.max(8, #points * 6))
	for i, p in line do line[i] = self:snap(p) end
	for _ = 1, 6 do local n = table.clone(line) for i = 2, #line - 1 do n[i] = line[i]:withY((line[i - 1].y + line[i].y * 2 + line[i + 1].y) / 4) end line = n end
	for i = 1, #line - 1 do E.stamp(line[i], line[i + 1], width / 2, soft or width) E.clearScatter(line[i], line[i + 1], width / 2 + 0.3, 0) end
	return line
end
-- Loads terrains/<name>.luau or an inline definition.
function world.terrain(what)
	local def, name = what, "inline"
	if type(what) == "string" then def, name = E.load("terrains", what), what end
	E.terrain(name, def)
	world.ground = setmetatable({}, Terrain)
	return world.ground
end

---------------------------------------------------------------- effects
local fxCache = {}
local Fx = {}
Fx.__index = Fx
-- Lets the remaining particles finish.
function Fx:stop() for _, i in self.ids do pcall(E.fxCtl, i, true) end if self.light and self.light.alive then self.light:destroy() end end
function Fx:destroy() for _, i in self.ids do E.despawn(i) end if self.light and self.light.alive then self.light:destroy() end end
function Fx:rate(r) for _, i in self.ids do pcall(E.fxCtl, i, nil, r) end return self end
function Fx:attract(p) for _, i in self.ids do pcall(E.fxCtl, i, nil, nil, p) end return self end
function Fx:move(p, r) for _, i in self.ids do if E.alive(i) then E.setPos(i, p) if r then E.setRot(i, r) end end end return self end
local fxSeed = 0
-- world.fx("explosion", {pos=..., rot=..., scale=1, parent=entity, uniforms={...}}). `dir` points the effect's up axis.
function world.fx(what, o)
	o = o or {}
	check("fx options", o, set("pos", "rot", "dir", "scale", "parent", "uniforms", "color"))
	local def = if type(what) == "table" then what else E.load("fx", what)
	local label = if type(what) == "table" then "inline effect" else "fx/" .. what
	local c = fxCache[def]
	if not c then
		c = { handles = {} }
		local layers = def.layers
		if layers then
			check(label, def, set("layers", "light", "shake", "sound"))
			for i, l in layers do c.handles[i] = E.fxDef(`{label} layer {i}`, l) end
			c.light, c.shake, c.sound = def.light, def.shake, def.sound
		else
			local l = table.clone(def)
			c.light, c.shake, c.sound = l.light, l.shake, l.sound
			l.light, l.shake, l.sound = nil, nil, nil
			c.handles[1] = E.fxDef(label, l)
		end
		fxCache[def] = c
	end
	local rot = o.rot or zero
	if o.dir then rot = lookRotation(o.dir, if math.abs(o.dir:unit().y) > 0.99 then vec3(1, 0, 0) else nil) * quat(vec3(-90, 0, 0)) end
	local sc = o.scale or 1
	if type(sc) == "number" then sc = vec3(sc, sc, sc) end
	local h = setmetatable({ ids = {} }, Fx)
	for i, d in c.handles do
		fxSeed += 1
		h.ids[i] = E.fx(d, o.pos or zero, rot, sc, o.parent and o.parent.id, fxSeed, o.uniforms)
	end
	local at = o.parent and E.toWorld(o.parent.id, o.pos or zero) or o.pos or zero
	if c.light then
		local l = table.clone(c.light)
		local fade = l.fade
		l.fade = nil
		local e = world.spawn({ name = "fxlight", pos = o.pos or zero, parent = o.parent, light = l })
		h.light = e
		if fade then
			local t, full = 0, l.intensity or 1
			local u
			u = world.onUpdate(function(dt)
				t += dt
				if not e.alive then u.dead = true return end
				if t >= fade then u.dead = true e:destroy() return end
				l.intensity = full * (1 - t / fade) ^ 2
				E.light(e.id, l)
			end)
		end
	end
	if c.shake then world.camera.shake(c.shake * clamp(1.4 - V.magnitude(at - cam.pos) / 40, 0, 1)) end
	if c.sound and world.sound then world.sound(c.sound, { pos = at }) end
	return h
end
-- Projects a texture onto whatever is there: {texture, pos, normal, size, depth, rotate, parent, life}.
function world.decal(t)
	t = table.clone(t)
	local parent, life = t.parent, t.life
	t.parent, t.life = nil, nil
	local e = wrap(E.decal(t, parent and parent.id), "decal")
	if life then world.after(life, function() if e.alive then e:destroy() end end) end
	return e
end
-- A box of haze that shows light shafts: {center, size, density, color}.
function world.fogBox(t) return wrap(E.fogBox(t), "fog") end
-- Bakes bounced light and reflections for everything fixed in place. Call it last in a scene's build.
function world.bakeLight(t) t = table.clone(t) t.scene = t.scene or world._scene return E.bakeLight(t) end
-- A ribbon that follows an entity: {width=, endWidth=, life=, color=, material=, offset=, normal=}.
function world.trail(e, o) return wrap(E.trail(e.id, o or {}), "trail") end

-- Swaps an entity for physical chunks of its own shape.
function world.shatter(e, o)
	o = o or {}
	local g = o.geo or (if o.model then world.modelGeo(o.model, o.params) else E.entityGeo(e.id))
	local pos, q, sc = e.worldPos, e.worldQuat, e.scale
	local vel = e.vel
	local parts = g:clone():scale(sc):fracture({ pieces = o.pieces or 14, seed = o.seed or 1, inner = o.inner or "", focus = o.at and e:toLocal(o.at) })
	e:destroy()
	local out = {}
	for i, p in parts do
		local c = p.center
		p:move(-c)
		local at = pos + q * c
		-- A sliver has almost no resistance to spinning about its long axis, which physics cannot
		-- handle; a slightly thicker box can.
		local z = p.size
		local shape = if math.min(z.x, z.y, z.z) < 0.03 then { box = vec3(math.max(z.x, 0.04), math.max(z.y, 0.04), math.max(z.z, 0.04)) } else "hull"
		local s = world.spawn({ name = "shard", model = p, pos = at, rot = q, tags = { "shard" }, body = { type = "dynamic", shape = shape, mass = math.max(p.volume * (o.density or 800), 0.05) } })
		local away = if o.at then (at - o.at):unit() else (at - pos):unit()
		s.vel = vel + away * (o.power or 4) + vec3(0, (o.power or 4) * 0.4, 0)
		if o.life ~= false then world.after((o.life or 6) + i * 0.05, function() if s.alive then world.tween(s, { scale = vec3(0.01, 0.01, 0.01) }, 0.4, "in", function() s:destroy() end) end end) end
		out[i] = s
	end
	return out
end

---------------------------------------------------------------- scenes
function world.scene() return world._scene end
function world.clear()
	for _, e in table.clone(byId) do if e ~= cam and not rawget(e, "_parent") then e:destroy() end end
	table.clear(scripts) table.clear(timers) table.clear(tweens) table.clear(updates) table.clear(events) table.clear(tags)
	for id, e in table.clone(byId) do if e ~= cam then byId[id] = nil end end
	E.clear()
	cam.rig = nil
	world.ground = nil
	rawset(cam, "_shake", 0)
	world.emitClear()
end
function world.emitClear() end
-- Loads scenes/<name>.luau: a function(world), or a table { env = {...}, build = function(world) end, entities = {...} }.
-- Called from a running script it takes effect at the end of the frame.
local inFrame, nextScene = false, nil
function world.load(name)
	if inFrame then nextScene = name return end
	world.clear()
	world._scene = name
	local s = E.load("scenes", name)
	edits = if E.exists("scenes", name .. ".edits") then E.load("scenes", name .. ".edits") else nil
	table.clear(order)
	building = true
	local ok, err = pcall(function()
		world.env({})
		if type(s) == "function" then s(world) else
			check(`scenes/{name}`, s, set("env", "build", "entities", "title", "terrain"))
			if s.env then world.env(s.env) end
			if s.terrain then world.terrain(s.terrain) end
			for _, e in s.entities or {} do local c = table.clone(e) local n = c.prefab c.prefab = nil if n then world.spawn(n, c) else world.spawn(c) end end
			if s.build then s.build(world) end
		end
		if edits then
			if edits.env then world.env(edits.env) end
			for key, c in edits.change or {} do if c == false then for _, e in table.clone(byId) do if rawget(e, "_key") == key then e:destroy() end end end end
			for i, a in edits.add or {} do local c = table.clone(a) local n = c.prefab c.prefab = nil local e = if n then world.spawn(n, c) else world.spawn(c) rawset(e, "_key", `+{i}`) end
		end
	end)
	building = false
	if not ok then error(err, 0) end
	E.terrainSettle()
end

E.setStart(function(scene)
	local g = E.load("", "game")
	check("game.luau", g, set("title", "start", "input", "description", "window", "init", "version", "menu", "controls"))
	world._menuStart(g)
	for k, v in g.input or {} do input.actions[k] = v end
	if g.init then g.init(world) end
	world.load(scene or g.start or "main")
end)

---------------------------------------------------------------- pause menu
-- Every game has one: Escape or Start opens it. `menu = false` in game.luau leaves it out,
-- `menu = { accent = "#48c0ff" }` colours it, `controls = { { "W A S D", "Move" }, ... }` fills its controls page.
world.settings = { volume = 0.8, sensitivity = 1, quality = 3, fullscreen = false, vsync = true }
local menu = { open = false, page = "main", at = 1, on = false }
local qualities = { "Low", "Medium", "High", "Ultra" }
local function applySettings()
	local s = world.settings
	E.masterVolume(gameVolume * s.volume)
	E.quality(s.quality)
	E.window(s.fullscreen, s.vsync)
end
local drawMenu
local function closeMenu()
	menu.open = false
	world.ui.set("__menu", nil)
	E.menu(false)
	if input._grabbed then E.grabMouse(true) end
end
local function openMenu()
	menu.open, menu.page, menu.at = true, "main", 1
	E.menu(true)
	E.grabMouse(false)
	drawMenu()
end
local function saveSettings() E.save("_settings", world.settings) applySettings() end
local function slider(id, text, min, max, step, show)
	return { id = id, text = text, value = function() return show(world.settings[id]) end, part = function() return (world.settings[id] - min) / (max - min) end, turn = function(d) world.settings[id] = math.clamp(math.round((world.settings[id] + d * step) / step) * step, min, max) saveSettings() end }
end
local function toggle(id, text) return { id = id, text = text, value = function() return if world.settings[id] then "On" else "Off" end, turn = function() world.settings[id] = not world.settings[id] saveSettings() end } end
local function percent(v) return `{math.round(v * 100)}%` end
local function page(name) return function() menu.page, menu.at = name, 1 drawMenu() end end
local function menuRows()
	if menu.page == "settings" then
		local r = { slider("volume", "Volume", 0, 1, 0.05, percent), slider("sensitivity", "Look speed", 0.2, 3, 0.1, percent), slider("quality", "Graphics", 1, 4, 1, function(v) return qualities[v] end) }
		if E.host() == "window" then table.insert(r, toggle("fullscreen", "Full screen")) table.insert(r, toggle("vsync", "Vertical sync")) end
		table.insert(r, { id = "back", text = "Back", go = page("main") })
		return r
	elseif menu.page == "controls" then
		return { { id = "back", text = "Back", go = page("main") } }
	end
	local r = { { id = "resume", text = "Resume", go = closeMenu } }
	table.insert(r, { id = "restart", text = "Restart", go = function() closeMenu() world.load(world._scene) end })
	if menu.controls then table.insert(r, { id = "controls", text = "Controls", go = page("controls") }) end
	table.insert(r, { id = "settings", text = "Settings", go = page("settings") })
	table.insert(r, { id = "quit", text = if E.host() == "editor" then "Back to the editor" else "Quit", go = E.quit })
	return r
end
function drawMenu()
	local list = {}
	table.insert(list, { text = if menu.page == "main" then menu.title elseif menu.page == "settings" then "SETTINGS" else "CONTROLS", size = 62, font = "title", color = "#ffffff" })
	table.insert(list, { width = 56, height = 4, bg = menu.accent, radius = 2, margin = 4 })
	if menu.page == "controls" then
		local rows = {}
		for _, c in menu.controls do
			table.insert(rows, { dir = "row", width = 420, justify = "between", padding = 5, children = { { text = c[2], size = 18, color = "#aab0bb" }, { text = c[1], size = 18, font = "bold", color = "#ffffff" } } })
		end
		table.insert(list, { dir = "column", gap = 2, children = rows })
	end
	for i, r in menuRows() do
		local on = i == menu.at
		local kids = { { text = r.text, size = 22, color = if on then "#ffffff" else "#c4c8d0" } }
		if r.turn then
			local right = {}
			if r.part then
				table.insert(right, { id = r.id .. "-", button = true, width = 30, height = 30, radius = 6, align = "center", justify = "center", bg = "#ffffff14", hover = "#ffffff33", children = { { text = "-", size = 20 } } })
				table.insert(right, { width = 90, height = 5, radius = 3, bg = "#ffffff22", value = r.part(), fill = menu.accent })
				table.insert(right, { id = r.id .. "+", button = true, width = 30, height = 30, radius = 6, align = "center", justify = "center", bg = "#ffffff14", hover = "#ffffff33", children = { { text = "+", size = 20 } } })
			end
			table.insert(right, { width = 78, align = "end", dir = "column", children = { { text = r.value(), size = 19, color = "#ffffff" } } })
			table.insert(kids, { dir = "row", align = "center", gap = 9, children = right })
		end
		table.insert(list, { id = r.id, button = true, dir = "row", align = "center", justify = "between", width = 440, height = 50, padding = 14, radius = 8, border = 1, borderColor = if on then menu.accent else "#00000000", bg = if on then "#ffffff18" else "#ffffff08", hover = "#ffffff26", children = kids })
	end
	world.ui.set("__menu", { left = 0, top = 0, width = "100%", height = "100%", bg = "#06080cd8", children = { { left = "8%", top = 0, height = "100%", dir = "column", justify = "center", gap = 9, children = list } } })
end
-- Runs instead of the game while the menu is open.
local function menuTick()
	if not menu.open then return end
	local rows = menuRows()
	local now = rows[menu.at]
	local function step(d) menu.at = (menu.at - 1 + d) % #rows + 1 drawMenu() end
	for _, c in E.uiClicks() do
		if c[1] ~= "__menu" then continue end
		for i, r in rows do
			if c[2] == r.id then menu.at = i if r.go then r.go() elseif r.turn and not r.part then r.turn(1) drawMenu() else drawMenu() end return end
			if c[2] == r.id .. "-" or c[2] == r.id .. "+" then menu.at = i r.turn(if string.sub(c[2], -1) == "+" then 1 else -1) drawMenu() return end
		end
	end
	if any("pause", 1) or E.key("PadB", 1) then if menu.page == "main" then closeMenu() else page("main")() end return end
	if E.key("Up", 1) or E.key("W", 1) or E.key("PadUp", 1) then step(-1) elseif E.key("Down", 1) or E.key("S", 1) or E.key("PadDown", 1) then step(1) end
	local d = (if E.key("Right", 1) or E.key("D", 1) or E.key("PadRight", 1) then 1 else 0) - (if E.key("Left", 1) or E.key("A", 1) or E.key("PadLeft", 1) then 1 else 0)
	if d ~= 0 and now.turn then now.turn(d) drawMenu() end
	if E.key("Enter", 1) or E.key("Space", 1) or E.key("PadA", 1) then if now.go then now.go() elseif now.turn and not now.part then now.turn(1) drawMenu() end end
end
function world._menuStart(g)
	menu.on = g.menu ~= false
	menu.title = string.upper(g.title or "Paused")
	menu.accent = if type(g.menu) == "table" and g.menu.accent then g.menu.accent else "#ff8a3d"
	menu.controls = g.controls
	-- Tests always run with the same settings.
	if E.host() ~= "test" then
		for k, v in E.loadSave("_settings") or {} do if type(world.settings[k]) == type(v) then world.settings[k] = v end end
	end
	applySettings()
end
-- Opens the pause menu from code, for games with a button for it.
function world.pause() if menu.on then openMenu() end end

---------------------------------------------------------------- frame hooks
local function sweep(list) for i = #list, 1, -1 do if list[i].dead or list[i]._dead then table.remove(list, i) end end end

local function tick(dt)
	if menu.on and not menu.open and (any("pause", 1) or (input._grabbed and not E.focused())) then openMenu() return end
	now += dt
	frame += 1
	world.dt, world.time, world.frame = dt, now, frame
	-- The engine removes some things by itself: spent trails, light flashes, parts of a replaced model.
	-- Let go of them here, stopping any scripts they carried.
	if frame % 30 == 0 then for id, e in table.clone(byId) do if e ~= cam and not E.alive(id) then pcall(Entity.destroy, e) byId[id] = nil end end end
	for _, t in table.clone(timers) do
		if not t.dead and now >= t.at then
			if t.every then t.at += t.every else t.dead = true end
			local ok, r = guard("timer", t.f)
			if not ok or r == false then t.dead = true end
		end
	end
	sweep(timers)
	for _, x in tweens do
		if getmetatable(x.target) == Entity and (byId[x.target.id] ~= x.target or not E.alive(x.target.id)) then x.dead = true continue end
		x.t += dt
		local k = x.ease(math.min(x.t / x.dur, 1))
		-- A tween that fails ends; it must not stop the rest of the frame.
		local ok, e = pcall(function() for p, v in x.to do local a = x.from[p] x.target[p] = a + (v - a) * k end end)
		if not ok then x.dead = true fail("tween", e) continue end
		if x.t >= x.dur then x.dead = true if x.done then guard("tween done", x.done) end end
	end
	sweep(tweens)
	for _, s in table.clone(scripts) do
		if s._dead or not s.update then continue end
		local ok, r = pcall(s.update, s, dt)
		if not ok then
			-- One report per script, then stop it, so a broken behaviour cannot flood the log.
			fail(`scripts/{s._name} update (stopped)`, r)
			s._dead = true
		end
	end
	sweep(scripts)
	for _, u in table.clone(updates) do if not u.dead and not guard("onUpdate", u.f, dt) then u.dead = true end end
	sweep(updates)
	for _, c in E.uiClicks() do world.emit("ui", c[1], c[2]) end
	if cam.rig and not guard("camera rig", cam.rig, cam, dt) then cam.rig = nil end
	local s = cam._shake
	if s > 0.001 then
		local t = now * 28
		local k = s * s
		cam.pos += (cam.right * noise.perlin(vec3(t, 0, 0)) + cam.up * noise.perlin(vec3(0, t, 5))) * k * 0.35
		cam.quat = cam.quat * quat(vec3(noise.perlin(vec3(t, 9, 0)) * k * 3, noise.perlin(vec3(9, t, 0)) * k * 3, noise.perlin(vec3(3, 3, t)) * k * 4))
		rawset(cam, "_shake", s * math.exp(-5 * dt))
	end
end

local function fixed(dt)
	for _, s in table.clone(scripts) do
		if not s._dead and s.fixed and not guard(`scripts/{s._name} fixed`, s.fixed, s, dt) then s._dead = true end
	end
end

local function contact(a, b, start, sensor, speed)
	local x, y = byId[a], byId[b]
	if not x or not y then return end
	local name = if sensor then (if start then "onTrigger" else "onTriggerEnd") elseif start then "onHit" else nil
	if not name then return end
	x:send(name, y, speed)
	if byId[b] == y then y:send(name, x, speed) end
end

local function anim(id, name)
	local e = byId[id]
	if e then e:send("onAnim", name) end
end

-- What the editor shows about an entity.
function world._describe(id)
	local e = byId[id]
	if not e then return nil end
	local from = rawget(e, "_from") or { def = {} }
	local def = from.def
	local out = { name = e.name or "", key = rawget(e, "_key") or "", prefab = from.what or "", tags = {}, scripts = {}, params = {}, data = {}, light = nil, model = if type(def.model) == "string" then def.model else "", material = if type(def.material) == "string" then def.material else "" }
	for t in e.tags do table.insert(out.tags, t) end
	table.sort(out.tags)
	local function plain(v) return type(v) == "number" or type(v) == "string" or type(v) == "boolean" or type(v) == "vector" end
	local function fields(t) local r = {} for k, v in t do if type(k) == "string" and string.sub(k, 1, 1) ~= "_" and plain(v) then table.insert(r, { k, type(v), if type(v) == "vector" then { v.x, v.y, v.z } else v }) end end table.sort(r, function(a, b) return a[1] < b[1] end) return r end
	for i, s in rawget(e, "_scripts") or {} do table.insert(out.scripts, { name = s._name, index = i, values = fields(s) }) end
	if out.model ~= "" and E.exists("models", out.model) then
		local all = {}
		local m = E.load("models", out.model)
		for k, v in m.params or {} do all[k] = v end
		for k, v in def.params or {} do all[k] = v end
		out.params = fields(all)
	end
	if type(def.light) == "table" then out.light = fields(def.light) end
	return out
end
function world._setScript(id, index, k, v) local e = byId[id] local s = e and (rawget(e, "_scripts") or {})[index] if s then s[k] = v end end
world.dt, world.time, world.frame = 0, 0, 0
_G.world = world
_G.input = input
local function hook(f) return function(...) inFrame = true local ok, e = pcall(f, ...) inFrame = false if not ok then error(e, 0) end end end
local function pending() local n = nextScene nextScene = nil if n then world.load(n) end end
return { tick = hook(tick), fixed = hook(fixed), contact = hook(contact), anim = hook(anim), menu = hook(menuTick), pending = pending }
