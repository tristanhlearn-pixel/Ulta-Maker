-- Game feel: everything that makes a hit, a landing or an explosion land, from one call.
-- world.feel("hit_heavy", { at = pos, entity = victim, dir = push, power = 1.2 }). Presets are in feel/.
local I = ...
local E, eases, input = I.E, I.eases, I.input
local cam = world.camera
local zero = vec3(0, 0, 0)

---------------------------------------------------------------- time
-- What the game asks for, times what feeling adds to it. The clock that wears the latter off runs in real time.
local base, stops = 1, {}
local shown = 1
local function showTime()
	local k = 1
	for _, s in stops do k = math.min(k, s.scale) end
	shown = base * k
	E.timeScale(shown)
end
function world.timeScale(s) if s == nil then return base end base = s showTime() end
local function slow(scale, time) table.insert(stops, { scale = scale, left = time }) showTime() end

---------------------------------------------------------------- springs on the camera
local kicks, shakes = {}, {}
local function range(at, reach) return if at then math.clamp(1 - vector.magnitude(at - cam.pos) / reach, 0, 1) ^ 0.7 else 1 end

---------------------------------------------------------------- things
local flashes, squashes, pads = {}, {}, {}
local keys = I.set("shake", "stop", "slow", "flash", "squash", "kick", "screen", "rumble", "sound", "fx", "light", "reach", "text", "volume", "pitch", "decal")

function world.feel(what, o)
	o = o or {}
	I.check("feel options", o, I.set("at", "entity", "dir", "power", "text", "normal"))
	local def = if type(what) == "table" then what else E.load("feel", what)
	I.check(if type(what) == "table" then "inline feel" else "feel/" .. what, def, keys)
	local p = o.power or 1
	local e = o.entity
	local at = o.at or (e and e.alive and e.worldPos) or nil
	local near = range(at, def.reach or 30)

	if def.shake and near > 0 then
		local s = if type(def.shake) == "number" then { size = def.shake } else def.shake
		table.insert(shakes, { size = s.size * p * near, time = s.time or 0.35, speed = s.speed or 24, t = 0, seed = world.time * 13.7 % 100, dir = if s.push and o.dir then vector.normalize(o.dir) else nil })
	end
	if def.kick and near > 0 then
		local k = def.kick
		table.insert(kicks, { t = 0, time = k.time or 0.22, fov = (k.fov or 0) * p * near, rot = vec3(k.pitch or 0, k.yaw or 0, k.roll or 0) * p * near, back = (k.back or 0) * p * near })
	end
	-- A frozen moment only makes sense for what the player looks at.
	if def.stop and near > 0.3 then slow(0.02, math.min(def.stop * p, 0.25)) end
	if def.slow and near > 0.3 then slow(def.slow.scale or 0.3, def.slow.time or 0.4) end
	if e and e.alive then
		if def.flash then
			local f = if type(def.flash) == "string" then { color = def.flash } else def.flash
			flashes[e] = { t = 0, time = f.time or 0.1, color = color(f.color or "#ffffff") * (f.glow or 1.6) * math.min(p, 2) }
		end
		if def.squash then
			local s = squashes[e]
			squashes[e] = { t = 0, time = if type(def.squash) == "table" then def.squash.time or 0.28 else 0.28, size = math.clamp((if type(def.squash) == "table" then def.squash.size or 0.2 else def.squash) * p, -0.6, 0.6), base = if s then s.base else e.scale }
		end
	end
	if def.screen and near > 0 then
		local s = def.screen
		I.flashScreen(s.color or "#ffffff", (s.alpha or 0.25) * math.min(p, 1.5) * near, s.time or 0.25)
	end
	if def.rumble and near > 0 then local r = if type(def.rumble) == "number" then { strong = def.rumble, weak = def.rumble * 0.6 } else def.rumble E.rumble((r.strong or 0) * p * near, (r.weak or 0) * p * near, r.time or 0.18) end
	if def.sound then
		for _, s in if type(def.sound) == "table" then def.sound else { def.sound } do world.sound(s, { pos = at, volume = (def.volume or 1) * math.clamp(0.6 + 0.4 * p, 0.3, 1.6), pitch = (def.pitch or 1) * (1 - (p - 1) * 0.12), vary = 0.08 }) end
	end
	if def.fx and at then
		local dir = o.normal or o.dir
		for _, f in if type(def.fx) == "table" then def.fx else { def.fx } do world.fx(f, { pos = at, dir = if dir and vector.magnitude(dir) > 0.001 then dir else nil, scale = math.clamp(p, 0.4, 2.5) }) end
	end
	local words = o.text or def.text
	if words and at then world.popup(words, at, { size = 24 + 8 * math.clamp(p, 0, 2) }) end
end

-- A wash of colour over the whole picture. Softer for players who have turned shaking down.
local wash
function I.flashScreen(c, alpha, time)
	wash = { color = if type(c) == "string" then string.sub(c, 1, 7) else "#ffffff", a = alpha * math.max(world.settings.shake, 0.35), t = 0, time = time }
end

---------------------------------------------------------------- words in the world
local pops, popN = {}, 0
-- world.popup("-25", pos or entity, { color, size, time, rise }): damage numbers, "+1", "Locked".
function world.popup(text, at, o)
	o = o or {}
	I.check("popup options", o, I.set("color", "size", "time", "rise", "font"))
	popN += 1
	-- Several at once spread out instead of covering each other.
	local side = ((popN * 0.618) % 1 - 0.5) * 0.7
	table.insert(pops, { id = `p{popN}`, text = tostring(text), at = at, t = 0, time = o.time or 0.9, rise = o.rise or 1.1, color = o.color or "#ffffff", size = o.size or 28, font = o.font or "bold", side = side })
	if #pops > 24 then table.remove(pops, 1) end
