-- Speed lines and stretch toward the edges. `amount` 0 to 1.
return { uniforms = { amount = 0.7 }, code = [[
	let q = uv - 0.5; var sum = vec3<f32>(0.0); for (var i = 0; i < 10; i++) { sum += scene(uv - q * f32(i) * 0.011 * amount); } color = sum / 10.0;
	let a = atan2(q.y * size.y, q.x * size.x); let r = length(q * vec2<f32>(size.x / size.y, 1.0)); let l = pow(noise2u(vec2<f32>(a * 26.0, floor(time * 18.0) * 3.7)), 7.0); color += vec3<f32>(0.9, 0.95, 1.0) * l * smoothstep(0.32, 0.85, r) * amount * 1.6;
]] }
