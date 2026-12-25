# What developers and players dislike, miss and wish for in Unreal Engine and Unity (state: 24 December 2026)

**How to read the evidence.** Web pages could not be opened from this environment (every fetch was refused by the network settings), so all findings come from search-engine extracts of the linked pages, not from reading the full pages. Quotation marks are only used for text that the extracts showed as wording from the page. Strength labels used below:
- **[official]** = vendor or organiser page (Epic, Unity, GDC, Microsoft, Godot docs, store pages)
- **[press]** = news outlet or known specialist
- **[forum]** = user posts; shows that a complaint exists, not how common it is
- **[blog]** = company blog, SEO page or single author; weak
- One search often returned several pages and a joint extract. Where it did not say which page a detail came from, the best-matching page is linked; check blog-sourced details before quoting them.
- Nothing here was measured by the researcher. No survey was found that ranks complaints directly, so the ranking is a judgement (explained in Inferences).

**Version status, December 2026.** Unreal Engine 5.8 came out in June 2026 ([blog](https://www.biunivoca.com/en/blog/unreal-engine-5-8-all-the-main-news-and-in-depth-information-has-been-released)); 5.9 on 10 December 2026 ([official](https://forums.unrealengine.com/t/unreal-engine-5-9-released/2880274)). Unity 7 alpha appeared around October 2026 ([official](https://discussions.unity.com/t/coreclr-scripting-and-net-update-october-2026/1738338)), its beta was planned for December 2026 and the full release for Q1 2027 ([official](https://unity.com/news/unity-7-roadmap-revealed-at-unite-seoul)); one blog already describes a beta build ([blog](https://ai-game.dev/blog/unity-7-beta-coreclr-csharp-14)). Complaints written about UE 5.0-5.6 or Unity 6 may already be partly fixed; this is marked per item.

## 1. What are the most frequent complaints about Unreal and Unity?

### Takeaway
Unreal's main problem is what reaches the player (stutter, soft image, heavy default features) plus slow C++ iteration, binary assets and thin documentation. Unity's main problem is what the developer lives with every minute (waiting after each script change, three render pipelines, unfinished or replaced features, broken trust). Both vendors spent 2026 on exactly these points, which confirms the complaints, but most fixes are new, optional, experimental or due in 2027.

### Cited Findings

#### Ranked list (cause, evidence, best known solution)

**1. Stutter in Unreal games: two different problems**
- *Shader (PSO) stutter.* Cause: the pipeline is compiled right before the first draw and the frame waits ([80.lv, on Epic's 2025 article, press](https://80.lv/articles/epic-games-devs-on-solutions-to-unreal-engine-5-shader-stuttering-issues)). Creating one on demand can stall the game for 100 ms or more ([Tom Looman, press](https://tomlooman.com/unreal-engine-psocaching/)).
- Older remedy: a recorded ("bundled") cache. It needs someone to play through the game to collect data, so it is laborious and often incomplete, and drivers or game updates invalidate it ([80.lv](https://80.lv/articles/epic-games-devs-on-solutions-to-unreal-engine-5-shader-stuttering-issues)).
- Newer remedy: PSO precaching since UE 5.2 compiles while content loads. It compiles on average about 5 times more pipelines than are needed, and Epic says a gap in coverage remains ([Epic tutorial, official](https://dev.epicgames.com/community/learning/tutorials/xjzE/unreal-engine-epic-for-indies-game-engines-shader-stuttering-ue-s-solution)).
- Developers told Digital Foundry these systems did not work properly from 5.1 to 5.4 without specialised work ([Wccftech, press](https://wccftech.com/unreal-engine-5-shader-compilation-systems-prevent-stuttering-not-work-properly/)).
- *Traversal stutter.* A separate problem: loading and activating level content while the player moves. Epic's guide names component registration, BeginPlay, PostLoad, physics-state creation, and garbage collection landing in the same frame as streaming ([Epic Level Streaming Hitching Guide, official](https://dev.epicgames.com/community/learning/tutorials/qpll/unreal-engine-level-streaming-hitching-guide)).
- It survives even in the best cases: Digital Foundry found ARC Raiders free of shader stutter, but still with traversal hitches when CPU-limited ([NeonLightsMedia on Digital Foundry, blog, late 2025](https://www.neonlightsmedia.com/blog/arc-raiders-pc-performance-ue5-stutter-fix)).
- *Best known solutions:* see section 2.

**2. Unity: waiting after every script change (domain reload)**
- Cause: Unity on Mono unloads and reloads the whole managed code space after each script change and on entering Play mode. The 6000.7 manual still describes AppDomain reloads ([Unity manual, official](https://docs.unity.com/en-us/engine/6000.7/manual/programming-environment/scripting-backends/coreclr)).
- A long forum thread, "Why is 'Domain Reload' sooo slow, and will this ever be fixed?", spans several pages ([forum](https://discussions.unity.com/t/why-is-domain-reload-sooo-slow-and-will-this-ever-be-fixed/798176)); another is titled "Reloading Domain, Importing Assets - Killing Development" ([forum](https://discussions.unity.com/t/reloading-domain-importing-assets-killing-development/1573916)). One blog treats 90 seconds on large projects as a typical case to fix ([blog](https://bugnet.io/blog/fix-unity-domain-reload-takes-90-seconds-large-projects)).
- Market proof: a third-party plug-in called Hot Reload is on the Asset Store best-seller page with about 300 reviews ([Asset Store, official](https://assetstore.unity.com/best-selling-tools)).
- It also hurts AI agents: Unity MCP connections drop at each reload ([StraySpark, blog, 2026](https://www.strayspark.studio/blog/unity-mcp-keeps-disconnecting-domain-reload)).
- *Status of the fix:* Unity 7 replaces it with a reload of only what changed; entering Play mode without reload is the default from 6.6. Unity's example: LORDNINE enters Play mode in 6 s instead of 16 s ([Unity, July 2026, official](https://unity.com/blog/unite-seoul-keynote-2026-recap)). An experimental MethodReload package patches small method edits through an interpreter, with limits on which changes it accepts ([Unity Discussions, official](https://discussions.unity.com/t/skipping-domain-reload-faster-iteration-using-the-methodreload-feature/1740090)).
- *New trap:* static variables are no longer reset automatically between runs ([blog, 2026](https://tamamini.com/blog/unity-7-alpha-coreclr-editor/)).

**3. Performance on ordinary hardware (Unreal's modern defaults)**
- Tim Sweeney (August 2025) blamed the order of development: studios build for high-end machines and test weak ones at the end; he promised automated optimisation tools and more education ([VGC, press](https://www.videogameschronicle.com/news/unreal-engine-5-performance-issues-are-mainly-due-to-devs-not-optimising-properly-epic-ceo-tim-sweeney-says/); [TechSpot, press](https://www.techspot.com/news/109267-performance-woes-unreal-engine-5-games-developers-fault.html)). Critics answered that this shifts the blame and that small teams lack the staff ([blog](https://clawsomegamer.com/tim-sweeney-on-unreal-engine-5-optimization-issues-the-main-cause-is-order-of-development/)).
- Borderlands 4 (September 2025) launched to mostly negative Steam reviews over performance and crashes ([PC Gamer, press](https://www.pcgamer.com/games/fps/borderlands-4-launches-to-mostly-negative-reviews-on-steam-thanks-to-widespread-performance-problems-and-crashes/)).
- *Status:* the engine is improving. A test found about 17% lower CPU use in 5.6 than in 5.4 ([Yahoo Tech, press, 2025](https://tech.yahoo.com/gaming/articles/unreal-engine-5-6-30-121500904.html)). UE 5.8 added Lumen Lite, about twice as fast as Lumen High, and made MegaLights production ready ([Tom Looman, 2026, press](https://tomlooman.com/unreal-engine-5-8-performance-highlights/)). UE 5.9 speeds up Nanite culling in dense scenes ([Epic, official](https://www.unrealengine.com/news/unreal-engine-5-9-is-now-available)).

**4. Soft or smeared image from temporal techniques**
- See section 2. Developers report ghosting in reflections with Lumen + TSR ([Epic forum](https://forums.unrealengine.com/t/ghosting-in-reflections-lumen-tsr/1556997)); Epic keeps an official TSR feedback thread ([Epic forum](https://forums.unrealengine.com/t/tsr-feedback-thread/883977)), and its own guide says artifacts cannot always be removed entirely ([official](https://dev.epicgames.com/community/learning/tutorials/mjo7/unreal-engine-temporal-quality-guide)).
- A flicker and fine-noise thread exists for UE 5.7/5.8 on RTX 4070 and 5060 Ti ([Epic forum, 2026](https://forums.unrealengine.com/t/persistent-flickering-and-fine-visual-noise-in-ue-5-7-5-8-rtx-5060-ti-and-rtx-4070/2848528)).

**5. Unity: several render pipelines, features that exist in only one of them**
- Built-in was marked deprecated in 6.5 and HDRP gets no new features ([Unity "Render Pipelines strategy for 2026", official + forum](https://discussions.unity.com/t/render-pipelines-strategy-for-2026/1710004/print)). The thread reached at least 39 pages, a sign of how strongly it is felt ([page 39](https://discussions.unity.com/t/render-pipelines-strategy-for-2026/1710004?page=39)).
- Complaints there: custom URP features are a "borderline nightmare" because of the split between Render Graph and non-Render Graph; URP lacks physical light units, emissive weight, real-time area and tube lights; basic tasks need a lot of boilerplate; a studio had moved from HDRP to URP although it used nearly all HDRP features ([forum](https://discussions.unity.com/t/render-pipelines-strategy-for-2026/1710004/print)).
- *Status:* Unity 7 has one pipeline (URP). Built-in is gone from 7.0 and supported in 6.7 LTS until the end of 2028; HDRP is deprecated in 7.0 and removed after the first Unity 7 LTS (estimated end of 2027) ([Unity, official](https://discussions.unity.com/t/the-path-to-a-single-render-pipeline-in-unity-7/1737908)). Users reply that many store packages still target Built-in and that rebuilding HDRP features in URP could take years ([same thread](https://discussions.unity.com/t/the-path-to-a-single-render-pipeline-in-unity-7/1737908)).

**6. Trust in Unity after the Runtime Fee**
- Announced September 2023, cancelled 12 September 2024 before anyone was charged. Prices then rose: Pro +8% to $2,200 and Enterprise +25%, and both +5% on 12 January 2026 (Pro now $2,310 a year) ([cloudspress, blog](https://www.cloudspress.com/unity-canceled-its-runtime-fee-heres-what-developers-pay-now/)).
- Concrete loss: Mega Crit moved Slay the Spire 2 to Godot after more than two years of work in Unity ([PC Gamer, April 2024, press](https://www.pcgamer.com/games/card-games/slay-the-spire-2-ditched-unity-for-open-source-engine-godot-after-2-years-of-development/)) and called Unity's conduct a "violation of trust" ([80.lv, press](https://80.lv/articles/slay-the-spire-2-is-sticking-with-godot-leaving-unity-behind)).
- *Best known solution:* a licence that cannot be changed afterwards (Godot: MIT).

**7. Unreal: slow C++ compile and iteration**
- Threads: "Losing hours and days to re-compiling a project when making extremely small changes" ([Epic forum](https://forums.unrealengine.com/t/losing-hours-and-days-to-re-compiling-a-project-when-making-extremely-small-changes/2763533)); "UE5 C++ Compile Time is Substantially Longer", with one team going from 16 to 30 minutes ([Epic forum](https://forums.unrealengine.com/t/ue5-c-compile-time-is-substantially-longer/619980)). Cause: edits to widely included headers and reflected types; edits to function bodies stay fast (same threads).
- *Best known solution:* a text script language with instant reload. Hazelight (It Takes Two, Split Fiction) wrote most gameplay in its open-source AngelScript integration: instant reload, near-C++ speed when transpiled, and a VS Code extension with completion and rename. The cost: it needs a modified engine source build ([Hazelight, vendor's own claims](https://angelscript.hazelight.se/); [independent write-up, blog](https://goldensyrupgames.com/blog/2024-10-09-angelscript-integration-tests/)). Epic's own answer is Verse, which becomes the gameplay language of UE6; early access is targeted for late 2027 ([blog summary](https://aplusgamesstudio.com/blog/unreal-engine-6-what-developers-should-know)).

**8. Unreal: binary assets, no merging**
- Blueprints and maps (.uasset, .umap) cannot be merged; if two people edit one, one version is thrown away ([StraySpark, blog, 2026](https://www.strayspark.studio/blog/version-control-ue5-git-lfs-perforce)). The accepted practice is exclusive locking in Perforce (`+l` typemap) ([gameheim, blog](https://www.gameheim.com/docs/perforce-file-locking-unreal-assets)); Epic publishes a Perforce guide ([official](https://dev.epicgames.com/community/learning/tutorials/O4MG/unreal-engine-ue5-perforce-best-practices)).
- *Best known solution:* text scene and resource files, as in Godot, that ordinary Git can compare and merge. Inside Unreal only visual comparison (diff) of Blueprints exists, not merging ([Perforce, vendor](https://www.perforce.com/blog/p4/how-use-unreal-engine-5-perforce)).

**9. Unreal: thin documentation and a steep learning curve**
- C++ reference is described as auto-generated and "next to useless", without examples or intent; people learn through the debugger and engine source ([Epic forum](https://forums.unrealengine.com/t/why-does-this-suck-so-badly/268180); [Epic forum](https://forums.unrealengine.com/t/ue-cpp-documentation-is-very-limited/777830)). *These threads are several years old.*
- *Status:* Epic now ships an in-editor assistant and an expanded MCP server (5.9) ([ixbt.games, press, 12 Dec 2026](https://ixbt.games/en/news/2026/12/12/epic-games-released-unreal-engine-59-what-changed-in-the-game-engine.html)).

**10. Size and start-up time of both engines**
- One developer built the same small game base twice: Unity install 21 GB (with Hub) against 164 MB for Godot; editor load 80 s against 13.5 s; script compile 15.5 s against 0.5 s; first export 15 min against 2.5 s; frame rate about equal. Commenters questioned the method ([Automaton West, press](https://automaton-media.com/en/news/developer-makes-the-same-game-twice-in-unity-and-godot-after-struggling-to-choose-an-engine-delivering-detailed-comparison-of-the-pros-and-cons/)). One person, one machine.
- Unreal: 30-60 GB per engine version, and a shared cache of 80-100 GB is "not unusual" ([diruim, blog](https://diruim.com/guides/unreal-derived-data-cache/) and similar clean-up guides).
- An empty UE 5.3 Windows Shipping build is 321 MB uncompressed ([georgy.dev, blog](https://georgy.dev/posts/reducing-mobile-build-size/)).

**11. Unity: unfinished, replaced or unowned features**
- DOTS/ECS: users said it was usable in production only "if you are willing to take ownership of the packages yourself" and complained of a constantly changing API ([forum, about 2019-2020, dated](https://discussions.unity.com/t/is-dots-production-ready/741314)). No good 2026 source found for UI Toolkit, animation or networking.
- Unity 7 again brings a list of breaking changes ([Unity, official](https://discussions.unity.com/t/planned-breaking-changes-in-unity-7-0/1740094)), although marketing speaks of "zero rebuilding" ([official](https://unity.com/news/unity-7-roadmap-revealed-at-unite-seoul)).
- Unreal has a similar habit: most new features in 5.9 are marked Experimental ([ixbt.games, press](https://ixbt.games/en/news/2026/12/12/epic-games-released-unreal-engine-59-what-changed-in-the-game-engine.html)), and Blueprints, Actors and the C++ gameplay framework are reported to be absent from the first UE6 early access ([blog](https://aplusgamesstudio.com/blog/unreal-engine-6-what-developers-should-know)).

**12. Basics must be bought or built (mainly Unity)**: see section 3.

**13. Editor crashes and slow editor (Unreal)**
- 5.7 start-up crashes were traced to Intel NPU drivers ([Epic forum](https://forums.unrealengine.com/t/cant-open-unreal-5-7-crash/2715943)) and to damaged caches (Zen/DerivedDataCache), cured by deleting them ([Epic forum](https://forums.unrealengine.com/t/ue-5-7-crashes-on-startup/2677074)). Frequency unknown.

#### Which engines are used, and who is moving
- GDC, November 2026: Unreal 35% (from 42%), Unity 28% (from 30%), proprietary engines 23% (from 19%); 11% of respondents work at indie studios using Godot (from 7%) ([GDC, official](https://gdconf.com/state-of-the-game-industry-november-2026/)). The report has 2,600+ respondents, the engine question went to about 1,200 developers, and the sample shifted towards the US and AAA, so comparisons with the year before are weak ([GameDev Reports, secondary](https://gamedevreports.substack.com/p/gdc-the-state-of-the-game-industry-52b)).
- Same survey, AAA only: 53% in-house engines (from 44%), Unreal 41% (from 47%) ([Automaton Japan, press](https://automaton-media.com/articles/newsjp/20261113-479125/)).

### Inferences
- Ranking basis: (a) whether the vendor itself made the point a headline of its 2026 releases, (b) whether it damages sales or blocks daily work, (c) amount of independent evidence. Items 1-6 meet at least two; items 7-13 rest mainly on forums and blogs.
- The two complaints with the strongest evidence are stutter and script-change waiting: vendor, press, users and paid products all point to them.
- "Text files, instant reload, no compile, small download, one renderer" answers items 2, 5, 7, 8 and 10 together. Both big engines are only now moving in this direction (Unity 7, Verse in UE6).
- Defaults matter more than options: Epic's remedies existed for years, but games shipped without them because they were optional or needed expert set-up.

### Gaps
- No survey was found that asks developers to rank their complaints; how common each one is can only be estimated.
- Reddit and Hacker News threads did not appear in search results and could not be opened.
- Crash frequency, Unity editor speed in large projects, and the state of UI Toolkit, animation and networking packages in 2026 are not covered by reliable sources.
- A claim that the share of new projects started in Unity fell from 62% (2023) to 49% (2026), attributed to GDC by a blog, does not match GDC's published figures and should not be used.
- JetBrains' 2025 report shows Unity at 64% among AAA studios ([JetBrains, official](https://blog.jetbrains.com/dotnet/2026/01/29/game-dev-in-2025-excerpts-from-the-state-of-game-development-report/)), which clashes with GDC; its audience is probably Unity-heavy C# users. Prefer GDC for engine shares.

## 2. Look and performance: what do players and developers say, and which techniques fix it?

### Takeaway
Players punish stutter much more than modest graphics. The well-regarded Unreal games got there by leaving out the heavy new features and engineering the streaming. The fixes are known: compile every pipeline before it is needed, spread activation work over frames, separate simulation from display, and offer a sharp non-temporal image as a choice.

### Cited Findings

**What players say**
- An analysis of about 27,000 Steam reviews of 95 games: about 4.6% mention performance; reviews that mention stutter are negative 42.1% of the time, against 15.8% for all reviews ([jumbojelly, blog, 2026; method not verified](https://jumbojelly.com/shader-compilation-stutter-steam-launch/)).
- Elden Ring's negative PC reviews were mostly about frame rate and stutter ([GamesRadar, press, 2022](https://www.gamesradar.com/elden-ring-hardware-causing-mixed-steam-ratings-despite-record-player-counts/)): not an Unreal game, so stutter is an industry problem.
- 720p upscaled with TSR to 1440p/4K looks "dramatically bad" on a 4K screen, and software Lumen reflections degrade at such resolutions; the cause given is features eating the CPU/GPU time budget ([NeoGAF summary of a Digital Foundry discussion, forum](https://www.neogaf.com/threads/digital-foundry-what-can-be-done-about-unreal-engine-5-games-with-image-quality-performance-issues.1693808/)).
- Upscaling is widely accepted, frame generation much less: it does not repair a low base frame rate ([TechSpot, press](https://www.techspot.com/article/3121-frame-gen-wont-fix-performance/); [XDA, opinion](https://www.xda-developers.com/gamers-prefer-upscaling-over-frame-generation/)). Many see upscaling as an excuse for poor optimisation ([XDA, opinion](https://www.xda-developers.com/upscaling-tech-is-ruining-the-gaming-industry-but-i-think-were-too-far-gone/)).

**The positive example: ARC Raiders (Unreal Engine 5, late 2025)**
- Embark left out Lumen, Nanite and Virtual Shadow Maps, used NVIDIA's engine branch, ordinary mesh LODs and aggressive asset streaming; the price is visible LOD changes and some light leaks ([Tech4Gamers on Digital Foundry, press](https://tech4gamers.com/arc-raiders-unreal-engine-5-optimization/)).
- Lowering its dynamic global illumination from Ultra to High gains about 24% with almost no visible difference ([NeonLightsMedia, blog](https://www.neonlightsmedia.com/blog/arc-raiders-pc-performance-ue5-stutter-fix)).

**Techniques: shader stutter**

| Technique | Where | Strength | Weakness |
|---|---|---|---|
| Recorded pipeline cache | Unreal | Exact, few pipelines | Someone must play everything; goes stale ([80.lv](https://80.lv/articles/epic-games-devs-on-solutions-to-unreal-engine-5-shader-stuttering-issues)) |
| Precaching while loading | Unreal 5.2+ | Automatic | About 5x too many pipelines; gaps remain ([Epic](https://dev.epicgames.com/community/learning/tutorials/xjzE/unreal-engine-epic-for-indies-game-engines-shader-stuttering-ue-s-solution)) |
| Ubershader + optimised variant compiled in the background + detection at load | Godot 4.4+ | Something can always be drawn at once; no recording | "Not a perfect solution"; not in the OpenGL renderer ([Godot docs, official](https://docs.godotengine.org/en/stable/tutorials/performance/pipeline_compilations.html)) |
| Precompiled shaders delivered by the store (Advanced Shader Delivery) | Unreal 5.8+, DirectX 12 | Survives driver updates | Microsoft stores only for now; Epic says keep the other methods ([TechSpot, press](https://www.techspot.com/news/114326-unreal-engine-58-introduces-advanced-shader-delivery-support.html); [Microsoft, official](https://devblogs.microsoft.com/directx/introducing-advanced-shader-delivery/)) |
| Fewer variants | Unreal 5.8 reduces shader counts and permutations ([Looman](https://tomlooman.com/unreal-engine-5-8-performance-highlights/)); Unity 6.7 claims up to 90% shorter shader builds with a new profile ([Unity, official](https://unity.com/blog/unite-seoul-keynote-2026-recap)) | Attacks the root cause | Needs discipline in material design |

**Techniques: traversal stutter** ([Epic Hitching Guide, official](https://dev.epicgames.com/community/learning/tutorials/qpll/unreal-engine-level-streaming-hitching-guide); [Epic "Great Hitch Hunt", official](https://dev.epicgames.com/community/learning/tutorials/6XW8/unreal-engine-the-great-hitch-hunt-tracking-down-every-frame-drop))
- Give every activation step a time budget per frame and carry the rest over. Unreal 5.5 defaults: 5 ms for adding actors, 1 ms for unregistering components.
- Set a budget per object to find slow start-up code.
- Keep static scenery out of the object system: instancing or the Fast Geometry Streaming plug-in (experimental in 5.6, developed together with CD Projekt: [Hardware Busters, press](https://hwbusters.com/news/the-witcher-4-unreal-engine-5-switch-wasnt-about-cyberpunk-and-a-matrix-demo-is-what-settled-it/)).
- Create physics state on another thread. Epic did not recommend shipping this in 5.5/5.6.
- Never let garbage collection and streaming fall into the same frame; trigger collection in quiet moments, incrementally, not as a full purge.
- UE 5.8 adds an opt-in loader that spreads requests over time, starting with a quarter of them ([Looman](https://tomlooman.com/unreal-engine-5-8-performance-highlights/)).

**Techniques: image quality**
- TAA blends earlier frames, hence blur and ghosting; deferred rendering made MSAA too expensive ([factlen, blog](https://factlen.com/news/why-modern-games-force-taa-the-trade-off-between-ghosting-and-performance-30345-adf5557d)).
- MSAA: sharp edges, no ghosting, but does not treat shiny shimmer; in Unreal only with the forward renderer ([techfuelhq, blog, 2026](https://techfuelhq.com/gaming/anti-aliasing-on-or-off-2026/)).
- SMAA: cheap and sharp, some shimmer left. DLAA: best temporal quality at native resolution, NVIDIA RTX only ([Windows Forum guide, blog](https://windowsforum.com/news/pc-game-anti-aliasing-when-to-use-msaa-taa-smaa-or-dlaa.445513/)).
- Players disagree: some want SMAA, others consider TAA necessary ([Steam thread, forum](https://steamcommunity.com/app/1643320/discussions/0/4701287772393185740)). So it must be a menu choice.

**Techniques: smooth motion (frame pacing)**
- Run game logic at a fixed step and interpolate for display; without interpolation, 50 Hz physics on a 60-144 Hz screen looks like stutter ([John Austin, blog, 2019](https://johnaustin.io/articles/2019/fix-your-unity-timestep); [Unity manual, official](https://docs.unity3d.com/2022.3/Documentation/Manual/TimeFrameManagement.html)).
- Limit how much simulation time one slow frame may catch up (`Time.maximumDeltaTime` in Unity), or one hitch causes more (same sources).
- Player guides recommend a frame cap the machine can hold, just below the refresh rate ([itechguides, blog, 2026](https://www.itechguides.com/phantom-blade-zero-pc-settings-for-smoother-performance-and-higher-fps/)).

**What a PC settings menu should contain** (put together from 2026 player guides, not from one standard)
- Shader compilation before play with visible progress; frame cap with separate limits for menus and for an unfocused window; field of view; motion blur off, separate for world and weapon; upscaler choice (DLSS/FSR/XeSS) with quality levels ([hone.gg](https://hone.gg/blog/modern-warfare-4-best-pc-settings); [allthings.how](https://allthings.how/phantom-blade-zero-best-pc-settings/); [boostingfactory](https://www.boostingfactory.com/modern-warfare-4/blog/best-mw4-pc-settings)).

### Inferences
- The most effective design is the Godot one taken to its end: few shader variants, a general fallback that is always ready, and compilation of everything the project contains at load. An engine that keeps the number of material variants small can list every pipeline a project needs; in Unreal the large number of permutations is what makes precaching wasteful and incomplete.
- A check tool that plays the game by itself and fails when a frame exceeds a budget would answer Sweeney's "tested too late" problem directly. Neither engine was found to do this by default.
- Good defaults: SMAA or MSAA on, temporal methods optional, motion blur off or easily disabled, frame cap at the display rate.

### Gaps
- No Digital Foundry test of UE 5.7-5.9 for traversal stutter was found, nor frame-time measurements with and without Fast Geometry Streaming.
- Digital Foundry's work was only reachable through secondary reports.
- Dynamic resolution, variable-refresh displays and the delay added by frame caps: nothing solid found. Unity's own pipeline warm-up (GraphicsStateCollection) was not covered by the results.
- No survey on how many players switch off temporal methods.

## 3. What do small teams always have to build themselves or buy?

### Takeaway
The Asset Store best-seller list is the clearest evidence: inspector tools, tweening, saving, fast code reload, dialogue, input rebinding, pathfinding, inverse kinematics and "game feel" are what Unity developers pay for again and again. In Unreal the pieces exist, but the settings menu is sample code (Lyra), not an engine feature.

### Cited Findings

| Need | Evidence that teams buy or build it | Best known solution |
|---|---|---|
| Save and load | Easy Save, about 1,040 reviews ([Asset Store](https://assetstore.unity.com/best-selling-tools)); Unreal sellers list save/load among the standard bundles ([StraySpark, April 2026](https://www.strayspark.studio/blog/selling-plugins-fab-marketplace)) | One call to save, slots, automatic backup on each save ([UnrealBits Save System](https://unrealbits.gumroad.com/l/savesystem)) |
| Dialogue and quests | Dialogue System for Unity, about 850 reviews ([Asset Store](https://assetstore.unity.com/best-selling-tools)) and dialogue is a standard bundle on Fab ([StraySpark, April 2026](https://www.strayspark.studio/blog/selling-plugins-fab-marketplace)) | Dialogue written as plain text: SUDS, free, MIT ([assetsifter, 2026](https://assetsifter.com/best/best-free-ue5-plugins/)) |
| Inspector and editor tools | Odin Inspector, about 790 reviews ([Asset Store](https://assetstore.unity.com/best-selling-tools)), licensed per seat ([Odin](https://odininspector.com/pricing)); editor tools are called the highest-earning category ([blog, 2026](https://generalistprogrammer.com/tutorials/unity-asset-store-selling-guide-revenue)) | Automatic property panels from annotated code |
| Input and rebinding | Rewired, $45, 411 reviews; a reviewer's main gripe is the remapping screen, especially for translation ([Asset Store](https://assetstore.unity.com/packages/tools/utilities/rewired-21676/reviews)) | Actions instead of keys, plus a ready rebinding screen |
| Tweening, game feel | DOTween Pro and Feel (244 reviews, 5.0) are best-sellers ([Asset Store](https://assetstore.unity.com/best-selling-tools)) | Built-in tweens and feedback presets (shake, flash, freeze) |
| Fast code reload | Hot Reload, about 300 reviews ([Asset Store](https://assetstore.unity.com/best-selling-tools)) | Engine-level reload |
| Visual scripting, AI behaviour | Playmaker, 3,421 reviews, among the most reviewed ([Asset Store; snapshot is old](https://assetstore.unity.com/top-assets/top-paid)) | Built-in state machines and behaviour trees |
| Pathfinding, IK | A* Pathfinding Pro and Final IK are best-sellers ([Asset Store](https://assetstore.unity.com/best-selling-tools)) | Built-in navigation and IK |
| Settings menu | Unreal: `UGameUserSettings` stores values, the menu itself is in the Lyra sample ([Epic docs, official](https://dev.epicgames.com/documentation/en-us/unreal-engine/scalability-and-device-profiles-in-lyra-sample-game-for-unreal-engine)); people extract it into plug-ins ([LyraUI](https://github.com/oivio/LyraUI), [Ultimate CommonUI Menu System](https://github.com/Adriwin06/Ultimate-CommonUI-Menu-System) with DLSS/FSR/XeSS/TSR options) | Ready menu; local settings (graphics, volume) kept apart from cloud settings (key bindings), as Lyra does |
| Online sessions | Free Advanced Sessions plug-in is the usual advice ([assetsifter, 2026](https://assetsifter.com/best/best-free-ue5-plugins/)) | Built in |

- A solo developer writes that settings are often underestimated in small projects and that a complete configuration system takes a lot of time; localisation was unplanned and gamepad support was pushed back ([Past Due: Midnight, Steam](https://steamcommunity.com/app/4548250)). Another had controller support on the backlog for a long time; designing the interface for a controller early helped ([Yurei devlog](https://brightflask.itch.io/yurei/devlog/847274/art-finalized-and-controller-support-devlog-48)).
- Known traps in rebinding: keyboard bindings load back but controller bindings do not; bindings reset between scenes or at each start; wanted: mouse buttons, reset to default, saving between sessions ([itch.io post](https://itch.io/post/7364552) and other posts in the same search; exact post per trap not confirmed).
- Translation: Steam expects achievement names and descriptions in every language of the game and flags missing text ([Steamworks, official](https://partner.steamgames.com/doc/features/achievements/ach_guide?language=english)).

**Accessibility as a list of requirements**
- The Accessible Games Initiative defines 24 tags; "Full Input Remapping" must cover all controls, not only buttons; subtitles must cover all speech, with a minimum default text height of 32 at 1080p ([criteria, March 2025, official](https://accessiblegames.com/wp-content/uploads/2025/03/Accessible-Games-Initiative-Tags-and-Criteria-March-2025.pdf)).
- In November 2026 EA, Google, Nintendo of America, Riot, Ubisoft and Xbox adopted the tags ([press release](https://au.finance.yahoo.com/news/six-companies-adopt-accessible-games-180000037.html)).
- About a third of developers build accessibility features; of those, basic remapping 65%, colour alternatives 58%, clear subtitles 52%, full remapping 37% (attributed to GDC 2026 by a blog; another gives 28% and 64%) ([VoxBooster, blog](https://voxbooster.com/blog/game-accessibility-features-statistics-2026/)).

### Inferences
- A useful "ready in every new project" set, in order of evidence: saving with slots and backups; settings menu with graphics, sound, controls and accessibility; actions with a rebinding screen for keyboard, mouse and controller; dialogue and quests in plain text; tweens and feedback presets; translation tables; subtitles that meet the tag criteria.
- With text formats, an AI agent can fill dialogue, translation and settings files directly, which store plug-ins with their own editors make hard.

### Gaps
- No sales figures. Review counts are a stand-in, and some store snapshots are years old.
- Fab best-seller data for Unreal was not found.
- No evidence found, for or against, on inventory, camera controllers, object pooling, debug consoles or analytics as separate pain points. Common knowledge says they are rebuilt often, but no source was located.

## 4. What do people praise in Godot, Blender and other tools?

### Takeaway
Godot is praised for being free for good, tiny, instant and readable; the praise is about friction, not power. It is criticised for 3D scale, streaming, consoles and ecosystem. Blender's lesson is that procedural parameters stay editable, which is lost on export to either engine.

### Cited Findings
- **Reasons to choose Godot:** no royalties or subscriptions, open source, 2D tools and simpler code, small footprint ([Outlook Respawn, press, 2026](https://respawn.outlookindia.com/gaming/gaming-guides/godot-for-indie-developers-why-its-gaining-ground-in-2026)). Those who switched often did so for ethical or financial reasons tied to Unity ([Game Developer, press](https://www.gamedeveloper.com/programming/godot-adoption-is-rising-what-are-devs-enjoying-about-the-engine-)).
- **Small and instant:** editor download under 100 MB, opens in seconds on old laptops ([coddy.tech, blog, 2026](https://coddy.tech/docs/gdscript/godot-vs-unreal)); measured comparison in section 1, item 10.
- **What Godot lacks:** no direct counterpart to virtual texturing, large open worlds need manual LOD work, and collaboration tools for large teams are weak ([StraySpark, blog, 2026](https://www.strayspark.studio/blog/godot-4-2026-vs-unreal-indie-developers-comparison)); open worlds and large multiplayer games strain it ([DEV, blog, 2026](https://dev.to/oceanviewgames/which-game-engine-should-you-use-unity-vs-unreal-vs-godot-2026-4ndj)); console ports go through third parties such as W4 Games ([Wikipedia](https://en.wikipedia.org/wiki/Godot_(game_engine))).
- **Blender:** engines do not run its node graphs. Without a bridge, each change means going back, exporting, importing, reassigning materials and repairing what broke ([Medium, blog](https://medium.com/@Jamesroha/blender-geometry-nodes-to-unreal-engine-5-the-procedural-environment-art-guide-05cf8d8b4701)). Blender shader nodes do not transfer. A paid plug-in, AlterMesh, keeps the parameters live inside Unreal while Blender recalculates in the background ([StraySpark, blog, 2026](https://www.strayspark.studio/blog/geometry-nodes-to-unreal-engine-2026-pipeline)).
- **Signs that the big engines are copying this:** Unity 7 promises near-instant Play mode ([official](https://unity.com/blog/unite-seoul-keynote-2026-recap)); UE 5.9 has experimental web export through WebAssembly and WebGPU ([blog](https://infinitebrief.com/blog/unreal-engine-5-9-launch-ai-tools-browser-support)).

### Inferences
- The unoccupied position: Godot's lightness together with 3D scale (streaming worlds, automatic LOD, real-time global illumination) and modelling that stays editable inside the engine. No tool in these results offers all three.
- What makes people switch, in order of evidence: a breach of trust over licence or price; daily friction; fit for the type of game. Graphics quality is mainly a reason to go *to* Unreal: Halo Studios named its lighting and rendering ([Wikipedia](https://en.wikipedia.org/wiki/Halo:_Campaign_Evolved)).

### Gaps
- No documented case of a studio leaving Godot because of 3D limits, except a blog titled "Why We Switched from Godot to Unity" that was not opened ([DEV](https://dev.to/cosmictrinitygames/why-we-switched-from-godot-to-unity-5-hard-lessons-from-an-indie-studio-1ke4)).
- No ranked list of the most wanted Godot features was found.
- Direct praise for Godot's text scene files was not found in a citable source; the advantage is inferred from the merge problem in section 1, item 8.

## 5. What do large ("AAA") productions require, compared with small ones?

### Takeaway
Large studios need control, parallel work by many people and measured performance; they are moving to their own engines where Unreal does not give this. Small teams need short iteration, small scope, many platforms and ready-made basics.

### Cited Findings

**Large productions**
- 53% of AAA developers use in-house engines, 41% Unreal ([Automaton Japan on GDC, press, November 2026](https://automaton-media.com/articles/newsjp/20261113-479125/)). Reasons named: control over rendering, memory and low-level access; genre fit; no royalties. IO Interactive says ready-made engines cannot give the fine control its games need ([ZyntoHub, blog](https://zyntohub.com/2025/12/20/aaa-studios-abandoning-ue5/); [thinkgamerz, blog](https://www.thinkgamerz.com/custom-game-engines-aaa-studios/)).
- *Streamed worlds:* one persistent level divided into grid cells that load by distance (World Partition) ([Epic, official](https://dev.epicgames.com/community/learning/knowledge-base/r6wl/unreal-engine-world-building-guide)).
- *Shared cache of processed assets:* so that each machine does not redo the work (Derived Data Cache) ([Epic, official](https://dev.epicgames.com/documentation/en-us/unreal-engine/derived-data-cache?application_version=5.3)).
- *Build and test farm:* Horde, suited to studios with dedicated staff; complex to set up ([StraySpark, blog](https://www.strayspark.studio/blog/cicd-build-pipelines-ue5-teams)).
- *Version control with locking:* Perforce 45% in AAA; indies and hobbyists use GitHub (61-79%), and 33-38% rely heavily on Google Drive to pass assets around ([JetBrains 2025 report, official](https://lp.jetbrains.com/the-state-of-gamedev-2025/)). Version control use rose to 94% in Perforce's 2026 survey (from 86%) ([Perforce, vendor](https://www.perforce.com/resources/p4/state-of-real-time-workflows)).
- *Lighting and geometry at 60 fps:* what Epic now markets to this group (Lumen Lite, MegaLights, faster Nanite) ([OC3D, press, 2026](https://overclock3d.net/news/software/unreal-engine-5-8-delivers-megalights-and-lumen-lite-with-60-fps-performance-targets/)).

**Small productions**
- About half of the studios (52%) are moving to smaller, more manageable projects; 74% of small teams target new platforms; 62% use AI for coding help ([Unity 2026 report, survey of 300, vendor](https://unity.com/resources/gaming-report); figures via [Wccftech](https://wccftech.com/unity-2026-game-development-report-points-to-smaller-teams-making-games-in-less-time-with-ai/)).

**Target platforms (GDC, November 2026)**
- PC 81%, PlayStation 5 45%, Xbox Series 37%, Steam Deck 32%, Switch 2 29%, Steam Machine 21% ([GDC, official](https://gdconf.com/state-of-the-game-industry-november-2026/)).

### Inferences
- A new engine can serve PC and Steam Deck first and still reach most developers; missing console support excludes roughly the 30-45% who target each console. Console kits are under non-disclosure agreements, so open engines leave it to partners.
- "Works at 60 fps on a Steam Deck by default" is a concrete promise that matches demand, and no evidence was found that either engine gives it by default.
- Large-team requirements that text files satisfy cheaply: parallel editing, review, automated checks. Requirements that need real engineering: cell streaming with time budgets, automatic LOD, shared asset cache, profiler with history, automated play tests.

### Gaps
- No studio-written requirement list was found; this section is put together from tools and surveys.
- Nothing citable found on Gauntlet, One File Per Actor, Unreal Insights or console certification.
- The reasons for returning to in-house engines come mainly from blogs, not from the studios.
