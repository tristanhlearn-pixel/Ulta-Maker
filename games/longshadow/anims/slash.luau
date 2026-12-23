-- Right-to-left cut: wind up over the shoulder, whip through, follow past the hip.
return { length = 0.62, tracks = {
	["spine.rot"] = { { 0, vec3(0, -6, 0) }, { 0.16, vec3(4, -34, 0), "out" }, { 0.27, vec3(-14, 30, 0), "in" }, { 0.42, vec3(-12, 40, 0), "out" }, { 0.62, vec3(0, 0, 0), "smooth" } },
	["chest.rot"] = { { 0, vec3(0, -4, 0) }, { 0.16, vec3(6, -30, 0), "out" }, { 0.27, vec3(-10, 24, 0), "in" }, { 0.42, vec3(-8, 32, 0), "out" }, { 0.62, vec3(0, 0, 0), "smooth" } },
	["armR.rot"] = { { 0, vec3(20, 0, 20) }, { 0.16, vec3(150, 0, 58), "out" }, { 0.27, vec3(74, 0, -22), "in" }, { 0.42, vec3(38, 0, -48), "out" }, { 0.62, vec3(14, 0, 10), "smooth" } },
	["forearmR.rot"] = { { 0, vec3(50, 0, 0) }, { 0.16, vec3(92, 0, 0), "out" }, { 0.27, vec3(14, 0, 0), "in" }, { 0.42, vec3(24, 0, 0), "out" }, { 0.62, vec3(40, 0, 0), "smooth" } },
	["armL.rot"] = { { 0, vec3(10, 0, -12) }, { 0.16, vec3(44, 0, -30) }, { 0.27, vec3(-34, 0, -40) }, { 0.62, vec3(8, 0, -10), "smooth" } }, ["forearmL.rot"] = { { 0, vec3(40, 0, 0) }, { 0.27, vec3(60, 0, 0) }, { 0.62, vec3(30, 0, 0) } },
}, events = { { 0.22, "cut" } } }
