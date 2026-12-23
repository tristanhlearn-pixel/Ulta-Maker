-- Paint that has worn off the edges and collected dirt in the corners.
return {
	uniforms = { paint = "#2d6e8e" }, rough = 0.45,
	surface = [[
		let n = noise3(c.wpos * 9.0) * 0.5 + noise3(c.wpos * 31.0) * 0.25;
		let wear = smoothstep(0.62, 0.70, c.edge + n * 0.14);
		let grime = smoothstep(0.9, 0.35, c.ao + n * 0.25);
		s.albedo = mix(paint, vec3<f32>(0.55, 0.54, 0.52), wear);
		s.metal = wear; s.rough = mix(0.42 + n * 0.1, 0.35, wear);
		s.albedo = mix(s.albedo, vec3<f32>(0.05, 0.04, 0.03), grime * 0.75); s.rough = mix(s.rough, 0.95, grime);
	]],
}
