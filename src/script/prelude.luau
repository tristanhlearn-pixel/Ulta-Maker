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
	if rawget(self, "net") then world.net._drop(self) end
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

---------------------------------------------------------------- vehicles, water, ropes, cloth
-- Turns a dynamic body into something with wheels. axles = { { pos = vec3(0.8, 0.35, -1.3), radius = 0.35, steer = 32 }, { pos = ..., drive = true, handbrake = true } }
-- makes a wheel on each side; `wheel` names a model to show, or an axle names two of the body's own parts in `parts`.
local vehicleKeys = set("axles", "wheels", "wheel", "travel", "stiffness", "damping", "grip", "power", "brakes", "topSpeed", "downforce")
local axleKeys = set("pos", "radius", "steer", "drive", "handbrake", "parts", "wheel")
local Car = {}
Car.__index = function(c, k)
	if k == "speed" or k == "grounded" or k == "slip" or k == "wheels" then local s = E.vehicleState(c.entity.id) return s and s[k] end
	return Car[k]
end
function Car:drive(o)
	check("drive", o, set("throttle", "steer", "brake", "handbrake"))
	local h = o.handbrake
	E.driveVehicle(self.entity.id, o.throttle or 0, o.steer or 0, o.brake or 0, if h == true then 1 else h or 0)
	return self
end
function world.vehicle(e, o)
	check("vehicle", o, vehicleKeys)
	local wheels = {}
	for i, a in o.axles or {} do
		check(`vehicle axles[{i}]`, a, axleKeys)
		local p, r = a.pos or error(`vehicle axles[{i}] needs pos, the middle of the right wheel`, 2), a.radius or 0.35
		for side = 1, if math.abs(p.x) < 0.01 then 1 else 2 do
			local at = if side == 1 then p else vec3(-p.x, p.y, p.z)
			local show
			if a.parts then show = e:part(a.parts[side]).id
			elseif a.wheel or o.wheel then show = world.spawn({ name = `wheel{i}{if side == 1 then "R" else "L"}`, model = a.wheel or o.wheel, parent = e, pos = at, rot = vec3(0, if side == 1 then 0 else 180, 0) }).id end
			table.insert(wheels, { pos = at, radius = r, steer = a.steer, drive = a.drive, handbrake = a.handbrake, show = show })
		end
	end
	for _, w in o.wheels or {} do table.insert(wheels, w) end
	local t = table.clone(o) t.axles, t.wheel, t.wheels = nil, nil, wheels
	E.vehicle(e.id, t)
	local c = setmetatable({ entity = e }, Car)
	e.vehicle = c
	return c
end
-- A sea without `size`, or a lake of that size. Bodies float in it by their weight.
local waterKeys = set("level", "size", "center", "waves", "length", "choppy", "direction", "flow", "material", "set", "reach", "name")
local seas = {}
function world.water(o)
	o = o or {}
	check("water", o, waterKeys)
	local size = o.size
	if type(size) == "number" then size = vec3(size, size, 0) end
	local c = o.center or vec3(0, 0, 0)
	local level = o.level or c.y
	local mesh = if size then geo.plane(size.x, size.y, { segs = math.clamp(math.floor(math.max(size.x, size.y) / 1.5), 8, 160) }) else E.waterSheet(o.reach or 3000)
	local e = world.spawn({ name = o.name or "water", model = mesh, material = o.material or "ocean", pos = vec3(c.x, level, c.z), shadows = false, movable = true })
	local w = E.water(e.id, { level = level, size = size and vec3(size.x, size.y, 0), center = c, waves = o.waves, length = o.length, choppy = o.choppy, direction = o.direction, flow = o.flow })
	if E.materialHas(e.id, "w1") then
		for i, q in w do e:set("w" .. i, q) end
		e:set("steep", o.choppy or 0.8)
	end
	if o.set then e:set(o.set) end
	table.insert(seas, { entity = e, follow = size == nil, level = level })
	return e
end
-- How far below the surface a point is: negative above it, nil where there is no water.
function world.waterDepth(p) return E.waterDepth(p) end
local under = false
local function seaTick()
	if #seas == 0 then return end
	local p = world.camera.pos
	for i = #seas, 1, -1 do
		local s = seas[i]
		if not s.entity.alive then table.remove(seas, i)
		elseif s.follow then s.entity.pos = vec3(math.round(p.x / 4) * 4, s.level, math.round(p.z / 4) * 4) end
	end
	local now = (E.waterDepth(p) or -1) > 0
	if now ~= under then under = now if now then world.post("underwater") else world.post("underwater", nil) end end
