-- Ink outlines where shape or depth changes, for a comic look.
return { uniforms = { tint = "#0b0a12", width = 1.4, strength = 1 }, code = [[
	let o = texel * width; let d = depth_at(uv); let n = normal_at(uv); var e = 0.0;
	for (var i = 0; i < 4; i++) { let k = select(vec2<f32>(0.0, f32(i) * 2.0 - 5.0), vec2<f32>(f32(i) * 2.0 - 1.0, 0.0), i < 2); let u = uv + k * o; let dd = depth_at(u); e = max(e, smoothstep(0.02, 0.06, abs(dd - d) / max(min(d, dd), 0.1))); e = max(e, smoothstep(0.25, 0.6, distance(normal_at(u), n)) * step(d, 200.0)); }
	color = mix(color, tint, e * strength);
]] }
