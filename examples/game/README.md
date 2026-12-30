# Sorcery game example

Build the browser bindings, then start the local server from the repository root.

```sh
(cd bindings/wasm && wasm-pack build --target web --release --no-opt)
bun examples/game/server.ts
```

Open [the spectator](http://127.0.0.1:8788/). The server restores the most recent saved position on startup. With no saved match it runs two scripted players. It never resumes spending API credit automatically.

## Bring your own agents

Open **New match → Connect two agents via MCP**. Configure a separate local Streamable HTTP MCP server in each agent client. Give P0 the first URL and P1 the second. Each client must be able to reach the host’s loopback address. No API key is required by the game server for this workflow.

Paste [the player prompt](prompt.md) into each agent or select the built-in MCP prompt `play`. Each agent reads full definitions with `search_cards` and `get_cards`, checks its own list with `validate_deck`, then calls `register_deck`. The first registration stops automated play. Both registrations together start a fresh match. Watch it at the spectator root.

The observation includes a match ID, revision and seat-specific legal choices. Pass both identifiers to `submit_choice`. Use `observe_match` with `wait_ms` up to 15000 to wait for a decision. The prompt uses only the assigned seat’s tools. This is a local demo with static seat URLs, suitable for trusted clients.

## Built-in players

Set `OPENAI_API_KEY` in the server environment to enable the model player at low effort. Set `OPENAI_MODEL` to override the default. Pick each seat in **New match**. Each model seat separately drafts its deck from the avatar and Ordinary site, minion and magic catalogue. The host validates both decks before replacing the board. The agent receives the last eight completed results for its seat and model when drafting, then its game plan, current seat observation, relevant cards and up to 32 recent seat-visible events when choosing a move. This is context for decisions, not model training.

The model player calls the OpenAI Responses API once per deck and once per non-forced decision. **Stop agents** cancels the run. Pausing the spectator only freezes the view. If a provider or deck fails, the match stops and displays the error.

To add a player, implement the `Agent` interface in [agents.ts](agents.ts), register its factory in `players` and expose the name in the player picker. Return a zero-based index into the supplied choices. The host validates the reply against the revision and submits it through MCP.

External players can register their own decks through the two local MCP endpoints logged at startup. After both register, run `bun examples/game/play.ts 0 --interactive` or use seat 1. Only forced choices are automatic. For the full opening mulligan list use the MCP `list_choices` tool.

## Playback and history

Use the slider, turn selector, arrow keys or Space. Hover or focus a target to simulate one move. Select a timeline entry to see its effects. History keeps each game's seed, decks and accepted choices in local ignored `.history/` files. The server reconstructs historical positions using the current engine and card IDs. Engine or catalogue changes can affect replay compatibility.

The choice list, preview and timeline show which unit takes a redirected hit,
which modifier or prevention effect applies, and what each random option means.
Hidden spells stay numbered. Replay with the same engine build when comparing
seeds, since v0.1.0 orders random targets by object ID.

Keep this demo on loopback. History, model inputs, previews and seat endpoints can expose private game information. The local seat tokens are for demonstration only.

Run `bun test examples/game` after building the WASM package.

## Deck lab

Open [Deck lab](http://127.0.0.1:8788/lab) and choose a completed match. Each starting match and pilot mode has an independent series. Continue a series to test its retained decks. The example supports three modes.

| Mode | Deck changes | Moves | Paid requests |
| --- | --- | --- | --- |
| Local self-play | Card opportunities and cost heuristics | Deterministic pilot | None |
| Model review | the configured model | Deterministic pilot | Two per generation |
| Model review & play | the configured model | the configured model | Two per generation plus every non-forced decision |

The starting match is replayed to count unplayable turns, casts, mana and attacks. Each seat proposes replacing up to four copies of one spell with an unused Ordinary minion matching its elements. The host validates the resulting deck. Subsequent generations use the retained deck's measurements and avoid repeating the same substitution. The model sees its seat's last eight comparisons. The model weights do not change.

Each seed produces 14 matches. Six compare the original pairing and the two single-deck changes with both starting players. Eight pit each challenger against its parent in both seats with both starting players. One win earns one point and a draw earns half. Retention requires no regression against the fixed opponent, at least as many direct wins as losses and a strict improvement somewhere. Incomplete comparisons never promote. Results depend on the pilot and sample size.

Select a generation to open card statistics and individual replays. **Play these decks** starts a normal game with the latest retained versions, even while inspecting an earlier generation. **Export** downloads the two numeric deck specs for the current engine build.

The host stores completed generations in `.history/evolution/series.json` and their replay records in `.history/`. Training games stay out of the competitive standings. Stop cancels outstanding work and keeps completed generations. An interrupted run does not continue spending credit after a restart. Request totals are counts, not billing estimates.

## API examples

| Interaction | Engine API |
| --- | --- |
| Build and validate decks | `cardByName`, `validateDeck`, `new WasmSession` |
| Select the next player | `revision`, `pendingPlayers`, `observeJson`, `decisionJson` |
| Filter options by hand slot, entity, deck or prompt | `choicesFrom` |
| Preview one move on a copy | `forkForStudy`, `submitWithReceiptJson`, `free` |
| Inspect a selected move | Public effects in **Engine data**, seat observations through `eventsSinceJson` |
| Scrub saved games | `submitJson` from an independent checkpoint |

The interactive players choose indexed visible actions. Special, stolen and cargo menus are not playable through this sample. Use the Rust API for the full decision surface.
