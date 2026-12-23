-- Collapsed masonry: chunks settle on a dusty mound, bricks and rebar poke out.
return { params = { seed = 1, r = 1.3, h = 0.5 }, masks = true, shape = "mesh", build = function(p)
	local r = rng(p.seed * 31 + 1) local list = {}
	local mound = geo.sphere(1, { segs = 28 }):scale(vec3(p.r, p.h * 0.72, p.r * 0.85)):roughen({ amp = 0.13, scale = 0.35, octaves = 4, seed = p.seed }):mat("rubble") table.insert(list, mound)
	for i = 1, 34 do local a, d = r:range(0, 6.28), math.sqrt(r:next()) * 1.12 local s = r:range(0.07, 0.30) * (1.15 - d * 0.5) local y = p.h * 0.70 * math.sqrt(math.max(0, 1 - math.min(1, d) ^ 2)) * r:range(0.8, 1.05)
		local pts = {} for k = 1, 11 do table.insert(pts, vec3(r:range(-1, 1) * 1.2, r:range(-1, 1) * 0.55, r:range(-1, 1)) * s) end
		table.insert(list, geo.hull(pts):flat():uv("box"):rotate(vec3(r:range(-40, 40), r:range(0, 360), r:range(-40, 40))):move(vec3(math.cos(a) * d * p.r, y, math.sin(a) * d * p.r * 0.85)):mat("concrete")) end
	for i = 1, 26 do local a, d = r:range(0, 6.28), math.sqrt(r:next()) * 1.35 local y = p.h * 0.70 * math.sqrt(math.max(0, 1 - math.min(1, d) ^ 2)) + 0.03 table.insert(list, geo.box(0.21, 0.065, 0.10, { bevel = 0.006 }):rotate(vec3(r:range(-50, 50), r:range(0, 360), r:range(-50, 50))):move(vec3(math.cos(a) * d * p.r, y, math.sin(a) * d * p.r * 0.85)):mat("brick")) end
	for i = 1, 7 do local b = r:inCircle(p.r * 0.6) local e = b + vec3(r:range(-0.4, 0.4), r:range(0.4, 0.9), r:range(-0.4, 0.4)) table.insert(list, geo.tube(geo.spline({ b, b:lerp(e, 0.5) + vec3(r:range(-0.1, 0.1), 0.1, 0), e }, 10), 0.008, { sides = 6 }):mat("rust")) end
	return geo.merge(list)
end }
