-- Trowelled slab, decades of oil, dust, tyre marks and chips. Height also decides where water pools.
return { size = 2048, relief = 0.012, functions = [[
fn crk(uv: vec2<f32>, f: f32, s: f32) -> f32 { let w = vec2<f32>(tfbm(uv + s, 5.0, 6), tfbm(uv + s + 0.5, 5.0, 6)) * 0.13; let c = tcells(uv + w + s, f); return smoothstep(0.02, 0.0, c.y); }
]], code = [[
	let big = tfbm(uv, 2.0, 6); let mid = tfbm(uv + 0.31, 8.0, 6); let fine = tfbm(uv, 100.0, 4);
	let cr = crk(uv, 3.0, 0.2) * smoothstep(-0.1, 0.25, big) + crk(uv, 8.0, 0.6) * smoothstep(0.2, 0.42, mid) * 0.8;
	let g = tcells(uv, 48.0); let g2 = tcells(uv + 0.3, 110.0);
	let wornm = smoothstep(0.10, 0.36, tfbm(uv + 0.5, 4.0, 6)); let agg = smoothstep(0.42, 0.2, g.x) * step(0.35, g.z) * wornm;
	let chip = smoothstep(0.37, 0.43, tfbm(uv + 0.13, 11.0, 5) + cr * 0.2);
	let grit = smoothstep(0.24, 0.1, g2.x) * step(0.9, g2.z);
	s.height = sat(0.6 + big * 0.22 + mid * 0.06 + fine * 0.03 + agg * 0.05 - cr * 0.4 - chip * 0.2 + grit * 0.12);
	var c = mix(srgb(0.36, 0.35, 0.33), srgb(0.56, 0.54, 0.50), sat(0.5 + big * 0.7 + mid * 0.5));
	c = mix(c, mix(srgb(0.42, 0.38, 0.33), srgb(0.62, 0.59, 0.54), g.w), agg * 0.6);
	let oil = smoothstep(0.16, 0.44, tfbm(uv + 0.83, 3.0, 6)); c *= 1.0 - oil * 0.55;
	let dust = smoothstep(-0.05, 0.35, tfbm(uv + 0.44, 5.0, 7)); c = mix(c, srgb(0.60, 0.56, 0.49), dust * 0.32);
	let scr = smoothstep(0.62, 0.8, tnoise(vec2<f32>(uv.x * 0.03125 + uv.y * 0.0, uv.y + tnoise(uv, 3.0) * 0.05), 128.0)) * smoothstep(0.1, 0.4, mid + 0.1); c *= 1.0 - scr * 0.18;
	c = mix(c, vec3<f32>(0.03), sat(cr) * 0.8); c = mix(c, srgb(0.5, 0.47, 0.42), chip * 0.5); c = mix(c, srgb(0.3, 0.28, 0.25) * (0.6 + g2.w), grit);
	s.albedo = c * (0.94 + fine * 0.18); s.rough = sat(0.78 - oil * 0.3 + dust * 0.18 + mid * 0.1); s.ao = sat(1.0 - cr * 0.6 - chip * 0.2);
]] }
