-- Heat camera: brightness becomes temperature.
return { uniforms = { low = 0.02, high = 0.8 }, code = [[
	let t = sat((sqrt(luma(color)) - low) / (high - low)); let a = mix(vec3<f32>(0.01, 0.0, 0.08), vec3<f32>(0.22, 0.0, 0.42), sat(t * 4.0)); let b = mix(a, vec3<f32>(0.85, 0.10, 0.08), sat(t * 4.0 - 1.0)); let e = mix(b, vec3<f32>(1.0, 0.65, 0.05), sat(t * 4.0 - 2.0)); color = mix(e, vec3<f32>(1.0, 1.0, 0.85), sat(t * 4.0 - 3.0));
]] }
