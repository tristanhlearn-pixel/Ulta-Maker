-- A leafy bush. Vary size and seed.
return { params = { size = 1.1, seed = 1 }, lods = { { 0.4, 40 } }, build = function(p)
	local r, g = rng(p.seed), {}
	for i = 1, 26 do local d = r:dir() d = vec3(d.x, math.abs(d.y) * 0.8, d.z) local s = r:range(0.55, 0.85) table.insert(g, geo.plane(s, s):uv("fit"):rotate(vec3(r:range(-70, 70), r:range(0, 360), r:range(-40, 40))):move(d * r:range(0.2, 0.55) + vec3(0, 0.25, 0))) end
	return geo.merge(g):color(function(q) return vec3(1, 1, 1) * clamp(0.45 + q.y * 0.7, 0.4, 1) end):scale(p.size):mat("foliage_leaves")
end }
