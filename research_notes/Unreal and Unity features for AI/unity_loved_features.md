# Most loved Unity features (state as of 24 December 2026)

**How these notes were made, and their main limit.** Direct page fetching failed: gamefromscratch.com, discussions.unity.com, docs.unity3d.com and a Reddit mirror were all outside the session's network rules, so no other sites were tried. Every finding below comes from web-search extracts of the linked pages, not from reading the full pages. Quotation marks show wording the search extract attributed to that page; check a quote on the page before publishing it. Where the extract did not make clear which page a statement came from, this is marked "(attribution uncertain)".

**Version facts used throughout.** Newest Unity 6 release: Unity 6.7 LTS, 9 December 2026, the last of the Unity 6 family. Unity 7 is in public beta, with full release targeted for Q1 2027.

## Q1. Which features do developers name most often as the reason they use or stay with Unity?

### Takeaway
The same small set recurs in every set of opinions found: components + prefabs, the Inspector with live tweaking in Play Mode, C# with editor extensions written in the same language, the Asset Store, and reach across platforms with fast prototyping. I found no survey that asks "which Unity feature do you love most", so the ranking below is a judgement from forum threads, reviews and usage data, not a poll result.

### Cited Findings

**Ranked list (order = my judgement of how often and how strongly it is praised; evidence strength shown)**

