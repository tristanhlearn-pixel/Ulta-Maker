return { color = "#cfd6d8", rough = 0.1, reflectance = 0.8, uniforms = { on = 0 }, emissive = "#000000", surface = [[ let r = length(c.uv * 40.0); s.emissive = vec3<f32>(12.0, 12.0, 11.0) * on; ]] }
