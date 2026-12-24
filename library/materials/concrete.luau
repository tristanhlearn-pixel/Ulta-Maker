-- Cast concrete: soft stains, pores, darker corners.
return { rough = 0.9, uniforms = { tint = "#8f8c86", stains = 1 }, surface = [[
	let big = fbm3u(c.wpos * 0.9, 5); let mid = fbm3u(c.wpos * 6.0, 4); let fine = noise3u(c.wpos * 90.0);
	let run = smoothstep(0.45, 0.8, noise2u(vec2<f32>(c.wpos.x + c.wpos.z, c.wpos.y * 0.12) * 4.0)) * (1.0 - abs(c.wnormal.y)) * stains;
	let pore = smoothstep(0.86, 0.95, noise3u(c.wpos * 34.0));
	s.albedo = tint * (0.72 + big * 0.3 + mid * 0.16 + fine * 0.08) * (1.0 - run * 0.28) * (1.0 - pore * 0.55); s.albedo = mix(s.albedo, tint * 1.25, smoothstep(0.62, 0.9, c.edge) * 0.4);
	s.rough = 0.82 + mid * 0.16; s.ao *= 1.0 - pore * 0.4;
]] }
