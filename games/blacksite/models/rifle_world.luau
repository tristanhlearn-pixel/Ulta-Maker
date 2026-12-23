-- The same carbine for other hands, with detail levels.
return { masks = true, lods = { { 0.35, 7 }, { 0.10, 18 }, { 0.03, 45 } }, build = function() return world.modelGeo("rifle"):simplify(0.4) end }