end
-- Something soft: its entity also has wind(v), release(n) and point(u, v).
local Soft = { wind = function(e, v) E.strandSet(e.id, "wind", v) return e end, release = function(e, n) E.strandSet(e.id, "release", n) return e end, point = function(e, u, v) return E.strandPoint(e.id, u, v) end }
local function soft(id, name) local e = wrap(id, name) for k, f in Soft do rawset(e, k, f) end return e end
local function anchor(x, at)
	if type(x) == "table" then return (E.worldTf(x.id) and x:toWorld(at or zero)), x.id, at or zero end
	return x, nil, x
end
-- from and to are points or entities (with fromAt and toAt in their own space); without `to` it hangs loose.
function world.rope(o)
	check("rope", o, set("from", "to", "fromAt", "toAt", "length", "radius", "segments", "material", "wind", "damping", "hold", "ignore", "shadows"))
	local a, ai, al = anchor(o.from or error("rope needs `from`: a point or an entity", 2), o.fromAt)
	local b, bi, bl
	if o.to then b, bi, bl = anchor(o.to, o.toAt) end
	local length = o.length or (if b then a:dist(b) * 1.05 else 2)
	b = b or a - vec3(0, length, 0)
	local n = math.clamp(o.segments or math.ceil(length / math.max((o.radius or 0.02) * 5, 0.12)), 3, 90)
	local points, slack = {}, math.sqrt(math.max(length * length - a:dist(b) ^ 2, 0)) * 0.45
	for i = 0, n do local t = i / n points[i + 1] = a + (b - a) * t - vec3(0, math.sin(t * math.pi) * slack, 0) end
	local pins, ignore = { { u = 0, v = 0, to = ai, at = al } }, { ai, bi }
	if o.to then table.insert(pins, { u = 0, v = 1, to = bi, at = bl }) end
	local skip = {} for _, x in { ai or false, bi or false } do if x then table.insert(skip, x) end end
	for _, x in o.ignore or {} do table.insert(skip, x.id) end
	local e = soft(E.strand("rope", { points = points, length = length, radius = o.radius, pins = pins, material = o.material, wind = o.wind, damping = o.damping, ignore = skip, shadows = o.shadows }), "rope")
	-- Between two entities it also holds: neither gets further away than it is long.
	if ai and bi and o.hold ~= false then world.joint({ type = "rope", a = o.from, b = o.to, anchorA = al, anchorB = bl, max = length }) end
	return e
end
-- pin = "top" (default), "corners", "left" for a flag, or a list of { u, v }, held by `to` (an entity) or in place.
function world.cloth(o)
	check("cloth", o, set("size", "cell", "pos", "rot", "pin", "to", "material", "wind", "stiffness", "damping", "ignore", "shadows"))
	local size = o.size or vec3(2, 2, 0)
	local pins, how = {}, o.pin or "top"
	local function pin(u, v) table.insert(pins, { u = u, v = v, to = o.to and o.to.id }) end
	if how == "top" then for i = 0, 40 do pin(i / 40, 0) end
	elseif how == "corners" then pin(0, 0) pin(1, 0)
	elseif how == "left" then for i = 0, 40 do pin(0, i / 40) end
	elseif type(how) == "table" then for _, p in how do pin(p[1], p[2]) end
	elseif how ~= "none" then error(`cloth: pin is "top", "corners", "left", "none" or a list of \{u, v\}, got {how}`, 2) end
	local skip = {} if o.to then table.insert(skip, o.to.id) end
	for _, x in o.ignore or {} do table.insert(skip, x.id) end
	return soft(E.strand("cloth", { size = size, cell = o.cell, pos = o.pos, rot = o.rot, pins = pins, material = o.material or { color = "#a33b32", rough = 0.9, side = "double" }, wind = o.wind, stiffness = o.stiffness, damping = o.damping, ignore = skip, shadows = o.shadows }), "cloth")
end
-- How heavy a body is compared to water: 0.2 rides high, 0.9 barely shows, above 1 it sinks.
function Entity:float(density) E.float(self.id, density) return self end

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

---------------------------------------------------------------- multiplayer
-- One player hosts and decides; the others join by address. world.net.spawn makes things everybody sees.
local net = { RATE = 20, DELAY = 0.1, me = 1, on = false, players = {} }
world.net = net
local shared, nextShared, netHandlers, netSendAt = {}, 1, {}, 0
local function netInfo() local i = E.netInfo() if i then net.on, net.me, net.isHost = true, i.me, i.host net.players = i.players else net.on, net.me, net.isHost = false, 1, false net.players = {} end end
netInfo()
-- net.start({ port = 7777, players = 8, name = "Ada" })
function net.start(o)
	o = o or {}
	check("net.start", o, set("port", "players", "name"))
	local p = E.netHost(o.port or 7777, o.players or 8, o.name or "host")
	netInfo()
	return p
end
-- net.join("192.168.1.20", { name = "Bob" }); world.on("net joined"/"net failed", ...) tells how it went.
function net.join(addr, o)
	o = o or {}
	check("net.join", o, set("name"))
	E.netJoin(addr, o.name or "guest")
	netInfo()
