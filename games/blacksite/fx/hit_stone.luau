return { layers = {
	{ burst = 18, life = { 0.4, 1.1 }, speed = { 2, 9 }, spread = 40, gravity = 13, size = { 0.5, 1.8 }, spin = { -900, 900 }, mesh = geo.ico(0.0075, 0):mat("#8d8a83 rough=0.95"), collide = true, bounce = 0.35 },
	{ burst = 12, life = { 0.6, 1.8 }, speed = { 0.8, 5 }, spread = 32, drag = 5, size = { 0.09, 0.22 }, scale = { 0.35, 2.8 }, spin = { -50, 50 }, sprite = "smoke", lit = true, color = "#a8a49b", alpha = { 0.65, 0 }, soft = 0.25 },
	{ burst = 5, life = { 0.05, 0.16 }, speed = { 5, 14 }, spread = 50, gravity = 6, size = { 0.004, 0.008 }, sprite = "spark", stretch = 0.012, blend = "add", glow = 7, color = { "#ffe0a0", "#ff7a20" } },
} }
