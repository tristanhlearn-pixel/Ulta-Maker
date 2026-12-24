-- Darkens and tints the edges of the picture. Turn it on with world.post("<name>").
return {
	stage = "final",
	uniforms = { amount = 0.6, tint = "#10131f" },
	code = [[
		let d = length((uv - 0.5) * vec2<f32>(size.x / size.y, 1.0));
		color = mix(color, tint, smoothstep(0.35, 0.95, d) * amount);
	]],
}
