-- Projected figure: scan lines, flicker, a rolling glitch and a glowing outline. Works on any model.
return { blend = "add", side = "double", unlit = true, fog = false, uniforms = { tint = "#48e0ff", strength = 1, lines = 90, glitch = 1 },
	vertex = [[ let band = step(0.96, hash21(vec2<f32>(floor(p.y * 9.0), floor(time * 14.0)))); p += vec3<f32>(band * 0.12 * glitch * sin(time * 90.0), 0.0, 0.0); ]],
	surface = [[
		let rim = pow(1.0 - abs(dot(c.view, s.normal)), 2.0);
		let line = 0.55 + 0.45 * sin(c.wpos.y * lines * TAU * 0.5 - time * 5.0);
		let sweep = pow(fract(c.wpos.y * 0.35 - time * 0.22), 18.0);
		let flicker = 0.88 + 0.12 * step(0.25, hash11(floor(time * 24.0)));
		s.albedo = tint * strength * ((rim * 1.5 + 0.16) * line + sweep * 0.7) * flicker; s.alpha = 1.0;
	]] }
