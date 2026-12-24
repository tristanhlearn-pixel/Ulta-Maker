-- Painted metal that wears off at the edges and rusts in the corners.
return {
	uniforms = { paint = "#2f6f8f", wear = 0.55, rust = 0.5 },
	surface = [[
		let n = fbm3(c.wpos * 6.0, 4);
		let bare = smoothstep(wear, wear + 0.1, c.edge + n * 0.25);
		let old = smoothstep(1.0 - rust, 1.2 - rust, (1.0 - c.ao) + n * 0.6);
		s.albedo = mix(paint * (0.85 + 0.3 * n), vec3<f32>(0.56, 0.55, 0.53), bare);
		s.albedo = mix(s.albedo, vec3<f32>(0.24, 0.10, 0.04) * (0.6 + n), old);
		s.metal = bare * (1.0 - old);
		s.rough = mix(mix(0.38, 0.28, bare), 0.92, old);
	]],
}
