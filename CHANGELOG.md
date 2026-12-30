# Changelog

## [v0.1.0](https://github.com/caspiano/sorcery-engine/releases/tag/v0.1.0) — 2026-12-30

### Features

- feat(examples): explain damage choices and random outcomes in the game spectator ([40e0422](https://github.com/caspiano/sorcery-engine/commit/40e0422))

### Fixes

- fix(random): stabilize target selection and test random outcomes, strikes and layer interactions ([e6794e2](https://github.com/caspiano/sorcery-engine/commit/e6794e2))
- fix(damage): offer player choices for standalone strikes and card damage ([cac04cb](https://github.com/caspiano/sorcery-engine/commit/cac04cb))

### Other changes

- test(rules): verify Mortals follow the King's current controller ([a5e4621](https://github.com/caspiano/sorcery-engine/commit/a5e4621))
- docs(rules): settle Bodach Bogeyman dropping a captive that becomes an ally ([44c84d1](https://github.com/caspiano/sorcery-engine/commit/44c84d1))
- docs(verification): keep findings focused on open questions and limits ([593be94](https://github.com/caspiano/sorcery-engine/commit/593be94))

## [v0.1.0-rc.3](https://github.com/caspiano/sorcery-engine/releases/tag/v0.1.0-rc.3) — 2026-12-30

### Features

- feat(engine): support the Codex tournament opening and death-blow variants ([f8f36a6](https://github.com/caspiano/sorcery-engine/commit/f8f36a6))

### Fixes

- fix(resolution): resume nested effects before their waiting summon batches ([db20fa4](https://github.com/caspiano/sorcery-engine/commit/db20fa4))
- fix(movement): carry Planar Gate grants through route previews until exit ([e4049f5](https://github.com/caspiano/sorcery-engine/commit/e4049f5))
- fix(movement): resolve crossing deaths before continuing a nested walk ([e3c0831](https://github.com/caspiano/sorcery-engine/commit/e3c0831))
- fix(movement): declare granted routes and settle each arrival before resuming ([e324246](https://github.com/caspiano/sorcery-engine/commit/e324246))
- fix(genesis): finish permanent choices before the next entry or end phase ([61103ae](https://github.com/caspiano/sorcery-engine/commit/61103ae))
- fix(engine): preserve spell choices and ordered arrivals across movement and summons ([914b78d](https://github.com/caspiano/sorcery-engine/commit/914b78d))
- fix(movement): apply source protection to each push choice and passenger ([e1130d9](https://github.com/caspiano/sorcery-engine/commit/e1130d9))
- fix(summon): share entry choices when Mephistopheles summons from hand ([2c56c46](https://github.com/caspiano/sorcery-engine/commit/2c56c46))
- fix(layers): check ally conditions across occupied locations in the same region ([6e8f55a](https://github.com/caspiano/sorcery-engine/commit/6e8f55a))
- fix(summon): evaluate active replacements at entry across the entire footprint ([52008e3](https://github.com/caspiano/sorcery-engine/commit/52008e3))
- fix(life): honor each seat’s maximum during exchanges, recovery and Avatar replacement ([d669aff](https://github.com/caspiano/sorcery-engine/commit/d669aff))
- fix(damage): credit sword kills to the bearer after prevention and redirection ([19ec0fb](https://github.com/caspiano/sorcery-engine/commit/19ec0fb))
- fix(properties): keep generated riders in contact with their carriers ([301e92a](https://github.com/caspiano/sorcery-engine/commit/301e92a))
- fix(engine): honor damage choices, competing entries and granted rules across occupied locations ([6e59aab](https://github.com/caspiano/sorcery-engine/commit/6e59aab))
- fix(engine): preserve grants, timing and individual choices across Codex paths ([ad59873](https://github.com/caspiano/sorcery-engine/commit/ad59873))
- fix(engine): enforce Codex rules across declarations, resolution and control ([664c1dc](https://github.com/caspiano/sorcery-engine/commit/664c1dc))
- fix(issue-1): integrate msull00's follow-ups through 5a899d7 ([ccb789d](https://github.com/caspiano/sorcery-engine/commit/ccb789d))
- fix(engine): keep simultaneous Genesis choices independent of passive order ([ff06159](https://github.com/caspiano/sorcery-engine/commit/ff06159))
- fix(engine): repair independent property and entry-order failures ([273c8e4](https://github.com/caspiano/sorcery-engine/commit/273c8e4))
- fix(issue-1): address the reported gaps and bound route offers ([6abcbdd](https://github.com/caspiano/sorcery-engine/commit/6abcbdd))
- fix(rules): integrate msull00’s remaining issue 1 changes through 4f2d513 ([6380bb4](https://github.com/caspiano/sorcery-engine/commit/6380bb4))
- fix(rules): release banished cargo, enforce untap restrictions and clear disabled site Ward ([cbe8517](https://github.com/caspiano/sorcery-engine/commit/cbe8517))
- fix(rules): port Displace vs Ward and Begone! vs untargetable Evil fixes ([24354a5](https://github.com/caspiano/sorcery-engine/commit/24354a5))
- fix(rules): protect Avatars from silence and disable and clear disabled minion marks ([6189f10](https://github.com/caspiano/sorcery-engine/commit/6189f10))

### Other changes

- test(lean): set the damage boards’ maximum life to match their starting life ([36be5dd](https://github.com/caspiano/sorcery-engine/commit/36be5dd))
- test(codex): register the nested settlement counterexample and both replies ([32e24fc](https://github.com/caspiano/sorcery-engine/commit/32e24fc))
- test(codex): exercise both bridge choices during a waiting summon ([b777374](https://github.com/caspiano/sorcery-engine/commit/b777374))
- test(properties): pin a nested summon and movement callback panic ([eeeedb7](https://github.com/caspiano/sorcery-engine/commit/eeeedb7))
- docs(codex): record boundary checks and document standalone evidence review ([32ebc70](https://github.com/caspiano/sorcery-engine/commit/32ebc70))
- test(codex): exercise Planar Gate across declarations, paid moves and defense ([660e9c2](https://github.com/caspiano/sorcery-engine/commit/660e9c2))
- test(codex): require wall hits to resolve before a nested landing ([cb6cae8](https://github.com/caspiano/sorcery-engine/commit/cb6cae8))
- docs(codex): link complete route declarations and nested arrival decisions ([57b08aa](https://github.com/caspiano/sorcery-engine/commit/57b08aa))
- test(codex): enumerate granted paths and keep redirect choices at the last step ([c4e1f0e](https://github.com/caspiano/sorcery-engine/commit/c4e1f0e))
- test(codex): cover dead ends and both replies to a bridge during Genesis ([3a364d3](https://github.com/caspiano/sorcery-engine/commit/3a364d3))
- test(codex): require a full declaration before resolving Loot Goblin steps ([cce2590](https://github.com/caspiano/sorcery-engine/commit/cce2590))
- test(codex): link 120 more scenarios to rules, card clauses and publisher decisions ([23ebdb6](https://github.com/caspiano/sorcery-engine/commit/23ebdb6))
- test(codex): distinguish terrain changes, protected occupants and ordered landings ([38ebf81](https://github.com/caspiano/sorcery-engine/commit/38ebf81))
- test(codex): reproduce premature End Turn and lost simultaneous Goblin steps ([6887cda](https://github.com/caspiano/sorcery-engine/commit/6887cda))
- test(codex): cover connected paths, legal summons and interrupted water movement ([cfda3f5](https://github.com/caspiano/sorcery-engine/commit/cfda3f5))
- test(codex): exercise Mimic replacement during a direct Evil summon ([c9575f1](https://github.com/caspiano/sorcery-engine/commit/c9575f1))
- test(codex): check push protection for both seats, mounts and oversized bodies ([f4e636c](https://github.com/caspiano/sorcery-engine/commit/f4e636c))
- test(codex): exercise competing entries, protection and interrupted shark hunts ([cd63e0a](https://github.com/caspiano/sorcery-engine/commit/cd63e0a))
- test(codex): reproduce spell timing and mirrored Maze and Trial of Water decisions ([b289cb2](https://github.com/caspiano/sorcery-engine/commit/b289cb2))
- test(codex): follow changed life totals through healing, replacement and recovery ([032ee9f](https://github.com/caspiano/sorcery-engine/commit/032ee9f))
- test(codex): check sword kill credit, redirects and two independent weapons ([e3caf5b](https://github.com/caspiano/sorcery-engine/commit/e3caf5b))
- test(codex): distinguish free casts from hand, reveals and copies of giants ([5b7b619](https://github.com/caspiano/sorcery-engine/commit/5b7b619))
- test(codex): expose replacement timing, banishment and adjacency at every corner ([a4ae5c0](https://github.com/caspiano/sorcery-engine/commit/a4ae5c0))
- test(properties): exercise both seats with oversized minions and generated riders ([f24d98e](https://github.com/caspiano/sorcery-engine/commit/f24d98e))
- test(properties): expose mismatched footprints and random marks in the seat swap ([8c8f207](https://github.com/caspiano/sorcery-engine/commit/8c8f207))
- test(codex): check placement restrictions, connections and nearby effects across regions ([c6a5c0b](https://github.com/caspiano/sorcery-engine/commit/c6a5c0b))
- test(codex): check independent curses, pursuits and printed entry examples ([1b0d0dc](https://github.com/caspiano/sorcery-engine/commit/1b0d0dc))
- test(codex): exercise live spell choices, sacrifice and granted attack triggers ([120813c](https://github.com/caspiano/sorcery-engine/commit/120813c))
- test(codex): register 75 cross-rule scenarios and distinguish the Druid erratum ([d7ca251](https://github.com/caspiano/sorcery-engine/commit/d7ca251))
- test(codex): order projectile splashes and damage from revealed cards ([26bdbe1](https://github.com/caspiano/sorcery-engine/commit/26bdbe1))
- test(codex): expose skipped damage choices inside spells, site replies and splash damage ([ccdc77d](https://github.com/caspiano/sorcery-engine/commit/ccdc77d))
- test(codex): make charges and healing wait for strike decisions ([cf81768](https://github.com/caspiano/sorcery-engine/commit/cf81768))
- test(codex): require player decisions before triggered damage and strikes resolve ([df9655b](https://github.com/caspiano/sorcery-engine/commit/df9655b))
- test(codex): cover movement grants, leading edges and multi-level shots ([dfeb5a5](https://github.com/caspiano/sorcery-engine/commit/dfeb5a5))
- test(codex): compare borrowed rules and defer non-targeted choices ([26c6024](https://github.com/caspiano/sorcery-engine/commit/26c6024))
- test(codex): exercise competing arrivals, declared targets and granted healing ([8b7ddfb](https://github.com/caspiano/sorcery-engine/commit/8b7ddfb))
- test(codex): track each diagram and require evidence for every Codex scenario ([5014c9f](https://github.com/caspiano/sorcery-engine/commit/5014c9f))
- test(codex): specify both optional tournament rules and their replay settings ([42e0161](https://github.com/caspiano/sorcery-engine/commit/42e0161))
- test(codex): check grants across footprints and spells across hand positions ([586078c](https://github.com/caspiano/sorcery-engine/commit/586078c))
- test(codex): expose split-strike, reach, grant and timing failures ([ebae47f](https://github.com/caspiano/sorcery-engine/commit/ebae47f))
- test(codex): verify publisher overrides and require engine evidence for releases ([bdf15a4](https://github.com/caspiano/sorcery-engine/commit/bdf15a4))
- test(issue-1): cover blocked Slide and uncontrolled Rubble in older scenarios ([17f800b](https://github.com/caspiano/sorcery-engine/commit/17f800b))
- test(issue-1): track the reported cases and all follow-up commits ([36f17f9](https://github.com/caspiano/sorcery-engine/commit/36f17f9))
- test(codex): map every rule and preserve failing properties before repairs ([c6def44](https://github.com/caspiano/sorcery-engine/commit/c6def44))
- test(rules): reconcile hook and lure scenarios with their current outcomes ([2709c9a](https://github.com/caspiano/sorcery-engine/commit/2709c9a))
- test(codex): flag changed sections before carrying evidence into a review ([416b868](https://github.com/caspiano/sorcery-engine/commit/416b868))
- test(rules): track Codex blocks, run linked scenarios and report gaps ([2729060](https://github.com/caspiano/sorcery-engine/commit/2729060))

## [v0.1.0-rc.2](https://github.com/caspiano/sorcery-engine/releases/tag/v0.1.0-rc.2) — 2026-12-30

### Features

- feat(examples): replace mcp-arena server with examples/game ([7ceb83b](https://github.com/caspiano/sorcery-engine/commit/7ceb83b))
- feat(wasm): update WebAssembly bindings, demo, and documentation ([d901dcf](https://github.com/caspiano/sorcery-engine/commit/d901dcf))
- feat(session): expose spectator board observation and action helpers ([1cb9b6a](https://github.com/caspiano/sorcery-engine/commit/1cb9b6a))
- feat(examples): add Cloudflare Durable Objects and MCP Arena examples ([c76dbb7](https://github.com/caspiano/sorcery-engine/commit/c76dbb7))
- feat(wasm): expose deck validation and hosted Session over WebAssembly ([96878de](https://github.com/caspiano/sorcery-engine/commit/96878de))
- feat(analysis): expose semantic effect analysis, layer cycles, and query API ([cba3f42](https://github.com/caspiano/sorcery-engine/commit/cba3f42))
- feat(engine): refine casting, layers, session projection, and catalogue rulings ([faa8622](https://github.com/caspiano/sorcery-engine/commit/faa8622))
- feat(api): expose a play prelude with tested integration examples ([4a0fa6c](https://github.com/caspiano/sorcery-engine/commit/4a0fa6c))
- feat(simulation): validate matches before invoking policy callbacks ([d9a39c5](https://github.com/caspiano/sorcery-engine/commit/d9a39c5))
- feat(game): share decision eligibility and typed action errors ([a5ea36f](https://github.com/caspiano/sorcery-engine/commit/a5ea36f))
- feat(session): distinguish available replies from complete projections ([aaf9c62](https://github.com/caspiano/sorcery-engine/commit/aaf9c62))
- feat(analysis): expose typed dependency queries over compiler reports ([4fac63f](https://github.com/caspiano/sorcery-engine/commit/4fac63f))
- feat(cards): validate catalogue indices and printed marks ([c217f34](https://github.com/caspiano/sorcery-engine/commit/c217f34))
- feat(dsl): compile typed card declarations into semantic rule plans ([c291369](https://github.com/caspiano/sorcery-engine/commit/c291369))
- feat(examples): expose trace runners and telemetry harnesses ([082e305](https://github.com/caspiano/sorcery-engine/commit/082e305))
- feat(codegen): compile card DSL declarations and semantic effect analyses ([5b95f61](https://github.com/caspiano/sorcery-engine/commit/5b95f61))
- feat(engine): implement deterministic Sorcery rules engine and hosted session API ([d1ea3cf](https://github.com/caspiano/sorcery-engine/commit/d1ea3cf))
- feat(cards): ship canonical card catalogue and generated printing snapshot ([e28384f](https://github.com/caspiano/sorcery-engine/commit/e28384f))

### Fixes

- fix(rules): port 21 more Codex-backed rules fixes from msull00/sorcery-engine ([61377a1](https://github.com/caspiano/sorcery-engine/commit/61377a1))
- fix(rules): port 25 Codex-backed rules fixes from msull00/sorcery-engine ([cc6bdf2](https://github.com/caspiano/sorcery-engine/commit/cc6bdf2))
- fix(rules): port Black Mass, Trial by Water, Sneak Thief, Sphere, and Astral Alcazar fixes ([6d884fa](https://github.com/caspiano/sorcery-engine/commit/6d884fa))
- fix(rules): exclude Lord of Lies from both of its choices ([4c0de21](https://github.com/caspiano/sorcery-engine/commit/4c0de21))
- fix(catalogue): correct Yeti cost, Runeling rarity and token data ([4431d43](https://github.com/caspiano/sorcery-engine/commit/4431d43))
- fix(engine): discover native site casts and Genesis triggers directly ([0ad7724](https://github.com/caspiano/sorcery-engine/commit/0ad7724))
- fix(sites): preserve the tap and Ward cost through resolution ([d811d23](https://github.com/caspiano/sorcery-engine/commit/d811d23))
- fix(projectiles): require declared damage for sacrifice shots ([bf804e6](https://github.com/caspiano/sorcery-engine/commit/bf804e6))
- fix(deck): exempt casual Duplicator collections from rarity caps ([a6bf17f](https://github.com/caspiano/sorcery-engine/commit/a6bf17f))
- fix(session): check blind Atlas eligibility before revealing a site ([f4cedc6](https://github.com/caspiano/sorcery-engine/commit/f4cedc6))
- fix(deps): pin serde_json to 1.0.157 ([ef56f48](https://github.com/caspiano/sorcery-engine/commit/ef56f48))

### Performance

- perf(casting): reuse the active cursor for nested reactions ([473a7b3](https://github.com/caspiano/sorcery-engine/commit/473a7b3))

### Other changes

- ci: publish version tags with generated notes and a changelog ([bded89a](https://github.com/caspiano/sorcery-engine/commit/bded89a))
- test(properties): verify avatars never enter void and submerged units stay on water ([52dd9e9](https://github.com/caspiano/sorcery-engine/commit/52dd9e9))
- docs(readme): remove stale_decision blurb from Try a match ([1c20073](https://github.com/caspiano/sorcery-engine/commit/1c20073))
- test(lean): verify board, combat, movement, layers, and cost models in Lean 4 ([ddc5d1c](https://github.com/caspiano/sorcery-engine/commit/ddc5d1c))
- refactor(dsl): introduce fluent card builders, grid! macro, and auto-inferred evidence ([ce4cc69](https://github.com/caspiano/sorcery-engine/commit/ce4cc69))
- docs(engine): publish integrator guide, action reference, and llms.txt ([0925242](https://github.com/caspiano/sorcery-engine/commit/0925242))
- chore(git): keep build output and caches out of the repository ([3673a46](https://github.com/caspiano/sorcery-engine/commit/3673a46))
- refactor(actions): require explicit opt-out from card hooks ([80deb2e](https://github.com/caspiano/sorcery-engine/commit/80deb2e))
- refactor(catalog): group native rule helpers under one module ([1e2c908](https://github.com/caspiano/sorcery-engine/commit/1e2c908))
- refactor(sites): distinguish nearby grants from damage bonuses ([fb1ce5c](https://github.com/caspiano/sorcery-engine/commit/fb1ce5c))
- refactor(dsl): distinguish summon, keyword and arrival variants ([872bfbc](https://github.com/caspiano/sorcery-engine/commit/872bfbc))
- test(engine): simplify rule fixtures and action assertions ([a48175b](https://github.com/caspiano/sorcery-engine/commit/a48175b))
- refactor(engine): group casting, movement and prompt inputs ([dd23fae](https://github.com/caspiano/sorcery-engine/commit/dd23fae))
- refactor(engine): share card resolution and hook helpers ([0003bca](https://github.com/caspiano/sorcery-engine/commit/0003bca))
- refactor(codegen): share rule binding and projection inputs ([7faf4fe](https://github.com/caspiano/sorcery-engine/commit/7faf4fe))
- docs(dsl): document adoption coverage and remaining rule gaps ([645c152](https://github.com/caspiano/sorcery-engine/commit/645c152))
- refactor(dsl): derive rule order without printing names ([55561b7](https://github.com/caspiano/sorcery-engine/commit/55561b7))
- refactor(engine): resolve legacy card overrides through DSL selectors ([a55d270](https://github.com/caspiano/sorcery-engine/commit/a55d270))
- docs(dsl): explain typed rule authoring and dependency queries ([9a1d416](https://github.com/caspiano/sorcery-engine/commit/9a1d416))
- test(dsl): verify targeting, water pulls and invalid declarations ([bb575c1](https://github.com/caspiano/sorcery-engine/commit/bb575c1))
- docs(catalogue): reconcile Kairos printings with publisher data ([68d5889](https://github.com/caspiano/sorcery-engine/commit/68d5889))
- test(combat): exercise native Deathrites in kill ordering ([61099f2](https://github.com/caspiano/sorcery-engine/commit/61099f2))
- test(rules): cover independent keywords and single-ally wards ([7c5f4b4](https://github.com/caspiano/sorcery-engine/commit/7c5f4b4))
- docs(rules): clarify publisher precedence and release status ([8ebc1aa](https://github.com/caspiano/sorcery-engine/commit/8ebc1aa))
- docs(engine): document integration APIs, movement profiles and release process ([d2dd1ac](https://github.com/caspiano/sorcery-engine/commit/d2dd1ac))
- test(verification): include formal Lean traces, spec tables and release checks ([c06e6ae](https://github.com/caspiano/sorcery-engine/commit/c06e6ae))
- test(engine): lock in rules, session, replay and codegen integration suites ([e3d4e87](https://github.com/caspiano/sorcery-engine/commit/e3d4e87))
- chore(repo): establish repository ignores and MPL-2.0 legal notices ([cc2b405](https://github.com/caspiano/sorcery-engine/commit/cc2b405))
