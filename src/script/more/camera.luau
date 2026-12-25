-- Cameras that behave: smooth changes from one to another, framing with dead zones, groups, rails, zones.
local I = ...
local E, eases, input = I.E, I.eases, I.input
local cam, rigs = world.camera, world.rigs
local zero = vec3(0, 0, 0)

local function pose() return { pos = cam.pos, quat = cam.quat, fov = world._lens.fov } end
local function wear(p) cam.pos, cam.quat = p.pos, p.quat if p.fov and not world._lens.ortho and math.abs((world._lens.fov or 60) - p.fov) > 0.001 then cam.lens({ fov = p.fov }) end end

-- Changes to another rig without a jump: world.camera.to(rig, { time = 1, ease = "smooth" }).
-- `rig` may also be { pos = , look = , fov = } to go and stand somewhere.
function cam.to(rig, o)
	o = o or {}
	I.check("camera.to options", o, I.set("time", "ease", "fov", "done"))
	local time, ease = o.time or 1, eases[o.ease or "smooth"] or error(E.unknown("ease", o.ease, { "linear", "smooth", "in", "out", "back", "bounce", "elastic" }), 2)
	if type(rig) == "table" then
		local s = rig
		I.check("camera.to", s, I.set("pos", "look", "fov", "rot"))
		rig = function(c)
			c.pos = s.pos or c.pos
			if s.look then c:lookAt(if type(s.look) == "vector" then s.look else s.look.worldPos) elseif s.rot then c.rot = s.rot end
			if s.fov then c.lens({ fov = s.fov }) end
		end
	end
	local from, mine, t = pose(), pose(), 0
	if o.fov then mine.fov = o.fov end
	if time <= 0 then cam.rig = rig wear(mine) return end
	local me
	me = function(c, dt)
		t += dt
		-- The new rig works on a camera of its own; it must not mistake the picture in between for its last one.
		wear(mine)
		rig(c, dt)
		mine = pose()
		if t >= time then
			if cam.rig == me then cam.rig = rig end
			if o.done then I.guard("camera.to done", o.done) end
			return
		end
		local k = ease(t / time)
		cam.pos = from.pos + (mine.pos - from.pos) * k
		cam.quat = from.quat:slerp(mine.quat, k)
		if mine.fov and from.fov and not world._lens.ortho then cam.lens({ fov = from.fov + (mine.fov - from.fov) * k }) end
	end
	cam.rig = me
end

-- Breathing, a hand-held camera, a rattling vehicle: a small unrest that stays. world.camera.sway("handheld") or
-- { move = metres, turn = degrees, speed = }, nil for none.
local ways = { breath = { move = 0.012, turn = 0.25, speed = 0.45 }, handheld = { move = 0.03, turn = 0.9, speed = 1.1 }, nervous = { move = 0.04, turn = 1.6, speed = 2.6 }, vehicle = { move = 0.018, turn = 0.35, speed = 9 }, drunk = { move = 0.2, turn = 7, speed = 0.35 } }
local sway
function cam.sway(w, amount)
	if type(w) == "string" then local l = {} for k in ways do table.insert(l, k) end w = ways[w] or error(E.unknown("sway", w, l), 2) end
	sway = w and { move = (w.move or 0) * (amount or 1), turn = (w.turn or 0) * (amount or 1), speed = w.speed or 1 }
end
table.insert(I.shake, function()
	if not sway then return end
	rawset(cam, "_undo", rawget(cam, "_undo") or { cam.pos, cam.quat })
	local t = world.time * sway.speed
	local k = math.max(world.settings.shake, 0.25)
	local function n(a) return noise.perlin(vec3(t + a * 17, a * 3.1, 0.5)) + 0.5 * noise.perlin(vec3(t * 2.3 + a * 5, a, 7.5)) end
	cam.pos += (cam.right * n(1) + cam.up * n(2)) * sway.move * k
	cam.quat = cam.quat * quat(vec3(n(3), n(4), n(5) * 0.6) * sway.turn * k)
end)

