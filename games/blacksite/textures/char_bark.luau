-- Alligatored char on burnt conifer trunks: deep cracks, pale ash in the relief, bare silver wood in strips.
return { size = 1024, relief = 0.035, code = [[
	let w = vec2<f32>(tfbm(uv, 8.0, 4), tfbm(uv + 0.5, 8.0, 4)) * 0.05; let a = tcells(vec2<f32>(uv.x + w.x, uv.y * 0.5 + w.y), 14.0); let b = tcells(vec2<f32>(uv.x + w.y, uv.y * 0.5 + w.x) + 0.3, 34.0);
	let n = tfbm(uv, 40.0, 5); let mid = tfbm(uv + 0.2, 5.0, 6); let grain = tfbm(vec2<f32>(uv.x, uv.y * 0.0625), 64.0, 4);
	let plate = smoothstep(0.0, 0.16, a.y); let crack = smoothstep(0.0, 0.10, b.y); let bare = smoothstep(0.18, 0.24, tfbm(vec2<f32>(uv.x, uv.y * 0.25) + 0.6, 8.0, 5));
	let h = plate * 0.55 + crack * 0.2 * plate + n * 0.12 + a.w * 0.12; s.height = sat(mix(h, 0.30 + grain * 0.22, bare));
	var c = mix(vec3<f32>(0.011, 0.011, 0.012), vec3<f32>(0.040, 0.039, 0.039), sat(plate * 0.6 + n * 0.8 + a.w * 0.3)); c = mix(c, vec3<f32>(0.13, 0.13, 0.13), smoothstep(0.55, 0.95, h + n * 0.3) * smoothstep(-0.1, 0.3, mid) * 0.55);
	let wood = mix(vec3<f32>(0.075, 0.062, 0.050), vec3<f32>(0.21, 0.185, 0.155), sat(grain + 0.45)); c = mix(c, wood * (0.7 + mid * 0.6), bare * 0.85);
	s.albedo = c * 1.9; s.rough = mix(0.72 + n * 0.2, 0.9, bare); s.ao = mix(0.35 + 0.65 * plate * (0.6 + 0.4 * crack), 0.9, bare);
]] }
