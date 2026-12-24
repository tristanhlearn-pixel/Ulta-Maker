-- Digital breakdown. Raise `amount` for a hit or a hacked screen, then let it fall back to 0.
return { uniforms = { amount = 0.5 }, code = [[
	let t = floor(time * 14.0); let y = floor(uv.y * 28.0); let on = step(1.0 - amount * 0.45, hash21(vec2<f32>(y, t))); let dx = (hash21(vec2<f32>(y + 40.0, t)) - 0.5) * 0.16 * on * amount; let s = 0.012 * amount * (hash11(t) + 0.3);
	color = vec3<f32>(scene(uv + vec2<f32>(dx + s, 0.0)).r, scene(uv + vec2<f32>(dx, 0.0)).g, scene(uv + vec2<f32>(dx - s, 0.0)).b);
	let b = floor(uv * vec2<f32>(16.0, 9.0)); let bad = step(1.0 - amount * 0.06, hash21(b + t * 3.0)); color = mix(color, color.brg * 1.4, bad);
]] }