-- Follows one thing or several, the way a camera operator would. Options:
--   offset   where it stands, seen from the target: vec3(0, 6, 10)
--   turn     true: the offset turns with the target, so the camera stays behind it
--   look     the point to look at, from the target: vec3(0, 1, 0)
--   dead     how far (0..1 of the picture) the target may move before the camera follows; a number or vec2
--   smooth   seconds it takes to catch up
--   ahead    seconds of the target's movement it looks ahead
--   confine  { min = vec3, max = vec3 } or a list of those: the camera stays inside
--   blocked  "closer" (default) comes nearer when something is in the way, "over" rises, "ignore"
--   group    { min = , max = , pad = } with a list of targets: moves away until all of them fit
--   fov
function rigs.follow(target, o)
	o = o or {}
	I.check("rigs.follow", o, I.set("offset", "turn", "look", "dead", "smooth", "ahead", "confine", "blocked", "group", "fov", "roll"))
	local list = if type(target) == "table" and target.id == nil then target else { target }
	local offset, look, smooth = o.offset or vec3(0, 4, 8), o.look or vec3(0, 1, 0), o.smooth or 0.25
	local dead = if type(o.dead) == "number" then vec2(o.dead) else o.dead or zero
	local group = o.group or {}
	local at, velocity, yaw, far, was, near
	local function measure()
		local lo, hi, n = nil, nil, 0
		for _, e in list do
			local p = if type(e) == "vector" then e elseif e.alive then e.worldPos else nil
			if p then n += 1 lo = if lo then vector.min(lo, p) else p hi = if hi then vector.max(hi, p) else p end
		end
		if n == 0 then return nil end
		return (lo + hi) * 0.5, vector.magnitude(hi - lo) * 0.5
	end
	return function(c, dt)
		local p, spread = measure()
		if not p then return end
		if not at then at, was, velocity, far = p, p, zero, spread end
		if dt > 0 then velocity += ((p - was) / dt - velocity) * (1 - math.exp(-4 * dt)) end
		if vector.magnitude(p - was) > 30 then at, velocity = p, zero end
		was = p
		local want = p + velocity * (o.ahead or 0)
		local stand = offset
		if o.turn then
			local first = list[1]
			local to = if type(first) == "table" and first.alive then first.rot.y else 0
			yaw = if yaw then dampAngle(yaw, to, 1.6 / math.max(smooth, 0.05), dt) else to
			stand = quat(vec3(0, yaw, 0)) * offset
		end
		local fov = o.fov or world._lens.fov or 60
		if #list > 1 then
			far = damp(far, spread, 2 / math.max(smooth, 0.05), dt)
			local need = (far + (group.pad or 2)) / math.tan(math.rad(fov * 0.5))
			stand = vector.normalize(stand) * math.clamp(math.max(need, vector.magnitude(offset) * 0.5), group.min or 4, group.max or 60)
		end
		-- The dead zone is a box in the picture, measured where the target is.
		local d = want - at
		if dead.x > 0 or dead.y > 0 then
			local h = math.tan(math.rad(fov * 0.5)) * vector.magnitude(stand)
			local s = world.screen()
			local q = lookRotation(-stand)
			local x, y = vector.dot(d, q.right), vector.dot(d, q.up)
			local wx, wy = h * dead.x * s.x / s.y, h * dead.y
			local over = q.right * (x - math.clamp(x, -wx, wx)) + q.up * (y - math.clamp(y, -wy, wy))
			d = over + q.forward * vector.dot(d, q.forward)
		end
		at += d * (1 - math.exp(-dt * 3 / math.max(smooth, 0.01)))
		local eye = at + look
		local pos = at + stand
		if o.blocked ~= "ignore" then
			local v = pos - eye
			local l = vector.magnitude(v)
			local first = list[1]
			local h = world.ray(eye, v, l, { radius = 0.2, ignore = if type(first) == "table" then first else nil })
			if h and o.blocked == "over" then
				-- Rises on the spot until it can see again.
				for i = 1, 8 do
					local up = quat(cam.right * 0) * v + vec3(0, l * 0.25 * i, 0)
					if not world.ray(eye, up, vector.magnitude(up), { radius = 0.2, ignore = if type(first) == "table" then first else nil }) then pos = eye + vector.normalize(up) * l break end
				end
			elseif h then
				local free = math.max(h.dist - 0.1, 0.4)
				near = if near and free > near then damp(near, free, 4, dt) else free
				pos = eye + v / l * near
			else
				near = if near then damp(near, l, 4, dt) else l
				if near < l - 0.02 then pos = eye + v / l * near end
			end
		end
		local boxes = o.confine
		if boxes then
			if boxes.min then boxes = { boxes } end
			local best, away
			for _, b in boxes do
				local q = vector.max(b.min, vector.min(pos, b.max))
				local a = vector.magnitude(q - pos)
				if not away or a < away then best, away = q, a end
			end
			pos = best or pos
		end
		c.pos = if o.blocked == "over" then c.pos + (pos - c.pos) * (1 - math.exp(-dt * 8)) else pos
		c:lookAt(eye)
		if o.roll then c.quat = c.quat * quat(vec3(0, 0, o.roll)) end
		if o.fov and world._lens.fov ~= o.fov then c.lens({ fov = o.fov }) end
	end
