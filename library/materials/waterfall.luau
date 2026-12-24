-- Falling water for a curved sheet: streaks, foam at the bottom (low v), see-through at the top.
return { blend = "alpha", side = "double", rough = 0.25, uniforms = { water = "#5f9fb0", speed = 1.6, foam = 0.5 }, surface = [[
	let q = vec2<f32>(c.uv.x * 9.0, c.uv.y * 1.6 + time * speed); let a = noise2u(q * vec2<f32>(1.0, 0.7)); let b = noise2u(q * vec2<f32>(3.3, 1.2) + 5.0); let k = a * 0.6 + b * 0.4;
	let white = smoothstep(0.62 - foam * 0.4, 0.86, k + (1.0 - c.uv.y) * 0.25); s.albedo = mix(water, vec3<f32>(0.93, 0.97, 1.0), white);
	s.alpha = sat(0.28 + white * 0.8 + k * 0.25) * smoothstep(0.0, 0.05, c.uv.x) * smoothstep(1.0, 0.95, c.uv.x); s.rough = mix(0.08, 0.7, white);
]] }
