# Card explorer

A search page for every card, built from the engine's own analysis of each ability. Search for what a card does (`does:draws to:opponent`), what it touches (`interacts:ward`) or one exact operation (`[reads:water scope:adjacent]`).

```sh
cd examples/card-explorer
bun install
bun run build
bun test
```

The result is one file, `target/card-explorer.html`. Open it directly or put it on any static host. Use `--out` to write it elsewhere.

The tests read the data out of that page. Set `EXPLORER_PAGE` to test another one. Tests that need [more data](#more-data) are skipped without it.

Card images load from the publisher's image server and are not part of this repository. `art.json` holds only their file names. `--images 'art/{}.webp'` uses your own copies. Without images the page shows card names.

## The chart

The chart above the filters shows the shape of the results. Choose a field for x, and for y either the number of cards or a second field. Every bar and cell is also a filter.

## Decks

**Deck** opens a panel beside the results. Add cards with +, or import a deck:

- a link to a public deck on sorcerytcg.com
- a decklist, with or without headings such as `Atlas`
- CSV with a name and a quantity column
- JSON with a card list or a map from name to copies for each zone

A maybe list is left out. **Add** beside the Collection makes **+** in the results put cards there. **+** stops at the limits of a Constructed deck: `src/deck/rules.ts` follows `DeckRules` in the engine, which also names the cards that change them.

A strip has one mark for each of the 101 cards: Avatar, Atlas, Spellbook and Collection, in the colours of their elements. Empty marks are cards still to choose. The panel also shows:

- **Cards**, with the mana curve, the threshold each element needs and the sites that provide it
- **Abilities**: how many cards draw, kill, give Ward and so on, and when
- **Synergies**: ideas such as Ward that some cards use and others bring, and ideas that no card in the deck brings yet

Searches can use the deck too: `in:deck`, `!in:deck`, `with:deck` and `counters:deck`.

**Synergies** ranks every other card by what it shares with the deck: it brings an idea such as Ward that the deck uses, or the other way round. Sites count too. Cards with Submerge go with water sites and cards with Burrowing go with land. Spells that the sites cannot cast drop to the end. `src/related/synergies.ts` derives all of this from the rules text and the engine's analysis. It shows which cards work together, not how strong the deck is.

Under the cards, **Also bring** lists what the deck needs on the table: the basic site that hides each trap, and the tokens its cards make. The engine names both, and `src/deck/extras.ts` collects them. Tokens have no number, because that depends on the game.

**Pack** puts a tick beside each card, to use while you take the cards out of their boxes. The strip at the top fills in as you go.

**Add the cards you own** in the sidebar takes exports from Curiosa, TCGplayer and other apps, or a list, and adds owned counts to the cards, filters and charts. The deck, the ticks and these counts stay in the browser. There is no account, and a built page never holds them.

## How it works

`build.ts` joins `cards/catalogue.json` with `codegen --analysis` and `codegen --inventory`, then bundles `src/` and the data into the page. Nobody tags cards by hand, so a new card needs no work here.

| Folder           | Holds                                                                                            |
| ---------------- | ------------------------------------------------------------------------------------------------ |
| `src/data`       | The card data and its types. `mechanics.ts` turns engine operations into words like `does:draws` |
| `src/search`     | The query language: parsing, matching, suggestions and deck lists                                |
| `src/related`    | Counters, cards with the same job, everything that touches an idea, and synergies in a deck      |
| `src/page`       | The parts of the page, one file each                                                             |
| `src/styles`     | The style sheets                                                                                 |
| `src/wording.ts` | Describes an ability in plain words                                                              |

To follow one search, start at `src/page/results.ts`. It asks `rowsMatching` in `src/page/state.ts` for the cards, which uses `compile` in `src/search/compile.ts` to turn the query into a function that says whether a card matches.

## More data

`--extra file.json` adds what the engine cannot know:

| Key                                 | Adds                                                                      |
| ----------------------------------- | ------------------------------------------------------------------------- |
| `cards.<name>`                      | Fields for one card, such as `seen`, `hits` and `removes` from test games |
| `related.with`                      | **Played with**, from public decks                                        |
| `related.similar`                   | **Similar rules**                                                         |
| `related.duels`, `related.matchups` | **Counters**                                                              |
| `meta.boards`                       | How many boards the test games used                                       |

The page hides whatever is missing.
