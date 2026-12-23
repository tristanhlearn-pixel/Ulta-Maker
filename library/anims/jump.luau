-- Airborne pose, looped while off the ground.
return { length = 0.9, pose = function(t, ph)
	local b = math.sin(ph * math.pi * 2) * 3
	return { hips = vec3(-6, 0, 0), spine = vec3(-6, 0, 0), chest = vec3(4, 0, 0), head = vec3(4, 0, 0), thighR = vec3(48 + b, 0, 3), shinR = vec3(-72, 0, 0), footR = vec3(-18, 0, 0), thighL = vec3(-6 - b, 0, -3), shinL = vec3(-34, 0, 0), footL = vec3(-28, 0, 0),
		armR = vec3(-22, 0, 42 + b), armL = vec3(28, 0, -46 - b), forearmR = vec3(38, 0, 0), forearmL = vec3(46, 0, 0) }
end }
