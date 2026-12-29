# Changelog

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
