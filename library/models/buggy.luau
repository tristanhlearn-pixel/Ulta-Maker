-- Two-seat off-road buggy without wheels, for world.vehicle. params: paint.
return { params = { paint = "#d8641f" }, masks = true, build = function(p)
	local body, frame, dark = p.paint .. " rough=0.35 clearcoat=0.8", "#2a2d31 metal=1 rough=0.45", "#1c1d20 rough=0.8"
	local tub = poly.box(1.05, 0.34, 2.3):select("top"):inset(0.09):extrude(-0.2):geo():mat(dark)
	local nose = poly.box(0.86, 0.3, 0.9):select(vec3(0, 0, -1)):scale(vec3(0.72, 0.45, 1)):move(vec3(0, -0.05, 0)):select("all"):bevel(0.035, { segs = 3 }):geo():mat(body):move(vec3(0, 0.62, -1.42))
	local tail = poly.box(0.9, 0.42, 0.62):select(vec3(0, 0, 1)):scale(vec3(0.85, 0.7, 1)):select("all"):bevel(0.035, { segs = 3 }):geo():mat(body):move(vec3(0, 0.72, 1.28))
	local out = { tub:move(vec3(0, 0.5, -0.05)), nose, tail }
	local function tube(...) table.insert(out, geo.tube({ ... }, 0.028, { sides = 10 }):mat(frame)) end
	for s = -1, 1, 2 do
		tube(vec3(s * 0.5, 0.66, -0.95), vec3(s * 0.52, 1.02, -0.62), vec3(s * 0.46, 1.62, -0.1), vec3(s * 0.46, 1.62, 0.62), vec3(s * 0.5, 0.95, 1.2))
		tube(vec3(s * 0.52, 0.5, -0.9), vec3(s * 0.66, 0.52, 0), vec3(s * 0.52, 0.5, 0.95))
		tube(vec3(s * 0.5, 0.86, 0.75), vec3(s * 0.46, 1.62, 0.5))
		-- Wraps around the upper part of a wheel; `y` 0 is the axle.
		local fender = geo.box(0.34, 0.035, 0.96, { bevel = 0.014 }):subdivideTo(0.08):mat(body)
		fender:warp(function(q) local r, a = 0.5 + q.y, q.z / 0.5 return vec3(q.x, r * math.cos(a), r * math.sin(a)) end)
		table.insert(out, fender:clone():move(vec3(s * 0.86, 0.42, -1.25)))
		table.insert(out, fender:clone():move(vec3(s * 0.88, 0.42, 1.12)))
		local seat = geo.merge({ geo.box(0.4, 0.12, 0.46, { bevel = 0.04 }):move(vec3(0, 0.58, 0.08)), geo.box(0.4, 0.62, 0.12, { bevel = 0.04 }):rotate(vec3(12, 0, 0)):move(vec3(0, 0.9, 0.36)) })
		table.insert(out, seat:clone():move(vec3(s * 0.24, 0, 0)):mat("#26282c rough=0.7"))
		table.insert(out, geo.cylinder(0.085, 0.07, { bevel = 0.012 }):rotate(vec3(90, 0, 0)):move(vec3(s * 0.26, 0.68, -1.88)):mat("#fff4dc glow=2.5"))
		table.insert(out, geo.box(0.16, 0.07, 0.03, { bevel = 0.008 }):move(vec3(s * 0.28, 0.76, 1.6)):mat("#ff2a18 glow=1.2"))
	end
	for _, z in { -0.1, 0.55 } do tube(vec3(-0.46, 1.62, z), vec3(0.46, 1.62, z)) end
	tube(vec3(-0.5, 1.02, -0.62), vec3(0.5, 1.02, -0.62))
	table.insert(out, geo.torus(0.15, 0.016, { segs = 28 }):rotate(vec3(62, 0, 0)):move(vec3(-0.24, 0.98, -0.42)):mat(dark))
	table.insert(out, geo.box(1.0, 0.06, 0.08, { bevel = 0.012 }):move(vec3(0, 0.44, -1.98)):mat(frame))
	return geo.merge(out)
end }
