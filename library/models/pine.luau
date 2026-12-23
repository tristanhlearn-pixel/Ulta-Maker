-- A conifer: tapered trunk and rings of drooping needle cards.
return { params = { height = 14, seed = 1 }, masks = false, shape = "trunk", cull = 0, lods = { { 0.5, 35 }, { 0.22, 90 }, { 0.09, 200 } }, build = function(p)
	local r, h = rng(p.seed), p.height
	local pts = {}
	for i = 0, 8 do local t = i / 8 table.insert(pts, vec3(noise.perlin(vec3(t * 2, p.seed, 0)) * 0.25 * t, t * h, noise.perlin(vec3(0, p.seed, t * 2)) * 0.25 * t)) end
	local w = h * 0.021
	local trunk = geo.tube(pts, function(t) return w * (1 - t) ^ 0.8 + 0.015 + 0.12 * w / 0.3 * math.exp(-t * 30) end, { sides = 9 }):mat("bark")
	local cards = {}
	local y, turn = h * r:range(0.14, 0.2), 0
	while y < h * 0.985 do
		local t = y / h
		local reach = (1 - t) ^ 0.75 * h * 0.27 * smoothstep(0.08, 0.3, t) + 0.35
		local n = math.max(5, math.floor(9.5 - t * 4))
		for i = 1, n do
			turn += 360 / n + r:range(-14, 14)
			local l = reach * r:range(0.82, 1.12)
			local droop = lerp(24, -28, t ^ 0.8) + r:range(-7, 7)
			local c = geo.plane(l * 0.78, l, { segsZ = 2, segsX = 2 }):uv("fit"):warp(function(q) return q + vec3(0, -(q.z / l + 0.5) ^ 2 * l * 0.12 - math.abs(q.x) * 0.42, 0) end)
			c:move(vec3(0, 0, l * 0.5)):uv("transform", { scale = { 1, -1 }, offset = { 0, 1 } }):rotate(vec3(droop, turn, 0)):move(vec3(0, y, 0))
			local shade = 0.78 + 0.3 * t
			table.insert(cards, c:color(function(q) return vec3(1, 1, 1) * clamp(0.62 + math.sqrt(q.x * q.x + q.z * q.z) / (reach + 0.1) * 0.6, 0.55, 1.15) * shade end))
		end
		y += h * lerp(0.046, 0.028, t)
	end
	for i = 0, 2 do local s = h * 0.09 table.insert(cards, geo.plane(s * 0.6, s):uv("fit"):rotate(vec3(-90, 0, 0)):uv("transform", { scale = { 1, 1 } }):move(vec3(0, h * 0.99 + s * 0.2, 0)):rotate(vec3(0, i * 60, 0))) end
	return { trunk, geo.merge(cards):mat("foliage_pine") }
end }
