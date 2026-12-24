-- Laser or energy beam for a long thin cylinder. Bright core, noisy edge, moving pulses.
return { unlit = true, blend = "add", side = "double", fog = false, uniforms = { tint = "#ff3b30", strength = 1, speed = 6 }, surface = [[
	let f = abs(dot(c.view, c.wnormal)); let n = noise3u(c.wpos * vec3<f32>(14.0) + vec3<f32>(time * speed)); let pulse = 0.75 + 0.25 * sin(length(c.wpos) * 6.0 - time * speed * 4.0);
	s.albedo = (tint * pow(f, 1.6) * (0.8 + n * 0.7) * 2.4 + vec3<f32>(1.0) * pow(f, 7.0) * 3.0) * strength * pulse; s.alpha = 1.0;
]] }
