-- Bare earth with pebbles.
return { size = 1024, relief = 0.035, code = [[
	let n = tfbm(uv, 8.0, 6); let p = tcells(uv + n * 0.02, 22.0); let q = tcells(uv + 0.5, 51.0);
	let stone = smoothstep(0.38, 0.22, p.x) * step(0.62, p.z); let peb = smoothstep(0.36, 0.2, q.x) * step(0.55, q.z);
	s.height = sat(0.35 + n * 0.35 + stone * 0.35 * (1.0 - p.x) + peb * 0.16);
	let d = mix(srgb(0.31, 0.27, 0.21), srgb(0.50, 0.44, 0.35), sat(n * 0.9 + 0.5));
	s.albedo = mix(d, mix(srgb(0.40, 0.37, 0.33), srgb(0.58, 0.54, 0.48), p.w), max(stone, peb * 0.7) * 0.85); s.rough = 0.94 - stone * 0.15; s.ao = 0.55 + s.height * 0.6;
]] }
