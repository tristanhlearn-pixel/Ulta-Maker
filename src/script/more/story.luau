-- Languages, conversations and quests, all as plain text.
local I = ...
local E, input, menu = I.E, I.input, I.menu
local settings = world.settings

---------------------------------------------------------------- languages
-- lang/de.luau returns { ["Play"] = "Spielen", ["{n} coins"] = "{n} Münzen" }. Everything shown through the
-- interface, subtitles and conversations is looked up there by itself; tr() is for texts put together in code.
local words, missing = nil, {}
settings.language = ""
local function pick()
	local l = settings.language
	words = nil
	if l ~= "" and table.find(E.list("lang"), l) then words = E.load("lang", l) end
	if I.showQuests then I.showQuests() end
end
local function look(s)
	if not words then return s end
	local w = words[s]
	if w == nil and string.find(s, "%a%a") then missing[s] = true end
	return w or s
end
function tr(text, values)
	local s = look(tostring(text))
	return if values then (string.gsub(s, "{(%w+)}", function(k) local v = values[k] return if v == nil then nil else tostring(v) end)) else s
end
_G.tr = tr
local function each(t)
	local out = table.clone(t)
	if type(t.text) == "string" then out.text = look(t.text) end
	if t.children then out.children = {} for i, c in t.children do out.children[i] = each(c) end end
	if t.text == nil and t.children == nil then for i, c in t do if type(i) == "number" and type(c) == "table" then out[i] = each(c) end end end
	return out
end
local set, update = world.ui.set, world.ui.update
function world.ui.set(name, t) set(name, if words and t then each(t) else t) end
function world.ui.update(name, id, t) if words and type(t.text) == "string" then t = table.clone(t) t.text = look(t.text) end update(name, id, t) end
-- world.language("de") changes it, world.language() tells it. The settings menu offers whatever lang/ holds.
function world.language(l) if l ~= nil then settings.language = l pick() world.emit("language", l) end return settings.language end
I.pickLanguage = pick
-- Texts that were shown and have no translation in the present language.
function world._untranslated() local l = {} for s in missing do table.insert(l, s) end table.sort(l) return l end

---------------------------------------------------------------- what the story remembers
-- world.facts.door_open = true. Kept from scene to scene; world.story() returns all of it for a save, and
-- world.story(saved) puts it back.
world.facts = {}
local quests, order, quiet = {}, {}, false
function world.story(saved)
	if saved then
		quiet = true
		table.clear(world.facts) table.clear(quests) table.clear(order)
		for k, v in saved.facts or {} do world.facts[k] = v end
		for _, q in saved.quests or {} do local x = world.quest(q.id, q.def) x.count = table.clone(q.count) x.state = q.state end
		quiet = false
		I.showQuests()
		return
	end
	local l = {}
	for _, id in order do local q = quests[id] table.insert(l, { id = id, def = { title = q.title, text = q.text, goals = q.goals }, count = table.clone(q.count), state = q.state }) end
	return { facts = table.clone(world.facts), quests = l }
end

-- Beginning a scene again also takes the story back to where it was when the scene first began.
local snapshot
function world._turn(name)
	if name == world._scene and snapshot then world.story(snapshot) end
	snapshot = world.story()
end

