-- Cracked cliff rock.
return { size = 1024, relief = 0.09, code = [[
	let w = vec2<f32>(tfbm(uv, 4.0, 4), tfbm(uv + 0.4, 4.0, 4)) * 0.09;
	let c = tcells(uv + w, 5.0); let c2 = tcells(uv + w * 1.4 + 0.3, 13.0);
	let strata = tnoise(vec2<f32>(uv.x * 0.25, uv.y + w.x), 16.0) * 0.5 + 0.5;
	let n = tfbm(uv, 12.0, 6);
	let crack = smoothstep(0.0, 0.07, c.y) * (0.55 + 0.45 * smoothstep(0.0, 0.08, c2.y));
	s.height = sat((0.3 + c.z * 0.3 + c2.z * 0.14 + strata * 0.16 + n * 0.22) * mix(0.45, 1.0, crack));
	let a = mix(srgb(0.36, 0.34, 0.31), srgb(0.56, 0.52, 0.46), sat(strata * 0.6 + n + c.w * 0.3));
	s.albedo = mix(a * 0.45, a, crack) * (0.75 + 0.4 * s.height);
	s.albedo = mix(s.albedo, srgb(0.42, 0.42, 0.28), smoothstep(0.25, 0.5, tfbm(uv + 0.7, 9.0, 4)) * 0.35);
	s.rough = 0.88; s.ao = mix(0.45, 1.0, crack);
]] }
