-- Brushed steel: highlights stretch across fine lines.
return { color = "#c3c7cb", metal = 1, rough = 0.32, anisotropy = 0.85, uniforms = { lines = 260 }, surface = [[ let n = noise2u(vec2<f32>(c.uv.x * 3.0, c.uv.y * lines)) - 0.5; s.rough = sat(0.3 + n * 0.16); s.albedo *= 0.96 + n * 0.1; ]] }
