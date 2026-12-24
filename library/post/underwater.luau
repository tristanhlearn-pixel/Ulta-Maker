-- Below the surface: swaying view, blue depth and light shafts from above.
return { stage = "light", uniforms = { tint = "#0b5f78", clarity = 9, sway = 1 }, code = [[
	let w = vec2<f32>(sin(uv.y * 18.0 + time * 1.6), cos(uv.x * 14.0 + time * 1.3)) * 0.0035 * sway; let u = uv + w; let d = min(depth_at(u), 200.0); let k = exp(-d / clarity);
	let p = world_at(u); let c1 = pow(1.0 - abs(noise3(vec3<f32>(p.xz * 0.9, time * 0.35))), 7.0) * smoothstep(0.0, 1.0, normal_at(u).y) * step(d, 60.0);
	let ray = pow(noise2u(vec2<f32>(uv.x * 7.0 + uv.y * 1.5, time * 0.25)), 3.0) * smoothstep(1.0, 0.0, uv.y);
	color = scene(u) * mix(vec3<f32>(0.25, 0.75, 0.85), vec3<f32>(1.0), k); color = mix(tint * 0.45, color + c1 * k * 0.25, k) + tint * ray * 0.55;
]] }