end
function net.leave()
	E.netLeave()
	netInfo()
	for id, s in table.clone(shared) do if not s.mine then s.entity:destroy() end shared[id] = nil end
end
-- Messages: net.send("fire", { at = p }) reaches everybody else; `to` picks one player, `fast` allows it to get lost.
function net.send(name, data, o)
	if not net.on then return end
	o = o or {}
	check("net.send", o, set("to", "fast"))
	local m = { "m", name, data, net.me, o.to }
	if net.isHost then E.netSend(o.to, nil, m, not o.fast) else E.netSend(nil, nil, m, not o.fast) end
end
function net.receive(name, f) if not netHandlers[name] then netHandlers[name] = {} end table.insert(netHandlers[name], f) end
local Shared = {}
Shared.__index = Shared
local function describe(s) return { "s", s.id, s.owner, s.prefab, s.opts, s.entity.worldPos, E.getRot(s.entity.id), s.values } end
-- Makes a thing for everybody, from a prefab. Only the host does this. `owner` is the player who moves it;
-- the names in `sync` are fields of the entity whose changes by the owner or the host reach everyone.
function net.spawn(prefab, o)
	if net.on and not net.isHost then error("net.spawn: only the host makes shared things; send it a message asking for one", 2) end
	o = table.clone(o or {})
	local s = setmetatable({ id = nextShared, owner = o.owner or 1, prefab = prefab, sync = o.sync or {}, values = {}, last = {} }, Shared)
	nextShared += 1
	o.owner = nil o.sync = nil
	s.opts = { data = o.data, params = o.params, name = o.name, tags = o.tags, scale = o.scale, sync = s.sync }
	net._make(s, o.pos, o.rot)
	for _, k in s.sync do s.values[k] = s.entity[k] end
	if net.on then E.netSend(nil, nil, describe(s), true) end
	return s.entity
end
function net._make(s, pos, rot)
	s.mine = s.owner == net.me
	local o = table.clone(s.opts) o.sync = nil
	o.pos, o.rot = pos, rot
	if E.exists("prefabs", s.prefab) then
		-- Elsewhere it only follows, so physics must not pull at it.
		local p = E.load("prefabs", s.prefab)
		if type(p) == "function" then p = p(o.params or {}) end
		local b = p.body
		if b and not s.mine then
			local kind = if type(b) == "table" then b.type else b
			if kind == "dynamic" or kind == "character" then o.body = if type(b) == "table" then { type = "kinematic", shape = b.shape, layer = b.layer } else { type = "kinematic", shape = if kind == "character" then { type = "capsule", radius = 0.35, height = 1.8, at = vec3(0, 0.9, 0) } else nil } end
		end
	end
	o.data = table.clone(o.data or {})
	o.data.net = s o.data.mine = s.mine
	s.entity = world.spawn(s.prefab, o)
	s.track = {}
	shared[s.id] = s
end
function net.find(id) local s = shared[id] return s and s.entity end
function net._drop(e)
	local s = rawget(e, "net")
	if type(s) == "table" and shared[s.id] == s then shared[s.id] = nil if net.on and net.isHost then E.netSend(nil, nil, { "d", s.id }, true) end end
end
local function netEvent(ev)
	if ev.kind == "joined" then
		netInfo()
		if net.isHost then
			for _, s in shared do E.netSend(ev.id, nil, describe(s), true) end
			E.netSend(ev.id, nil, { "go", world.scene() }, true)
		else
			-- What was here before belongs to nobody now.
			for id, s in table.clone(shared) do shared[id] = nil if s.entity.alive then s.entity:destroy() end end
		end
		world.emit("net joined", ev.id, ev.name)
	elseif ev.kind == "left" then
		netInfo()
		if net.isHost then for _, s in table.clone(shared) do if s.owner == ev.id then s.entity:destroy() end end
		else net.leave() end
		world.emit("net left", ev.id, ev.name)
	elseif ev.kind == "failed" then
		net.leave()
		world.emit("net failed", ev.why)
	else
		local m, from = ev.value, ev.id
		if type(m) ~= "table" then return end
		local k = m[1]
		if k == "m" and type(m[2]) == "string" then
			-- Players speak only for themselves, whatever a message claims.
			local who = if net.isHost then from else m[4]
			local to = m[5]
			if net.isHost and to ~= 1 then m[4] = who E.netSend(to, from, m, true) end
			if to == nil or to == net.me then for _, f in netHandlers[m[2]] or {} do guard(`net message "{m[2]}"`, f, m[3], who) end end
		elseif k == "p" and type(m[2]) == "table" then
			local fresh = {}
			for _, q in m[2] do
				local s = shared[q[1]]
				if s and not s.mine and (not net.isHost or s.owner == from) and type(q[2]) == "vector" and type(q[3]) == "vector" then
					table.insert(s.track, { now, q[2], q[3] })
					if #s.track > 12 then table.remove(s.track, 1) end
					table.insert(fresh, q)
				end
			end
			if net.isHost and #fresh > 0 and #net.players > 1 then E.netSend(nil, from, { "p", fresh }, false) end
		elseif k == "v" then
			local s = shared[m[2]]
			if s and type(m[3]) == "string" and table.find(s.sync or s.opts.sync or {}, m[3]) and (not net.isHost or s.owner == from) then
				s.values[m[3]] = m[4] s.last[m[3]] = m[4] s.entity[m[3]] = m[4]
				if net.isHost then E.netSend(nil, from, m, true) end
				if s.entity.onSync then guard("onSync", s.entity.onSync, s.entity, m[3], m[4]) end
			end
		elseif net.isHost then return
		elseif k == "s" then
			if shared[m[2]] then return end
			local s = setmetatable({ id = m[2], owner = m[3], prefab = m[4], opts = m[5] or {}, values = m[8] or {}, last = {} }, Shared)
			s.sync = s.opts.sync or {}
			local ok, err = pcall(net._make, s, m[6], m[7])
			if not ok then fail(`net: cannot make "{m[4]}"`, err) return end
			for key, v in s.values do s.entity[key] = v s.last[key] = v end
			world.emit("net spawned", s.entity)
		elseif k == "d" then local s = shared[m[2]] if s then shared[m[2]] = nil s.entity:destroy() end
		elseif k == "go" then if world.scene() ~= m[2] then world.load(m[2]) end
		end
	end
