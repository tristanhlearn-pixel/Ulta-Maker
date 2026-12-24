-- Off-road wheel. params: radius, width, rim colour. Its axle lies along X, the outside faces +X.
return { params = { radius = 0.38, width = 0.26, rim = "#c9ccd1" }, masks = true, build = function(p)
	local r, w = p.radius, p.width
	local tyre = geo.lathe({ { r * 0.6, -w * 0.5 }, { r * 0.86, -w * 0.5 }, { r * 0.97, -w * 0.4 }, { r, -w * 0.24 }, { r, w * 0.24 }, { r * 0.97, w * 0.4 }, { r * 0.86, w * 0.5 }, { r * 0.6, w * 0.5 } }, { segs = 40 }):mat("#17181a rough=0.92")
	local lug = geo.box(r * 0.16, w * 0.5, r * 0.07, { bevel = 0.006 }):mat("#141517 rough=0.95")
	local parts = { tyre }
	for i = 0, 23 do
		local a = i * 15
		table.insert(parts, lug:clone():move(vec3(r * 0.97, (if i % 2 == 0 then 1 else -1) * w * 0.22, 0)):rotate(vec3(0, a, 0)))
	end
	table.insert(parts, geo.lathe({ { r * 0.6, w * 0.46 }, { r * 0.53, w * 0.44 }, { r * 0.5, w * 0.1 }, { r * 0.5, -w * 0.44 }, { r * 0.6, -w * 0.46 } }, { segs = 40 }):mat(p.rim .. " metal=1 rough=0.35"))
	for i = 0, 5 do table.insert(parts, geo.box(r * 0.5, w * 0.12, r * 0.13, { bevel = 0.008 }):move(vec3(r * 0.29, w * 0.24, 0)):rotate(vec3(0, i * 60, 0)):mat(p.rim .. " metal=1 rough=0.35")) end
	table.insert(parts, geo.cylinder(r * 0.16, w * 0.26, { bevel = 0.01 }):move(vec3(0, w * 0.24, 0)):mat("#3a3d42 metal=1 rough=0.4"))
	return geo.merge(parts):rotate(vec3(0, 0, -90))
end }
