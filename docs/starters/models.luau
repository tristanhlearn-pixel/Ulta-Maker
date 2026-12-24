-- A model is a function of its params that returns geometry. Change a number and look again.
return {
	params = { width = 1, height = 0.8, depth = 1, bevel = 0.04 },
	build = function(p)
		local body = geo.box(p.width, p.height, p.depth, { bevel = p.bevel, bevelSegs = 3 }):mat("#8a5a34 rough=0.6")
		local rim = geo.box(p.width + 0.06, 0.1, p.depth + 0.06, { bevel = 0.02, bevelSegs = 2 }):mat("#3b3f45 metal=1 rough=0.35")
		return geo.merge({ body, rim:move(0, p.height * 0.5, 0), rim:move(0, -p.height * 0.5, 0) }):masks()
	end,
}
