-- Night vision goggles: bright green, grain and a round mask. `gain` lifts the darkness.
return { stage = "final", uniforms = { gain = 3.5, tint = "#4dff6a", mask = 1 }, code = [[
	let l = luma(color); let g = 1.0 - exp(-l * gain * 1.6); let n = hash21(px + floor(time * 30.0) * 11.0) - 0.5; let r = length((uv - 0.5) * vec2<f32>(size.x / size.y, 1.0));
	color = tint * (g + n * 0.13 + 0.02) * (0.92 + 0.08 * sin(px.y * 2.2)); color = mix(color, color * smoothstep(0.56, 0.44, r), mask);
]] }
