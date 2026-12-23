-- Fallen, burnt timber: a trunk section with a splintered end and stubs. Lies along X.
return {
	params = { seed = 1, length = 5, radius = 0.17 }, masks = true, shape = "mesh", lods = { { 0.4, 16 }, { 0.12, 40 } },
	build = function(p)
		local r = rng(p.seed * 37 + 3) local L = p.length * r:range(0.7, 1.2) local pts = {}
		for i = 0, 8 do local t = i / 8 table.insert(pts, vec3((t - 0.5) * L, noise.perlin(vec3(t * 2, p.seed, 1)) * 0.16, noise.perlin(vec3(t * 2, p.seed, 5)) * 0.24)) end
		local list = { geo.tube(geo.spline(pts, 20), function(t) return p.radius * lerp(1.1, 0.62, t) end, { sides = 14 }):roughen({ amp = 0.030, scale = 0.16, octaves = 4, seed = p.seed }) }
		for _, e in { { pts[1], -1, 1.1 }, { pts[#pts], 1, 0.62 } } do for i = 1, 8 do local a = r:range(0, 6.28) local o = vec3(0, math.cos(a), math.sin(a)) * p.radius * e[3] * r:range(0.15, 0.75) table.insert(list, geo.cone(r:range(0.02, 0.05), r:range(0.12, 0.5), { segs = 5 }):rotate(vec3(0, 0, -90 * e[2] + r:range(-14, 14))):move(e[1] + o)) end end
		for i = 1, 7 do local t = r:range(0.1, 0.9) local b = vec3((t - 0.5) * L, 0, 0) local a = r:range(-1.2, 4.3) local d = vec3(r:range(-0.3, 0.6), math.sin(a), math.cos(a)) local len = r:range(0.15, 0.75) table.insert(list, geo.tube({ b, b + d * len * 0.6, b + d * len + vec3(0.05, 0.03, 0) }, function(k) return 0.028 * (1.05 - k * 0.7) end, { sides = 6 })) end
		return geo.merge(list):mat("charred")
	end,
}
