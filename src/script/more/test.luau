-- Walks the player somewhere for a playtest, with the same keys and mouse a person has.
local I = ...
local input = I.input
local agent, last
function world._steer(goal, within)
	local p = world.all("player")[1] or world.find("player")
	if not p then error("goto: no entity is tagged or named \"player\"", 0) end
	local to = goal
	if type(goal) == "string" then
		local e = world.find(goal) or world.all(goal)[1]
		if not e then error(`goto: there is nothing named or tagged "{goal}"`, 0) end
		to = e.worldPos
	end
	local d = (to - p.worldPos):flat()
	if vector.magnitude(d) <= within then agent = nil return "there" end
	local dir = vector.normalize(d)
	if world.grid then
		if not agent or last ~= goal then agent, last = world.grid:agent({ arrive = within }), goal end
		local way = agent:step(p, to, world.dt)
		if vector.magnitude(way) > 0.1 then dir = vector.normalize(way) end
	end
	local yaw = world.camera.yaw
	if yaw then
		-- First and third person: turn, then forward.
		local diff = angleDiff(yaw, dir:yaw())
		return string.format("%s;%.4f", if math.abs(diff) < 50 then "forward" else "", math.clamp(diff, -9, 9))
	end
	-- Seen from outside: the keys mean directions of the picture.
	local q = quat(vec3(0, world.camera.rot.y, 0)):inverse()
	local v = q * dir
	local k = {}
	if v.z < -0.38 then table.insert(k, "forward") elseif v.z > 0.38 then table.insert(k, "back") end
	if v.x > 0.38 then table.insert(k, "right") elseif v.x < -0.38 then table.insert(k, "left") end
	return table.concat(k, " ") .. ";0"
end
-- The keys behind those names, whatever the player or the game has made of them.
function world._keyOf(action)
	for _, k in input._keys[action] or input.actions[action] or I.defaults[action] do if string.sub(k, 1, 3) ~= "Pad" then return k end end
	return "W"
end
function world._stuck(goal)
	local p = world.all("player")[1] or world.find("player")
	local to = if type(goal) == "string" then (world.find(goal) or world.all(goal)[1]).worldPos else goal
	local d = (to - p.worldPos):flat()
	local h = world.ray(p.worldPos + vec3(0, 0.8, 0), d, math.min(vector.magnitude(d), 3), { ignore = p })
	return string.format("got to (%.1f, %.1f, %.1f), %.1f m away%s", p.worldPos.x, p.worldPos.y, p.worldPos.z, vector.magnitude(d), if h and h.entity then `, {h.entity.name} is in the way` else "")
end
table.insert(I.clear, function() agent, last = nil, nil end)
