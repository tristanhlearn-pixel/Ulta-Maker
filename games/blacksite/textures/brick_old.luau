-- Soot-stained engineering brick with failing mortar, chips, salts and scraps of old whitewash.
return { size = 2048, relief = 0.022, code = [[
	let w = vec2<f32>(tfbm(uv, 24.0, 4), tfbm(uv + 0.5, 24.0, 4)) * 0.006;
	let b = bricks(uv + w, 6.0, 18.0, 0.10); let n = tfbm(uv, 40.0, 5); let mid = tfbm(uv + 0.2, 7.0, 6); let big = tfbm(uv, 2.0, 5);
	let id = b.w; let id2 = fract(id * 57.31); let id3 = fract(id * 131.7);
	let chip = smoothstep(0.30, 0.44, tfbm(uv + 0.7, 26.0, 4) + smoothstep(0.12, 0.0, b.z) * 0.22);
	let face = smoothstep(0.0, 0.05, b.z + n * 0.03 - chip * 0.06);
	let gone = step(0.93, id2) * face; // spalled brick faces
	let pit = tcells(uv, 130.0); let pits = smoothstep(0.24, 0.1, pit.x) * step(0.72, pit.z);
	let mort = tfbm(uv + 0.9, 70.0, 3); let raked = smoothstep(-0.1, 0.35, mid);
	s.height = sat(mix(0.36 + mort * 0.16 - raked * 0.16, 0.70 + (id3 - 0.5) * 0.16 + n * 0.09 - pits * 0.12 - chip * 0.12 - gone * (0.22 - n * 0.2), face));
	var c = mix(srgb(0.38, 0.19, 0.14), srgb(0.62, 0.36, 0.26), sat(id + n * 0.35)); c = mix(c, srgb(0.27, 0.17, 0.15), step(0.78, id3) * 0.8); c = mix(c, srgb(0.60, 0.45, 0.34), step(0.88, id2) * 0.6);
	c = mix(c, srgb(0.66, 0.42, 0.30), chip * 0.45); c = mix(c, srgb(0.58, 0.33, 0.22), gone * 0.7);
	let m = mix(srgb(0.40, 0.38, 0.34), srgb(0.60, 0.57, 0.51), sat(mort + 0.5)); c = mix(m * (1.0 - raked * 0.4), c, face);
	let soot = smoothstep(-0.1, 0.45, big + mid * 0.5); c *= 1.0 - soot * 0.5;
	let salt = smoothstep(0.22, 0.42, tfbm(uv + 0.35, 5.0, 7) + n * 0.15); c = mix(c, srgb(0.72, 0.70, 0.66), salt * 0.35);
	let wash = smoothstep(0.26, 0.30, tfbm(uv + 0.6, 4.0, 7) + n * 0.12) * face; c = mix(c, srgb(0.74, 0.72, 0.66), wash * 0.75);
	s.albedo = c * (0.9 + n * 0.25); s.rough = sat(0.90 + n * 0.1); s.ao = mix(0.45, 1.0, face) * (1.0 - pits * 0.2);
]] }
