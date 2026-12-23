return {
	size = 1024, relief = 0.015,
	code = [[
		let n = 5.0;
		let row = floor(uv.x * n);
		let r = hash21(vec2<f32>(row, 3.0));
		let f = fract(uv.x * n);
		let grain = tfbm(vec2<f32>(uv.x * 1.0, uv.y * 0.125 + r), 32.0, 5);
		let ring = sin((uv.x * 60.0 + tfbm(uv, 4.0, 4) * 9.0 + r * 40.0)) * 0.5 + 0.5;
		let gap = smoothstep(0.0, 0.03, f) * smoothstep(1.0, 0.97, f);
		let nail = 1.0 - smoothstep(0.006, 0.009, length(vec2<f32>((f - 0.5) / n, fract(uv.y * 2.0 + 0.04) / 2.0 - 0.03)));
		s.height = gap * (0.75 + grain * 0.35 + ring * 0.05) - nail * 0.25;
		s.albedo = mix(srgb(0.36, 0.24, 0.15), srgb(0.62, 0.45, 0.29), sat(ring * 0.5 + grain + r * 0.35)) * mix(0.35, 1.0, gap);
		s.albedo = mix(s.albedo, vec3<f32>(0.12), nail);
		s.rough = 0.78 + grain * 0.3; s.metal = nail * 0.9; s.ao = mix(0.4, 1.0, gap);
	]],
}
