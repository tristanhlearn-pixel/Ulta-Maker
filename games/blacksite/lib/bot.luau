-- Plays a mission honestly for automated tests: walks a route, aims with human-like error and
-- reaction time, and only at enemies in line of sight. Use from a playtest: require("bot").run(route).
local B = {}
function B.run(route, o)
	o = o or {} local r, leg, seen, log = rng(o.seed or 4), 1, 0, { kills = 0, minHp = 100 } world.botLog = log
	world.on("kill", function() log.kills += 1 end)
	local function press(k, on) if on then world.botKeys[k] = true else world.botKeys[k] = nil end end
	world.botKeys = {} local real = input.down input.down = function(k) return world.botKeys[k] == true or real(k) end
	local rp = input.pressed local once = {} input.pressed = function(k) if once[k] then once[k] = nil return true end return rp(k) end
	local mv = vec3(0, 0, 0) input.move = function() return mv end
	local agent = world.grid and world.grid:agent({ arrive = 0.8 })
	world.onUpdate(function(dt)
		local p = world.all("player")[1] if not p then return false end local op = p:getScript("operator") if op.dead then log.dead = true return false end
		log.minHp = math.min(log.minHp, op.hp) log.time = world.time log.leg = leg
		local eye, best, bd = world.camera.pos, nil, 60
		for _, h in world.all("hostile") do local d = h.pos + vec3(0, 1.15, 0) - eye local l = d:length() if l < bd then local q = world.ray(eye, d, l + 0.5, { ignore = p }) if q and q.entity == h then best, bd = h, l end end end
		seen = if best then seen + dt else 0
		local goal = route[leg] mv = vec3(0, 0, 0) press("aim", best ~= nil) press("fire", false)
		if best and seen > 0.28 then
			local d = best.pos + vec3(0, 1.15, 0) - eye local err = lerp(5, 0.9, clamp((seen - 0.28) / 0.7, 0, 1))
			op.yaw = dampAngle(op.yaw, d:yaw() + noise.perlin(vec3(world.time * 2, 1, 0)) * err, 11, dt) op.pitch = damp(op.pitch, math.deg(math.asin(d:unit().y)) + noise.perlin(vec3(world.time * 2, 7, 0)) * err, 11, dt)
			if math.abs(angleDiff(op.yaw, d:yaw())) < 4 and op.ads > 0.6 then press("fire", world.time % 0.7 < 0.42) end if op.hp < 45 then mv = vec3(math.sin(world.time * 2), 0, 0.6) end
		elseif goal then
			local d = (goal - p.pos):flat() if d:length() < 1.0 then leg += 1 else local dir = if agent then agent:step(p, goal, dt) else d:unit() if dir:length() > 0.1 then op.yaw = dampAngle(op.yaw, dir:yaw(), 6, dt) op.pitch = damp(op.pitch, 0, 5, dt) end if op.hp > 60 then mv = quat(vec3(0, -op.yaw, 0)) * dir end end
		elseif o.use then press("use", true) end
		if op.ammo < 8 and not op.reloading then once.reload = true end
	end)
end
return B