end

---------------------------------------------------------------- every frame
table.insert(I.after, function(dt)
	local real = if shown > 0.0001 then dt / shown else dt
	if #stops > 0 then
		for i = #stops, 1, -1 do stops[i].left -= real if stops[i].left <= 0 then table.remove(stops, i) end end
		showTime()
	end
	for e, f in flashes do
		f.t += real
		if not e.alive then flashes[e] = nil elseif f.t >= f.time then flashes[e] = nil E.flash(e.id, nil) else E.flash(e.id, f.color * (1 - f.t / f.time) ^ 1.5) end
	end
	for e, s in squashes do
		s.t += real
		if not e.alive then squashes[e] = nil continue end
		local k = math.min(s.t / s.time, 1)
		-- Down fast, back with a little too much, at rest.
		local x = s.size * math.sin(k * math.pi * 1.5) * (1 - k) ^ 1.3 * 1.6
		e.scale = vec3(s.base.x * (1 + x * 0.5), s.base.y * (1 - x), s.base.z * (1 + x * 0.5))
		if k >= 1 then e.scale = s.base squashes[e] = nil end
	end
	if wash then
		wash.t += real
		local a = wash.a * math.max(1 - wash.t / wash.time, 0) ^ 1.6
		if a < 0.004 then wash = nil world.ui.set("__wash", nil) else world.ui.set("__wash", { left = 0, top = 0, width = "100%", height = "100%", bg = wash.color .. string.format("%02x", math.floor(math.clamp(a, 0, 1) * 255)) }) end
	end
	if #pops > 0 or I._pops then
		local list = {}
		for i = #pops, 1, -1 do
			local p = pops[i]
			p.t += dt
			if type(p.at) == "table" then if p.at.alive then p.last = p.at.worldPos + vec3(0, 1.8, 0) end elseif not p.last then p.last = p.at end
			if p.t >= p.time or not p.last then table.remove(pops, i) continue end
			local k = p.t / p.time
			local s = cam.toScreen(p.last + cam.right * p.side + vec3(0, p.rise * (1 - (1 - k) ^ 2.5), 0))
			local grow = if k < 0.12 then 0.6 + 0.7 * k / 0.12 elseif k < 0.25 then 1.3 - 0.3 * (k - 0.12) / 0.13 else 1
			if s then table.insert(list, { id = p.id, text = p.text, size = p.size * grow, font = p.font, shadow = true, color = p.color .. string.format("%02x", math.floor(math.clamp((1 - k) * 3, 0, 1) * 255)), left = s.x - 100, top = s.y - p.size * 0.6, width = 200, textAlign = "center" }) end
		end
		world.ui.set("__pops", if #list > 0 then list else nil)
		I._pops = #list > 0
	end
end)

table.insert(I.shake, function(dt)
	local real = if shown > 0.0001 then dt / shown else dt
	local amount = world.settings.shake
	if #shakes == 0 and #kicks == 0 then
		if I._fov then E.setLens({ fov = I._fov }) I._fov = nil end
		return
	end
	rawset(cam, "_undo", rawget(cam, "_undo") or { cam.pos, cam.quat })
	local move, turn, fov = zero, zero, 0
	for i = #shakes, 1, -1 do
		local s = shakes[i]
		s.t += real
		if s.t >= s.time then table.remove(shakes, i) continue end
		local k = s.size * (1 - s.t / s.time) ^ 2 * amount
		local t = s.seed + s.t * s.speed
		if s.dir then
			-- A push: away once and back, swinging out.
			local w = math.sin(s.t * s.speed * 0.6) * math.exp(-s.t * 6)
			move += s.dir * w * k * 0.6
			turn += vec3(s.dir.y * w * k * 4, 0, vector.dot(s.dir, cam.right) * w * -k * 6)
		end
		move += (cam.right * noise.perlin(vec3(t, 0, s.seed)) + cam.up * noise.perlin(vec3(0, t, s.seed))) * k * 0.35
		turn += vec3(noise.perlin(vec3(t, 9, s.seed)) * 3.4, noise.perlin(vec3(9, t, s.seed)) * 3.4, noise.perlin(vec3(s.seed, 3, t)) * 5) * k
	end
	for i = #kicks, 1, -1 do
		local s = kicks[i]
		s.t += real
		if s.t >= s.time then table.remove(kicks, i) continue end
		local k = s.t / s.time
		local x = (if k < 0.18 then k / 0.18 else (1 - (k - 0.18) / 0.82) ^ 2) * amount
		turn += s.rot * x
		move += cam.forward * -s.back * x
		fov += s.fov * x
	end
	cam.pos += move
	cam.quat = cam.quat * quat(turn)
	if fov ~= 0 and not world._lens.ortho then I._fov = world._lens.fov or 60 E.setLens({ fov = I._fov + fov }) end
end)

table.insert(I.clear, function()
	base = 1 table.clear(stops) showTime()
	table.clear(kicks) table.clear(shakes) table.clear(flashes) table.clear(squashes) table.clear(pops)
	wash, I._pops, I._fov = nil, nil, nil
end)
