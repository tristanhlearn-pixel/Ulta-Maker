-- First-person arms in the rifle's space: right hand on the grip, left hand on the handguard, and a
-- second left hand holding a magazine for reloads (shown in turn by the weapon script).
local H = require("hands")
return {
	masks = true, lods = false, shadows = false,
	build = function(p)
		local v = p.voxel
		local r, rw = H.build({ side = "R", pos = vec3(0.0270, -0.0560, 0.0830), rot = vec3(-14, 10, -84), index = { 18, 26, 14, 2 }, middle = { 62, 78, 34 }, ring = { 64, 80, 36 }, pinky = { 66, 82, 38 }, thumb = { 6, 26, 20, yaw = 4, roll = 78 }, voxel = v })
		local l, lw = H.build({ side = "L", pos = vec3(-0.0290, -0.0800, -0.2700), rot = vec3(2, -6, 96), index = { 50, 72, 36, 2 }, middle = { 58, 76, 38 }, ring = { 60, 78, 38 }, pinky = { 62, 80, 40 }, thumb = { 4, 20, 14, yaw = 8, roll = 70 }, voxel = v })
		local m, mw = H.build({ side = "L", pos = vec3(-0.0330, -0.1560, -0.0700), rot = vec3(24, -14, 98), index = { 46, 60, 30 }, middle = { 50, 64, 34 }, ring = { 52, 66, 36 }, pinky = { 54, 68, 38 }, thumb = { 6, 22, 14, yaw = 24, roll = 60 }, voxel = v })
		return {
			right = geo.merge({ r, H.sleeve(rw, vec3(0.135, -0.225, 0.340), { seed = 3 }) }),
			left = geo.merge({ l, H.sleeve(lw, vec3(-0.150, -0.260, 0.060), { seed = 8 }) }),
			magHand = geo.merge({ m, H.sleeve(mw, vec3(-0.180, -0.340, 0.150), { seed = 8 }) }),
		}
	end,
	params = { voxel = 0.0022 },
}
