-- A ruined signal tower: tapering dry-stone drum, broken crown, stair door, timber stubs, brazier platform.
return { params = { seed = 1, h = 11 }, masks = true, shape = "mesh", lods = { { 0.35, 45 }, { 0.10, 140 }, { 0.03, 420 } }, build = function(p)
	local r = rng(p.seed * 13 + 2) local list = {} local H = p.h
	-- Coursed masonry: every stone is its own block, so silhouettes break up close and far.
	local rows = math.floor(H / 0.42) for i = 0, rows - 1 do local y = i * 0.42 local rad = 3.1 - y * 0.075 local n = 22 local off = r:range(0, 1) local top = 1 - i / rows
		for k = 0, n - 1 do local a = (k + (i % 2) * 0.5 + off * 0.2) / n * math.pi * 2 local door = i < 6 and math.abs(angleDiff(math.deg(a), 90)) < 13 local win = (i % 9 == 7 or i % 9 == 6) and math.abs(angleDiff(math.deg(a), (i // 9) * 130 + 200)) < 9
			local crumble = i > rows - 7 and noise.perlin(vec3(math.cos(a) * 1.3, p.seed * 3.1, math.sin(a) * 1.3)) * 4 + (rows - i) < 3.2 if not (door or win or crumble) then local w = 2 * math.pi * rad / n * r:range(0.93, 1.0) table.insert(list, geo.box(w, 0.405, r:range(0.52, 0.64), { bevel = 0.035 }):rotate(vec3(r:range(-1.2, 1.2), 0, r:range(-0.8, 0.8))):move(vec3(0, y + 0.2, -rad)):rotate(vec3(0, -math.deg(a) + 90, 0))) end end end
	local stone = geo.merge(list):mat("masonry") local wood = {}
	for i = 0, 6 do table.insert(wood, geo.box(0.16, 0.14, 5.2, { bevel = 0.02 }):move(vec3(-2.1 + i * 0.7, H - 1.9, 0))) end for i = 0, 15 do if not r:chance(0.16) then table.insert(wood, geo.box(5.0 * math.sqrt(math.max(0.1, 1 - ((i - 7.5) / 8.2) ^ 2)), 0.05, 0.30, { bevel = 0.008 }):rotate(vec3(0, r:range(-1.5, 1.5), 0)):move(vec3(0, H - 1.80, -2.4 + i * 0.32))) end end
	-- Stair spiralling inside.
	for i = 0, math.floor((H - 1.9) / 0.24) do local a = i * 15 + 60 table.insert(list, geo.box(1.15, 0.2, 0.62, { bevel = 0.02 }):move(vec3(1.95, i * 0.24 + 0.1, 0)):rotate(vec3(0, a, 0))) end
	local rub = {} for i = 1, 40 do local a, d = r:range(0, 6.28), r:range(3.3, 5.6) table.insert(rub, geo.box(r:range(0.2, 0.7), r:range(0.15, 0.4), r:range(0.2, 0.55), { bevel = 0.04 }):rotate(vec3(r:range(-30, 30), r:range(0, 360), r:range(-30, 30))):move(vec3(math.cos(a) * d, 0.05, math.sin(a) * d))) end
	return geo.merge({ geo.merge(list):mat("masonry"), geo.merge(rub):mat("masonry"), geo.merge(wood):mat("timber") }) end }
