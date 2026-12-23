return {
	layers = {
		{ burst = 3, life = { 0.018, 0.034 }, speed = { 0.5, 2.5 }, spread = 10, size = { 0.10, 0.19 }, spin = { -400, 400 }, sprite = "star", blend = "add", glow = 9, color = { "#fff0c8", "#ff9a3a" }, alpha = { 1, 0 } },
		{ burst = 9, life = { 0.015, 0.032 }, speed = { 4, 13 }, spread = 9, size = { 0.030, 0.070 }, sprite = "flame", orient = "velocity", stretch = 0.022, blend = "add", glow = 8, color = { "#ffe2a4", "#ff7a22" }, alpha = { 1, 0 } },
		{ burst = 7, life = { 0.10, 0.28 }, speed = { 6, 18 }, spread = 14, gravity = 5, size = { 0.004, 0.009 }, sprite = "spark", stretch = 0.012, blend = "add", glow = 8, color = { "#ffd890", "#ff6a14" } },
		{ burst = 5, life = { 0.35, 0.85 }, speed = { 0.8, 3.2 }, spread = 16, drag = 5, gravity = -0.35, size = { 0.06, 0.13 }, scale = { 0.5, 2.6 }, spin = { -40, 40 }, sprite = "smoke", lit = true, color = "#b9bcbd", alpha = { 0.16, 0 }, soft = 0.15 },
	},
	light = { color = "#ffb465", intensity = 5, range = 9, fade = 0.045 },
}
