-- Rippled sand.
return { size = 1024, relief = 0.02, code = [[ let w = tfbm(uv, 3.0, 4); let r = sin((uv.y * 22.0 + w * 2.6) * TAU * 0.5); let n = tfbm(uv, 64.0, 3); s.height = sat(0.5 + r * 0.22 + w * 0.3 + n * 0.1); s.albedo = mix(srgb(0.70, 0.58, 0.41), srgb(0.86, 0.76, 0.58), sat(s.height + n * 0.3)); s.rough = 0.93; ]] }
