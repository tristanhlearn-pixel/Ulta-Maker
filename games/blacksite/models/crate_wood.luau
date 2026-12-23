return { params = { w = 1.1, h = 0.8, d = 0.8, seed = 1 }, masks = true, shape = "box", build = function(p)
	local r, l = rng(p.seed), {} local function pl(w, h, d, x, y, z, up) local g = geo.box(w, h, d, { bevel = 0.004 }) if up then g:uv("box") else g:rotate(vec3(0, 0, 90)):uv("box"):rotate(vec3(0, 0, -90)) end table.insert(l, g:rotate(vec3(0, 0, r:range(-0.5, 0.5))):move(vec3(x, y, z + r:range(-0.003, 0.003)))) end
	local n = 5 local ph = p.h / n
	for _, s in { -1, 1 } do for i = 0, n - 1 do pl(p.w - 0.02, ph - 0.008, 0.020, 0, (i + 0.5) * ph, s * (p.d / 2 - 0.02)) local g = geo.box(0.020, ph - 0.008, p.d - 0.06, { bevel = 0.004 }) table.insert(l, g:move(vec3(s * (p.w / 2 - 0.02), (i + 0.5) * ph, 0))) end
		for _, x in { -1, 1 } do pl(0.085, p.h, 0.026, x * (p.w / 2 - 0.05), p.h / 2, s * (p.d / 2 + 0.002), true) end pl(p.w - 0.18, 0.085, 0.026, 0, 0.05, s * (p.d / 2 + 0.002)) pl(p.w - 0.18, 0.085, 0.026, 0, p.h - 0.05, s * (p.d / 2 + 0.002)) end
	for i = 0, 5 do table.insert(l, geo.box(p.w + 0.01, 0.022, p.d / 6 - 0.008, { bevel = 0.004 }):move(vec3(0, p.h + 0.008, -p.d / 2 + (i + 0.5) * p.d / 6))) end
	return geo.merge(l):mat("wood")
end }
