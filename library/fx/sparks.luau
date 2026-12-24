-- Grinder or impact sparks that bounce. `dir` sets where they fly.
return { layers = {
	{ burst = 46, life = { 0.3, 0.9 }, speed = { 3, 9 }, spread = 38, gravity = 13, size = { 0.016, 0.034 }, sprite = "spark", stretch = 0.045, blend = "add", glow = 8, color = { "#fff6d0", "#ffb347", "#d1420a" }, collide = true, bounce = 0.5, alpha = { { 0, 1 }, { 0.7, 1 }, { 1, 0 } } },
	{ burst = 1, life = 0.09, size = 0.7, sprite = "star", blend = "add", glow = 6, color = "#ffe0a8", alpha = { 1, 0 } },
}, light = { color = "#ffb060", intensity = 4, range = 6, fade = 0.12 } }
