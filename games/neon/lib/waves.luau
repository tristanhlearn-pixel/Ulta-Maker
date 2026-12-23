-- Endless waves with a pick-one-of-three upgrade between them, and a brute every fourth.
local W = {}
local UP = {
	{ "Overclock", "+22% fire rate", function(h) h.rate *= 1.22 end }, { "Hollow points", "+30% damage", function(h) h.damage *= 1.3 end }, { "Split barrel", "+1 projectile", function(h) h.shots += 1 end },
	{ "Rail core", "Bullets pierce one more target", function(h) h.pierce += 1 end }, { "Synthetic skin", "+35 armour and repair", function(h) h.max += 35 h.hp = h.max end }, { "Adrenal pump", "+14% speed, faster dash", function(h) h.speed *= 1.14 h.dashCool *= 0.75 end },
	{ "Arc rounds", "Hits jump to a nearby target", function(h) h.arc += 1 end }, { "Cluster charge", "+1 grenade, bigger blast", function(h) h.nades += 2 h.blast *= 1.2 end },
}
function W.start(world, hero)
	local h, r = hero:getScript("hero"), rng(77) W.n, W.score, W.combo, W.live = 0, 0, 0, 0
	world.ui.set("hud", {
		{ id = "hpb", left = 30, bottom = 30, width = 280, height = 12, bg = "#ffffff1a", radius = 6, value = 1, fill = "#ff2f6e" }, { id = "hpt", left = 30, bottom = 48, text = "", size = 15, color = "#ffd3e0" }, { id = "nade", left = 326, bottom = 25, text = "", size = 18, color = "#ffb02e" },
		{ id = "wave", right = 34, top = 24, text = "", size = 22, color = "#9fe9ff", shadow = true }, { id = "score", right = 34, top = 54, text = "0", size = 40, color = "#ffffff", shadow = true }, { id = "combo", right = 34, top = 104, text = "", size = 20, color = "#ffb02e" },
		{ id = "big", top = "30%", left = 0, width = "100%", textAlign = "center", text = "", size = 60, color = "#ffffff", shadow = true },
	})
	local function big(t, s) world.ui.update("hud", "big", { text = t }) world.after(s or 1.6, function() world.ui.update("hud", "big", { text = "" }) end) end
	local last = {} world.onUpdate(function() local function put(id, k, v) if last[id] ~= v then last[id] = v world.ui.update("hud", id, { [k] = v }) end end if not hero.alive then return false end
		put("hpb", "value", clamp(h.hp / h.max, 0, 1)) put("hpt", "text", `{math.max(0, math.ceil(h.hp))} / {math.floor(h.max)}`) put("nade", "text", string.rep("o ", h.nades)) put("score", "text", tostring(W.score)) put("combo", "text", if W.combo > 2 then `x{W.combo}` else "") if W.comboT and world.time > W.comboT then W.combo = 0 end end)
	local function spot() for _ = 1, 30 do local a = r:range(0, 6.283) local p = world.grid:snap(hero.pos + vec3(math.cos(a), 0, math.sin(a)) * r:range(17, 24), 3, hero.pos) if p and math.abs(p.x) < 38 and math.abs(p.z) < 38 then return p end end return world.grid:random(hero.pos, 22) or vec3(0, 0, -20) end
	local function spawn(kind) W.live += 1 local p = spot() local e = world.spawn(kind, { name = kind, pos = p + (if kind == "seeker" then vec3(0, 2.2, 0) else vec3(0, 0.05, 0)) }) world.fx("spawn", { pos = p + vec3(0, 0.1, 0) }) return e end
	W.spawn = spawn
	world.on("dead", function(e, pts, kind) W.live -= 1 W.combo += 1 W.comboT = world.time + 2.4 W.score += pts * math.max(1, W.combo // 3) if r:chance(if kind == "brute" then 1 else 0.07) then world.spawn("pickup", { pos = e.pos + vec3(0, 0.5, 0) }) end end)
	local function choose()
		W.picking = true local set = table.clone(UP) r:shuffle(set) local kids = {} for i = 1, 3 do table.insert(kids, { id = "u" .. i, button = true, width = 270, padding = 22, gap = 10, dir = "column", radius = 10, bg = "#0d1526f0", border = 1, borderColor = "#3bd5ff80", children = { { text = set[i][1], size = 24, color = "#9fe9ff" }, { text = set[i][2], size = 16, color = "#c8d4e4" }, { text = `[{i}]`, size = 14, color = "#6b7a92" } } }) end
		world.ui.set("pick", { left = 0, top = 0, width = "100%", height = "100%", align = "center", justify = "center", gap = 22, dir = "row", bg = "#04060c90", children = kids }) world.timeScale(0.05) world.sound("pick", { pitch = 0.7 })
		local done = false local function take(i) if done then return end done = true set[i][3](h) world.ui.set("pick", nil) world.timeScale(1) world.sound("pick") W.picking = false end W.take = take
		local f f = world.on("ui", function(s, id) if s == "pick" then world.off("ui", f) take(tonumber(id:sub(2))) end end) world.onUpdate(function() if done then return false end for i = 1, 3 do if input.pressed(tostring(i)) then take(i) end end end)
	end
	world.run(function() wait(1.2)
		while hero.alive and not h.dead do
			W.n += 1 local n = W.n world.ui.update("hud", "wave", { text = `WAVE {n}` }) big(if n % 4 == 0 then "RIOT UNIT INBOUND" else `WAVE {n}`) world.sound("alarm", { volume = 0.5 }) wait(1.1)
			local husks, seekers = 6 + n * 4, math.max(0, n * 2 - 2) if n % 4 == 0 then spawn("brute") end
			while (husks > 0 or seekers > 0) and not h.dead do if W.live < 26 + n * 2 then if seekers > 0 and r:chance(0.3) then seekers -= 1 spawn("seeker") elseif husks > 0 then husks -= 1 spawn("husk") else seekers -= 1 spawn("seeker") end end wait(math.max(0.12, 0.55 - n * 0.03)) end
			waitUntil(function() return W.live <= 0 or h.dead end) if h.dead then break end big("CLEAR", 1) wait(1) choose() waitUntil(function() return not W.picking end) wait(0.5)
		end
		big(`FLATLINED\n{W.score}`, 5) wait(4.5) world.load("city")
	end)
end
return W
