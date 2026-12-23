-- Right knee down, left foot planted. Angles are solved so the knee and the sole both meet the ground.
return { length = 3, loop = true, pose = function(t, ph)
	local b = math.sin(ph * math.pi * 2)
	return { ["hips.pos"] = vec3(0, -0.445 + b * 0.002, 0.06), hips = vec3(0, 0, 0), spine = vec3(-5 + b * 0.5, 0, 0), chest = vec3(-3, 0, 0), thighL = vec3(92, 0, -9), shinL = vec3(-92, 0, 6), footL = vec3(0, 0, 0), thighR = vec3(-11, 0, 9), shinR = vec3(-74, 0, 0), footR = vec3(48, 0, 0), armR = vec3(20, 0, 8), armL = vec3(20, 0, -8), forearmR = vec3(60, 0, 0), forearmL = vec3(60, 0, 0) }
end }
