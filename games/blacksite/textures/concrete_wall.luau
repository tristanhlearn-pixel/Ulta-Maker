-- Board-formed structural concrete: panel seams, tie holes, bleeding rust, water streaks, cracks and spalls.
return { size = 2048, relief = 0.012, functions = [[
fn crack(uv: vec2<f32>, f: f32, s: f32) -> f32 { let w = vec2<f32>(tfbm(uv + s, 6.0, 5), tfbm(uv + s + 0.5, 6.0, 5)) * 0.10; let c = tcells(uv + w + s, f); return smoothstep(0.022, 0.0, c.y) * smoothstep(0.05, 0.35, tfbm(uv + s * 3.0, 3.0, 3) + 0.12); }
]], code = [[
	let big = tfbm(uv, 2.0, 6); let mid = tfbm(uv + 0.31, 9.0, 6); let fine = tfbm(uv, 90.0, 4);
	// Air bubbles trapped against the form.
	let b1 = tcells(uv, 70.0); let b2 = tcells(uv + 0.4, 160.0);
	let pores = smoothstep(0.20, 0.10, b1.x) * step(0.80, b1.z) + smoothstep(0.22, 0.12, b2.x) * step(0.72, b2.z) * 0.6;
	let boards = fract(uv.y * 8.0); let bid = floor(uv.y * 8.0);
	let seam = smoothstep(0.018, 0.0, min(boards, 1.0 - boards)); let lip = (hash11(bid + 3.0) - 0.5) * 0.10;
	let grain = tnoise(vec2<f32>(uv.x * 0.0625 + hash11(bid) , uv.y), 128.0) * 0.05;
	let panel = min(fract(uv.x * 2.0), 1.0 - fract(uv.x * 2.0)); let joint = smoothstep(0.006, 0.002, panel);
	let tq = vec2<f32>(fract(uv.x * 2.0) - 0.5, fract(uv.y * 2.0) - 0.5); let td = min(length((tq - vec2<f32>(0.3, 0.0)) * 1.0), length((tq + vec2<f32>(0.3, 0.0)) * 1.0));
	let tie = smoothstep(0.024, 0.019, td);
	let cr = max(crack(uv, 3.0, 0.1), crack(uv, 5.0, 0.67) * 0.7);
	let sp = smoothstep(0.34, 0.42, tfbm(uv + 0.77, 5.0, 5) + cr * 0.12); let rub = tcells(uv, 60.0);
	s.height = sat(0.62 + mid * 0.10 + fine * 0.05 + lip + grain - pores * 0.28 - seam * 0.14 - joint * 0.4 - tie * 0.5 - cr * 0.55 - sp * (0.28 - rub.x * 0.16));
	var c = mix(srgb(0.43, 0.42, 0.40), srgb(0.62, 0.61, 0.58), sat(0.5 + big * 0.8 + mid * 0.45 + (hash11(bid + 9.0) - 0.5) * 0.25));
	c = mix(c, srgb(0.66, 0.64, 0.60), smoothstep(0.15, 0.5, tfbm(uv + 0.2, 4.0, 6)) * 0.45);
	// Long vertical streaks under seams and holes.
	let st = tfbm(vec2<f32>(uv.x, uv.y * 0.0625 + 0.2), 64.0, 4) * 0.5 + tfbm(vec2<f32>(uv.x, uv.y * 0.125), 24.0, 4);
	c *= 1.0 - smoothstep(0.02, 0.5, st + big * 0.4) * 0.42;
	let below = fract(uv.y * 2.0 - 0.5); let rust = smoothstep(0.035, 0.0, min(abs(tq.x - 0.3), abs(tq.x + 0.3)) + tnoise(uv, 40.0) * 0.012 - 0.004) * exp(-below * 5.0) * step(0.25, hash21(floor(uv * 2.0 + vec2<f32>(0.0, 0.5)) + 0.5));
	c = mix(c, srgb(0.40, 0.24, 0.13), rust * 0.65);
	c = mix(c, srgb(0.50, 0.46, 0.40) * (0.75 + rub.w * 0.4), sp * 0.8);
	c = mix(c, vec3<f32>(0.035), max(cr * 0.85, max(pores * 0.45, max(joint * 0.6, tie * 0.75))));
	c *= 0.93 + fine * 0.2;
	s.albedo = c; s.rough = sat(0.86 + mid * 0.12 - rust * 0.05 + sp * 0.1); s.ao = sat(1.0 - pores * 0.35 - cr * 0.6 - tie * 0.6 - joint * 0.5 - seam * 0.15);
]] }
