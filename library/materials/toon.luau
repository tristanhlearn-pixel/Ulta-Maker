-- Cartoon shading: flat bands of light and a bright rim. Pair it with the `outline` material or post/ink.
return { rough = 1, reflectance = 0, uniforms = { tint = "#e8734a", bands = 3, rim = 0.5 }, surface = [[ s.albedo = tint * c.color.rgb; ]],
	light = [[ let l = luma(color.rgb) / max(luma(s.albedo), 0.02); let k = (floor(sat(l * 0.9) * bands) + 0.6) / bands; let r = smoothstep(0.62, 0.68, 1.0 - abs(dot(c.view, s.normal))) * step(0.35, l);
		color = vec4<f32>(s.albedo * mix(vec3<f32>(0.62, 0.66, 0.85), vec3<f32>(1.0), k) * (0.35 + k) + r * rim * 0.4, color.a); ]] }
