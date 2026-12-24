-- A burst of sparks with a flash and a little smoke. Set `rate` instead of `burst` for a steady stream.
return {
	layers = {
		{ burst = 1, life = 0.12, size = 1.2, sprite = "soft", blend = "add", glow = 8, color = "#ffd9a0", scale = { 0.4, 1.2 }, alpha = { 1, 0 } },
		{ burst = 60, life = { 0.4, 1.1 }, speed = { 3, 9 }, spread = 60, gravity = 11, size = { 0.02, 0.05 }, sprite = "spark", stretch = 0.04, blend = "add", glow = 6, color = { "#fff3c4", "#ff7a1c" }, collide = true },
		{ burst = 8, life = { 0.8, 1.6 }, speed = { 0.4, 1.2 }, size = { 0.25, 0.5 }, scale = { 0.5, 1.8 }, sprite = "smoke", color = "#8a8580", alpha = { 0.35, 0 }, lit = true },
	},
	light = { color = "#ffb060", intensity = 5, range = 7, fade = 0.2 },
}
