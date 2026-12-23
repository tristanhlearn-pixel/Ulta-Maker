-- A steady flame with embers and thin smoke. Scale it for anything from a torch to a bonfire.
return {
	layers = {
		{ rate = 38, life = { 0.5, 0.95 }, shape = { type = "disc", radius = 0.22 }, speed = { 0.9, 1.7 }, gravity = vec3(0, 1.6, 0), size = { 0.45, 0.8 }, scale = { { 0, 0.5 }, { 0.3, 1 }, { 1, 0.25 } }, sprite = "flame", orient = "upright", randomRotation = false, blend = "add",
			color = { { 0, "#ffe9a8" }, { 0.35, "#ff9a30" }, { 1, "#b3260a" } }, glow = 2.2, alpha = { { 0, 0 }, { 0.15, 0.7 }, { 1, 0 } }, turbulence = { strength = 1.4, scale = 0.7 } },
		{ rate = 9, life = { 0.9, 2 }, shape = { type = "disc", radius = 0.2 }, speed = { 1, 2.4 }, gravity = vec3(0, 1, 0), size = { 0.015, 0.035 }, sprite = "disc", blend = "add", color = "#ff9a40", glow = 8, turbulence = { strength = 5, scale = 0.6 }, alpha = { { 0, 1 }, { 0.8, 1 }, { 1, 0 } } },
		{ rate = 7, life = { 2, 3.4 }, shape = { type = "disc", radius = 0.15 }, speed = { 0.9, 1.4 }, size = { 0.5, 0.8 }, scale = { 0.5, 2.6 }, spin = { -25, 25 }, sprite = "smoke", color = "#3a3633", alpha = { { 0, 0 }, { 0.25, 0.22 }, { 1, 0 } }, turbulence = { strength = 0.8, scale = 1.4 } },
	},
	light = { color = "#ff8c3a", intensity = 1.6, range = 12 },
}
