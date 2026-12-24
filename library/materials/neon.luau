-- Glowing tube for signs and strips. `flicker` 1 makes it fail now and then.
return { unlit = true, uniforms = { tint = "#ff2f7a", strength = 1, flicker = 0 }, surface = [[
	let f = abs(dot(c.view, c.wnormal)); let id = hash21(floor(c.wpos.xz * 0.7)); let bad = step(0.55, noise2u(vec2<f32>(time * 9.0, id * 50.0))) * step(0.6, noise2u(vec2<f32>(time * 0.7, id * 90.0)));
	s.albedo = (tint * 2.2 + vec3<f32>(1.0) * pow(f, 3.0) * 1.8) * strength * mix(1.0, 1.0 - bad * 0.85, flicker);
]] }
