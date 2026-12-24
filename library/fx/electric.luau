-- Crackling electricity around a point: jumping arcs and tiny sparks. Runs until stopped.
return { layers = {
	{ rate = 34, life = { 0.05, 0.13 }, shape = { type = "sphere", radius = 0.12 }, size = { 0.5, 1.1 }, sprite = "none", blend = "add", glow = 5, color = "#8fc4ff", look = [[
		var a = 0.0; for (var i = 0; i < 3; i++) { let f = f32(i); let w = (noise2(vec2<f32>(q.y * 3.0 + seed * 60.0 + f * 9.0, floor(time * 30.0) + f)) * 0.55 + noise2(vec2<f32>(q.y * 11.0 + seed * 40.0, floor(time * 30.0) - f)) * 0.16) * (1.0 - q.y * q.y); a += 0.014 / (abs(q.x - w) + 0.012) * (1.0 - f * 0.28); }
		color.a *= sat(a - 0.12) * smoothstep(1.0, 0.55, abs(q.y)); emissive = vec3<f32>(1.0) * pow(sat(a * 0.7), 3.0) * color.a * 3.0;
	]] },
	{ rate = 24, life = { 0.2, 0.5 }, speed = { 0.8, 2.6 }, spread = 180, size = { 0.01, 0.02 }, sprite = "spark", stretch = 0.03, blend = "add", glow = 8, color = "#bfe0ff", gravity = 6 },
}, light = { color = "#7fb4ff", intensity = 1.6, range = 6 } }
