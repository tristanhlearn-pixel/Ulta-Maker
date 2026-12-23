-- A conifer: tapered trunk and rings of drooping needle cards.
-- Farther versions are built for their distance: fewer, wider sprays around a dark core, then plain
-- jagged tiers, so forests keep their mass all the way to the horizon.
return { params = { height = 14, seed = 1, far = 0 }, masks = false, shape = "trunk", cull = 0, lods = { { { far = 1 }, 38 }, { { far = 2 }, 95 }, { { far = 3 }, 230 } }, build = function(p)
	local far = p.far
	local r, h = rng(p.seed), p.height
	local pts = {}
	for i = 0, 8 do local t = i / 8 table.insert(pts, vec3(noise.perlin(vec3(t * 2, p.seed, 0)) * 0.25 * t, t * h, noise.perlin(vec3(0, p.seed, t * 2)) * 0.25 * t)) end
	local w = h * 0.021
	local trunk = geo.tube(pts, function(t) return w * (1 - t) ^ 0.8 + 0.015 + 0.12 * w / 0.3 * math.exp(-t * 30) end, { sides = ({ [0] = 9, 6, 4, 3 })[far] }):mat("bark")
	local cards = {}
	-- Inner foliage: what fills the gaps between sprays.
	local function tiers(n, k, fill) local g = {} for i = 0, n - 1 do local t0 = 0.13 + 0.86 * i / n local t1 = math.min(t0 + 0.86 / n * 1.75, 1.02) local reach = ((1 - t0) ^ 0.75 * h * 0.27 * smoothstep(0.06, 0.24, t0) + 0.3) * fill local pos, idx = { vec3(0, t1 * h, 0) }, {} for q = 0, k * 2 - 1 do local a = q / (k * 2) * 6.283 + i * 0.7 local rr = reach * (if q % 2 == 0 then r:range(0.9, 1.15) else r:range(0.52, 0.68)) table.insert(pos, vec3(math.cos(a) * rr, t0 * h - (if q % 2 == 0 then rr * 0.22 else 0), math.sin(a) * rr)) end for q = 0, k * 2 - 1 do for _, v in { 1, (q + 1) % (k * 2) + 2, q + 2 } do table.insert(idx, v) end end table.insert(g, geo.mesh({ pos = pos, idx = idx }):color(function(v) local e = clamp(math.sqrt(v.x * v.x + v.z * v.z) / (reach + 0.1), 0, 1) return vec3(1, 1, 1) * lerp(0.35, 1.1, e) * (0.75 + 0.35 * v.y / h) end)) end return geo.merge(g):smooth(80):mat("foliage_far") end
	if far == 3 then return { trunk, tiers(5, 4, 1.0) } end
	local y, turn = h * r:range(0.14, 0.2), 0
	while y < h * 0.985 do
		local t = y / h
		local reach = (1 - t) ^ 0.75 * h * 0.27 * smoothstep(0.08, 0.3, t) + 0.35
		local n = if far == 0 then math.max(5, math.floor(9.5 - t * 4)) elseif far == 1 then 5 else 3
		local wide = if far == 0 then 0.78 elseif far == 1 then 1.05 else 1.5
		for i = 1, n do
			turn += 360 / n + r:range(-14, 14)
			local l = reach * r:range(0.82, 1.12)
			local droop = lerp(24, -28, t ^ 0.8) + r:range(-7, 7)
			local c = geo.plane(l * wide, l, { segsZ = if far == 2 then 1 else 2, segsX = if far == 0 then 2 else 1 }):uv("fit"):warp(function(q) return q + vec3(0, -(q.z / l + 0.5) ^ 2 * l * 0.12 - math.abs(q.x) * 0.42, 0) end)
			c:move(vec3(0, 0, l * 0.5)):uv("transform", { scale = { 1, -1 }, offset = { 0, 1 } }):rotate(vec3(droop, turn, 0)):move(vec3(0, y, 0))
			local shade = 0.78 + 0.3 * t
			table.insert(cards, c:color(function(q) return vec3(1, 1, 1) * clamp(0.62 + math.sqrt(q.x * q.x + q.z * q.z) / (reach + 0.1) * 0.6, 0.55, 1.15) * shade end))
		end
		y += h * lerp(0.046, 0.028, t) * (if far == 0 then 1 elseif far == 1 then 1.35 else 2.1)
	end
	for i = 0, 2 do local s = h * 0.09 table.insert(cards, geo.plane(s * 0.6, s):uv("fit"):rotate(vec3(-90, 0, 0)):uv("transform", { scale = { 1, 1 } }):move(vec3(0, h * 0.99 + s * 0.2, 0)):rotate(vec3(0, i * 60, 0))) end
	return { trunk, geo.merge(cards):mat("foliage_pine"), tiers(if far == 2 then 6 else 9, if far == 2 then 5 else 6, if far == 2 then 0.80 else 0.55) }
end }
