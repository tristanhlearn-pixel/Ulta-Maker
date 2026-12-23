-- Broken masonry and dust seen from above.
return { size = 2048, relief = 0.05, code = [[
	let w = vec2<f32>(tfbm(uv, 10.0, 4), tfbm(uv + 0.4, 10.0, 4)) * 0.04; let a = tcells(uv + w, 11.0); let b = tcells(uv + w + 0.3, 27.0); let c = tcells(uv + 0.7, 64.0); let n = tfbm(uv, 50.0, 4);
	let ha = smoothstep(0.02, 0.10, a.y) * step(0.35, a.z) * (0.45 + a.w * 0.55); let hb = smoothstep(0.02, 0.09, b.y) * step(0.3, b.z) * (0.25 + b.w * 0.4); let hc = smoothstep(0.02, 0.1, c.y) * (0.08 + c.w * 0.18);
	let h = max(ha, max(hb, hc)); s.height = sat(h * 0.9 + n * 0.08);
	let id = select(select(c.w, b.w, hb >= hc), a.w, ha >= max(hb, hc)); let brick = step(0.68, fract(id * 17.3));
	var k = mix(mix(srgb(0.44, 0.42, 0.39), srgb(0.64, 0.61, 0.56), fract(id * 7.7)), mix(srgb(0.42, 0.22, 0.16), srgb(0.58, 0.34, 0.25), fract(id * 3.1)), brick); k = mix(srgb(0.47, 0.44, 0.39), k, smoothstep(0.05, 0.25, h)); k = mix(k, srgb(0.62, 0.59, 0.53), smoothstep(0.0, 0.5, n + 0.2) * 0.35);
	s.albedo = k * (0.55 + 0.5 * h + n * 0.1); s.rough = 0.95; s.ao = 0.35 + h * 0.75;
]] }