end
-- Takes everybody to another scene.
function net.load(scene) if net.isHost then for id in shared do shared[id] = nil end E.netSend(nil, nil, { "go", scene }, true) end world.load(scene) end
local function netTick()
	if not net.on then return end
	for _, ev in E.netPoll() do netEvent(ev) end
	if not net.on then return end
	-- Others are shown a moment late, between two known places, which hides the gaps between packets.
	for _, s in shared do
		if s.mine then continue end
		local l = s.track
		if #l == 0 or not s.entity.alive then continue end
		local t = now - net.DELAY
		while #l > 2 and l[2][1] <= t do table.remove(l, 1) end
		local a, b = l[1], l[2]
		if b then
			local k = clamp((t - a[1]) / math.max(b[1] - a[1], 1e-3), 0, 1.25)
			s.entity.velocity = (b[2] - a[2]) / math.max(b[1] - a[1], 1e-3)
			s.entity.pos = a[2] + (b[2] - a[2]) * k
			s.entity.quat = quat(a[3]):slerp(quat(b[3]), math.min(k, 1))
		else s.entity.pos = a[2] s.entity.quat = quat(a[3]) end
	end
	if now < netSendAt then return end
	netSendAt = now + 1 / net.RATE
	netInfo()
	local list = {}
	for id, s in shared do
		if not s.entity.alive then shared[id] = nil if net.isHost then E.netSend(nil, nil, { "d", id }, true) end continue end
		if s.mine then
			local p, r = s.entity.pos, E.getRot(s.entity.id)
			-- Things at rest are only repeated now and then.
			if not s.sentPos or s.sentPos:dist(p) > 0.002 or s.sentRot:dist(r) > 0.05 or now - s.sentAt > 1 then s.sentPos, s.sentRot, s.sentAt = p, r, now table.insert(list, { id, p, r }) end
		end
		if s.mine or net.isHost then
			for _, key in s.sync do local v = s.entity[key] if v ~= s.last[key] then s.last[key] = v s.values[key] = v E.netSend(nil, nil, { "v", id, key, v }, true) end end
		end
	end
	for i = 1, #list, 24 do E.netSend(nil, nil, { "p", table.move(list, i, i + 23, 1, {}) }, false) end
end

---------------------------------------------------------------- sequences and animators
-- sequences/<name>.luau: camera shots, movements, clips, effects, sounds and words on one timeline.
local seqKeys = set("length", "loop", "camera", "tracks", "events", "sounds", "fx", "text", "bars", "fade", "skip", "hold")
local camKeys = set("pos", "look", "fov", "roll", "ease", "cut", "shake", "follow")
local trackKeys = set("pos", "rot", "scale", "ease", "play", "speed", "fade", "visible", "set")
local Seq = {}
Seq.__index = Seq
local function spot(x, seq)
	if type(x) == "string" then local e = seq:actor(x) return e.worldPos + vec3(0, 1, 0) end
	if type(x) == "table" and x.id then return x.worldPos + vec3(0, 1, 0) end
	return x
end
-- Keys around a time: the one before, the one after, and how far in between.
local function around(keys, t)
	local a, b
	for _, k in keys do if k[1] <= t then a = k else b = k break end end
	if not a then return keys[1], nil, 0 end
	if not b then return a, nil, 0 end
	local f = eases[b.ease or "smooth"] or error(E.unknown("ease", b.ease, { "linear", "smooth", "in", "out", "back", "bounce", "elastic" }), 0)
	return a, b, f((t - a[1]) / math.max(b[1] - a[1], 1e-4))
