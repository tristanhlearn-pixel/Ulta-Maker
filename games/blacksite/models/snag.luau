-- A fire-killed conifer: bare tapered trunk, snapped or pointed top, brittle downswept limb stubs.
return {
	params = { seed = 1, height = 24, radius = 0.21, limbs = 46, sides = 12, rings = 26, thick = 1, broken = false }, shape = "trunk", lods = { { { sides = 8, rings = 12, thick = 1.15 }, 16 }, { { limbs = 26, sides = 6, rings = 7, thick = 1.7 }, 42 }, { { limbs = 9, sides = 4, rings = 4, thick = 3 }, 95 } },
	build = function(p)
		local r = rng(p.seed * 71 + 5)
		local h = p.height * r:range(0.85, 1.15)
		local lean = r:inCircle(h * 0.035)
		local pts = {}
		for i = 0, 14 do local t = i / 14 table.insert(pts, vec3(lean.x * t * t + noise.perlin(vec3(t * 3, p.seed, 0)) * 0.22 * t, h * t - 0.4, lean.z * t * t + noise.perlin(vec3(t * 3, p.seed, 9)) * 0.22 * t)) end
		local cut = if p.broken then r:range(0.32, 0.6) else 1
		local line, n = {}, p.rings
		local curve = geo.spline(pts, 60)
		for i = 0, n do local f = 1 + (i / n) ^ 1.35 * (#curve - 1) * cut local a = math.floor(f) local b = math.min(a + 1, #curve) table.insert(line, curve[a] + (curve[b] - curve[a]) * (f - a)) end
		local function rad(t) local y = t ^ 1.35 * cut * h return p.radius * ((1 - y / h) ^ 0.85 + 0.03) * (1 + 0.55 * math.exp(-y * 1.7)) end
		local trunk = geo.tube(line, rad, { sides = p.sides }):roughen({ amp = 0.022, scale = 0.22, octaves = 3, seed = p.seed })
		local list = { trunk }
		if p.broken then
			-- Splintered fibres where the trunk snapped.
			local top, q = line[#line], rad(1)
			for i = 1, 9 do local a = r:range(0, 6.28) local o = vec3(math.cos(a), 0, math.sin(a)) * q * r:range(0.2, 0.8) table.insert(list, geo.cone(r:range(0.02, 0.05), r:range(0.25, 1.1), { segs = 4 }):rotate(vec3(r:range(-9, 9), 0, r:range(-9, 9))):move(top + o + vec3(0, 0.12, 0))) end
		end
		for i = 1, p.limbs do
			local t = r:range(0.10, 0.97) local y = t * h * cut
			local f = 1 + t * (#curve - 1) * cut local a = math.floor(f) local base = curve[a]:lerp(curve[math.min(a + 1, #curve)], f - a)
			local ang = r:range(0, 6.283) local d = vec3(math.cos(ang), 0, math.sin(ang))
			local len = r:range(0.18, 1.0) * (if r:chance(0.35) then 2.2 else 1) * lerp(1.1, 0.45, t)
			local droop = r:range(-0.75, 0.15) local q0 = r:range(0.010, 0.024) * lerp(1.3, 0.6, t) * p.thick
			local br = { base, base + (d + vec3(0, droop * 0.5, 0)) * len * 0.5, base + (d + vec3(0, droop, 0)) * len + vec3(r:range(-0.1, 0.1), 0, r:range(-0.1, 0.1)) }
			table.insert(list, geo.tube(br, function(k) return q0 * (1.05 - k * 0.85) end, { sides = if p.thick > 1.5 then 3 elseif p.thick > 1 then 4 else 5 }))
			if len > 0.9 and p.thick < 1.5 then for k = 1, r:int(1, 3) do local s = br[2]:lerp(br[3], r:next()) local e = s + (d + r:dir() * 0.9 + vec3(0, -0.2, 0)) * r:range(0.12, 0.4) table.insert(list, geo.tube({ s, e }, function(k2) return q0 * 0.5 * (1.05 - k2 * 0.8) end, { sides = 4 })) end end
		end
		return geo.merge(list):mat("charred")
	end,
}
