-- Fireball, flash, sparks, smoke and a ground shockwave.
return {
	layers = {
		{ burst = 1, life = 0.16, size = 7, sprite = "star", blend = "add", color = "#ffd9a0", glow = 6, scale = { 0.6, 1.2 }, alpha = { 1, 0 } },
		{ burst = 34, life = { 0.45, 0.9 }, shape = { type = "sphere", radius = 0.5 }, speed = { 2, 7 }, drag = 4, gravity = vec3(0, 2, 0), size = { 1.2, 2.4 }, scale = { { 0, 0.3 }, { 0.25, 1 }, { 1, 1.3 } }, spin = { -60, 60 },
			sprite = "smoke", lit = false, blend = "add", color = { { 0, "#fff0c8" }, { 0.2, "#ffa23c" }, { 0.5, "#d8430f" }, { 1, "#3a0d05" } }, glow = 2.4, alpha = { { 0, 0.9 }, { 0.6, 0.5 }, { 1, 0 } }, soft = 0.6 },
		{ burst = 26, delay = 0.08, life = { 1.4, 2.8 }, shape = { type = "sphere", radius = 0.9 }, speed = { 1.5, 4.5 }, drag = 2.6, gravity = vec3(0, 1.1, 0), size = { 1.6, 3.2 }, scale = { { 0, 0.4 }, { 1, 1.9 } }, spin = { -30, 30 },
			sprite = "smoke", color = { "#2c2824", "#57524c" }, alpha = { { 0, 0 }, { 0.12, 0.75 }, { 1, 0 } }, turbulence = { strength = 1.6, scale = 1.6 } },
		{ burst = 90, life = { 0.5, 1.5 }, shape = { type = "sphere", radius = 0.2 }, speed = { 6, 19 }, gravity = 14, drag = 0.7, size = { 0.03, 0.07 }, sprite = "spark", stretch = 0.03, blend = "add", color = { "#fff2c0", "#ff8a2a", "#c03808" }, glow = 7, collide = true, bounce = 0.45, alpha = { { 0, 1 }, { 0.7, 1 }, { 1, 0 } } },
		{ burst = 1, life = 0.45, size = 9, orient = "ground", sprite = "ring", blend = "add", color = "#ffcf9a", glow = 1.2, scale = { 0.1, 1 }, alpha = { 0.8, 0 }, soft = 0 },
	},
	light = { color = "#ffa050", intensity = 26, range = 22, fade = 0.5 }, shake = 0.8,
}