end
function Seq:actor(n)
	local e = self.actors[n]
	if not e or not e.alive then e = world.find(n) self.actors[n] = e end
	return e or error(`sequence "{self.name}": there is no entity named "{n}"; spawn it first or pass actors = \{ {n} = entity }`, 0)
end
-- Smooth through three or more shots without a cut: neighbours decide the speed at each key.
local function glide(run, field, t, seq)
	local i = 1
	for k = 1, #run do if run[k][1] <= t then i = k end end
	local a, b = run[i], run[i + 1]
	local pa = spot(a[field], seq)
	if not b then return pa end
	local pb = spot(b[field], seq)
	if not pa or not pb then return pa or pb end
	local u = clamp((t - a[1]) / math.max(b[1] - a[1], 1e-4), 0, 1)
	if b.ease then return pa + (pb - pa) * (eases[b.ease] or eases.smooth)(u) end
	local before, after = run[i - 1], run[i + 2]
	if not before and not after then return pa + (pb - pa) * eases.smooth(u) end
	local span = b[1] - a[1]
	local ma = if before then (pb - spot(before[field], seq)) / (b[1] - before[1]) * span else zero
	local mb = if after then (spot(after[field], seq) - pa) / (after[1] - a[1]) * span else zero
	local u2, u3 = u * u, u * u * u
	return pa * (2 * u3 - 3 * u2 + 1) + ma * (u3 - 2 * u2 + u) + pb * (3 * u2 - 2 * u3) + mb * (u3 - u2)
end
function Seq:show(t)
	local d = self.def
	if d.camera and #d.camera > 0 then
		-- The run of keys since the last cut.
		local first, last = 1, #d.camera
		for i, k in d.camera do if k.cut and i > 1 then if k[1] <= t then first = i else last = math.min(last, i - 1) break end end end
		local run = table.move(d.camera, first, last, 1, {})
		local a, b, u = around(run, t)
		local p = glide(run, "pos", t, self)
		if a.follow then p = self:actor(a.follow).worldPos + (a.pos or vec3(0, 2, 5)) end
		if p then cam.pos = p end
		local look = glide(run, "look", t, self)
		if look then cam:lookAt(look) end
		local roll = (a.roll or 0) + ((b and b.roll or a.roll or 0) - (a.roll or 0)) * u
		if roll ~= 0 then cam.rot = cam.rot + vec3(0, 0, roll) end
		if a.fov then cam.fov = a.fov + ((b and b.fov or a.fov) - a.fov) * u end
	end
	for name, keys in d.tracks or {} do
		local e = self:actor(name)
		local a, b, u = around(keys, t)
		for _, f in { "pos", "scale" } do
			if a[f] ~= nil then local q = b and b[f] e[f] = if q then a[f] + (q - a[f]) * u else a[f] end
		end
		if a.rot then e.quat = if b and b.rot then quat(a.rot):slerp(quat(b.rot), u) else quat(a.rot) end
	end
end
-- Things that happen at a moment rather than over time.
function Seq:fire(from, to)
	local d = self.def
	local function now(t) return t > from and t <= to or from < 0 and t <= 0 and to >= 0 end
	for name, keys in d.tracks or {} do for _, k in keys do if now(k[1]) then
		local e = self:actor(name)
		if k.play then e:play(k.play, { speed = k.speed, fade = k.fade }) end
		if k.visible ~= nil then e.visible = k.visible end
		if k.set then e:set(k.set) end
	end end end
	for _, k in d.camera or {} do if k.shake and now(k[1]) then cam.shake(k.shake) end end
	for _, k in d.events or {} do if now(k[1]) then
		if type(k[2]) == "function" then guard(`sequence "{self.name}" event`, k[2], world, self) else world.emit(k[2], k[3], self) end
	end end
	for _, k in d.sounds or {} do if now(k[1]) then world.sound(k[2], { pos = spot(k.pos, self), volume = k.volume, pitch = k.pitch }) end end
	for _, k in d.fx or {} do if now(k[1]) then world.fx(k[2], { pos = spot(k.pos, self), uniforms = k.uniforms }) end end