---------------------------------------------------------------- quests
-- world.quest("key", { title = "The lost key", goals = { { "find", "Find the key" }, { "coins", "Collect coins", 5 } } })
-- starts it, or quests/key.luau holds the table. Later: world.quest("key"):add("coins"), :done("find"), :fail().
-- It finishes by itself when all goals are met; world.on("quest", function(id, state) end) hears of every change.
local Quest = {}
Quest.__index = Quest
local toast
function I.showQuests()
	local list = {}
	for _, id in order do
		local q = quests[id]
		if q.state ~= "open" or q.hidden then continue end
		local kids = { { text = tr(q.title), size = 22, font = "bold", color = menu.accent or "#ffb25c", shadow = true } }
		if q.text then table.insert(kids, { text = tr(q.text), size = 17, color = "#d4d8e0", shadow = true, maxWidth = 330 }) end
		for _, g in q.goals do
			local n, need = q.count[g[1]] or 0, g[3] or 1
			table.insert(kids, { text = (if n >= need then "+ " else "- ") .. tr(g[2]) .. (if need > 1 then ` {n}/{need}` else ""), size = 18, color = if n >= need then "#8a93a0" else "#ffffff", shadow = true, maxWidth = 330 })
		end
		table.insert(list, { dir = "column", gap = 3, children = kids })
	end
	set("__quests", if #list > 0 and not world.playing then { right = 28, top = 90, dir = "column", gap = 16, width = 340, children = list } else nil)
end
local function tell(text, q)
	toast = { till = world.time + 3.2 }
	set("__toast", { left = 0, top = "16%", width = "100%", dir = "column", align = "center", gap = 4, children = { { text = tr(text), size = 17, color = "#c8ccd4", shadow = true }, { text = tr(q.title), size = 38, font = "title", color = "#ffffff", shadow = true } } })
end
function world.quest(id, def)
	local q = quests[id]
	if q and def == nil then return q end
	if not q then
		def = def or E.load("quests", id)
		I.check(`quest "{id}"`, def, I.set("title", "text", "goals", "hidden", "onDone"))
		q = setmetatable({ id = id, title = def.title or id, text = def.text, goals = def.goals or {}, count = {}, state = "open", hidden = def.hidden, onDone = def.onDone }, Quest)
		quests[id] = q
		table.insert(order, id)
		if not q.hidden and not quiet then tell("New task", q) end
		if not quiet then world.emit("quest", id, "open") end
		I.showQuests()
	end
	return q
end
local function goal(q, name)
	for _, g in q.goals do if g[1] == name then return g end end
	local l = {} for _, g in q.goals do table.insert(l, g[1]) end
	error(E.unknown(`quest "{q.id}" goal`, name, l), 3)
end
function Quest:add(name, n)
	local g = goal(self, name)
	if self.state ~= "open" then return self end
	self.count[name] = math.clamp((self.count[name] or 0) + (n or 1), 0, g[3] or 1)
	world.emit("quest goal", self.id, name, self.count[name])
	local all = true
	for _, x in self.goals do if (self.count[x[1]] or 0) < (x[3] or 1) then all = false end end
	if all then self:finish() end
	I.showQuests()
	return self
end
function Quest:done(name) local g = goal(self, name) return self:add(name, g[3] or 1) end
function Quest:finish()
	if self.state ~= "open" then return self end
	self.state = "done"
	if not self.hidden then tell("Done", self) end
	if self.onDone then I.guard(`quest "{self.id}"`, self.onDone, self) end
	world.emit("quest", self.id, "done")
	I.showQuests()
	return self
end
function Quest:fail() if self.state == "open" then self.state = "failed" if not self.hidden then tell("Failed", self) end world.emit("quest", self.id, "failed") I.showQuests() end return self end
table.insert(I.before, function() if toast and world.time > toast.till then toast = nil world.ui.set("__toast", nil) end end)

---------------------------------------------------------------- conversations
-- talks/<name>.luau: { start = "hello", hello = { who = "Mira", text = "...", options = { { "Why?", to = "why" }, { "Bye" } } },
-- why = { { "Mira", "Because." }, { "You", "I see." }, to = "hello" } }. world.talk("mira", { with = entity }).
local Talk = {}
Talk.__index = Talk
local partKeys = I.set("who", "text", "options", "to", "run", "when", "sound")
local optionKeys = I.set("to", "when", "run", "once")
local function lines(self, p) -- one part as a list of { who, text }
	local l = {}
	for _, x in p do if type(x) == "table" and type(x[1]) == "string" and x[2] ~= nil then table.insert(l, { who = x[1], text = x[2], sound = x.sound }) end end
	if #l == 0 and p.text then l[1] = { who = p.who, text = p.text, sound = p.sound } end
	return l
end
local function value(self, v) if type(v) == "function" then local ok, r = I.guard(`talks/{self.name}`, v, self) return if ok then r else nil end return v end
local function draw(self)
	local kids = {}
	local x = self.lines[self.line]
	local full = tr(value(self, x.text) or "")
	self.full = full
	if x.who then table.insert(kids, { text = tr(x.who), size = 21, font = "bold", color = menu.accent or "#ffb25c" }) end
	-- Letters come one after the other; cutting between bytes would break an accent in two.
	local n = math.min(math.floor(self.shown), utf8.len(full) or #full)
	local cut = utf8.offset(full, n + 1)
	table.insert(kids, { text = string.sub(full, 1, (cut or #full + 1) - 1), size = ({ 21, 24, 30 })[settings.subtitles] or 24, color = "#ffffff" })
	if self:ready() and self.options then
		for i, o in self.options do table.insert(kids, { id = `o{i}`, button = true, dir = "row", padding = 9, radius = 6, bg = if i == self.at then "#ffffff2a" else "#ffffff0c", hover = "#ffffff33", border = 1, borderColor = if i == self.at then menu.accent or "#ffb25c" else "#00000000", children = { { text = `{i}   {tr(value(self, o[1]))}`, size = 20, color = "#ffffff" } } }) end
	elseif self:ready() then table.insert(kids, { text = `[{input.name("use")}]`, size = 15, color = "#9aa2ae" }) end
	set("__talk", { left = 0, bottom = "5%", width = "100%", dir = "column", align = "center", children = { { width = 860, bg = "#080a0ee0", radius = 12, padding = 24, gap = 9, dir = "column", children = kids } } })
end
function Talk:ready() return self.shown >= (utf8.len(self.full or "") or 0) end
function Talk:go(name)
	if name == nil then return self:stop() end
	local p = self.def[name]
	if type(p) ~= "table" then local l = {} for k, v in self.def do if type(v) == "table" then table.insert(l, k) end end error(E.unknown(`talks/{self.name}`, name, l), 2) end
	for k in p do if type(k) == "string" and not partKeys[k] then error(E.unknown(`talks/{self.name} "{name}"`, k, { "who", "text", "options", "to", "run", "when", "sound" }), 2) end end
	self.part, self.partName, self.line, self.shown, self.at, self.full = p, name, 1, 0, 1, nil
	if p.run then value(self, p.run) end
	if world.talking ~= self then return end
	self.lines = lines(self, p)
	if #self.lines == 0 then return self:go(p.to) end
	self.options = nil
	world.emit("talk", self.name, name)
	self:line_()
end
function Talk:line_()
	local x = self.lines[self.line]
	self.shown, self.full = 0, nil
	if x.sound then world.sound(x.sound, { parent = self.with }) end
	-- Choices belong to the last line.
	if self.line == #self.lines and self.part.options then
		local l = {}
		for _, o in self.part.options do
			for k in o do if type(k) == "string" and not optionKeys[k] then error(E.unknown(`talks/{self.name} option`, k, { "to", "when", "run", "once" }), 2) end end
			if (o.when == nil or value(self, o.when)) and not (o.once and self.used[o]) then table.insert(l, o) end
		end
		self.options = if #l > 0 then l else nil
	end
	draw(self)
end
function Talk:choose(i)
	local o = self.options and self.options[i]
	if not o then return end
	self.used[o] = true
	world.emit("talk choice", self.name, self.partName, i)
	if o.run then value(self, o.run) end
	if world.talking == self then self:go(o.to) end
end
function Talk:next()
	if not self:ready() then self.shown = 1e6 draw(self) return end
	if self.line < #self.lines then self.line += 1 self:line_() return end
	if self.options then return end
	self:go(self.part.to)
end
function Talk:stop()
	if world.talking ~= self then return end
	world.talking = nil
	world.ui.set("__talk", nil)
	if self.grabbed then input.grab(true) end
	if self.onDone then I.guard("talk onDone", self.onDone, self) end
	world.emit("talk done", self.name)
end
local used = {}
function world.talk(what, o)
	o = o or {}
	I.check("talk options", o, I.set("with", "onDone", "from"))
	if world.talking then world.talking:stop() end
	local def = if type(what) == "table" then what else E.load("talks", what)
	local name = if type(what) == "table" then "inline" else what
	used[def] = used[def] or {}
	local t = setmetatable({ def = def, name = name, with = o.with, onDone = o.onDone, used = used[def], grabbed = input._grabbed, began = world.frame }, Talk)
	world.talking = t
	if t.grabbed then input.grab(false) end
	t:go(o.from or value(t, def.start) or error(`talks/{name}: \`start\` names the first part`, 2))
	return t
end
table.insert(I.before, function(dt)
	local t = world.talking
	if not t then return end
	if t.with and not t.with.alive then t:stop() return end
	if not t:ready() then t.shown += dt * 45 draw(t) end
	-- The key that began the conversation must not also skip its first line.
	if world.frame == t.began then return end
	local list = t:ready() and t.options
	if list then
		for i = 1, math.min(#list, 9) do if E.key(tostring(i), 1) then t:choose(i) return end end
		local d = (if I.any("back", 1) or E.key("PadDown", 1) then 1 else 0) - (if I.any("forward", 1) or E.key("PadUp", 1) then 1 else 0)
		if d ~= 0 then t.at = (t.at - 1 + d) % #list + 1 draw(t) end
		if I.any("use", 1) or E.key("Enter", 1) or E.key("Space", 1) or E.key("PadA", 1) then t:choose(t.at) end
	elseif I.any("use", 1) or E.key("Enter", 1) or E.key("Space", 1) or E.key("Mouse1", 1) or E.key("PadA", 1) then t:next() end
end)
table.insert(I.after, function()
	-- Clicks on answers arrive as events of the interface.
	local t = world.talking
	if t and t._click then local i = t._click t._click = nil t:choose(i) end
end)
function I.clicked(screen, id) if screen == "__talk" and world.talking then world.talking._click = tonumber(string.sub(id, 2)) end end
table.insert(I.clear, function() world.talking, toast = nil, nil I.showQuests() end)