| # | Feature | Evidence strength | Basis |
|---|---|---|---|
| 1 | GameObject + component model, with prefabs (nested, variants, overrides) | Strong but old (2010-2018 threads) | Named first or repeatedly in "favourite feature" threads; applause for nested prefabs in 2018 |
| 2 | Inspector + editing values while playing | Strong but old | Named in the same threads; ~900 votes to make Play Mode edits stick |
| 3 | Asset Store and ready-made packages | Strong, old and current | Most common pick across the favourite threads; repeated in 2026 reviews |
| 4 | Editor extensibility in the game's own language | Good | Favourite threads; success of Odin and vHierarchy-type tools |
| 5 | C# scripting, fast prototyping | Good | Threads and Hacker News comments |
| 6 | Cinemachine (+ Timeline) | Good, mostly tutorials/press | Praised at 2017 launch; repeatedly recommended |
| 7 | Build to many platforms, mobile strength | Good, usage data | 72% of top 1,000 mobile games (Unity's own figure) |
| 8 | 2D toolset (Tilemap, Rule Tiles, 2D rigging) | Moderate | Case studies, anecdotes |
| 9 | ScriptableObjects as data assets and event channels | Moderate | Hipple 2017 talk spawned many community packages |
| 10 | Shader Graph | Moderate | Vendor + tutorials; still gaining major features each release |
| 11 | Particle System (Shuriken) as the easy option, VFX Graph for scale | Moderate | Real-time VFX and Unity forums |
| 12 | Humanoid animation retargeting, blend trees | Moderate, documentation only | No praise data found |
| 13 | ProBuilder greyboxing in the scene | Moderate | Forum thread, devlogs |
| 14 | Profiler, Frame Debugger, Memory Profiler, Profile Analyzer | Moderate | Unity guides, optimisation tutorials |
| 15 | GPU Resident Drawer, Adaptive Probe Volumes (Unity 6) | Vendor claims + one independent test | See Q4 |
| 16 | Multiplayer Play Mode | Limited | Documentation; one bug thread |
| 17 | Input System | Mixed | Praised for features, criticised for complexity (Q5) |

**What people said, by theme**
- Prefabs: the January 2016 thread "Your favourite feature of Unity" opens with "Mine is probably prefabs. It's basically object oriented, and I love that"; another member: "Components, prefabs and C#. Basically easier OOP." — [Unity Forum, Jan 2016](https://forum.unity.com/threads/your-favourite-feature-of-unity.383132/)
- Live tweaking: same thread, "Play-mode and the ability to adjust values in the inspector", described as a major time saver — [Unity Forum, Jan 2016](https://forum.unity.com/threads/your-favourite-feature-of-unity.383132/)
- Real-time material editing in Play Mode was called "probably the one of the best features" in a related thread (exact thread uncertain) — [Unity Discussions, "What do you like most about Unity editor?"](https://discussions.unity.com/t/what-do-you-like-most-about-unity-editor/628444)
- Editor extensions: "I really like how easy it is to write editor extensions. You write editor extensions in the same language you write the game in" — [Unity Forum, Jan 2016](https://forum.unity.com/threads/your-favourite-feature-of-unity.383132/)
- Across several such threads (2010-2017) the Asset Store was the most common pick: "For reasonable prices, it saves me tons of hours of work" — [Unity Discussions, "What is your favorite part about Unity as a whole?"](https://discussions.unity.com/t/what-is-your-favorite-part-about-unity-as-a-whole/656224), [related thread](https://discussions.unity.com/t/favorite-part-of-unity/495657)
- Components and prefabs were praised for separating coders from designers and artists (2013 thread) — [Unity Discussions, "Favorite part of Unity?"](https://discussions.unity.com/t/favorite-part-of-unity/495657)
- Other picks: free tier, community, drag-and-drop references, cross-platform deployment — [Unity Forum, Jan 2016](https://forum.unity.com/threads/your-favourite-feature-of-unity.383132/)
- Thread on reasons to stay (about 2023): staff already know it (lower project risk), and prototyping speed, especially for code-focused people. Counter-view: prototyping speed should not decide a large project — [Unity Discussions, "Best arguments for sticking with Unity"](https://discussions.unity.com/t/best-arguments-for-sticking-with-unity-on-next-project-other-than-c/919605)
- r/unity, June 2024, "Why are you still using Unity": one user credits their own custom tools: graphs giving designers total control over missions, automatic validation on save, editor features that load the bootstrapper scene; another credits assets, the PlayMaker community and ease of use — [Reddit mirror](https://redlib.hackliberty.org/r/unity/comments/1dktzo2/why_are_you_still_using_unity/l9mfp2k/?context=3)
- Hacker News: "it is the fact Unity devs are cheaper and iteration speed from code changes is faster" (about hypercasual mobile games; which of the HN threads is uncertain, most likely this one) — [Hacker News](https://news.ycombinator.com/item?id=37481344)
- Long-running dissent: a recent Hacker News commenter called Unity's C# support the worst of any game engine (one opinion; which HN thread is uncertain) — [Hacker News, "Unity's Mono problem"](https://news.ycombinator.com/item?id=46414819)

**Reviews**
- G2: 4.5/5 from 365 reviews (page dated November 2026) — [G2](https://www.g2.com/products/unity/reviews)
- Capterra: 4.6/5 from about 844 reviews (2026). Praise: approachable for beginners, wide asset ecosystem, cross-platform deployment. Complaints: steep learning curve, weak default lighting and shadows, overhead in complex projects, licence cost at scale — [Capterra UK](https://www.capterra.co.uk/software/158591/unity), [Capterra Australia](https://www.capterra.com.au/software/158591/unity)

**Usage**
- GDC January 2026 (2,300+ respondents): primary engine Unreal 42%, Unity 30%, in-house 19%, Godot 5%. 54% of developers at older indie studios use Unity — [GDC](https://gdconf.com/article/gdc-2026-state-of-the-game-industry-reveals-impact-of-layoffs-generative-ai-and-more/), [GameDev Reports](https://gamedevreports.substack.com/p/gdc-the-state-of-the-game-industry-52b)
- GDC November 2026 follow-up (2,600+ respondents, 69 countries): Unreal 35%, Unity 28%, in-house 23%, Godot 6% — [Game World Observer, 13 Nov 2026](https://gameworldobserver.com/2026/11/13/fewer-developers-are-using-unreal-engine-and-unity-according-to-a-study). It is a separate survey, so the fall from January is not a strict like-for-like trend.
- Unity's own figures: about 21.8 million Unity 6 downloads since launch; 72% of the top 1,000 mobile games made with Unity as of June 2026 — [Unity](https://unity.com/releases/unity-6). Vendor figures, not independently audited.
- Steam: more than half of 2024 releases were made in Unity, but in-house engines and Unreal sold more units; Unity is strongest in smaller games — [VG Insights, Big Game Engines Report 2025](https://app.sensortower.com/vgi/assets/reports/The_Big_Game_Engines_Report_of_2025.pdf)

### Inferences
- The love is for the everyday loop (assemble from parts, expose a number, press Play, drag the slider, save as a reusable asset, build your own small tool), not for headline rendering features. In the opinion threads nobody chose a graphics feature except live material editing.
- "Why stay" is partly not a feature at all: team knowledge, hiring pool, tutorials and owned assets. A new engine cannot copy those, but it can copy the loop and ship the most-bought add-ons as built-ins (Q3).
- For Ultra Maker the transferable top five are: prefab overrides/variants, Inspector controls generated from script fields, live edits that can be kept, in-language editor tools, and a Cinemachine-class camera system.

### Gaps
- No quantitative poll of favourite Unity features was found. Most praise threads date from 2010-2017; older claims are marked as such.
- No Stack Overflow or JetBrains data on Unity satisfaction was found.
- The 2024 Reddit thread was seen only in fragments.

## Q2. What are the specific capabilities and controls people praise in each top feature?

### Takeaway
The best-loved tools share a pattern: a component with a few named, bounded knobs, a visual guide in the scene or game view, live response, and reuse as an asset. Cinemachine, prefab overrides, Rule Tiles and rebinding are the clearest models to copy.

### Cited Findings

**1. Prefabs**
- The **Overrides** dropdown sits on the root prefab instance only. It lists every override, compares each with the asset, and applies or reverts them singly or in bulk — [Unity Manual, Override prefab instances](https://docs.unity3d.com/Manual/PrefabInstanceOverrides.html)
- Per-property apply/revert is also in the right-click menu in the Inspector; added objects use Hierarchy > Added GameObject > Apply or Revert — [Unity Manual 2023.2, Editing a Prefab via its instances](https://docs.unity3d.com/2023.2/Documentation/Manual/EditingPrefabViaInstance.html)
- **Variants** inherit from a base prefab; edits to a variant are stored as overrides and win over the base. Apply All on a variant writes to the parent — [Unity Manual, Prefab variants](https://docs.unity3d.com/Manual/PrefabVariants.html)
- With nesting, Apply All always writes to the outermost prefab; to change the inner asset you right-click the property and choose "Apply to Prefab" with its name. Applying at the wrong level is a common cause of lost overrides — [Bugnet](https://bugnet.io/blog/fix-unity-prefab-nested-override-lost-on-apply)
- Reception: the 2018 nested-prefab announcement drew strong applause and relief; former CEO David Helgason joked Unity had been "secretly embarrassed" for years — [PocketGamer.biz, 2018](https://www.pocketgamer.biz/interview/69298/unity-on-creating-workable-nested-prefabs/)
- Criticism at launch: editing became slower and "powerful but not fast or intuitive" — [Unity Forum, "Nested Prefab Annoyance"](https://forum.unity.com/threads/nested-prefab-annoyance.625297/), [Unity Discussions, 2018-19](https://discussions.unity.com/t/nested-prefabs-improvements/728570)
- A community tool exists because the variant Inspector showed only the immediate base, so long inheritance chains were hard to follow — [pump-editor](https://github.com/rfadeev/pump-editor/wiki/Prefab-Variants-Editor-Window)

**2. Inspector and exposed variables**
- A script field becomes a control. `[SerializeField]` shows a private field without exposing it to other scripts; `[Header]` adds a bold label; `[Tooltip]` adds hover help; `[Range]` makes a slider; `[Space]`, `[TextArea]`, `[Multiline]` control layout — [DevForge Unity](https://devforgeunity.com/unity-serializefield-inspector-attributes/), [Tutorials.eu](https://tutorials.eu/unity-attributes-15-tipps-for-the-perfect-inspector-experience/)
- Trap: `[Range]` limits only Inspector input; code can still assign values outside it — [uhiyama-lab](https://uhiyama-lab.com/en/notes/unity/unity-attribute-guide/)
- Dictionary serialization arrived only in 6.7 LTS (December 2026) — [Unity blog](https://unity.com/blog/unity-6.7-lts-is-now-available)

**3. Editing while playing**
- Loved for tuning, but changes are discarded when Play Mode ends. Unity's Cinemachine manual says so directly: "normally, Unity does not save your changes to the Scene when you exit Play Mode" — [Cinemachine 2.3 manual](https://docs.unity3d.com/Packages/com.unity.cinemachine@2.3/manual/CinemachineSavingDuringPlay.html)
- Cinemachine's **Save During Play** option keeps most camera settings, but not structural changes such as added or removed behaviours — [same page](https://docs.unity3d.com/Packages/com.unity.cinemachine@2.3/manual/CinemachineSavingDuringPlay.html)
- A request to keep tweaked values had almost 900 votes by 2018; a Unity employee had said in 2015 it was in development — [Unity Forum, "We still can't save changes made in play mode?"](https://forum.unity.com/threads/we-still-cant-save-changes-made-in-play-mode.513509/)
- Add-ons fill the gap: [inkle's free tool](https://github.com/inkle/Unity-Save-Play-Mode-Changes) (drawbacks: large source-control diffs, breaks prefab links), paid [Play Mode Save](https://discussions.unity.com/t/play-mode-save/805410), and [CoInspector](https://stuff-solutions.itch.io/coinspector/devlog/839898/coinspector-v110) with a per-Transform Save button
- **Entering Play Mode**: Unity 6.6 offers four choices (reload domain and scene / scene only / domain only / neither), with **scene only** now the default — [Unity 6.6 Manual](https://docs.unity3d.com/6000.6/Documentation/Manual/configurable-enter-play-mode.html)

**4. Editor extensibility**
- Four entry points: `MenuItem` (menu command), `EditorWindow` (own window), `CustomEditor` (replace a component's Inspector), `PropertyDrawer` (how one field type draws). Calling `base.OnInspectorGUI()` keeps the default view and adds to it — [Unity editor extension guide](https://uhiyama-lab.com/en/notes/unity/unity-editor-extension-guide/), [Chomp Games](https://www.chompgames.co.uk/blog/unity-custom-inspector/)
- Graph Toolkit, for building your own node editors, gained state machine tools in 6.7 — [Unity 6.7 Manual](https://docs.unity.com/en-us/engine/6000.7/manual/whats-new/unity67)

**5. Cinemachine (exact behaviours)**
- Idea (general knowledge, not from the extracts): many lightweight virtual cameras hold settings; one real camera with a Brain follows the highest-priority one and blends between them. From the manual: behaviours can move, shake, track targets, compose shots, respond to input, follow a path, react to impulses and drive post effects — [Cinemachine 3.1, procedural behaviour](https://docs.unity3d.com/Packages/com.unity.cinemachine@3.1/manual/setup-procedural-behavior.html)
- **Position control**: Follow, Hard Lock to Target, Orbital Follow, Position Composer, Spline Dolly, Third Person Follow. **Rotation control**: Hard Look At, Pan Tilt, Rotate With Follow Target, Rotation Composer — [Cinemachine 3.1 Reference](https://docs.unity3d.com/Packages/com.unity.cinemachine@3.1/manual/Reference.html)
- **Extensions**: Auto Focus, Confiner 2D, Confiner 3D, Decollider, Deoccluder, Follow Zoom, among others — [Cinemachine 3.1 Reference](https://docs.unity3d.com/Packages/com.unity.cinemachine@3.1/manual/Reference.html)
- **Position Composer**: keeps the target at a fixed place on screen by moving, never rotating; has offsets, damping and lookahead (frames the point the target is about to reach) — [API 3.0](https://docs.unity3d.com/Packages/com.unity.cinemachine@3.0/api/Unity.Cinemachine.CinemachinePositionComposer.html)
- **Rotation Composer**: pans and tilts to keep the look-at target composed, with offsets, damping and composition rules; does not move — [API 3.0](https://docs.unity.cn/Packages/com.unity.cinemachine@3.0/api/Unity.Cinemachine.CinemachineRotationComposer.html). A guide describes it as keeping the target inside a screen zone with soft and hard limits, and Position Composer as following with dead zones and damping — [DevLoot](https://thedevloot.com/blog/cinemachine-3-unity-6-camera-setup-upgrade-guide)
- **Third Person Follow**: over-the-shoulder rig tuned by shoulder offset, camera side and distance — [DevForge Unity](http://devforgeunity.com/cinemachine-3-third-person-camera-unity-6/); it has its own obstacle avoidance, which conflicts with the Deoccluder if both are on — [Unity Discussions](https://discussions.unity.com/t/occlusion-on-third-person-follow-cinemachine/1598460/9)
- **Deoccluder**: Avoid Obstacles has Distance Limit, Camera Radius, Strategy, Smoothing Time, Minimum Occlusion Time, Damping (return speed) and Damping When Occluded (avoid speed). Strategies: Pull Camera Forward, Preserve Camera Height, Preserve Camera Distance. Obstacles nearer than a minimum distance from the target are ignored — [Cinemachine 3.0 Deoccluder](https://docs.unity3d.com/Packages/com.unity.cinemachine@3.0/manual/CinemachineDeoccluder.html)
- **Noise** (constant handheld shake): a noise profile asset plus Amplitude Gain (0 mutes) and Frequency Gain — [Cinemachine 3.1 Perlin](https://docs.unity3d.com/Packages/com.unity.cinemachine@3.1/manual/CinemachineBasicMultiChannelPerlin.html). Advice in the manual: handheld operators shake more in rotation than position, and long lenses need smaller amplitudes — [Cinemachine 2.3, noise profiles](https://docs.unity3d.com/Packages/com.unity.cinemachine@2.3/manual/CinemachineNoiseProfiles.html)
- **Impulse** (event shake from a place in the world): preset shapes Recoil, Bump, Explosion, Rumble, or a hand-drawn curve; duration in seconds; Dissipation Distance (beyond it nothing is felt) and Dissipation Rate; channel mask — [Cinemachine 3.1 Impulse Source](https://docs.unity3d.com/Packages/com.unity.cinemachine@3.1/manual/CinemachineImpulseSource.html), [API 3.1](https://docs.unity3d.com/Packages/com.unity.cinemachine@3.1/api/Unity.Cinemachine.CinemachineImpulseDefinition.html)
- **Manager cameras** (2.10 names): Mixing Camera (weighted mix of up to eight), Blend List Camera (sequence of blends or cuts), Clear Shot (picks the child with the best view), State-Driven (picks a child per animation state) — [Cinemachine 2.10](https://docs.unity3d.com/Packages/com.unity.cinemachine@2.10/manual/CinemachineManagerCameras.html)
- Clear Shot scores each child for obstruction and best distance; ties go to priority, with an optional random choice — [Cinemachine 3.1 Clear Shot](https://docs.unity3d.com/Packages/com.unity.cinemachine@3.1/manual/CinemachineClearShot.html). State-Driven has a Wait time per state so brief states do not trigger a cut — [Cinemachine 2.8 State-Driven](https://docs.unity3d.com/Packages/com.unity.cinemachine@2.8/manual/CinemachineStateDrivenCamera.html)
- Reception: praised by developers from its Unity 2017.1 launch — [Game Designing](https://gamedesigning.org/learn/cinemachine/); described at launch as removing "countless hours of hand animation, camera programming, and revision" (vendor framing) — [ProVideo Coalition](https://www.provideocoalition.com/unity-introducing-era-procedural-cinematography/). Criticism: a large toolbox with many parameters that is hard at first — [note.com solo developer](https://note.com/shumi_log/n/n78e5873d9ec6?hl=en)
- From Unity 6.6 it ships as a core package with the editor — [Cinemachine 6.6 manual](https://docs.unity3d.com/Packages/com.unity.cinemachine@6.6/manual/CinemachineCamera.html)

**6. Timeline**
- Tracks: Activation (object on/off), Animation (clips, or keys recorded in place), Audio, Control (nested timelines, particles, prefabs), Playable (custom scripted clips) and Signal (fires an event at a time; a Signal Receiver on the object sets the reaction) — [Timeline 1.8 manual](https://docs.unity3d.com/Packages/com.unity.timeline@1.8/manual/trk-add.html)
- Track header: bind to an object, avatar mask, show curves, record, lock, mute — [Timeline 1.8, track header](https://docs.unity3d.com/Packages/com.unity.timeline@1.8/manual/trk-header.html)

**7. Input System**
- **Rebinding**: `PerformInteractiveRebinding(bindingIndex)` waits for the next input of the right control type, and if several are pressed takes the strongest; the result is stored as an override path, so the original binding is never lost. An empty override disables a binding — [API 1.13](https://docs.unity3d.com/Packages/com.unity.inputsystem@1.13/api/UnityEngine.InputSystem.InputActionRebindingExtensions.html)
- **Saving**: `SaveBindingOverridesAsJson` writes only the changes; `LoadBindingOverridesFromJson` restores them, replacing existing ones by default. Bindings can be selected by scheme, for example "Gamepad". A ready Rebinding UI sample is included — [API 1.13](https://docs.unity3d.com/Packages/com.unity.inputsystem@1.13/api/UnityEngine.InputSystem.InputActionRebindingExtensions.html), [Input System docs on GitHub](https://github.com/Unity-Technologies/InputSystem/blob/develop/Packages/com.unity.inputsystem/Documentation~/ActionBindings.md)

**8. Animation (Animator)**
- 2D blend trees: Freeform Directional for motions that represent directions (several per direction), Freeform Cartesian for motions that do not; two parameters such as strafe and forward speed give 8-way movement — [uhiyama-lab](https://uhiyama-lab.com/en/notes/unity/unity-3d-animator-state-machine-guide/)
- Layers + Avatar Masks: for example an upper-body attack over leg locomotion — [uhiyama-lab](https://uhiyama-lab.com/en/notes/unity/unity-3d-animator-state-machine-guide/)
- Humanoid rigs share a structure, so one character's animation can be mapped to another, with inverse kinematics; masks limit which bones a clip affects, at import or at run time — [Unity Manual, humanoid import](https://docs.unity3d.com/Manual/ConfiguringtheAvatar.html)

**9. ScriptableObjects**
- Data stored as shared assets, not in scene objects. Ryan Hipple's Unite Austin 2017 talk made the pattern popular: shared observable variables and event assets, so sender and receiver never reference each other — [talk repository notes](https://deepwiki.com/roboryantron/Unite2017), [Unity how-to](https://unity.com/how-to/architect-game-code-scriptable-objects)
- Community packages add typed events, variables and runtime sets (live lists of objects) — [ScriptableObject-Architecture](https://github.com/DanielEverland/ScriptableObject-Architecture)
- Praised result: the event wiring can be changed in the Inspector "without editing a single line of code" (attribution uncertain) — [Scripts for Unity guide](https://scriptsforunity.com/blog/scriptableobjects-complete-guide/)

**10. Shader Graph**
- Node editor with live preview; the Blackboard holds exposed properties artists change per material without opening the graph; artists, technical artists and programmers can all read the same graph — [Unity glossary](https://unity.com/glossary/shader-graph)
- Sub Graphs for reuse, and Custom Function nodes for hand-written HLSL — [DeepWiki overview](https://deepwiki.com/Unity-Technologies/ShaderGraph/1-shader-graph-overview), [skill summary](https://lobehub.com/skills/a5c-ai-babysitter-unity-shader-graph)
- 6.3 added terrain shaders, custom lighting content, 8 texture coordinate sets and a template browser — [CG Channel, Dec 2025](https://www.cgchannel.com/2025/12/unity-6-3-lts-is-out-see-5-key-features-for-cg-artists/), [Unity blog](https://unity.com/blog/unity-6-3-lts-is-now-available). 6.5 added HLSL function reflection, Expression and Switch nodes — [Unity 6.5 Manual](https://docs.unity3d.com/6000.5/Documentation/Manual/WhatsNewUnity65.html)

**11. Particles**
- Shuriken is a stack of modules you switch on: Main, Emission, Shape, Velocity / Force / Color / Size over Lifetime, Inherit Velocity, External Forces, Noise, Collision, Triggers, Sub Emitters, Texture Sheet Animation, Lights, Trails, Custom Data, Renderer — [Unity 6.7 Manual](https://docs.unity.com/en-us/engine/6000.7/manual/visual-effects/particle-systems/particle-system-modules)
- It runs on the CPU, is easier to learn, works with the physics system and suits up to a few thousand particles and mobile; VFX Graph runs on the GPU and scales to millions — [Cadmus](https://cadmus.page/en/unity/02-3d/15-particles-vfx/), [Real Time VFX forum](https://realtimevfx.com/t/unity-vfx-graph-and-shuriken/15033)
- One user's test: VFX Graph was modestly faster at 29,000 particles, but Shuriken was clearly faster on integrated graphics — [Unity Forum](https://forum.unity.com/threads/should-i-allow-fallback-to-shuriken-particles-for-lower-end-gpu-bound-systems.892072/)

**12. 2D**
- **Rule Tile**: each rule is a 3x3 grid whose neighbours are Don't Care / This / Not This; can extend beyond 3x3; rules can be tried rotated by 90 degrees or mirrored in X, Y or both; output can be random, with shuffle and noise — [Tilemap Extras 1.6](https://docs.unity3d.com/Packages/com.unity.2d.tilemap.extras@1.6/manual/RuleTile.html), [4.2](https://docs.unity3d.com/Packages/com.unity.2d.tilemap.extras@4.2/manual/RuleTile.html)
- Grid, hex and isometric maps; Sprite Shape for organic outlines; layered Photoshop import with bones for 2D characters — [Lost Crypt e-book](https://assets2.brandfolder.io/bf-boulder-prod/g4bpkhf75nbjwvmpzvsmcv/v/59797785/original/2D%20Tools_Lost%20Crypt_eBook.pdf), [Unity 2D tips](https://unity.com/blog/games/a-lightning-round-of-great-tips-for-2d-games)

**13. ProBuilder and Terrain**
- ProBuilder: extrude, cut and bevel faces in the scene view, for example resizing a corridor during playtesting; UV tools; output is an ordinary mesh with colliders or triggers — [vi3w.in guide](https://vi3w.in/guides/probuilder-vs-ai-3d-models), [DeusVault devlog](https://deusvault.itch.io/deus-vault/devlog/48131/development-log-4-tom-forwood). Forum view: the best option for Quake-style maps (about 2022) — [Unity Discussions survey thread](https://discussions.unity.com/t/survey-and-discussion-built-in-mesh-and-greyboxing-tools-probuilder/893610)
- Terrain Tools adds 13 tools to the 6 built in (hydraulic and thermal erosion, noise, terrace, clone and others), brush mask filters, and a toolbox for heightmap import and batch edits across tiles — [Terrain Tools 5.1](https://docs.unity3d.com/Packages/com.unity.terrain-tools@5.1/manual/index.html)

**14. Performance tools**
- Profiler Timeline shows all threads side by side, so you can see which one holds up the frame — [Unity profiling e-book, 2025](https://makaka.org/wp-content/uploads/2026/01/unity-profiling-games.pdf)
- Frame Debugger freezes a frame and steps through its draw calls — [Unity how-to](https://unity.com/how-to/profiling-and-debugging-tools)
- Memory Profiler compares snapshots — [same e-book](https://makaka.org/wp-content/uploads/2026/01/unity-profiling-games.pdf). Profile Analyzer compares two captures side by side, and double-clicking a frame opens it in the Profiler — [Unity how-to](https://unity.com/how-to/optimize-your-game-unity-profile-analyzer)

**15. Multiplayer Play Mode**
- Up to four players on one machine (the editor plus three virtual players) from the same assets on disk, without a build — [Unity multiplayer overview](https://docs.unity.cn/6000.1/Documentation/Manual/multiplayer-overview.html), [VR template guide](https://docs.unity3d.com/Packages/com.unity.template.vr-multiplayer@2.0/manual/index.html)
- Known problem (2023): edits to networked prefabs left virtual players out of step — [Unity Discussions](https://discussions.unity.com/t/multiplayer-playmode-doesnt-survive-changes-with-netcode-for-gameobjects/925299)

### Inferences
- The strongest design opportunity: keep Play Mode edits by choice. People love live tuning and have asked for years to keep the result; third-party tools exist only for this. A "keep these changes" list on Stop, showing each changed value with keep/discard, would beat Unity at its own best feature.
- Store overrides as differences (prefab instance vs asset; input rebinds vs defaults). Both loved systems work this way, and it makes apply, revert and save files simple. For an AI-driven, text-based engine it also gives small readable files.
- Fix the known prefab weaknesses: name the target level in every apply action ("Apply to Lamp" / "Apply to Street") and show the whole variant chain.
- Range limits should bind both the slider and the script value, removing Unity's trap.
- Minimum camera set that covers what is praised: follow with damping, orbit, over-the-shoulder, spline dolly, group framing; screen composer with dead and soft zones and lookahead; noise; located impulses with preset shapes; confiner; de-occlusion with the three strategies; priority blending with per-pair blend rules; best-shot and state-driven pickers.

### Gaps
- Not covered by any source seen (known to me from general knowledge, so verify before use): Cinemachine Target Group, free-look three-ring orbit, custom blend tables and Impulse Listener settings; Prefab Mode in context; Timeline clip blending and ease; Input System composites, interactions and processors; gizmos, Presets and multi-object editing; VFX Graph's block structure; NavMesh; Test Framework; Localization; TextMeshPro; Polybrush.
- Most praise for Cinemachine comes from tutorials and press, not surveys. No source compared it directly with Unreal's cameras.

## Q3. Which Asset Store extensions are treated as essential, and what do they do?

### Takeaway
The most-recommended add-ons cluster into six gaps: a better Inspector (Odin), tweening (DOTween), game feel (Feel), saving (Easy Save), input (Rewired) and AI/navigation (A* Pathfinding, Behavior Designer). An engine that ships simple versions of these removes most of the usual shopping list.

### Cited Findings

| Asset | Gap it fills | What it offers | Evidence |
|---|---|---|---|
| **Odin Inspector** | Inspector too plain; dictionaries and complex types not saved | Attributes: `Button` (run a method from the Inspector), `ShowIf`/`HideIf`/`EnableIf`/`DisableIf`, `TableList`, `ListDrawerSettings`, `ValueDropdown`, `FilePath`, `Required` (error when a field is empty) — [docs](https://odininspector.com/documentation/sirenix.odininspector), [core features](https://wallstop.github.io/unity-tips/odin/02-core-features/) | 539 reviews; one reviewer: "first (and usually only) asset I import when starting a new project" — [Asset Store reviews](https://assetstore.unity.com/packages/tools/utilities/odin-inspector-and-serializer-89041/reviews). Vendor claims 96% 5-star — [Sirenix post](https://discussions.unity.com/t/released-odin-inspector-serializer-the-ultimate-workflow-tool/667982) |
| **DOTween / Pro** | No built-in tweening | Animate any value in one line with easing and loops (`SetEase(Ease.InOutQuad)`, `SetLoops(2, LoopType.Yoyo)`); Sequences with `Append`, `Join`, `Insert` at a time, `Prepend`, callbacks — [DOTween docs](https://dotween.demigiant.com/documentation.php), [HOTween upgrade guide](https://blog.demigiant.com/upgrade-guide-from-hotween-to-dotween/). Pro adds a visual editor | "Odin and DOTween are pretty much industry standard at this point" — [r/Unity3D, Dec 2024](https://redlib.hbubli.cc/r/Unity3D/comments/1hoh4oy/must_have_assetslibs_for_unity_imo) |
| **Feel (MMFeedbacks)** | No ready "juice" | One player component holds a stack of feedbacks fired together; 150+ types (camera shake, zoom, scale, squash and stretch spring with volume kept, haptics, chained players); a Pause item splits the stack into steps; `PlayFeedbacks(position, intensity)` scales the lot — [feedback list](https://feel-docs.moremountains.com/list_mmfeedbacks.html), [core concepts](https://feel-docs.moremountains.com/core-concepts.html), [MMF_Player](https://feel-docs.moremountains.com/mmf-player.html) | 243 reviews; haptics singled out as "alone makes this asset worthwhile"; complaints about documentation — [Asset Store reviews](https://assetstore.unity.com/packages/tools/particles-effects/feel-183370/reviews) |
| **Easy Save** | No built-in save-game system | Saves and loads game data, including complex structures and custom classes | $59 and 1,040 reviews (blog's figure, not checked) — [note.com](https://note.com/zebra_niitaka/n/nf2285115ace9?hl=en) |
| **Rewired** | Weak old input, complex new input | Wide controller support; feels like the simple old input API with the flexibility of the new one | Reviewer went back to it after bugs in Unity's system — [Asset Store reviews](https://assetstore.unity.com/packages/tools/utilities/rewired-21676/reviews) |
| **A* Pathfinding Project Pro** | Built-in navigation hard to change at run time | Grid, hex, navmesh and point graphs in 2D and 3D; automatic navmesh generation (Recast) in seconds; run-time graph updates; navmesh cutting for moving obstacles; local avoidance; path smoothing; multithreaded | [Official site](https://arongranberg.com/astar/), [documentation](https://arongranberg.com/astar/documentation/stable/index.html); details partly from store mirrors |
| **Behavior Designer (Pro)** | No long-standing built-in behaviour trees | Visual behaviour trees for designers and programmers, no memory allocated after start-up; Pro version supports ECS | Runner-up, 2025 Unity Awards — [Unity blog](https://unity.com/blog/17th-unity-awards-wrap-up-2025-winners-revealed); [listing](https://www.gameassetdeals.com/asset/15277/behavior-designer-behavior-trees-for-everyone) |
| **Dialogue System for Unity** | No conversation or quest system | Dialogue, quests and cutscene conversations | [Top 100 Paid Assets 2026](https://dizzymedia.net/top-100-paid-unity-assets/) |
| **vHierarchy / vFolders / vInspector** | Plain, crowded editor lists | Icons and colours in the Hierarchy and folders; easier reading of long scripts | vHierarchy 2 was a 2025 Unity Awards runner-up — [Unity blog](https://unity.com/blog/17th-unity-awards-wrap-up-2025-winners-revealed); [listing](https://www.gameassetdeals.com/asset/251318/editor-enhancers-bundle) |
| **Hot Reload** | Waiting for recompiles | Edit code without compiling | [Asset Store](https://assetstore-fallback.unity.com/packages/tools/utilities/hot-reload-edit-code-without-compiling-254358) |

- 2025 Unity Awards (record 36,000 votes): Best Development Tool went to Code Monkey Toolkit, Best Artistic Tool to Cozy Builder, Best Artistic Content to Fantasy Medieval Town, Publisher of the Year to Synty Studios — [Unity blog](https://unity.com/blog/17th-unity-awards-wrap-up-2025-winners-revealed)
- Unity's best-selling tools page features DOTween Pro, Odin Inspector, Easy Save, PlayMaker (visual state machines) and Final IK — [Asset Store](https://assetstore.unity.com/best-selling-tools) (list changes over time)

### Inferences
- Suggested built-ins, in order of value for effort: (1) one-line tweens and sequences; (2) a feedback stack triggered by one call with an intensity value; (3) save/load of any table with versioning; (4) Inspector hints in scripts: button, show-if, dropdown, table, required; (5) behaviour trees and dialogue; (6) run-time navmesh updates.
- The Feel model suits AI agents: one named "hit" asset bundles shake, freeze, flash, sound and particles, and scales with intensity.
- Unity has been absorbing these gaps itself (dictionary serialization in 6.7, method reload), which confirms they were real.

### Gaps
- No verified sales ranking for 2026; the search copy of the top-paid page was years old. Star ratings for DOTween, Rewired and A* were not found.
- Amplify Shader Editor was not covered in any result. Freeze-frame and time-scale items in Feel were not confirmed in the extracts.

## Q4. What did Unity 6.0 to 6.7 add, and what was best received?

### Takeaway
The pattern since 6.0 is: draw more with less CPU, light without baking, and wait less. The headline of the newest release is real-time bounce light in URP (Surface Cache GI, 6.7), and the most-wanted workflow change is ending the code-reload wait. Reception evidence is thin because 6.7 is two weeks old.

### Cited Findings

| Release | Main additions |
|---|---|
| **6.0** (Oct 2024) | GPU Resident Drawer (automatic GPU instancing of ordinary objects); Adaptive Probe Volumes out of experimental — [Unity 6.0 Manual](https://docs.unity.com/en-us/engine/6000.0/manual/whats-new/unity6); STP upscaling — [Unity blog](https://unity.com/blog/unity-6-features-announcement) |
| **6.1** | Not covered by any source seen; one third-party blog mentions Deferred+ without a clear version |
| **6.2** | Mesh LOD, world-space UI for UI Toolkit, Unity AI beta (secondary source) — [brewmonster guide](https://brewmonster.vn/en/blog/unity-6-whats-new/) |
| **6.3 LTS** (Dec 2025) | Platform Toolkit (one API for accounts, saves, achievements); Box2D v3 (multithreaded, more deterministic); Sprite Atlas Analyser; UI Toolkit custom shaders and filters; terrain in Shader Graph; 3D meshes in the 2D renderer; supported to Dec 2027 — [Unity blog](https://unity.com/blog/unity-6-3-lts-is-now-available), [CG Channel](https://www.cgchannel.com/2025/12/unity-6-3-lts-is-out-see-5-key-features-for-cg-artists/) |
| **6.4** | Entities (ECS) and related packages became core; URP Compatibility Mode removed — [brewmonster guide](https://brewmonster.vn/en/blog/unity-6-whats-new/) |
| **6.5** (June 2026) | Built-In Render Pipeline deprecated; Lighting Search window; Shader Graph Expression and Switch nodes; Unity Physics direct solver for gears, chains and ropes; 2D Profiler module — [CG Channel, June 2026](https://www.cgchannel.com/2026/06/unity-releases-unity-6-5-discover-5-key-features-for-cg-artists/), [Unity 6.5 Manual](https://docs.unity3d.com/6000.5/Documentation/Manual/WhatsNewUnity65.html) |
| **6.6** (about 1 Sept 2026) | New Hierarchy window by default (faster in large scenes, custom and reorderable columns); scene-only reload on Play by default; GPU light baker; WebGPU production-ready — [Unity Discussions](https://discussions.unity.com/t/unity-6-6-is-now-available/1735357) |
| **6.7 LTS** (9 Dec 2026) | Surface Cache GI, URP screen space reflections, new default ambient occlusion, Neural Texture Compression, Project Auditor migration views, Unity CLI, dictionary serialization, faster UI Toolkit — [Unity blog](https://unity.com/blog/unity-6.7-lts-is-now-available), [Unity Discussions](https://discussions.unity.com/t/unity-6-7-lts-is-now-available/1743329), [Digital Production](https://digitalproduction.com/2026/12/17/unity-6-7-lts-bounce-lighting-urp/) |

- **Surface Cache GI**: real-time diffuse bounce light with no baking and no lightmap UVs; Unity calls it the "first milestone toward fully dynamic Global Illumination in URP" — [Unity Discussions](https://discussions.unity.com/t/unity-6-7-lts-is-now-available/1743329), [80.lv](https://80.lv/articles/unity-6-7-lts-is-out-now-with-real-time-bounce-lighting-without-baking). Limits: diffuse only, reflection probes do not capture it, URP only, needs compute shaders, slower without hardware ray tracing (reported by secondary sources) — [Digital Production](https://digitalproduction.com/2026/12/17/unity-6-7-lts-bounce-lighting-urp/)
- **Neural Texture Compression**: smaller textures in memory and on disk; one report calls it experimental, another does not — [Flux Gamer](https://fluxgamer.com/unity-6-7-lts-release-surface-cache-gi-neural-textures)
- **Unity CLI**: anything done by clicking in the Hub or editor, such as installing editors, creating projects, building, testing or editing scenes, can be scripted — [Unity Discussions](https://discussions.unity.com/t/unity-6-7-lts-is-now-available/1743329)
- **GPU Resident Drawer**: Unity claims up to 50% less CPU frame time in large scenes — [Unity 6 Preview post](https://activation.unity3d.com/blog/engine-platform/unity-6-preview-release). An independent test cut batches to 128 in its scene — [The Knights of U](https://theknightsofu.com/boost-performance-of-your-game-in-unity-6-with-gpu-resident-drawer/). It slightly raises GPU work, so GPU-bound games may get slower — [Unity 6.4 Manual](https://docs.unity3d.com/6000.4/Documentation/Manual/urp/gpu-resident-drawer-performance.html)
- **Adaptive Probe Volumes**: places light probes automatically and can reduce or remove the need for lightmaps — [Unity Discussions](https://discussions.unity.com/t/boost-rendering-performance-and-achieve-more-engaging-visuals/1529800)
- **Method reload**: methods tagged `[MethodReload]` swap in new code while the game runs, covering loops, delegates and coroutines (a running coroutine keeps its old body); `[OnMethodReloaded]` runs on live objects afterwards; newly added methods need a full compile — [Unity blog](https://unity.com/blog/skipping-domain-reload-faster-iteration-using-the-methodreload-feature). A near-identical `[HotReload]` exists in the Unity Pipeline package, for the editor and Mono development builds — [Pipeline 0.6 manual](https://docs.unity3d.com/Packages/com.unity.pipeline@0.6/manual/hot-reload.html). Which release each ships in was not confirmed.
- **Unity 7**: announced at Unite Seoul 2026; moves to CoreCLR and reloads only the code that changed — [Unity blog](https://unity.com/blog/unite-seoul-keynote-2026-recap). Public beta reported from 14 December 2026, with C# 14 — [AI Game Dev](https://ai-game.dev/blog/unity-7-beta-coreclr-csharp-14)

### Inferences
- Best-received direction, judged from what users had been asking for: shorter waits (scene-only Play, method reload) and light without baking. Ultra Maker already has live script reload and real-time bounce light, so these are strengths to present, not gaps to fill.
- The new Hierarchy (columns, large-scene speed) and Lighting Search suggest that finding things in big scenes is a real need: filter by type, tag, light, or cost.
- The CLI and Project Auditor show Unity moving toward scriptable, checkable projects, the same direction as an agent-driven engine.

### Gaps
- No user reaction data for 6.6 or 6.7 could be read; the announcement threads were unreachable.
- Contents of 6.1 were not confirmed.

## Q5. Which features are widely considered a burden, and should not be copied as they are?

### Takeaway
The loudest complaints are about waiting (code reload), choosing (three render pipelines, overlapping UI and input systems) and heavy asset management (Addressables). Unity is removing the first two itself, which is the strongest evidence they were mistakes.

### Cited Findings
- **Code (domain) reload**: one analysis measured about 2 seconds of compiling followed by 10-14 seconds of reload that locks the editor — [Akash Bhatt](https://theakashbhatt.com/unity-editor-slow-fixes/) (attribution uncertain). A forum user disagrees: reload is 1-2 seconds and asset-import pop-ups are the real delay — [Unity Discussions, "Why is Domain Reload sooo slow"](https://discussions.unity.com/t/why-is-domain-reload-sooo-slow-and-will-this-ever-be-fixed/798176?page=3)
- Skipping the reload brings its own trap: static state must be reset by hand — [Akash Bhatt](https://theakashbhatt.com/unity-editor-slow-fixes/) (attribution uncertain)
- **Three render pipelines**: a forum developer says the split caused a lot of confusion for teams choosing early; shaders made for one pipeline do not work in another; the 6.0 Render Graph change broke older effects and assets — [Unity Discussions, "Render Pipelines strategy for 2026"](https://discussions.unity.com/t/render-pipelines-strategy-for-2026/1710004?page=34). A solo developer had to rewrite shaders when switching — [itch.io devlog, June 2025](https://algorocks.itch.io/mini-tank-mayhem/devlog/973973/monthly-transmission-manifest-june-2025-improving-the-visual)
- Unity is now heading for one pipeline; the Built-In one goes in Unity 7 — [Unity Discussions, "The path to a single render pipeline in Unity 7"](https://discussions.unity.com/t/the-path-to-a-single-render-pipeline-in-unity-7/1737908)
- **Addressables**: praised for asynchronous loading and reference-counted memory, but the API is called "a mess" with methods that "behave radically different in build and editor" and poor documentation — [Unity Discussions, "Addressables Frustrating in Practice"](https://discussions.unity.com/t/addressables-frustrating-in-practice/806676). A 2022 thread is titled "Addressables is still not production ready", though a developer with shipped games disagreed — [Unity Forum](https://forum.unity.com/threads/addressables-is-still-not-production-ready-in-2022.1323726/)
- **Input System**: "complex but feature-rich", with about half a millisecond extra cost when receiving input in one report (2019-2021) — [Unity Discussions, "new input system vs Rewired"](https://discussions.unity.com/t/unitys-new-input-system-vs-rewired/806152)
- **Packages that change or are dropped**: reviewers complain of features "suddenly being deprecated which can royally mess up your project" and packages not ready for production — [Capterra page 3](https://www.capterra.com/p/158591/Unity/reviews/?page=3) (attribution uncertain)
- **Default look**: reviewers cite weak default lighting and shadows — [Capterra UK](https://www.capterra.co.uk/software/158591/unity)
- **Trust in pricing**: the per-install Runtime Fee announced in 2023 was cancelled on 12 September 2024 — [Yahoo Finance / Reuters](https://finance.yahoo.com/news/unity-software-scraps-runtime-fee-165652555.html)

### Inferences
Do not copy: a choice of renderer at project start; two or more UI or input systems side by side; asset loading that differs between editor and build; Play Mode that throws edits away; "Apply All" with an unclear target; dozens of separately versioned packages. Do copy: one renderer with quality levels, one simple input map with rebinding saved as differences, automatic streaming, good lighting in a new empty scene.

### Gaps
- No recent (2025-2026) source was found on uGUI versus UI Toolkit, DOTS learning cost, or current Input System sentiment.
- No survey ranks Unity complaints; the above are individual posts.
