return {
	masks = true,
	build = function()
		local rim = sdf.torus(0.5, 0.06)
		local spokes = sdf.capsule(vec3(0, 0.05, 0), vec3(0, 0, 0.5), 0.05, 0.035):radial(5)
		local hub = sdf.cylinder(0.12, 0.2, 0.03):union(sdf.prism(6, 0.06, 0.3), 0.01)
		local wheel = sdf.union({ rim, spokes, hub }, 0.06):geo({ voxel = 0.012 })
		local pipe = geo.tube(geo.spline({ vec3(0, -0.2, 0), vec3(0, -0.9, 0), vec3(0, -1.2, 0.3), vec3(0, -1.2, 1) }, 40), 0.09, { sides = 24 })
		local flange = geo.cylinder(0.2, 0.06, { segs = 32, bevel = 0.012 }):move(vec3(0, -0.3, 0))
		return { wheel = wheel:mat("painted"), pipe = geo.merge({ pipe, flange }):mat("painted") }
	end,
}
