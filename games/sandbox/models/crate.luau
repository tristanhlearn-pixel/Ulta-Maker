return {
	params = { size = 1 }, masks = true,
	build = function(p)
		local b = poly.box(1, 1, 1):select("all"):inset(0.12, { individual = true }):extrude(-0.05, { individual = true })
		b:select("all"):bevel(0.012, { segs = 2 })
		local g = b:geo():mat("planks")
		local bolts = {}
		for _, x in { -0.44, 0.44 } do for _, y in { -0.44, 0.44 } do
			table.insert(bolts, geo.cylinder(0.02, 1.02, { segs = 12, bevel = 0.005 }):rotate(vec3(90, 0, 0)):move(vec3(x, y, 0)):mat("#8a8d90 metal=1 rough=0.4"))
		end end
		return geo.merge({ g, geo.merge(bolts) }):scale(p.size)
	end,
}
