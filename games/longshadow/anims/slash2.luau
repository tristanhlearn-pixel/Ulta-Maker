-- Backhand return cut, left to right: coil at the hip, whip through, follow past the hip.
return { length = 0.62, tracks = {
	["spine.rot"] = { { 0, vec3(0, -6, 0) }, { 0.16, vec3(-6, 38, 0), "out" }, { 0.27, vec3(-8, -26, 0), "in" }, { 0.42, vec3(-4, -36, 0), "out" }, { 0.62, vec3(0, 0, 0), "smooth" } },
	["chest.rot"] = { { 0, vec3(0, -4, 0) }, { 0.16, vec3(-6, 32, 0), "out" }, { 0.27, vec3(-6, -22, 0), "in" }, { 0.42, vec3(-2, -28, 0), "out" }, { 0.62, vec3(0, 0, 0), "smooth" } },
	["armR.rot"] = { { 0, vec3(20, 0, 20) }, { 0.16, vec3(58, 0, -62), "out" }, { 0.27, vec3(84, 0, 34), "in" }, { 0.42, vec3(60, 0, 74), "out" }, { 0.62, vec3(14, 0, 10), "smooth" } },
	["forearmR.rot"] = { { 0, vec3(50, 0, 0) }, { 0.16, vec3(92, 0, 0), "out" }, { 0.27, vec3(14, 0, 0), "in" }, { 0.42, vec3(24, 0, 0), "out" }, { 0.62, vec3(40, 0, 0), "smooth" } },
	["armL.rot"] = { { 0, vec3(10, 0, -12) }, { 0.16, vec3(44, 0, -30) }, { 0.27, vec3(-34, 0, -40) }, { 0.62, vec3(8, 0, -10), "smooth" } }, ["forearmL.rot"] = { { 0, vec3(40, 0, 0) }, { 0.27, vec3(60, 0, 0) }, { 0.62, vec3(30, 0, 0) } },
}, events = { { 0.22, "cut" } } }
