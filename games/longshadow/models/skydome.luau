-- A shallow dome that carries the cloud layer.
return { lods = false, shadows = false, build = function() local g = geo.plane(2, 2, { segs = 48 }) g:warp(function(q) local r = math.min(math.sqrt(q.x * q.x + q.z * q.z), 1.3) return vec3(q.x * 9000, 1500 * (1 - r * r) - 160, q.z * 9000) end) return g:flip():mat("clouds") end }
