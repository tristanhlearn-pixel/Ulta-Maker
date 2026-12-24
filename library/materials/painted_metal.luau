-- Painted steel that chips at the edges and rusts in the corners. Needs :masks() on the model for its wear.
return { uniforms = { paint = "#2f6f8f", wear = 0.55, rust = 0.45 }, surface = [[
	let n = fbm3u(c.wpos * 7.0, 4); let fine = noise3u(c.wpos * 48.0);
	let bare = smoothstep(wear + 0.1, wear + 0.2, c.edge + (n - 0.5) * 0.35); let old = smoothstep(1.05 - rust, 1.35 - rust, (1.0 - c.ao) * 1.3 + n * 0.75);
	s.albedo = mix(paint * (0.82 + 0.26 * n), vec3<f32>(0.55, 0.54, 0.52), bare);
	s.albedo = mix(s.albedo, mix(vec3<f32>(0.09, 0.035, 0.015), vec3<f32>(0.34, 0.13, 0.045), fine), old);
	s.metal = bare * (1.0 - old); s.rough = mix(mix(0.36 + n * 0.14, 0.3, bare), 0.93, old);
]] }