end
function Seq:screen(t)
	local d = self.def
	local l = {}
	if d.bars then
		local h = `{(if d.bars == true then 10 else d.bars * 100) * smoothstep(0, 0.5, t) * (1 - smoothstep(self.length - 0.5, self.length, t))}%`
		l = { { left = 0, top = 0, width = "100%", height = h, bg = "#000000" }, { left = 0, bottom = 0, width = "100%", height = h, bg = "#000000" } }
	end
	for _, k in d.text or {} do if t >= k[1] and t < k[2] then table.insert(l, { text = k[3], size = k.size or 26, bottom = k.bottom or "14%", width = "100%", textAlign = "center", shadow = true, color = k.color }) end end
	local f = d.fade
	if f then
		local a, b = if f == true then 0.6 else f[1] or 0, if f == true then 0.6 else f[2] or 0
		local k = math.max(1 - (if a > 0 then t / a else 1), 1 - (if b > 0 then (self.length - t) / b else 1), 0)
		if k > 0.004 then table.insert(l, { left = 0, top = 0, width = "100%", height = "100%", bg = "#000000" .. string.format("%02x", math.floor(clamp(k, 0, 1) * 255)) }) end
	end
	if #l > 0 or self._screen then E.ui("__sequence", if #l > 0 then l else nil) self._screen = #l > 0 end
end
function Seq:seek(t) self.time = t self:show(t) self:screen(t) return self end
function Seq:stop()
	if self.done then return end
	self.done = true
	if self._screen then E.ui("__sequence", nil) end
	if self.def.camera then cam.rig = self.rig if self.fov then cam.fov = self.fov end end
	world.playing = nil
	if self.onDone then guard("sequence done", self.onDone, self) end
	world.emit("sequence", self.name)
end
local playing = {}
-- world.sequence("intro", { actors = { hero = e }, onDone = function() end }) or with a definition instead of a name.
function world.sequence(what, o)
	o = o or {}
	check("sequence options", o, set("actors", "onDone", "from", "speed"))
	local d = if type(what) == "table" then what else E.load("sequences", what)
	local name = if type(what) == "table" then "made in code" else what
	check(`sequences/{name}`, d, seqKeys)
	local last = 0
	local function keys(l, where, valid)
		local t = -math.huge
		for i, k in l do
			if type(k) ~= "table" or type(k[1]) ~= "number" then error(`sequences/{name}: {where}[{i}] must start with its time, as in \{ 1.5, ... }`, 0) end
			if k[1] < t then error(`sequences/{name}: {where}[{i}] is earlier than the one before it`, 0) end
			t = k[1] last = math.max(last, t)
			if valid then check(`sequences/{name} {where}[{i}]`, k, valid) end
		end
	end
	keys(d.camera or {}, "camera", camKeys)
	for n, l in d.tracks or {} do keys(l, `tracks.{n}`, trackKeys) end
	for _, f in { "events", "sounds", "fx", "text" } do keys(d[f] or {}, f) end
	for _, k in d.text or {} do last = math.max(last, k[2]) end
	local s = setmetatable({ def = d, name = name, actors = o.actors or {}, onDone = o.onDone, length = d.length or last, time = o.from or 0, speed = o.speed or 1, rig = cam.rig, fov = cam.fov }, Seq)
	if d.camera then
		if world.playing then world.playing:stop() s.rig = cam.rig end
		cam.rig = nil
		world.playing = s
	end
	s:fire(-1, s.time)
	s:seek(s.time)
	table.insert(playing, s)
	return s
end
local function seqTick(dt)
	for i = #playing, 1, -1 do
		local s = playing[i]
		if s.done then table.remove(playing, i) continue end
		local ok, err = pcall(function()
			local t = s.time + dt * s.speed
			if s.def.skip and (input.pressed("Space") or input.pressed("Escape") or input.pressed("PadA")) then t = s.length end
			if t >= s.length and s.def.loop then s:fire(s.time, s.length) t -= s.length s:fire(-1, t) else s:fire(s.time, t) end
			s:seek(math.min(t, s.length))
			if t >= s.length and not s.def.loop then s:stop() end
		end)
		if not ok then s.done = true if s.def.camera then cam.rig = s.rig world.playing = nil end fail(`sequence "{s.name}"`, err) end
	end
end

-- animators/<name>.luau: which clips play in which state, and what leads from one to the next.
-- e:animator("hero") returns an object whose fields are the parameters; set them, and the rest follows.
local stateKeys = set("clip", "clips", "blend", "speed", "loop", "fade", "layer", "mask", "enter", "next", "sync")
local ruleKeys = set("from", "to", "when", "fade")
local animators = {}
local Anim = {}
local function enter(a, name, fade)
	local s = a._def.states[name] or error(`{a._label}: there is no state "{name}"`, 0)
	a._state, a._since, a._ended = name, now, false
	if s.clip then a._entity:play(s.clip, { fade = fade or s.fade or 0.2, loop = s.loop, speed = s.speed, layer = a._layer, mask = a._mask, restart = true }) end
	if s.enter then guard(`{a._label} {name}.enter`, s.enter, a._entity, a) end
