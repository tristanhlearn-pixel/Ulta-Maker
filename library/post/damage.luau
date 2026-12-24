-- Pain: pulsing red veins from the edges. Set `amount` from 0 (healthy) to 1.
return { uniforms = { amount = 0.7, tint = "#7a0408" }, code = [[
	let q = (uv - 0.5) * vec2<f32>(size.x / size.y, 1.0); let beat = 0.85 + 0.15 * pow(sin(time * 5.0) * 0.5 + 0.5, 3.0); let r = length(q) * 1.25 + (noise2u(uv * 9.0) - 0.5) * 0.28; let k = smoothstep(1.05 - amount * 0.62, 1.12, r * beat + 0.05);
	color = mix(mix(color, vec3<f32>(luma(color)), amount * 0.5), tint * (0.35 + 0.65 * noise2u(uv * 24.0)), k * amount);
]] }
