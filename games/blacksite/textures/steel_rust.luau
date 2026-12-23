-- Structural steel, fully weathered: scale, pitting and flaking layers.
return { size = 1024, relief = 0.012, code = [[
	let n = tfbm(uv, 32.0, 6); let mid = tfbm(uv + 0.3, 6.0, 6); let c1 = tcells(uv + n * 0.02, 18.0); let c2 = tcells(uv, 70.0); let fl = smoothstep(0.05, 0.12, mid + n * 0.35);
	s.height = sat(0.45 + fl * 0.22 + n * 0.18 - smoothstep(0.3, 0.1, c2.x) * step(0.6, c2.z) * 0.25 - smoothstep(0.04, 0.0, c1.y) * fl * 0.2);
	var c = mix(srgb(0.20, 0.11, 0.08), srgb(0.44, 0.24, 0.13), sat(n * 0.9 + 0.45)); c = mix(c, srgb(0.60, 0.35, 0.18), smoothstep(0.1, 0.5, n + mid * 0.5) * 0.7); c = mix(c, srgb(0.17, 0.15, 0.15), fl * 0.55);
	s.albedo = c; s.metal = fl * 0.35; s.rough = 0.9 - fl * 0.25; s.ao = 0.6 + s.height * 0.5;
]] }
