-- Shows things for a moment behind the loading screen, so that the renderer gets ready for them.
local I = ...
local E = I.E
local made = {}
local at = vec3(0, 0, -4)
local function put(t)
	t.name, t.parent, t.pos = "__warm", world.camera, t.pos or at
	table.insert(made, world.spawn(t))
end
local function looks(def)
	if type(def) == "function" then def = def({}) end
	if def.model then put({ model = def.model, params = def.params, material = def.material, shadows = def.shadows, set = def.set }) end
	for _, c in def.children or {} do looks(if c.prefab then E.load("prefabs", c.prefab) else c) end
end
function world._warm(kind, id)
	if kind == "models" then put({ model = id })
	elseif kind == "prefabs" then looks(E.load("prefabs", id))
	elseif kind == "materials" then put({ model = geo.box(1, 1, 1), material = id })
	elseif kind == "sounds" then E.warmSound(id)
	elseif kind == "fx" then for i, d in I.fxReady(id).handles do table.insert(made, { fx = E.fx(d, at, vec3(0, 0, 0), vec3(1, 1, 1), world.camera.id, i, nil) }) end
	elseif kind == "post" and not world._fx[id] then
		world.post("__warm_" .. id, E.load("post", id))
		table.insert(made, { post = "__warm_" .. id })
	end
end
function world._warmed()
	for _, e in made do if e.fx then E.despawn(e.fx) elseif e.post then world.post(e.post, nil) else e:destroy() end end
	table.clear(made)
end
