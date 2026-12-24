-- Supply crate with a frame and recessed panels.
return { params = { w = 1.2, h = 1.1, d = 1.2 }, masks = true, build = function(p)
	local b = poly.box(p.w, p.h, p.d):select("all"):inset(0.09, { individual = true }):extrude(-0.035, { individual = true }):inset(0.12, { individual = true }):extrude(0.02, { individual = true })
	local g = b:select("all"):bevel(0.010, { segs = 2 }):geo():mat("painted_metal")
	local feet = {}
	for _, x in { -1, 1 } do for _, z in { -1, 1 } do table.insert(feet, geo.box(0.14, 0.06, 0.14, { bevel = 0.012 }):move(vec3(x * (p.w / 2 - 0.08), -p.h / 2 - 0.02, z * (p.d / 2 - 0.08)))) end end
	return geo.merge({ g, geo.merge(feet):mat("droid_frame") })
end }
