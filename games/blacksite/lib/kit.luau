-- Level-building kit: walls with openings, industrial windows, pipework, and placed props.
local K = {}
local function bx(w, h, d, x, y, z, b) return geo.box(w, h, d, { bevel = b or 0.006 }):move(vec3(x, y, z)) end
-- A straight wall from a to b. openings: { {at = metres along, w, h, y = sill} }. Split into panels so edges chip realistically.
function K.wall(a, b, o)
	local d = b - a local len, t, h = d:flat():length(), o.t or 0.3, o.h or 3
	local ops = o.openings or {} table.sort(ops, function(p, q) return p.at < q.at end)
	local parts, x = {}, 0
	local function panel(x0, x1, y0, y1) if x1 - x0 > 0.01 and y1 - y0 > 0.01 then table.insert(parts, geo.box(x1 - x0, y1 - y0, t, { bevel = 0.012, segs = vec3(math.max(1, math.ceil((x1 - x0) / 1.0)), math.max(1, math.ceil((y1 - y0) / 1.0)), 1) }):move(vec3((x0 + x1) / 2, (y0 + y1) / 2, 0))) end end
	for _, q in ops do
		local l, r, s = q.at - q.w / 2, q.at + q.w / 2, q.y or 0
		panel(x, l, 0, h) panel(l, r, 0, s) panel(l, r, s + q.h, h) x = r
	end
	panel(x, len, 0, h)
	local g = geo.merge(parts):mat(o.mat or "concrete")
	local e = world.spawn({ name = o.name or "wall", model = g, pos = a, rot = vec3(0, math.deg(math.atan2(-d.z, d.x)), 0), body = "static", tags = { "concrete" } })
	return e
end
function K.slab(center, size, mat, name) return world.spawn({ name = name or "slab", model = geo.box(size.x, size.y, size.z, { bevel = 0.004, segs = vec3(math.max(1, size.x // 2), 1, math.max(1, size.z // 2)) }):mat(mat), pos = center, body = "static", tags = { "concrete" } }) end
-- Steel factory window. Some panes are gone, some cracked; frames keep their depth so light breaks up properly.
function K.window(w, h, cols, rows, seed, broken)
	local r = rng(seed) local f, gl = {}, {} local cw, ch = w / cols, h / rows
	for i = 0, cols do table.insert(f, bx(if i == 0 or i == cols then 0.055 else 0.026, h, 0.050, -w / 2 + i * cw, 0, 0, 0.003)) end
	for i = 0, rows do table.insert(f, bx(w, if i == 0 or i == rows then 0.055 else 0.026, 0.044, 0, -h / 2 + i * ch, 0, 0.003)) end
	for i = 0, cols - 1 do for k = 0, rows - 1 do
		local c = vec3(-w / 2 + (i + 0.5) * cw, -h / 2 + (k + 0.5) * ch, 0) local n = r:next()
		if n > (broken or 0.45) then table.insert(gl, geo.plane(cw - 0.02, ch - 0.02):rotate(vec3(90, 0, 0)):uv("planar"):move(c))
		elseif n > (broken or 0.45) * 0.45 then
			-- Jagged remains still puttied into the frame.
			for q = 1, r:int(2, 4) do local s, tpos = r:int(0, 3), r:range(-0.4, 0.2) local a1, a2 = tpos, tpos + r:range(0.15, 0.5) local dpt = r:range(0.12, 0.45)
				local function e2(t, inn) if s == 0 then return vec3(t * cw, -ch / 2 + inn * ch, 0) elseif s == 1 then return vec3(t * cw, ch / 2 - inn * ch, 0) elseif s == 2 then return vec3(-cw / 2 + inn * cw, t * ch, 0) else return vec3(cw / 2 - inn * cw, t * ch, 0) end end
				table.insert(gl, geo.mesh({ pos = { c + e2(a1, 0), c + e2(math.min(a2, 0.5), 0), c + e2((a1 + a2) / 2, dpt) }, idx = { 1, 2, 3 } }):uv("planar")) end
		end
	end end
	local g = geo.merge(f):mat("painted_steel") if #gl > 0 then g = g + geo.merge(gl):mat("glass_dirty") end
	return g
end
function K.pipe(points, r, mat, o)
	o = o or {} local len = 0 for i = 2, #points do len += points[i]:dist(points[i - 1]) end
	local g = { geo.tube(points, r, { sides = 14 }) }
	for i = 2, #points do local a, b = points[i - 1], points[i] local d = (b - a) local n = math.max(1, math.floor(d:length() / (o.every or 2.4))) for k = 0, n - 1 do g[#g + 1] = geo.cylinder(r * 1.28, r * 0.7, { segs = 16, bevel = r * 0.1 }):rotate(vec3(90, 0, 0)):rotate(lookRotation(d).euler):move(a + d * ((k + 0.5) / n)) end end
	return world.spawn({ name = "pipe", model = geo.merge(g):mat(mat or "painted_steel"), shadows = r > 0.04, tags = { "metal" }, body = if o.solid then "static" else nil })
end
function K.stain(tex, pos, normal, size, rot) return world.decal({ texture = tex, pos = pos, normal = normal, size = size, depth = 0.25, rotate = rot or 0 }) end
return K
