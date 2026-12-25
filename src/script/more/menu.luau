-- What every game has without asking: settings, a pause menu, keys the player can change, saves and subtitles.
-- Escape or Start opens the menu. In game.luau `menu = false` leaves it out, `menu = { accent = "#48c0ff",
-- save = function() return data end, load = function(data) end }` colours it and adds save slots, and
-- `controls = { { "W A S D", "Move" }, { "jump", "Jump" } }` fills its controls page.
local I = ...
local E, menu, any, input = I.E, I.menu, I.any, I.input
local settings = world.settings

---------------------------------------------------------------- keys
local words = {
	Mouse1 = "Left click", Mouse2 = "Right click", Mouse3 = "Middle click", Mouse4 = "Mouse back", Mouse5 = "Mouse forward", Escape = "Esc", Up = "Up arrow", Down = "Down arrow", Left = "Left arrow", Right = "Right arrow",
	Ctrl = "Ctrl", Backquote = "`", Minus = "-", Equals = "=", Comma = ",", Period = ".", Slash = "/", LBracket = "[", RBracket = "]", Semicolon = ";", RShift = "Right shift",
	PadA = "A", PadB = "B", PadX = "X", PadY = "Y", PadLB = "LB", PadRB = "RB", PadLT = "LT", PadRT = "RT", PadStart = "Start", PadSelect = "Select", PadUp = "D-pad up", PadDown = "D-pad down", PadLeft = "D-pad left", PadRight = "D-pad right", PadL3 = "Left stick press", PadR3 = "Right stick press",
}
local function isPad(k) return string.sub(k, 1, 3) == "Pad" end
local function bound(action)
	local l = input._keys[action] or input.actions[action] or I.defaults[action]
	return if type(l) == "string" then { l } else l
end
-- "keys" or "pad", whichever the player touched last.
input.device = "keys"
-- What to press for an action, on the device in use: "Space", "Left click", "A".
function input.name(action, device)
	local l = bound(action)
	if not l then return words[action] or action end
	local pad = (device or input.device) == "pad"
	for _, k in l do if isPad(k) == pad then return words[k] or k end end
	return words[l[1]] or l[1] or "nothing"
end
-- Gives an action another key. The same key on another action goes to that one's old key.
function input.bind(action, key)
	local l = bound(action) or error(`there is no action called "{action}"`, 2)
	local old
	local new = { key }
	for _, k in l do if isPad(k) ~= isPad(key) then table.insert(new, k) elseif not old then old = k end end
	for other in table.clone(I.defaults) do if other ~= action and menu.mine[other] then local o = bound(other) local i = table.find(o, key) if i then o = table.clone(o) o[i] = old or key settings.keys[other] = o end end end
	for other in input.actions do if other ~= action and menu.mine[other] then local o = bound(other) local i = table.find(o, key) if i then o = table.clone(o) o[i] = old or key settings.keys[other] = o end end end
	settings.keys[action] = new
	world.emit("keys changed", action)
end
local since, last = {}, {}
-- Seconds an action has been held down; 0 when it is not.
function input.held(n) return since[n] or (if any(n, 0) then world.dt else 0) end
-- True once if the action was pressed within the last moments. Forgives a jump pressed just before landing.
function input.buffered(n, within)
	if not last[n] then last[n] = -9 end
	if any(n, 1) then last[n] = world.time end
	if world.time - last[n] <= (within or 0.15) then last[n] = -9 return true end
	return false
end
-- True once if the action is pressed twice in quick succession.
local taps = {}
function input.double(n, within)
	if not any(n, 1) then return false end
	local t = taps[n]
	taps[n] = world.time
	if t and world.time - t <= (within or 0.3) then taps[n] = nil return true end
	return false
end
table.insert(I.before, function(dt)
	for n in last do if any(n, 1) then last[n] = world.time end end
	for _, set in { I.defaults, input.actions } do for n in set do since[n] = if any(n, 0) then (since[n] or 0) + dt else nil end end
	if E.padUsed() then input.device = "pad" elseif E.anyKey() or vector.magnitude((E.mouse())) > 3 then input.device = "keys" end
end)

---------------------------------------------------------------- settings
local function applySettings()
	E.volumes(I.loud() * settings.volume, settings.music)
	E.quality(settings.quality)
	E.smoothing(settings.smoothing)
	E.window(settings.fullscreen, settings.vsync)
	input._keys = settings.keys
	I.pickLanguage()
end
local function saveSettings() E.save("_settings", settings) applySettings() end

---------------------------------------------------------------- the menu
local drawMenu
local function closeMenu()
	menu.open, menu.waiting = false, nil
	world.ui.set("__menu", nil)
	E.menu(false)
	if input._grabbed then E.grabMouse(true) end
