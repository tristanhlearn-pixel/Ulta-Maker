-- A tuft of grass cards for scattering.
return { params = { width = 0.75, height = 0.5 }, shadows = false, lods = { { 0.5, 22 } }, build = function(p)
	local g = {}
	for i = 0, 3 do table.insert(g, geo.plane(p.width, p.height, { segsZ = 2 }):uv("fit"):rotate(vec3(90, 0, 0)):move(vec3(0, p.height * 0.5, (i % 2 - 0.5) * 0.14)):rotate(vec3(0, i * 45 + 10, 0))) end
	return geo.merge(g):mat("grass")
end }
