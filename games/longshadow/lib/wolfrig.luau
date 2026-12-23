-- A wolf's own proportions: deep chest, short back, head carried level with the shoulders.
return function()
	local o = {} local function add(n, parent, x, y, z, r, tip) table.insert(o, { name = n, parent = parent, pos = vec3(x, y, z), radius = r, tip = tip }) end
	add("hips", nil, 0, 0.70, 0.34, 0.15) add("spine", "hips", 0, 0.725, 0.04, 0.16) add("chest", "spine", 0, 0.71, -0.27, 0.19, vec3(0, 0.75, -0.40))
	add("neck", "chest", 0, 0.80, -0.42, 0.13) add("head", "neck", 0, 0.92, -0.63, 0.11, vec3(0, 0.89, -0.86)) add("tail1", "hips", 0, 0.70, 0.46, 0.05) add("tail2", "tail1", 0, 0.60, 0.59, 0.05) add("tail3", "tail2", 0, 0.46, 0.68, 0.05, vec3(0, 0.32, 0.74))
	for _, s in { { "L", -1 }, { "R", 1 } } do local x = s[2] add("front" .. s[1] .. "1", "chest", 0.100 * x, 0.60, -0.31, 0.085) add("front" .. s[1] .. "2", "front" .. s[1] .. "1", 0.100 * x, 0.36, -0.27, 0.05) add("front" .. s[1] .. "3", "front" .. s[1] .. "2", 0.100 * x, 0.10, -0.29, 0.04, vec3(0.10 * x, 0.02, -0.35))
		add("back" .. s[1] .. "1", "hips", 0.095 * x, 0.62, 0.34, 0.10) add("back" .. s[1] .. "2", "back" .. s[1] .. "1", 0.095 * x, 0.37, 0.25, 0.055) add("back" .. s[1] .. "3", "back" .. s[1] .. "2", 0.095 * x, 0.15, 0.40, 0.04, vec3(0.095 * x, 0.02, 0.33)) end
	return o
end
