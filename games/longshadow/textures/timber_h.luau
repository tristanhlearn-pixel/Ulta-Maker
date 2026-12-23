-- Planks with the grain running sideways.
return { size = 1024, relief = 0.012, code = [[
	let tv = uv.yx;
	let n = 6.0; let id = floor(tv.x * n); let r = hash21(vec2<f32>(id, 3.0)); let f = fract(tv.x * n); let y = tv.y * 0.125 + r;
	let g = tfbm(vec2<f32>(tv.x, y), 64.0, 5); let ring = sin((tv.x * 46.0 + tfbm(vec2<f32>(tv.x, y), 8.0, 4) * 5.0 + r * 40.0)) * 0.5 + 0.5; let gap = smoothstep(0.0, 0.035, min(f, 1.0 - f));
	let crk = smoothstep(0.42, 0.5, tnoise(vec2<f32>(tv.x, tv.y * 0.0625 + r), 96.0)); let stain = smoothstep(0.0, 0.5, tfbm(tv, 4.0, 6));
	s.height = sat(gap * (0.7 + g * 0.3 + ring * 0.06 - crk * 0.35)); var c = mix(srgb(0.30, 0.25, 0.20), srgb(0.58, 0.50, 0.41), sat(ring * 0.4 + g * 0.8 + r * 0.4)); c *= 1.0 - stain * 0.4; c = mix(c, vec3<f32>(0.02), max(crk * 0.7, 1.0 - gap));
	s.albedo = c; s.rough = 0.9; s.ao = mix(0.4, 1.0, gap) * (1.0 - crk * 0.4);
]] }
