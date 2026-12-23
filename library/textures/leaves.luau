-- A cluster of broad leaves on a transparent card.
return { size = 1024, clamp = true, relief = 0.01, functions = [[
fn leaf(q: vec2<f32>) -> vec2<f32> { let y = q.y; let w = 0.34 * sqrt(max(y * (1.0 - y), 0.0)) * (1.25 - y * 0.6) * 1.6; let d = w - abs(q.x); let vein = smoothstep(0.012, 0.0, abs(q.x)) + 0.6 * smoothstep(0.10, 0.0, abs(fract(y * 8.0 - abs(q.x) * 5.0) - 0.5) - 0.38); return vec2<f32>(d, sat(vein)); }
]], code = [[
	var best = -1.0; s.alpha = 0.0; s.height = 0.0;
	for (var i = 0; i < 46; i++) {
		let r = hash33(vec3<f32>(f32(i) + 0.5, 3.0, 9.0)); let ang = r.x * TAU; let rad = sqrt(r.y) * 0.36;
		let c = vec2<f32>(0.5) + vec2<f32>(cos(ang), sin(ang)) * rad; let sz = 0.15 + r.z * 0.07;
		let q = rot2(-ang + 1.57 + (r.z - 0.5) * 1.8) * (uv - c) / sz + vec2<f32>(0.0, 0.5);
		if q.y > 0.0 && q.y < 1.0 { let l = leaf(q); let z = r.y * 0.6 + f32(i) / 46.0; if l.x > 0.0 && z > best { best = z; s.alpha = 1.0; let k = hash11(f32(i) * 3.7); s.height = 0.25 + z * 0.35 - l.y * 0.1; s.albedo = mix(mix(srgb(0.24, 0.31, 0.14), srgb(0.44, 0.49, 0.22), k * 0.8), srgb(0.56, 0.59, 0.34), l.y * 0.45) * (0.55 + 0.45 * smoothstep(0.0, 0.7, z)); s.rough = 0.62; } }
	}
]] }
