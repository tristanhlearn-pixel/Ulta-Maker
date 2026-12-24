-- A pulse that sweeps through the world from a point and draws its edges in light. Update `origin` and `radius`.
return { uniforms = { origin = vec3(0, 0, 0), radius = 6, tint = "#38ffc0", dim = 0.75 }, code = [[
	let d = depth_at(uv); let p = world_at(uv); let q = distance(p, origin); let n = normal_at(uv); let near = step(d, 500.0);
	let e = smoothstep(0.03, 0.09, abs(depth_at(uv + vec2<f32>(texel.x * 1.5, 0.0)) - d) / d + abs(depth_at(uv + vec2<f32>(0.0, texel.y * 1.5)) - d) / d) + smoothstep(0.3, 0.7, distance(normal_at(uv + texel * 1.5), n));
	let tail = exp(-max(radius - q, 0.0) * 0.45) * step(q, radius) * near; let front = smoothstep(0.35, 0.0, abs(q - radius)) * near; let f = abs(fract(p * 1.0) - 0.5); let g = smoothstep(0.47, 0.5, max(max(f.x, f.y), f.z));
	color = color * (1.0 - dim) + tint * (sat(e) * tail * 1.2 + front * 1.4 + g * tail * 0.25);
]] }
