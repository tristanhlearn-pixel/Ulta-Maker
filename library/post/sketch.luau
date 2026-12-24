-- Pencil drawing: hatching that follows the light, outlines, paper grain.
return { uniforms = { ink = "#22242c", paper = "#efe9dc" }, code = [[
	let l = pow(luma(color), 0.45); let d = depth_at(uv); let n = normal_at(uv); let o = texel * 1.3; let e = smoothstep(0.02, 0.07, abs(depth_at(uv + vec2<f32>(o.x, 0.0)) - d) / d + abs(depth_at(uv + vec2<f32>(0.0, o.y)) - d) / d) + smoothstep(0.25, 0.6, distance(normal_at(uv + o), n) + distance(normal_at(uv - o), n));
	let j = (noise2(px * 0.02 + floor(time * 6.0)) + noise2(px * 0.3) * 0.4) * 2.0; let h1 = smoothstep(0.25, 0.75, abs(fract((px.x + px.y + j) / 7.0) - 0.5) * 2.0); let h2 = smoothstep(0.25, 0.75, abs(fract((px.x - px.y + j) / 6.0) - 0.5) * 2.0);
	var k = 1.0; if l < 0.72 { k *= 1.0 - h1 * 0.5 * smoothstep(0.72, 0.45, l); } if l < 0.48 { k *= 1.0 - h2 * 0.6 * smoothstep(0.48, 0.2, l); }
	color = mix(ink, paper * (0.94 + 0.08 * noise2u(px * 0.35)), k * (1.0 - sat(e) * 0.85));
]] }
