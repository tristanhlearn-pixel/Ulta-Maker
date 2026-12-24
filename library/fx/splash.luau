-- Something falls into water: crown, drops and a spreading ring.
return { layers = {
	{ burst = 60, life = { 0.4, 0.95 }, shape = { type = "ring", radius = 0.2 }, speed = { 2, 5 }, spread = 16, gravity = 11, size = { 0.03, 0.09 }, sprite = "soft", stretch = 0.03, blend = "add", glow = 0.5, color = "#cfe9f2", alpha = { { 0, 0.9 }, { 1, 0 } }, init = [[ let o = normalize(vec3<f32>(p.pos.x - E.world[3].x, 0.001, p.pos.z - E.world[3].z)); p.vel = o * (0.8 + rand()) + vec3<f32>(0.0, 2.4 + rand() * 2.6, 0.0); ]] },
	{ burst = 8, life = { 0.3, 0.6 }, shape = { type = "disc", radius = 0.2 }, speed = { 0.8, 2 }, size = { 0.4, 0.7 }, scale = { 0.5, 1.6 }, sprite = "smoke", color = "#e4f2f6", alpha = { 0.4, 0 } },
	{ burst = 2, life = { 0.8, 1.3 }, size = { 2, 3 }, orient = "ground", sprite = "ring", blend = "add", glow = 0.35, color = "#cfe9f2", scale = { 0.1, 1 }, alpha = { 0.7, 0 }, soft = 0 },
} }
