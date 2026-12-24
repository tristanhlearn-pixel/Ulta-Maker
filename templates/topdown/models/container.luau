-- Cargo container with ribbed sides.
return { params = { w = 2.4, h = 2.2, l = 5 }, masks = true, build = function(p)
	local V = vec3
	local core = geo.box(p.w - 0.1, p.h - 0.1, p.l - 0.1, { bevel = 0.02 })
	local ribs = {}
	local n = math.floor(p.l / 0.3)
	for i = 0, n do table.insert(ribs, geo.box(p.w, p.h - 0.16, 0.12, { bevel = 0.025 }):move(V(0, 0, (i / n - 0.5) * (p.l - 0.3)))) end
	local frame = {}
	for _, x in { -1, 1 } do for _, y in { -1, 1 } do table.insert(frame, geo.box(0.14, 0.14, p.l, { bevel = 0.02 }):move(V(x * (p.w - 0.1) / 2, y * (p.h - 0.1) / 2, 0))) end
		for _, z in { -1, 1 } do table.insert(frame, geo.box(0.15, p.h, 0.15, { bevel = 0.02 }):move(V(x * (p.w - 0.1) / 2, 0, z * (p.l - 0.12) / 2))) end end
	return geo.merge({ geo.merge({ core, geo.merge(ribs) }):mat("painted_metal"), geo.merge(frame):mat("droid_frame") })
end }
