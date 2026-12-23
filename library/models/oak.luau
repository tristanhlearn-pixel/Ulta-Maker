-- A branching broadleaf tree with leaf-cluster cards. Vary seed, height and spread.
return { params = { height = 9, seed = 1, spread = 1, leaves = 1 }, shape = "trunk", lods = { { 0.5, 30 }, { 0.2, 80 }, { 0.08, 180 } }, build = function(p)
	local r, k = rng(p.seed), p.height / 9
	local wood, cards = {}, {}
	local function branch(from, dir, len, rad, depth)
		local pts, q = { from }, from
		for i = 1, 4 do dir = (dir + r:dir() * (if depth == 0 then 0.1 else 0.22) + vec3(0, 0.07, 0)):unit() q += dir * len / 4 table.insert(pts, q) end
		table.insert(wood, geo.tube(geo.spline(pts, 7), function(t) return rad * (1 - t * 0.55) + (if depth == 0 then rad * 0.6 * math.exp(-t * 14) else 0) end, { sides = if depth == 0 then 10 elseif depth == 1 then 7 else 4, caps = false }))
		if depth >= 2 then
			for i = 1, math.floor(5 * p.leaves + 0.5) do
				local at = pts[r:int(2, 5)] + r:dir() * 0.35 * k
				local s = r:range(0.85, 1.35) * k
				local c = geo.plane(s, s, { segs = 1 }):uv("fit"):rotate(vec3(r:range(-60, 60), r:range(0, 360), r:range(-50, 50))):move(at)
				table.insert(cards, c)
			end
		end
		if depth < 3 then
			local n = if depth == 0 then 7 elseif depth == 1 then 4 else 2
			for i = 1, n do
				local t = if depth == 0 then lerp(0.45, 1, i / n) else lerp(0.35, 1, i / n)
				local at = pts[1 + math.floor(t * 4)]
				local a = (i * 137.5 + r:range(-25, 25)) * math.pi / 180
				local out = vec3(math.cos(a), r:range(0.15, 0.6), math.sin(a)) * vec3(p.spread, 1, p.spread)
				branch(at, (dir * 0.35 + out):unit(), len * r:range(0.5, 0.68), rad * r:range(0.42, 0.56), depth + 1)
			end
		end
	end
	branch(vec3(0, -0.15, 0), vec3(0, 1, 0), 4.2 * k, 0.24 * k, 0)
	local crown = geo.merge(cards)
	local c, s = crown.center, crown.size * 0.5
	-- Leaves deep inside the crown are darker, and normals point outward so the crown shades as one mass.
	crown:color(function(q) local d = ((q - c) / s):length() return vec3(1, 1, 1) * clamp(0.45 + d * 0.62, 0.5, 1.15) end)
	return { geo.merge(wood):mat("bark"), crown:mat("foliage_leaves") }
end }
