-- Skin.
return { rough = 0.52, subsurface = 0.12, reflectance = 0.42, surface = [[
	let n = noise3(vec3<f32>(c.uv * 34.0, 1.0));
	s.albedo *= 0.96 + 0.05 * n;
	s.albedo = mix(s.albedo, s.albedo * vec3<f32>(1.06, 0.78, 0.72), smoothstep(0.85, 0.4, c.ao) * 0.7);
	s.rough = 0.5 + n * 0.08;
]] }
