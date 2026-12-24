-- Breathing while standing.
return { length = 3.2, pose = function(t, ph)
	local b = math.sin(ph * math.pi * 2)
	return {
		["hips.pos"] = vec3(0, -0.012 + b * 0.003, 0), spine = vec3(-1 + b * 0.8, 0, 0), chest = vec3(1 + b * 1.4, 0, 0), neck = vec3(-1 - b * 0.8, 0, 0), head = vec3(1, math.sin(ph * math.pi * 2 + 1) * 3, 0),
		armL = vec3(2 + b, 0, -7), armR = vec3(2 + b, 0, 7), forearmL = vec3(13, 0, 2), forearmR = vec3(13, 0, -2),
		thighL = vec3(2, 0, -2.5), thighR = vec3(-1, 0, 2.5), shinL = vec3(-4, 0, 0), shinR = vec3(-3, 0, 0), footL = vec3(2, 8, 2.5), footR = vec3(4, -8, -2.5),
	}
end }
