-- Polished marble with veins.
return { rough = 0.12, clearcoat = 0.6, clearcoatRough = 0.05, uniforms = { stone = "#e9e6e0", vein = "#5b5f66", size = 1 }, surface = [[
	let q = c.wpos / size; let w = vec3<f32>(fbm3(q * 1.6, 5), fbm3(q * 1.6 + 5.0, 5), fbm3(q * 1.6 + 9.0, 5));
	let v = pow(1.0 - abs(sin((q.x + q.y * 0.6 + q.z * 0.8 + w.x * 1.6) * 3.4)), 9.0); let u = pow(1.0 - abs(sin((q.z - q.x * 0.5 + w.y * 2.2) * 6.0)), 16.0);
	s.albedo = mix(stone * (0.92 + w.z * 0.12), vein, sat(v * 0.75 + u * 0.35 + smoothstep(0.2, 0.7, w.x) * 0.12));
]] }
