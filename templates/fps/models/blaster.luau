-- A compact energy blaster, muzzle toward -Z, grip at the origin.
return { masks = true, shadows = false, build = function()
	local V = vec3
	local body = poly.box(0.05, 0.075, 0.30):move(V(0, 0.035, -0.09))
	body:select(function(f) return f.normal.z < -0.9 end):extrude(0.06, { scale = 0.72 })
	body:select(function(f) return math.abs(f.normal.x) > 0.9 end):inset(0.014, { individual = true }):extrude(-0.006, { individual = true })
	local shell = body:select("all"):bevel(0.006, { segs = 2 }):geo():mat("droid_shell"):color("#d9dbd6")
	local grip = geo.box(0.034, 0.12, 0.052, { bevel = 0.012, bevelSegs = 3 }):rotate(V(-16, 0, 0)):move(V(0, -0.045, 0.025)):mat("droid_frame")
	local guard = geo.tube({ V(0, -0.005, -0.055), V(0, -0.045, -0.052), V(0, -0.052, -0.012) }, 0.005, { sides = 8 }):mat("droid_frame")
	local barrel = geo.lathe({ { 0, 0 }, { 0.019, 0 }, { 0.019, 0.05 }, { 0.014, 0.056 }, { 0.014, 0.12 }, { 0.021, 0.126 }, { 0.021, 0.15 }, { 0.012, 0.152 }, { 0.012, 0.11 }, { 0, 0.11 } }, { segs = 28, smooth = 40 }):rotate(V(-90, 0, 0)):move(V(0, 0.042, -0.28)):mat("droid_frame")
	local rail = geo.merge({ geo.box(0.022, 0.010, 0.20, { bevel = 0.002 }):move(V(0, 0.079, -0.08)), geo.box(0.030, 0.006, 0.012):array(9, V(0, 0, 0.022)):move(V(0, 0.086, -0.17)) }):mat("droid_frame")
	local sight = geo.merge({ geo.box(0.006, 0.026, 0.03, { bevel = 0.002 }):move(V(0.015, 0.102, -0.02)), geo.box(0.006, 0.026, 0.03, { bevel = 0.002 }):move(V(-0.015, 0.102, -0.02)) }):mat("droid_frame")
	local lights = geo.merge({ geo.box(0.052, 0.006, 0.12, { bevel = 0.001 }):move(V(0, 0.052, -0.09)), geo.torus(0.0165, 0.0022, { segs = 28, sides = 8 }):rotate(V(90, 0, 0)):move(V(0, 0.042, -0.425)) }):mat("#58dcff glow=5")
	return geo.merge({ shell, grip, guard, barrel, rail, sight, lights })
end }
