-- Forest floor after a fire: charcoal crumbs, clods, grey ash drifts, scorched needles and twigs.
return { size = 2048, relief = 0.045, functions = [[
fn stick(uv: vec2<f32>, f: f32, seed: f32) -> vec2<f32> { // height, id
	var best = vec2<f32>(0.0); let g = uv * f; let c = floor(g);
	for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) { let o = c + vec2<f32>(f32(x), f32(y)); let q = o - floor(o / f) * f; let h = hash22(q + seed); let k = hash21(q + seed + 7.7); if (k < 0.45) { continue; }
		let a = k * 40.0; let d = vec2<f32>(cos(a), sin(a)); let p = g - o - h; let t = clamp(dot(p, d), -0.55, 0.55); let r = length(p - d * t + vec2<f32>(-d.y, d.x) * sin(t * 6.0 + k * 9.0) * 0.03); let v = 1.0 - r / (0.035 + h.x * 0.035); if (v > best.x) { best = vec2<f32>(v, k); } } }
	return vec2<f32>(sqrt(max(best.x, 0.0)), best.y); }
]], code = [[
	let big = tfbm(uv, 2.0, 6); let mid = tfbm(uv + 0.31, 7.0, 6); let n = tfbm(uv, 60.0, 5); let w = vec2<f32>(tfbm(uv, 14.0, 4), tfbm(uv + 0.4, 14.0, 4)) * 0.03;
	let a = tcells(uv + w, 13.0); let b = tcells(uv + w + 0.3, 31.0); let c1 = tcells(uv + 0.7, 78.0); let c2 = tcells(uv + 0.1, 150.0);
	let ha = smoothstep(0.5, 0.05, a.x) * step(0.62, a.z) * (0.35 + a.w * 0.45); let hb = smoothstep(0.5, 0.05, b.x) * step(0.42, b.z) * (0.2 + b.w * 0.3); let hc = smoothstep(0.5, 0.1, c1.x) * step(0.3, c1.z) * (0.1 + c1.w * 0.16); let hd = smoothstep(0.5, 0.1, c2.x) * 0.07;
	let s1 = stick(uv, 9.0, 1.0); let s2 = stick(uv + 0.37, 20.0, 5.0); let s3 = stick(uv + 0.11, 46.0, 9.0); let st = max(s1.x * 0.5, max(s2.x * 0.32, s3.x * 0.2)); let sid = fract(s1.y * 13.0 + s2.y * 7.0 + s3.y * 3.0);
	let soil = max(ha, max(hb, hc)) + hd; let ash = smoothstep(-0.05, 0.32, mid + big * 0.7) * (1.0 - smoothstep(0.1, 0.4, soil));
	s.height = sat(0.18 + big * 0.12 + n * 0.09 + max(soil * 0.8, st * 0.85));
	var c = mix(vec3<f32>(0.009, 0.0088, 0.0086), vec3<f32>(0.034, 0.031, 0.028), sat(0.4 + n * 0.8 + mid * 0.5)); c = mix(c, vec3<f32>(0.052, 0.049, 0.046), smoothstep(0.25, 0.7, soil + n * 0.2) * 0.7);
	c = mix(c, vec3<f32>(0.155, 0.150, 0.145) * (0.75 + n * 0.6), ash * 0.62); let wd = mix(mix(vec3<f32>(0.016, 0.015, 0.014), vec3<f32>(0.075, 0.063, 0.052), sat(sid * 1.6 - 0.4)), vec3<f32>(0.17, 0.16, 0.15), step(0.86, sid) * 0.7); c = mix(c, wd, smoothstep(0.05, 0.3, st) * step(soil * 0.8, st * 0.85));
	c = mix(c, vec3<f32>(0.085, 0.052, 0.028), smoothstep(0.20, 0.45, tfbm(uv + 0.8, 5.0, 6)) * smoothstep(0.1, 0.5, noise2(uv * 500.0)) * 0.5);
	s.albedo = c * 2.6; s.rough = sat(0.88 + n * 0.15 - ash * 0.02); s.ao = sat(0.35 + s.height * 1.1);
]] }