end
local function animTick()
	for i = #animators, 1, -1 do
		local a = animators[i]
		local e = a._entity
		if not e.alive or a._off then table.remove(animators, i) continue end
		local ok, err = pcall(function()
			for _, r in a._def.rules or {} do
				if r.to ~= a._state and (r.from == a._state or r.from == nil or r.from == "any" or type(r.from) == "table" and table.find(r.from, a._state)) and r.when(a, now - a._since) then enter(a, r.to, r.fade) break end
			end
			local s = a._def.states[a._state]
			if a._ended and s.next then enter(a, s.next) s = a._def.states[a._state] end
			if s.clips then
				-- Clips sit at values of the parameter; the two around the present value share the weight.
				local v = a[s.blend] or 0
				local lo, hi
				for clip, at in s.clips do
					if at <= v and (not lo or at > s.clips[lo]) then lo = clip end
					if at >= v and (not hi or at < s.clips[hi]) then hi = clip end
				end
				lo, hi = lo or hi, hi or lo
				local span = s.clips[hi] - s.clips[lo]
				local k = if span > 0 then (v - s.clips[lo]) / span else 0
				local w = {}
				for clip in s.clips do w[clip] = 0 end
				w[lo] = 1 - k
				w[hi] = if lo == hi then 1 else k
				e:blend(w, { layer = a._layer, fade = s.fade or 0.15, speed = s.speed })
			end
		end)
		if not ok then a._off = true fail(a._label, err) end
	end
end
function Entity:animator(what, o)
	local d = if type(what) == "table" then what else E.load("animators", what)
	local label = if type(what) == "table" then "animator" else `animators/{what}`
	check(label, d, set("params", "states", "rules", "start", "layer", "mask"))
	for n, s in d.states or error(`{label} needs states`, 2) do
		check(`{label} state "{n}"`, s, stateKeys)
		if s.clips and not s.blend then error(`{label} state "{n}": clips need blend = the name of the parameter that chooses between them`, 2) end
		if s.next and not d.states[s.next] then error(`{label} state "{n}": next is "{s.next}", which is no state`, 2) end
	end
	for i, r in d.rules or {} do
		check(`{label} rules[{i}]`, r, ruleKeys)
		if not d.states[r.to] then error(`{label} rules[{i}]: there is no state "{r.to}"`, 2) end
		if type(r.when) ~= "function" then error(`{label} rules[{i}] needs when = function(a, seconds) ... end`, 2) end
	end
	local a = setmetatable({ _def = d, _entity = self, _label = label, _layer = d.layer, _mask = d.mask }, { __index = Anim })
	for k, v in d.params or {} do a[k] = v end
	for k, v in o or {} do a[k] = v end
	enter(a, d.start or next(d.states), 0)
	table.insert(animators, a)
	return a
end
function Anim:go(state, fade) enter(self, state, fade) return self end
function Anim:is(state) return self._state == state end
function Anim:stop() self._off = true end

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

---------------------------------------------------------------- weather
-- world.weather("storm") or world.weather({ rain = 0.5, cover = 0.7, over = 20 }): clouds, rain or snow, wet or
-- white ground, light, wind, sound and lightning change together over `over` seconds.
local WEATHER = {
	clear = { cover = 0.25 }, cloudy = { cover = 0.55 }, overcast = { cover = 0.85, storm = 0.35 }, fog = { cover = 0.7, storm = 0.2, fog = 0.03 },
	drizzle = { rain = 0.25, cover = 0.75, storm = 0.4 }, rain = { rain = 0.65, cover = 0.88, storm = 0.7, fog = 0.003 }, storm = { rain = 1, cover = 0.97, storm = 1, lightning = 0.12, wind = vec3(5, 0, 2), fog = 0.006 },
	snow = { snow = 0.5, cover = 0.85, storm = 0.2, fog = 0.004 }, blizzard = { snow = 1, cover = 0.97, storm = 0.4, wind = vec3(9, 0, 3), fog = 0.03 },
}
local weatherKeys = set("rain", "snow", "cover", "storm", "fog", "lightning", "wind", "over", "sound", "clouds", "wet", "lie")
local sky, skyTick
function world.weather(what)
	local t = what
	if type(what) == "string" then t = WEATHER[what] if not t then local l = {} for k in WEATHER do table.insert(l, k) end table.sort(l) error(E.unknown("weather", what, l), 2) end end
	if t == nil then return sky and sky.now end
	check("world.weather", t, weatherKeys)
	local first = sky == nil
	if first then
		local e = envNow
		sky = { now = { rain = 0, snow = 0, cover = t.clouds == false and 0 or t.cover or 0.3, storm = 0, fog = 0, lightning = 0, wind = vec3(1.2, 0, 0.4) }, wet = 0, lie = 0, flash = 0, next = 0, base = { exposure = e.exposure or 0, ambient = e.ambient or 0.8, fog = e.fog or 0 }, t = 0 }
		if t.clouds ~= false then sky.clouds = true world.env({ clouds = 0 }) world.post("clouds") end
		sky.painted = e.clouds
	end
	sky.sound = t.sound ~= false
	sky.goal = { rain = t.rain or 0, snow = t.snow or 0, cover = t.cover or 0.3, storm = t.storm or 0, fog = t.fog or 0, lightning = t.lightning or 0, wind = t.wind or vec3(1.2, 0, 0.4) }
	sky.over = math.max(t.over or 8, 0)
	-- Weather that has always been so has left its traces already.
	sky.wetGoal, sky.lieGoal = t.wet or math.min(sky.goal.rain * 1.6, 1), t.lie or math.min(sky.goal.snow * 1.8, 1)
	if sky.over == 0 or first and t.over == nil then
		for k, v in sky.goal do sky.now[k] = v end
		sky.wet, sky.lie, sky.over = sky.wetGoal, sky.lieGoal, 0
	end
	sky.due = 0
	-- What is there at once can also be seen at once, before any time has passed.
	if sky.over == 0 then skyTick(0) end
