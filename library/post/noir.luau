-- Black and white film with deep contrast and grain. `keep` lets one colour through, e.g. red.
return { uniforms = { contrast = 1.35, keep = "#ff2010", amount = 0 }, code = [[
	let l = luma(color); let g = pow(sat((l - 0.04) * contrast), 1.15); let hue = dot(normalize(color + 0.001), normalize(keep + 0.001)); let sel = smoothstep(0.93, 0.985, hue) * amount;
	color = mix(vec3<f32>(g), color, sel) + (hash21(px + floor(time * 24.0) * 7.0) - 0.5) * 0.045;
]] }