end
function I.openMenu()
	menu.open, menu.page, menu.at = true, "main", 1
	E.menu(true)
	E.grabMouse(false)
	drawMenu()
end
local function slider(id, text, min, max, step, show)
	return { id = id, text = text, value = function() return show(settings[id]) end, part = function() return (settings[id] - min) / (max - min) end, turn = function(d) settings[id] = math.clamp(math.round((settings[id] + d * step) / step) * step, min, max) saveSettings() end }
end
local function toggle(id, text) return { id = id, text = text, value = function() return if settings[id] then "On" else "Off" end, turn = function() settings[id] = not settings[id] saveSettings() end } end
-- `first` is the number that stands for the first name.
local function choice(id, text, names, first) return { id = id, text = text, value = function() return names[settings[id] - first + 1] or "?" end, turn = function(d) settings[id] = (settings[id] - first + d) % #names + first saveSettings() end } end
local function percent(v) return `{math.round(v * 100)}%` end
local function page(name) return function() menu.page, menu.at = name, 1 drawMenu() end end
local slots = 5
local function slotInfo(i)
	for _, s in E.saves() do if s[1] == `slot{i}` then
		local t = tonumber(s[2])
		return if t < 60 then "just now" elseif t < 3600 then `{math.floor(t / 60)} min ago` elseif t < 86400 then `{math.floor(t / 3600)} h ago` else os.date("%d %b %H:%M", os.time() - t)
	end end
	return nil
end
local function menuRows()
	local back = { id = "back", text = "Back", go = page("main") }
	if menu.page == "settings" then
		local r = {
			slider("volume", "Volume", 0, 1, 0.05, percent), slider("music", "Music", 0, 1, 0.05, percent), slider("sensitivity", "Look speed", 0.2, 3, 0.1, percent), toggle("invert", "Invert up and down"),
			choice("quality", "Graphics", { "Low", "Medium", "High", "Ultra" }, 1), choice("smoothing", "Edge smoothing", { "Automatic", "Off", "Fast", "Sharp", "Clean", "Smooth" }, 0),
			slider("shake", "Screen shake", 0, 1, 0.1, percent), choice("subtitles", "Subtitles", { "Off", "Small", "Medium", "Large" }, 0),
		}
		-- Offered once the game has a translation.
		local langs = E.list("lang")
		if #langs > 0 then
			table.insert(langs, 1, "")
			local function name(l) return if l == "" then menu.language or "Original" else (E.load("lang", l)._name or string.upper(l)) end
			table.insert(r, { id = "language", text = "Language", value = function() return name(settings.language) end, turn = function(d) world.language(langs[((table.find(langs, settings.language) or 1) - 1 + d) % #langs + 1]) saveSettings() end })
		end
		if E.host() == "window" then table.insert(r, toggle("fullscreen", "Full screen")) table.insert(r, toggle("vsync", "Vertical sync")) end
		table.insert(r, back)
		return r
	elseif menu.page == "controls" then
		local r = {}
		for i, c in menu.list do
			if c.action then table.insert(r, { id = `key{i}`, text = c.text, small = true, value = function() return if menu.waiting == c.action then "Press a key" else input.name(c.action) end, go = function() menu.waiting = c.action drawMenu() end })
			else table.insert(r, { id = `key{i}`, text = c.text, small = true, plain = true, value = function() return c.key end }) end
		end
		if next(settings.keys) then table.insert(r, { id = "defaults", text = "Put all keys back", small = true, go = function() settings.keys = {} saveSettings() drawMenu() end }) end
		table.insert(r, back)
		return r
	elseif menu.page == "save" or menu.page == "load" then
		local r = {}
		for i = 1, slots do
			local at = slotInfo(i)
			table.insert(r, { id = `slot{i}`, text = `Slot {i}`, value = function() return at or "empty" end, plain = menu.page == "load" and not at, go = function()
				if menu.page == "save" then
					local ok, data = I.guard("menu.save", menu.save)
					if ok and data ~= nil then I.guard("saving", world.save, `slot{i}`, data) end
					drawMenu()
				elseif at then
					local data = world.loadSave(`slot{i}`)
					closeMenu()
					if data ~= nil then I.guard("menu.load", menu.load, data) end
				end
			end })
		end
		table.insert(r, back)
		return r
	end
	local r = { { id = "resume", text = "Resume", go = closeMenu } }
	if menu.save then table.insert(r, { id = "save", text = "Save", go = page("save") }) end
	if menu.load then table.insert(r, { id = "load", text = "Load", go = page("load") }) end
	table.insert(r, { id = "restart", text = "Restart", go = function() closeMenu() world.load(world._scene) end })
	if #menu.list > 0 then table.insert(r, { id = "controls", text = "Controls", go = page("controls") }) end
	table.insert(r, { id = "settings", text = "Settings", go = page("settings") })
	table.insert(r, { id = "quit", text = if E.host() == "editor" then "Back to the editor" else "Quit", go = E.quit })
	return r
end
function drawMenu()
	local list = {}
	table.insert(list, { text = if menu.page == "main" then menu.title else string.upper(menu.page), size = 62, font = "title", color = "#ffffff" })
	table.insert(list, { width = 56, height = 4, bg = menu.accent, radius = 2, margin = 4 })
	local rows = menuRows()
	-- A long list becomes tighter instead of leaving the screen.
	local tight = #rows > 11
	for i, r in rows do
		local on = i == menu.at and not r.plain
		local kids = { { text = r.text, size = if r.small then 19 else 22, color = if on then "#ffffff" elseif r.plain then "#8a909c" else "#c4c8d0" } }
		if r.value then
			local right = {}
			if r.part then
				table.insert(right, { id = r.id .. "-", button = true, width = 30, height = 30, radius = 6, align = "center", justify = "center", bg = "#ffffff14", hover = "#ffffff33", children = { { text = "-", size = 20 } } })
				table.insert(right, { width = 90, height = 5, radius = 3, bg = "#ffffff22", value = r.part(), fill = menu.accent })
				table.insert(right, { id = r.id .. "+", button = true, width = 30, height = 30, radius = 6, align = "center", justify = "center", bg = "#ffffff14", hover = "#ffffff33", children = { { text = "+", size = 20 } } })
			end
			table.insert(right, { width = if r.small or r.go then 190 else 100, align = "end", dir = "column", children = { { text = r.value(), size = if r.small then 17 else 19, font = if r.small then "bold" else nil, color = if menu.waiting and r.value() == "Press a key" then menu.accent elseif r.plain then "#aab0bb" else "#ffffff" } } })
			table.insert(kids, { dir = "row", align = "center", gap = 9, children = right })
		end
		table.insert(list, { id = r.id, button = not r.plain, dir = "row", align = "center", justify = "between", width = 470, height = if r.small or tight then 38 else 50, padding = if r.small or tight then 9 else 14, radius = 8, border = 1, borderColor = if on then menu.accent else "#00000000", bg = if on then "#ffffff18" else "#ffffff08", hover = "#ffffff26", children = kids })
	end
	world.ui.set("__menu", { left = 0, top = 0, width = "100%", height = "100%", bg = "#06080cd8", children = { { left = "8%", top = 0, height = "100%", dir = "column", justify = "center", gap = if #rows > 9 then 5 else 9, children = list } } })
end
-- Runs instead of the game while the menu is open.
function I.menuTick()
	if not menu.open then return end
	if menu.waiting then
		local k = E.anyKey()
		E.uiClicks()
		if not k then return end
		if k ~= "Escape" and k ~= "PadStart" then input.bind(menu.waiting, k) saveSettings() end
		menu.waiting = nil
		drawMenu()
		return
	end
	local rows = menuRows()
	menu.at = math.min(menu.at, #rows)
	local now = rows[menu.at]
	local function step(d)
		repeat menu.at = (menu.at - 1 + d) % #rows + 1 until not rows[menu.at].plain
		drawMenu()
	end
	for _, c in E.uiClicks() do
		if c[1] ~= "__menu" then continue end
		for i, r in rows do
			if c[2] == r.id then menu.at = i if r.go then r.go() elseif r.turn and not r.part then r.turn(1) drawMenu() else drawMenu() end return end
			if c[2] == r.id .. "-" or c[2] == r.id .. "+" then menu.at = i r.turn(if string.sub(c[2], -1) == "+" then 1 else -1) drawMenu() return end
		end
	end
	-- The menu's own keys stay what they are, whatever the player has done to the game's.
	if E.key("Escape", 1) or E.key("PadStart", 1) or E.key("PadB", 1) then if menu.page == "main" then closeMenu() else page("main")() end return end
	if E.key("Up", 1) or E.key("W", 1) or E.key("PadUp", 1) then step(-1) elseif E.key("Down", 1) or E.key("S", 1) or E.key("PadDown", 1) then step(1) end
	local d = (if E.key("Right", 1) or E.key("D", 1) or E.key("PadRight", 1) then 1 else 0) - (if E.key("Left", 1) or E.key("A", 1) or E.key("PadLeft", 1) then 1 else 0)
	if d ~= 0 and now.turn then now.turn(d) drawMenu() end
	if E.key("Enter", 1) or E.key("Space", 1) or E.key("PadA", 1) then if now.go then now.go() elseif now.turn and not now.part then now.turn(1) drawMenu() end end
end
-- The controls page, from what game.luau says. A key named there belongs to an action where one uses it, and
-- can then be changed by the player.
local function controls(g)
	local out, mine = {}, {}
	local function put(action, text) if not mine[action] then mine[action] = true table.insert(out, { action = action, text = text }) end end
	local by = {}
	for _, set in { I.defaults, g.input or {} } do for a, l in set do for _, k in if type(l) == "string" then { l } else l do by[string.lower(words[k] or k)] = a by[string.lower(k)] = a end end end
	for _, c in g.controls or {} do
		local k, text = tostring(c[1]), tostring(c[2])
		local low = string.lower(k)
		if low == "w a s d" or low == "wasd" then
			for _, a in { { "forward", "forward" }, { "back", "back" }, { "left", "left" }, { "right", "right" } } do put(a[1], `{text}: {a[2]}`) end
		elseif I.defaults[k] or (g.input or {})[k] then put(k, text)
		elseif by[low] then put(by[low], text)
		else table.insert(out, { key = k, text = text }) end
	end
	if not g.controls then for a in g.input or {} do put(a, (string.gsub(a, "^%l", string.upper))) end end
	menu.list, menu.mine = out, mine
end
menu.list, menu.mine = {}, {}
function world._menuStart(g)
	menu.on = g.menu ~= false
	menu.title = string.upper(g.title or "Paused")
	world._title = g.title or ""
	local m = if type(g.menu) == "table" then g.menu else {}
	menu.accent, menu.save, menu.load, menu.language = m.accent or "#ff8a3d", m.save, m.load, m.language
	controls(g)
	-- Tests always run with the same settings.
	if E.host() ~= "test" then
		for k, v in E.loadSave("_settings") or {} do if type(settings[k]) == type(v) then settings[k] = v end end
	end
	applySettings()
end
-- Opens the pause menu from code, for games with a button for it.
function world.pause() if menu.on then I.openMenu() end end

---------------------------------------------------------------- saves
-- Each save keeps the one before it, which is used if the newer one is damaged.
function world.save(name, data) E.save(name, data) end
function world.loadSave(name) return E.loadSave(name) end
function world.deleteSave(name) return E.deleteSave(name) end
-- { { name = "slot1", age = 120 }, ... }, newest first; age in seconds.
function world.saves() local l = {} for _, s in E.saves() do table.insert(l, { name = s[1], age = tonumber(s[2]) }) end return l end

---------------------------------------------------------------- words on the screen
local said = {}
local sizes = { 20, 26, 34 }
-- One line of speech, as the player wants it: the same look everywhere, in the size chosen in the settings.
function I.words(who, text)
	local size = sizes[settings.subtitles]
	if not size then return nil end
	local words = { { text = text, size = size, color = "#ffffff", textAlign = "center", maxWidth = 860 } }
	if who then table.insert(words, 1, { text = who, size = size, font = "bold", color = menu.accent or "#ffb25c" }) end
	return { dir = "row", bg = "#000000b4", radius = 6, padding = size * 0.36, maxWidth = 1000, gap = 10, align = "center", children = words }
end
local function showSaid()
	local rows = {}
	for _, s in said do local w = I.words(s.who, s.text) if w then table.insert(rows, w) end end
	world.ui.set("__say", if #rows > 0 then { left = 0, bottom = "7%", width = "100%", dir = "column", align = "center", gap = 5, children = rows } else nil)
end
-- world.say("Mira", "Behind you!") or world.say(nil, "[thunder]"): a subtitle that stays long enough to be read.
-- Returns its length in seconds. Options: time, sound (its voice), at (an entity or point the sound comes from).
function world.say(who, text, o)
	o = o or {}
	I.check("say options", o, I.set("time", "sound", "at"))
	text = tostring(text)
	local t = o.time or math.max(1.6, 0.9 + #text / 16)
	table.insert(said, { who = who, text = text, till = world.time + t })
	if #said > 3 then table.remove(said, 1) end
	if o.sound then world.sound(o.sound, { pos = if type(o.at) == "vector" then o.at else nil, parent = if type(o.at) == "table" then o.at else nil }) end
	showSaid()
	return t
end
table.insert(I.before, function()
	local n = #said
	for i = n, 1, -1 do if world.time >= said[i].till then table.remove(said, i) end end
	if #said ~= n then showSaid() end
end)
table.insert(I.clear, function() table.clear(said) end)