end

-- Rides on a rail beside the action and looks at the target: rigs.rail({ vec3, vec3, ... }, player, { smooth = 0.5 }).
function rigs.rail(points, target, o)
	o = o or {}
	I.check("rigs.rail", o, I.set("smooth", "look", "fov", "ahead"))
	local n = math.max(#points * 24, 48)
	local line = geo.spline(points, n)
	local at
	return function(c, dt)
		local p = if type(target) == "vector" then target else target.worldPos
		local best, far = 1, math.huge
		for i, q in line do local d = vector.magnitude(q - p) if d < far then best, far = i, d end end
		best = math.clamp(best + (o.ahead or 0) * n / 100, 1, n)
		at = if at then damp(at, best, 3 / math.max(o.smooth or 0.5, 0.01), dt) else best
		local i = math.clamp(math.floor(at), 1, n - 1)
		c.pos = line[i]:lerp(line[i + 1], at - i)
		c:lookAt(p + (o.look or vec3(0, 1, 0)))
		if o.fov and world._lens.fov ~= o.fov then c.lens({ fov = o.fov }) end
	end
end

-- The best camera for the moment. The first entry that applies is used, and changes glide:
-- world.camera.pick({ { box = { min, max }, of = player, rig = a }, { when = function() return hero.aiming end, rig = b, time = 0.2 }, { rig = c } })
function cam.pick(list)
	for i, x in list do I.check(`camera.pick {i}`, x, I.set("box", "of", "when", "rig", "time", "ease", "fov")) end
	local now
	local inner
	local function best()
		for _, x in list do
			local ok = true
			if x.when then ok = x.when() end
			if ok and x.box then
				local p = if type(x.of) == "vector" then x.of elseif x.of then x.of.worldPos else cam.pos
				ok = p.x >= x.box[1].x and p.y >= x.box[1].y and p.z >= x.box[1].z and p.x <= x.box[2].x and p.y <= x.box[2].y and p.z <= x.box[2].z
			end
			if ok then return x end
		end
		return now
	end
	local me
	me = function(c, dt)
		local x = best()
		if x and x ~= now then
			local first = now == nil
			now = x
			if first then inner = x.rig else
				cam.to(x.rig, { time = x.time or 1, ease = x.ease, fov = x.fov })
				inner = cam.rig
				cam.rig = me
			end
		end
		if not inner then return end
		inner(c, dt)
		-- A finished change hands over to the plain rig.
		if cam.rig ~= me then inner = cam.rig cam.rig = me end
	end
	cam.rig = me
	return me
end

table.insert(I.clear, function() sway = nil end)
