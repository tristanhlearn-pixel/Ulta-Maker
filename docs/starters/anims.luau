-- A looping pose for a rig made with library/lib/rigs. `ph` runs from 0 to 1 over the clip.
return { length = 1.6, pose = function(t, ph)
	local s = math.sin(ph * math.pi * 2)
	return {
		["hips.pos"] = vec3(0, s * 0.02, 0),
		spine = vec3(s * 3, 0, 0), head = vec3(-s * 4, s * 6, 0),
		armL = vec3(s * 20, 0, -8), armR = vec3(-s * 20, 0, 8),
	}
end }
