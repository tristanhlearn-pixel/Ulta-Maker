-- Grass blades on a transparent card.
return { size = 512, clamp = true, relief = 0.01, code = [[
	s.alpha = 0.0; let y = 1.0 - uv.y;
	for (var i = 0; i < 26; i++) {
		let r = hash33(vec3<f32>(f32(i) + 0.5, 11.0, 2.0)); let x0 = 0.08 + r.x * 0.84; let h = 0.45 + r.y * 0.52; let t = y / h;
		if t < 1.0 { let x = x0 + (r.z - 0.5) * 0.42 * t * t; let w = 0.0155 * (1.0 - pow(t, 1.8)); let d = abs(uv.x - x);
			if d < w { s.alpha = 1.0; let k = hash11(f32(i) + 40.0); s.height = 1.0 - d / w; s.albedo = mix(srgb(0.25, 0.28, 0.14), mix(srgb(0.46, 0.50, 0.25), srgb(0.66, 0.62, 0.38), k * k), smoothstep(0.0, 0.9, t)) * (0.85 + 0.25 * s.height); } }
	}
	s.rough = 0.75;
]] }
