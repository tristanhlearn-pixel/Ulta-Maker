-- Gold with fine wear.
return { space = "object", color = "#ffce78", metal = 1, rough = 0.16, surface = [[ let n = fbm3u(c.pos * 9.0, 3); let fine = noise3u(c.pos * 70.0); s.rough = sat(0.09 + n * 0.12 + fine * 0.03 + (1.0 - c.ao) * 0.3); s.albedo *= 1.02 + n * 0.05 - (1.0 - c.ao) * 0.35; ]] }
