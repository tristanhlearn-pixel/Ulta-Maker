# Story: conversations, quests, languages

## Conversations
`talks/<name>.luau` lists parts by name. `world.talk("name", { with = entity, onDone = fn })` starts one; while it runs, `world.talking` is set, so player scripts should wait for it.
```lua file=talks/mira_doc.luau
return {
	start = "hello",                                                       -- or a function returning a name
	hello = { who = "Mira", text = "You came back. I did not think anybody would.", options = {
		{ "What happened here?", to = "storm", once = true },               -- once: gone after it was asked
		{ "I have your key.", to = "key", when = function() return world.facts.has_key end },
		{ "Goodbye." },                                                     -- without `to` the talk ends
	} },
	storm = { { "Mira", "The storm took the bridge." }, { "Mira", "And my key with it." }, to = "hello",
		run = function() world.quest("key_doc") end },                      -- runs as the part begins
	key = { who = "Mira", text = "Wonderful! Take this.", run = function() world.quest("key_doc"):done("find") end },
}
```
Keys 1 to 9, arrows, mouse and controller choose; `use` goes on. A line may have `sound` (its voice). `text` may be a function. Events: `talk` (name, part), `talk choice` (name, part, number), `talk done`.

## Quests and facts
`world.facts` is a table for what the story remembers, kept from scene to scene. Quests show in the corner and announce themselves.
```lua file=quests/key_doc.luau
return { title = "The lost key", text = "Mira needs it to light the lamp.", goals = { { "find", "Find the key" }, { "coins", "Collect coins", 3 } } }
```
```lua run
local q = world.quest("key_doc")                                          -- starts it, or gives the one that runs
q:add("coins", 2)
q:add("coins"):done("find")                                               -- all goals met: finished by itself
assert(q.state == "done")
world.on("quest", function(id, state) end)                                -- open, done or failed (q:fail())
world.facts.has_key = true
local all = world.story()                                                 -- facts and quests, for a save; world.story(all) puts them back
assert(all.facts.has_key and all.quests[1].id == "key_doc")
local t = world.talk("mira_doc")
assert(world.talking == t and t.partName == "hello")
t:stop()
```
Restarting a scene takes facts and quests back to where they were when it began.

## Languages
A file per language is all it takes: whatever is shown through the interface, subtitles, conversations and quests is looked up in it by the original text, and the settings menu offers the choice.
```lua file=lang/de.luau
return { _name = "Deutsch", ["The lost key"] = "Der verlorene Schlüssel", ["Goodbye."] = "Leb wohl.", ["{n} coins left"] = "Noch {n} Münzen", ["Resume"] = "Weiter" }
```
```lua run
world.language("de")
assert(tr("{n} coins left", { n = 3 }) == "Noch 3 Münzen")                 -- for texts put together in code
world.language("")                                                        -- the original again
```
After playing in a language, `exec` `world._untranslated()` lists what had no translation. Letters missing from the built-in fonts need a `.ttf` in the game's `fonts/`.