end
function skyTick(dt)
	local s = sky
	if not s then return end
	local n, g = s.now, s.goal
	s.t += dt
	local k = if s.over <= 0 then 1 else math.min(dt / s.over * 3, 1)
	for key, v in g do n[key] = n[key] + (v - n[key]) * k end
	-- The ground gets wet fast and dries slowly; snow takes longer for both.
	s.wet += clamp(s.wetGoal - s.wet, -dt / 90, dt / 12)
	s.lie += clamp(s.lieGoal - s.lie, -dt / 60, dt / 40)
	local cam = world.camera.pos
	for name, amount in { rain = n.rain, snow = n.snow } do
		local f = s[name]
		if amount > 0.02 and (not f or f.wind:dist(n.wind) > 0.6) then
			if f then f.fx:stop() end
			f = { fx = world.fx(name, { pos = cam, uniforms = { wind = n.wind } }), wind = n.wind }
			s[name] = f
		elseif amount <= 0.02 and f then f.fx:stop() s[name] = nil f = nil end
		-- It hangs where the camera will be, not where it has been.
		if f then f.fx:rate(amount) f.fx:move(cam + (cam - (s.cam or cam)) * 12) end
	end
	s.cam = cam
	if s.sound then
		for name, v in { rain = n.rain, wind = clamp(n.wind:length() / 9 - 0.2, 0, 1) } do
			local id = "loop_" .. name
			if v > 0.03 then if not s[id] then s[id] = world.sound(name, { loop = true, volume = 0, fade = 1 }) end s[id]:volume(v * 0.8)
			elseif s[id] then s[id]:stop(1) s[id] = nil end
		end
	end
	if n.lightning > 0.01 then
		if s.t > s.next then
			if s.next > 0 then
				s.flash = 1
				local far = 200 + math.random() ^ 2 * 2500
				if s.sound then world.after(far / 340, function() world.sound("thunder", { volume = clamp(500 / far, 0.12, 1), vary = 0.2 }) end) end
				world.emit("lightning", far)
			end
			s.next = s.t + (0.35 + math.random() * 1.3) / n.lightning
		end
	end
	if s.t < s.due then return end
	s.due = s.t + (if s.flash > 0.02 then 0 else 0.1)
	-- A flash flickers: bright, dark, bright, gone.
	local lit = if s.flash > 0.02 then s.flash * (0.55 + 0.45 * math.sin(s.t * 70)) else 0
	s.flash *= math.exp(-dt * 6)
	local shade = clamp((n.cover - 0.55) * 2, 0, 1)
	-- Eyes and cameras adapt to the gloom, or the land below would be black.
	local e = { exposure = s.base.exposure + shade * (0.6 + 0.7 * n.storm), wet = s.wet * (1 - s.lie), snow = s.lie, rain = n.rain, overcast = shade, storm = n.storm, flash = lit * 1.4, ambient = s.base.ambient * (1 - shade * 0.3 * n.storm), fog = s.base.fog + n.fog }
	local same = s.sent ~= nil
	if same then for key, v in e do if math.abs(v - s.sent[key]) > 0.0015 * (if key == "fog" then 0.05 else 1) then same = false break end end end
	if not same then
		s.sent = e E.env(e)
		if s.clouds then world.postSet("clouds", "cover", n.cover) world.postSet("clouds", "storm", n.storm) world.postSet("clouds", "sun_gain", 1 - n.storm * 0.75) world.postSet("clouds", "glow", lit) end
	end
end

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
	netTick()
	seaTick()
	skyTick(dt)
	animTick()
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
	seqTick(dt)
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
	if not e then return end
	if string.sub(name, 1, 4) == "end:" then for _, a in animators do if a._entity == e and a._def.states[a._state].clip == string.sub(name, 5) then a._ended = true end end end
	e:send("onAnim", name)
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
return { entity = Entity, tick = hook(tick), fixed = hook(fixed), contact = hook(contact), anim = hook(anim), menu = hook(menuTick), pending = pending }
