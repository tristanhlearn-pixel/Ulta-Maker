-- A ball of living energy: veins of light crawling over a dark core.
return { space = "object", unlit = true, fog = false, uniforms = { tint = "#5a6bff", core = "#0a0420", speed = 1 }, surface = [[
	let q = c.pos * 3.2; let t = time * 0.6 * speed;
	let w = vec3<f32>(noise3u(q + t), noise3u(q + 5.0 - t), noise3u(q + 9.0 + t * 0.7));
	let v = 1.0 - abs(noise3u(q * 1.3 + w * 2.2 - t) * 2.0 - 1.0); let k = pow(v, 9.0);
	let rim = pow(1.0 - abs(dot(c.view, c.wnormal)), 2.0);
	s.albedo = core + tint * (pow(v, 3.0) * 0.7 + rim * 1.4) + vec3<f32>(0.85, 0.9, 1.0) * k * 3.5;
]] }
