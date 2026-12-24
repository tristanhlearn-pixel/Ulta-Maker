-- Woven cloth; tint it with color.
return { rough = 0.92, reflectance = 0.25, surface = [[
	let w = sin(c.uv.x * 900.0) * sin(c.uv.y * 900.0) * smoothstep(3.0, 0.5, c.dist);
	let n = noise3(c.wpos * 0.0 + vec3<f32>(c.uv * 14.0, 0.0));
	s.albedo *= 0.86 + 0.12 * n + 0.06 * w;
	s.albedo = mix(s.albedo, s.albedo * 1.7 + 0.02, smoothstep(0.62, 0.8, c.edge) * 0.35);
]] }
