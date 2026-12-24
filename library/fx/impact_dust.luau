-- A puff of dust and grit for footsteps, falls and bullets in earth.
return { layers = {
	{ burst = 9, life = { 0.4, 0.9 }, shape = { type = "disc", radius = 0.1 }, speed = { 0.6, 2 }, spread = 60, drag = 3, size = { 0.2, 0.4 }, scale = { 0.5, 2.2 }, sprite = "smoke", color = "#9c8b72", alpha = { { 0, 0.55 }, { 1, 0 } } },
	{ burst = 16, life = { 0.4, 0.8 }, speed = { 1.5, 4 }, spread = 55, gravity = 11, size = { 0.012, 0.035 }, sprite = "disc", lit = true, color = "#6e5d48", collide = true, bounce = 0.2 },
} }
