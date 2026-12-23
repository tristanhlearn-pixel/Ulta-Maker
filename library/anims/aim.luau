-- Two-handed rifle hold for the upper body. Play on its own layer: e:play("aim", {layer="arms", mask="chest"}).
return { length = 2.4, pose = function(t, ph)
	local b = math.sin(ph * math.pi * 2) * 0.6
	return { chest = vec3(-4 + b, -28, 0), neck = vec3(2, 14, 0), head = vec3(2, 14, 6), shoulderR = vec3(0, -8, 0), armR = vec3(48 + b, 12, 26), forearmR = vec3(98, 0, -34), handR = vec3(-8, 0, 10), armL = vec3(76 + b, -30, 18), forearmL = vec3(36, 0, 24), handL = vec3(-10, 0, 0) }
end }
