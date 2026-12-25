# Ultra Maker needs checks and polish next

*Update: all eleven additions listed below, and the plain-text dialogue and quests after them, have been built since this was written. The descriptions of what Ultra Maker lacks are how it was before.*

**Ultra Maker already has most of the big features people praise in Unreal and Unity. What it lacks is mostly the checking and finishing around them.** People choose Unreal for Blueprints (building game logic by joining boxes), for light that updates at once and for very detailed models. They choose Unity for reusable objects, sliders they can move while the game runs, and a huge asset store. When Claude or another AI is connected to either engine, users value one loop most: run the game, read the errors, look at it, fix it. Ultra Maker has that loop, plus live light, weather, cutscenes and multiplayer. I would add three things first: a check for floating or overlapping objects, a loading screen that finishes all graphics preparation before play, and a way to keep changes made while playing. This order is my judgement. I found no survey that ranks individual features, and most sources could only be read as search-engine extracts, not as full pages.

## People love the features that end a wait

The evidence has limits. Reddit could not be reached, the praise for Unity comes largely from forum threads of 2010 to 2018, and several Unreal quotes come from interviews Epic published itself. Quotes below are worded as the search extracts showed them. The section on AI stands on firmer ground: many of its project pages could be read in full, though the UnityBench, SimWorlds and 3D GameDev Arena papers could not. Both engines are still the two most used: in a November 2026 industry survey, **35% used Unreal and 28% Unity** ([GDC](https://gdconf.com/state-of-the-game-industry-november-2026/)).

**Blueprints is the feature Unreal users name first**, because people who cannot program can build real game logic with it. The makers of *Clair Obscur: Expedition 33* had only four programmers and built 95% of the game that way ([Game Developer](https://www.gamedeveloper.com/programming/clair-obscur-expedition-33-was-built-95-percent-with-unreal-blueprints)). Lumen, which bounces light around a scene live, comes next; their lead programmer called it "a game changer for us" ([Epic](https://www.unrealengine.com/developer-interviews/inside-the-development-journey-of-clair-obscur-expedition-33)). Reviewers also single out Nanite, which displays extremely detailed models without hand-made simpler copies ([G2](https://www.g2.com/products/unreal-engine)). Free scanned models matter too: one user called them "a major reason why developers choose the platform" ([Epic forum](https://forums.unrealengine.com/t/upcoming-changes-to-quixel-related-to-fabs-launch-in-october/2024362)).

**Unity users praise the everyday routine more than the graphics.** They build an object from parts, save it as a "prefab" (a reusable master copy), press Play and adjust values until it feels right ([Unity Forum](https://forum.unity.com/threads/your-favourite-feature-of-unity.383132/)). The Asset Store was the most common favourite across several threads ([Unity Discussions](https://discussions.unity.com/t/what-is-your-favorite-part-about-unity-as-a-whole/656224)). What sells there shows what is missing from Unity itself: better value panels, smooth motion, saving, dialogue and "game feel" kits ([Asset Store](https://assetstore.unity.com/best-selling-tools)).

These favourites share one trait. Each removes a wait: for a programmer, for lighting to be calculated, for art, or for the next test.

## With an AI connected, seeing the result matters most

The engines now expect AI helpers. Epic ships its own connection, using MCP, the common plug that lets an AI operate a program ([Epic](https://dev.epicgames.com/documentation/unreal-engine/unreal-mcp-in-unreal-editor?application_version=5.8)). Unity replaced its first version with a command-line tool ([Unity](https://docs.unity.com/en-us/unity-cli/replace-mcp-server-unity-cli)) and offers a plugin for Claude Code ([Pocket Gamer](https://www.pocketgamer.biz/unity-launches-official-claude-code-plugin-with-29-built-in-engine-skills/)).

**Pictures help, but they are not enough.** In one test on the Godot engine, giving an AI screenshots and video raised its success from 41.1% to 52.0% ([GameDevBench](https://raw.githubusercontent.com/waynchi/gamedevbench/HEAD/README.md)). In a Unity test of 21 AI models, building scenes was the weakest skill, at 44.3%; good models made the right objects but put them in the wrong place or at the wrong size ([UnityBench](https://arxiv.org/html/2610.35980v1)). In Blender, an AI helped by automatic checks for touching and overlapping parts scored 0.98 on the structure of still scenes, against 0.42 for one that relied on pictures ([SimWorlds](https://arxiv.org/html/2607.01766v1)).

**Passing tests does not make a game good.** Two AI-made games with almost equal test scores (59.8 and 59.4) got 25.86 and 69.24 from human voters ([3D GameDev Arena](https://arxiv.org/abs/2611.24073)). Someone, or a second AI, has to play and judge.

**A few strong tools beat many small ones.** One Unity connection with 48 tools used about 23,280 tokens (the small chunks of text an AI reads and pays for) just to describe itself; a six-tool version used about 915 ([project notes](https://raw.githubusercontent.com/Vangardo/unity-mcp-efficient/HEAD/README.md)). Users also report editors that hang ([Hacker News](https://news.ycombinator.com/item?id=47227078)) and commands that claim success but change nothing ([Unreal field notes](https://raw.githubusercontent.com/chongdashu/unreal-5.9-skill/main/.claude/skills/unreal-5-9/SKILL.md)).

Ultra Maker's design fits these lessons. It has seven tools, stores games as readable text, needs no open window and keeps every earlier state of a game.

## Ultra Maker already covers most of the big names

This table compares the README, the manual and parts of the source code with the loved features. I did not run Ultra Maker or time it against either engine.

| Loved feature | Ultra Maker today | Verdict |
|---|---|---|
| Live bounced light (Lumen) | On by default; fine detail to 32 m around the camera, coarse to 128 m | Covered |
| Quick changes without long rebuilds | Text files reload by themselves; the scene restarts | Covered |
| Running, seeing and testing by AI | `look`, `play`, `inspect` and `files` | Covered |
| Undo and history | Every state is kept and can be restored | Covered |
| Effects (Niagara, Unity particles) | Layered effects, over a hundred ready-made materials, effects, filters and sounds | Covered |
| Animation tools | State machines, layers, limb adjustment (IK), ragdolls | Covered |
| Multiplayer testing | Host and join; tests can run several players at once | Covered |
| Breaking things (Chaos) | Objects shatter into physical pieces | Basic version |
| Reusable objects (prefabs) | Prefabs and variants; no button to send a change back to the master copy | Partly |
| Cutscenes (Sequencer) | Shots, actors, sound and text on one timeline, written as text | Partly: no visual timeline |
| Very detailed models (Nanite) | Automatic simpler versions at a distance; hidden things are skipped | Partly: not the same technology |
| Worlds filled by rules (PCG) | Plants and rocks follow rules, on terrain only | Partly |
| Smart cameras (Cinemachine) | Six ready-made cameras; the third-person one avoids walls | Partly |
| Visual logic (Blueprints) | You describe it in words and the AI writes it | Different answer |

## Eleven additions, starting with a check for misplaced objects

| Rank | Add this | What you would notice | Modelled on | Evidence |
|---|---|---|---|---|
| 1 | Placement check | The AI is told "this lamp floats 20 cm" or "these crates overlap" | Blender tools, SimWorlds | Strong |
| 2 | Prepare all graphics before play | A progress bar, then no hitches or late-appearing objects | Fix for Unreal's main complaint | Strong |
| 3 | Keep what you tuned | Stop a test and choose which changes to keep; sliders with sensible limits | Unity's Inspector, Unreal's "Keep Simulation Changes" | Strong, partly old |
| 4 | Free asset search | Ask for "a mossy rock" and get one, with its licence noted | Megascans, Asset Store, Poly Haven | Good |
| 5 | One-call game feel | A hit shakes, freezes, flashes and sounds right, with one strength setting | Unity's Feel add-on | Good |
| 6 | Smarter cameras | Smooth changes between cameras; groups stay in frame | Cinemachine | Good |
| 7 | Player comforts | Change any key, several save slots with backups, readable subtitles | Rewired, Easy Save | Good |
| 8 | Measured pictures | Names, a metre grid and a "too dark" warning on the AI's screenshots | Epic's screenshot tool | Moderate |
| 9 | Finish checklist | A second AI scores look, feel and play before the game is called done | Unity's scorecard | Moderate |
| 10 | See the logic run | A simple live picture of what each character is doing and why | Blueprint debugger | Moderate |
| 11 | Hand edits that survive rebuilds | Regenerate a street and keep the bench you moved | Unreal's PCG in 5.8 | Moderate |

**The first three fix gaps I confirmed in the source code.** The editor has a "Drop" button that stands one object on whatever is below, but the AI's scene report gives positions without saying what floats or overlaps. The game window removes its loading screen a few frames after the level is built, without waiting for the graphics card's small programs, called shaders (`src/app.rs`). I have not measured whether that causes visible hitches. The risk is worth removing: in a blog's analysis of about 27,000 Steam reviews, those that mention stutter were negative 42.1% of the time, against 15.8% overall ([jumbojelly](https://jumbojelly.com/shader-compilation-stutter-steam-launch/), method unverified).

As for the third, material, light and sky changes made in a paused test are kept. Changes to script values, such as speed or health, are never saved, and neither are objects moved during a test (`src/studio/mod.rs`). Unity users gave almost 900 votes to a request for exactly this ([Unity Forum](https://forum.unity.com/threads/we-still-cant-save-changes-made-in-play-mode.513509/)).

**Ranks 4 to 7 make games look and feel finished.** Ultra Maker imports common model files but cannot search for them online. Poly Haven is the natural first source: about 2,400 items that are free for any use without credit ([Blender connector notes](https://raw.githubusercontent.com/ahujasid/blender-mcp/HEAD/README.md)). For game feel, an effect can already bundle particles, light, sound and camera shake. A brief freeze, a flash on the thing that was hit, controller rumble and one strength setting for the lot are missing. Ultra Maker's cameras switch instantly and follow one target; Unity's Cinemachine blends between them and has been praised since its launch in 2017 ([Game Designing](https://gamedesigning.org/learn/cinemachine/)). The pause menu has volume, look speed, graphics quality and full screen, but its Controls page only lists the keys. Saving writes one file with no backup copy. Easy Save, a paid add-on for this one job, has about 1,040 reviews ([Asset Store](https://assetstore.unity.com/best-selling-tools)).

**Ranks 8 to 11 help you and the AI judge the work.** Epic's screenshot tool can draw a grid and object names over the picture ([tool list](https://raw.githubusercontent.com/NousResearch/hermes-agent/HEAD/optional-skills/creative/unreal-mcp/references/tool-surface.md)), though I found no test showing that this beats plain numbers. The case for a second judge is better. Unity's plugin already tells AIs to score three pictures from 1 to 5 and calls the first one "a draft, never the deliverable" ([Unity](https://raw.githubusercontent.com/Unity-Technologies/unity-agent-plugin/HEAD/skills/using-unity/references/craft-game-floors/craft-game-floors.md)). Anthropic found that AIs praise their own mediocre work. A game maker built by one AI alone looked fine but could not be played, while one made with a planner, a builder and a separate judge could, at far higher cost ($200 against $9) ([Anthropic](https://www.anthropic.com/engineering/harness-design-long-running-apps)). Rank 11 copies Unreal 5.8, which keeps manual edits on top of generated scenery ([Epic](https://www.unrealengine.com/news/unreal-engine-5-8-is-now-available)). Ultra Maker remembers a hand edit as, for example, "the third crate", so it can land on the wrong crate if the AI adds one earlier in the list.

Dialogue and quests written as plain text would come next. They are a standard purchase in both engines' stores ([StraySpark](https://www.strayspark.studio/blog/selling-plugins-fab-marketplace)) and suit an AI that writes text.

## Six habits to leave behind

**Do not prepare graphics during play.** This is Unreal's best-known fault. Developers said its built-in remedies did not work properly for several versions without expert help ([Wccftech](https://wccftech.com/unreal-engine-5-shader-compilation-systems-prevent-stuttering-not-work-properly/)), so make it automatic from the start.

**Do not force a soft picture on players.** Blur and ghosting from the smoothing method called TAA are frequent complaints ([GameGPU](https://en.gamegpu.com/news/igry/remejki-na-unreal-engine-5-vse-chashche-vyzyvayut-nedovolstvo-igrokov)), and TAA is Ultra Maker's default today. Opinions differ, so put the choice in the settings menu, next to the sharper methods it already has.

**Do not offer several ways to do one job.** Unity's three separate drawing systems caused a lot of confusion, by one developer's account ([Unity Discussions](https://discussions.unity.com/t/render-pipelines-strategy-for-2026/1710004?page=34)), and Unity 7 is moving to one ([Unity](https://discussions.unity.com/t/the-path-to-a-single-render-pipeline-in-unity-7/1737908)).

**Do not copy Blueprints as a box-and-wire editor.** Its files cannot be compared or merged like text ([Hacker News](https://news.ycombinator.com/item?id=37509533)). Users report that AI edits can connect the wrong wire ([Epic forum](https://forums.unrealengine.com/t/blueprinttools-read-graph-dsl-output-is-not-round-trippable-through-write-graph-dsl-for-nodes-with-multiple-data-outputs-single-bind-emitted-for-a-non-first-output-write-binds-it-to-the-wrong-pin/2734654)). Epic itself plans to leave Blueprints out of Unreal Engine 6 ([Game Developer](https://www.gamedeveloper.com/programming/unreal-engine-6-to-remove-blueprints-and-actor-gameplay-framework-from-the-beginning)). Keep the wish behind it, understanding your game without reading code, which is rank 10.

**Do not add dozens of AI tools.** Put new abilities inside the seven that exist.

**Do not chase big-studio showpieces.** Unreal's Motion Matching picks each movement from a large library of animations; the free sample has over 500 ([80.lv](https://80.lv/articles/unreal-engine-offers-500-character-animations-completely-for-free)), and one developer argues it makes characters feel sluggish ([Lincoln Margison](https://x.com/LincolnMargison/status/1800960601893605875)). Nanite has a fixed cost that can slow simple scenes ([DevLoot](https://thedevloot.com/blog/nanite-and-lumen-explained)). Neither suits small games made from text.

## Conclusion

The big engines are moving toward what Ultra Maker already is: text instead of locked files, quick reloads ([Unity](https://unity.com/blog/unite-seoul-keynote-2026-recap)) and an AI at the controls. That head start will shrink, so more graphics features are a weaker bet than games that arrive correctly placed, smooth and pleasant to play. Unreal's plan to drop Blueprints also leaves people who do not program looking for a new home, and plain-language game making with a clear view of the logic could be one.

Build ranks 1 to 3 first, then make one small game and hand it to a few players. What they complain about should reorder the rest of this list, because their experience will be better evidence than any source I could read.
