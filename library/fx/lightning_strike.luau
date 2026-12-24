-- A bolt from the sky onto the point it is played at, with flash, sparks and scorched smoke.
return { layers = {
	{ burst = 3, life = { 0.12, 0.28 }, size = 14, sprite = "none", orient = "upright", randomRotation = false, blend = "add", glow = 7, color = "#bcd8ff", alpha = { { 0, 1 }, { 0.3, 0.5 }, { 0.4, 1 }, { 1, 0 } }, init = [[ p.pos += vec3<f32>(0.0, 7.0, 0.0); ]], look = [[
		let y = q.y * 0.5 + 0.5; let w = noise2(vec2<f32>(q.y * 3.0, seed * 77.0)) * 0.11 + noise2(vec2<f32>(q.y * 12.0, seed * 31.0)) * 0.035; let k = 1.0 - y * 0.0;
		var a = 0.0045 / (abs(q.x - w * smoothstep(0.0, 0.25, 1.0 - y) * k) + 0.002);
		let b = noise2(vec2<f32>(q.y * 6.0, seed * 13.0)) * 0.22 * sat((0.55 - y) * 2.5) * step(0.12, y); a += 0.0016 / (abs(q.x - w - b) + 0.002);
		color.a *= sat(a - 0.06); emissive = vec3<f32>(1.0) * pow(sat(a), 2.0) * color.a * 5.0;
	]] },
	{ burst = 50, life = { 0.3, 0.9 }, speed = { 3, 10 }, spread = 75, gravity = 12, size = { 0.02, 0.045 }, sprite = "spark", stretch = 0.04, blend = "add", glow = 8, color = { "#ffffff", "#9cc4ff" }, collide = true },
	{ burst = 10, delay = 0.05, life = { 1, 2 }, shape = { type = "disc", radius = 0.4 }, speed = { 0.4, 1.4 }, size = { 0.6, 1.1 }, scale = { 0.5, 2 }, sprite = "smoke", color = "#55524e", alpha = { { 0, 0 }, { 0.1, 0.5 }, { 1, 0 } } },
}, light = { color = "#bcd4ff", intensity = 60, range = 40, fade = 0.25 }, shake = 0.5 }
