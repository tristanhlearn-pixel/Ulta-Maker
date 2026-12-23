-- A flat spray of needles: twig along the middle, needles angled forward.
return { size = { 512, 1024 }, clamp = true, relief = 0.01, code = [[
	let x = uv.x * 2.0 - 1.0; let y = uv.y; var a = 0.0; var shade = 0.0;
	for (var i = 0; i < 11; i++) {
		let t = (f32(i) + 0.5) / 11.0; let len = (1.0 - t * t * 0.75) * 0.78 * smoothstep(0.0, 0.12, t + 0.05);
		for (var side = 0; side < 2; side++) {
			let sg = f32(side) * 2.0 - 1.0; let o = vec2<f32>(0.0, 1.0 - t * 0.96 - 0.02); let d = normalize(vec2<f32>(sg * 0.8, -0.32 - hash11(f32(i * 2 + side)) * 0.14));
			let q = vec2<f32>(x, y * 2.0) - vec2<f32>(o.x, o.y * 2.0); let u = dot(q, d); let v = dot(q, vec2<f32>(-d.y, d.x));
			if u > 0.0 && u < len {
				let comb = abs(fract(u * 34.0 + abs(v) * 14.0) - 0.5); let w = 0.105 * (1.0 - pow(u / len, 3.0)) * smoothstep(0.0, 0.1, u);
				if abs(v) < w && comb < 0.34 - abs(v) / w * 0.14 { a = 1.0; shade = max(shade, 0.5 + 0.5 * (1.0 - abs(v) / w)); }
				if abs(v) < 0.008 { a = 1.0; shade = 0.2; }
			}
		}
	}
	if abs(x) < 0.014 && y > 0.03 { a = 1.0; shade = 0.1; }
	s.alpha = a; s.height = shade; s.albedo = mix(srgb(0.17, 0.13, 0.08), mix(srgb(0.20, 0.27, 0.16), srgb(0.38, 0.45, 0.27), shade), smoothstep(0.15, 0.35, shade)); s.rough = 0.8;
]] }
