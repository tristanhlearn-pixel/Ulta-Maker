-- Rain around a place, usually the camera; it does not fall through roofs. `world.weather("rain")` places it for you.
return { layers = {
	{ rate = 9000, life = 0.8, shape = { type = "box", size = vec3(30, 0.5, 30) }, gravity = 4, size = { 0.012, 0.022 }, sprite = "spark", stretch = 0.06, blend = "add", glow = 0.42, color = "#c4d4e2", alpha = 0.7, collide = true, bounce = 0, shelter = true, soft = 0, uniforms = { wind = vec3(1.2, 0, 0.4) }, init = [[ p.pos.y += 9.0; p.pos -= wind * 0.45; p.vel = vec3<f32>(wind.x, -18.0 - rand() * 4.0, wind.z); ]] },
	-- What bounces up where the drops land.
	{ rate = 2600, life = { 0.12, 0.24 }, shape = { type = "box", size = vec3(18, 0, 18) }, gravity = -9, size = { 0.006, 0.013 }, sprite = "soft", stretch = 0.02, blend = "add", glow = 0.45, color = "#d2dfea", alpha = { 0.8, 0 }, shelter = true, soft = 0, uniforms = { wind = vec3(0, 0, 0) }, init = [[ let h = roof_at(p.pos); if h < -1e8 || h > 1e8 { p.life = 0.0; } p.pos.y = h + 0.02; p.vel = vec3<f32>(rand() - 0.5, 0.9 + rand(), rand() - 0.5) * 1.1; ]] },
} }
