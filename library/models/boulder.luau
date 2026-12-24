-- A rounded boulder. Vary size and seed.
return { params = { size = 1.6, seed = 1 }, masks = true, build = function(p)
	local r = rng(p.seed)
	local shape = sdf.box(1, 0.75, 0.85, { round = 0.12 }):rotate(vec3(r:range(-15, 15), r:range(0, 90), r:range(-15, 15)))
	for i = 1, 7 do local n = r:dir() shape = shape:intersect(sdf.plane(n, r:range(0.3, 0.46)), 0.03) end
	shape = shape:roughen({ amp = 0.05, scale = 0.45, octaves = 5, seed = p.seed, kind = "ridged" })
	return shape:geo({ res = 46, smooth = 38 }):scale(p.size):recenter("bottom"):move(vec3(0, -0.12 * p.size, 0)):mat("rock")
end }
