-- Everything a bullet does, shared by the player, the squad and hostiles.
local C = { rand = rng(77) }
function C.spread(dir, deg)
	local side = dir:cross(vec3(0, 1, 0)):unit() local up = side:cross(dir) local a, r = C.rand:range(0, 6.283), math.sqrt(C.rand:next()) * math.tan(math.rad(deg))
	return (dir + side * math.cos(a) * r + up * math.sin(a) * r):unit()
end
local function surface(h)
	local e = h.entity
	if e and e.alive then if e:has("flesh") then return "blood" end if e:has("metal") then return "metal" end if e:has("wood") then return "wood" end if e:has("concrete") then return "stone" end end
	if h.normal.y > 0.55 then return "dirt" end
	return if world.ground then "wood" else "stone"
end
-- o: { ignore, spread, damage, tracer, team }
function C.fire(from, dir, o)
	dir = C.spread(dir, o.spread or 0)
	local h = world.ray(from, dir, 320, { ignore = o.ignore })
	local to = if h then h.pos else from + dir * 320
	if h then
		local kind = surface(h)
		world.fx("hit_" .. kind, { pos = h.pos + h.normal * 0.01, dir = (h.normal + dir * -0.35):unit() })
		if kind ~= "blood" then
			world.sound("hit_" .. (if kind == "metal" then "metal" elseif kind == "dirt" then "dirt" else "hard"), { pos = h.pos, volume = 0.8, vary = 0.2 })
			if kind ~= "dirt" then world.decal({ texture = if kind == "wood" then "hole_wood" else "hole_stone", pos = h.pos, normal = h.normal, size = vec2(C.rand:range(0.09, 0.16)), depth = 0.12, rotate = C.rand:range(0, 360), life = 40 }) end
		end
		local e = h.entity
		if e and e.alive then
			if e:has("flesh") then e:send("hurt", o.damage or 34, h.pos, dir, o.team) elseif e.vel then pcall(function() e:impulse(dir * 5, h.pos) end) end
		end
	end
	if o.tracer then
		local t = world.spawn({ name = "tracer", pos = o.tracer, data = { life = 0 } }) local d = to - o.tracer local len, u = d:length(), d:unit()
		world.trail(t, { width = 0.022, endWidth = 0.004, life = 0.035, color = "#ffd9a0", material = "tracer" })
		local gone = 0 t.fly = world.onUpdate(function() gone += 420 * world.dt if gone >= len then t:destroy() return false end t.pos = o.tracer + u * gone end)
	end
	-- Rounds passing close by snap past the ear.
	local p = world.all("player")[1]
	if p and o.team ~= "blue" then local eye = p.pos + vec3(0, 1.5, 0) local t = clamp((eye - from):dot(dir), 0, (to - from):length()) local near = from + dir * t if t > 4 and near:dist(eye) < 2.2 then world.sound("snap", { pos = near, volume = 0.9, vary = 0.25 }) p:send("suppress", 1 - near:dist(eye) / 2.2) end end
	world.emit("shot", from, o.team)
	return h
end
return C
