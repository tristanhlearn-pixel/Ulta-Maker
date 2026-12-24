-- Gold with fine wear.
return { space = "object", color = "#ffc45e", metal = 1, rough = 0.18, surface = [[ let n = fbm3u(c.pos * 18.0, 3); s.rough = sat(0.16 + n * 0.14 + (1.0 - c.ao) * 0.3); s.albedo *= 0.92 + n * 0.12 - (1.0 - c.ao) * 0.35; ]] }
