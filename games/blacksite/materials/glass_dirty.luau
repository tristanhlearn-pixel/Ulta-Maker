-- Decades of grime: mostly a pale film that glows where the sky is behind it.
return { blend = "alpha", side = "double", rough = 0.12, reflectance = 0.6, subsurface = 0.4, surface = [[
	let q = c.uv; let g = fbm2(q * 3.0, 6) * 0.5 + 0.5; let run = fbm2(vec2<f32>(q.x * 9.0, q.y * 0.7), 5); let d = sat(0.25 + g * 0.5 + run * 0.45 + smoothstep(0.75, 0.2, c.ao) * 0.5);
	s.albedo = mix(vec3<f32>(0.10, 0.13, 0.12), vec3<f32>(0.42, 0.41, 0.35), d); s.rough = mix(0.06, 0.75, d); s.alpha = mix(0.16, 0.86, d);
]] }
