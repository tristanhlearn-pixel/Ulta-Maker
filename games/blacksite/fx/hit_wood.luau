return { layers = {
	{ burst = 16, life = { 0.4, 1.0 }, speed = { 2, 7 }, spread = 34, gravity = 11, size = { 0.7, 1.7 }, spin = { -900, 900 }, mesh = geo.box(0.006, 0.0035, 0.034):mat("#5a4836 rough=0.9"), collide = true, bounce = 0.25 },
	{ burst = 7, life = { 0.5, 1.3 }, speed = { 0.8, 3.4 }, spread = 30, drag = 4, size = { 0.07, 0.17 }, scale = { 0.35, 2.4 }, spin = { -50, 50 }, sprite = "smoke", lit = true, color = "#4a4643", alpha = { 0.6, 0 }, soft = 0.2 },
} }
