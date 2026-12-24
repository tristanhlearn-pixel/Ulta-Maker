-- Worn video tape: smeared colour, tracking noise, a timecode mood.
return { uniforms = { wear = 1 }, code = [[
	let row = floor(px.y / 3.0); let t = floor(time * 18.0); let bad = step(0.985, hash21(vec2<f32>(floor(uv.y * 24.0), t))) * wear; let shift = (hash21(vec2<f32>(row, t)) - 0.5) * (0.0016 + bad * 0.03) * wear;
	let u = uv + vec2<f32>(shift, 0.0); let y = luma(scene(u)); var chroma = vec3<f32>(0.0); for (var i = 0; i < 6; i++) { chroma += scene(u + vec2<f32>(f32(i) * 1.8 - 2.0, 0.0) * texel * 1.6); } chroma /= 6.0;
	color = max(vec3<f32>(y) + (chroma - luma(chroma)) * 1.25, vec3<f32>(0.0)); color += (hash21(px + t * 13.0) - 0.5) * 0.06 * wear; color = mix(color, vec3<f32>(0.75), bad * step(0.6, hash21(vec2<f32>(floor(px.x / 9.0), row + t)))); color = color * 0.92 + vec3<f32>(0.012, 0.008, 0.022);
]] }
