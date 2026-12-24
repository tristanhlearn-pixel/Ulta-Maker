-- Printed comic dots: dark areas get bigger dots.
return { uniforms = { dots = 5, paper = "#fff6e6" }, code = [[
	let g = rot2(0.52) * px / dots; let f = fract(g) - 0.5; let c0 = scene((rot2(-0.52) * (floor(g) + 0.5) * dots) / size); let l = pow(luma(c0), 0.45); let k = smoothstep(-0.08, 0.08, length(f) - sqrt(1.0 - l) * 0.62);
	let flat = pow(floor(pow(color, vec3<f32>(0.45)) * 5.0 + 0.5) / 5.0, vec3<f32>(2.2)); color = mix(flat * 0.25, mix(flat, paper * luma(paper), 0.12) * 1.1, k);
]] }
