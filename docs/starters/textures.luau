-- Tiles made of code. `s.height` becomes the normal map and the shading by itself.
return {
	size = 1024, relief = 0.015,
	code = [[
		let b = bricks(uv, 4.0, 4.0, 0.05);     // xy inside the tile, z distance to the gap, w random per tile
		let n = tfbm(uv, 16.0, 5);
		let face = smoothstep(0.0, 0.03, b.z);
		s.height = face * (0.8 + b.w * 0.1) + n * 0.05;
		s.albedo = mix(srgb(0.22, 0.21, 0.20), mix(srgb(0.58, 0.54, 0.48), srgb(0.70, 0.66, 0.58), b.w) + n * 0.06, face);
		s.rough = mix(0.95, 0.4 + n * 0.3, face);
		s.ao = mix(0.5, 1.0, face);
	]],
}
