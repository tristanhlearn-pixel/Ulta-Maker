-- Painted shell for machines: satin coat, fine speckle, chips on the edges, dirt in the corners. Tint it with geo:color().
return { rough = 0.42, clearcoat = 0.5, clearcoatRough = 0.18, surface = [[
	let n = fbm3u(c.wpos * 0.0 + vec3<f32>(c.uv * 7.0, c.color.g * 9.0), 4); let fine = noise2u(c.uv * 420.0) * smoothstep(3.0, 0.8, c.dist);
	let chip = smoothstep(0.72, 0.82, c.edge + (n - 0.5) * 0.3); let dirt = smoothstep(0.75, 0.25, c.ao) * 0.55;
	s.albedo *= 0.93 + n * 0.1 + fine * 0.03; s.albedo = mix(s.albedo, vec3<f32>(0.34, 0.33, 0.32), chip * 0.75); s.albedo = mix(s.albedo, vec3<f32>(0.05, 0.045, 0.04), dirt);
	s.metal = chip * 0.7; s.rough = mix(0.4 + n * 0.12, 0.34, chip) + dirt * 0.3; s.clearcoat = 0.5 * (1.0 - max(chip, dirt));
]] }
