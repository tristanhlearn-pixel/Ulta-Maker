-- Tree bark.
return { size = 1024, relief = 0.045, code = [[
	let w = tfbm(uv, 4.0, 4) * 0.05; let c = cells2p((uv + vec2<f32>(w, w * 0.3)) * vec2<f32>(22.0, 7.0), vec2<f32>(22.0, 7.0), 1.0); let n = tfbm(vec2<f32>(uv.x, uv.y * 0.25), 24.0, 5);
	let k = smoothstep(0.0, 0.16, c.y); s.height = sat(k * (0.6 + 0.3 * c.z) + n * 0.25);
	s.albedo = mix(srgb(0.24, 0.18, 0.14), mix(srgb(0.38, 0.29, 0.21), srgb(0.50, 0.42, 0.33), c.w), sat(k * 0.8 + n * 0.4)); s.rough = 0.93; s.ao = mix(0.35, 1.0, k);
]] }
