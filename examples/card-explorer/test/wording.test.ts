import assert from "node:assert/strict";
import { test } from "bun:test";
import { Glob } from "bun";
import { describeAbility, termLabel } from "../src/wording";
import { related, rowOf, rows, search } from "./helpers";

test("ability summaries use plain words and keep every effect findable", () => {
  const results = new Map<string, Set<string>>();
  const finds = (query: string, name: string) => {
    if (!results.has(query)) results.set(query, new Set(search(query)));
    return results.get(query)!.has(name);
  };
  for (const { card, abilities } of rows) {
    for (const ability of abilities) {
      const { when, tags, steps, checks, triggers, events } = describeAbility(ability);
      const links = steps.flatMap((step) => step.links);
      const shown = [
        when,
        ...tags,
        ...steps.flatMap((step) => [step.who, step.where, step.timing]),
        ...[...links, ...checks, ...triggers, ...events].map((link) => link.text),
      ];
      for (const text of shown) {
        assert(!/Unspecified|undefined|[a-z][A-Z]|\./.test(text), `${card.name} · ${text}`);
      }
      for (const text of steps.flatMap((step) => step.details)) {
        assert(!/[={_]|[a-z][A-Z]|packet|occurrence/.test(text), `${card.name} · ${text}`);
      }
      // Every button finds the card it stands on, and every effect with a name is shown.
      const queries = links.map((link) => link.query);
      for (const query of queries) assert(finds(query, card.name), `${card.name} · ${query}`);
      for (const mechanic of new Set(ability.terms.flatMap((term) => term.does))) {
        assert(queries.includes(`does:"${mechanic}"`), `${card.name} hides ${mechanic}`);
      }
    }
  }
});

test("steps say who, how often and under which conditions", () => {
  const { when, tags, steps } = describeAbility(rowOf("Ribble Boggart").abilities[0]);
  assert.equal(when, "Start of turn");
  assert(tags.includes("random"));
  const step = steps.find(({ links }) => links[0].text === "Gives keywords")!;
  assert.equal(step.who, "this card");
  assert.equal(step.where, "");
  assert.equal(step.details.length, 3);
  const transfer = {
    op: "Transfer",
    arg: ["Cemetery", "Hand"],
    effect: "Transfer.Cemetery.Hand",
  };
  assert.equal(termLabel(transfer), "Moves from the cemetery to the hand");
});

test("the page uses the wording of the rules", async () => {
  const wrongWords = [
    /colou?rless/i,
    /\bpips?\b/i,
    /\bhybrids?\b/i,
    /\bmono\b/i,
    /graveyard/i,
    /\bmills\b/,
    /creature/i,
    /takes control/i,
    /in play\b/,
    /leaves play/i,
    /affinity/i,
  ];
  const shown: Record<string, string> = {
    "test games": (related.duels?.lines ?? []).map(([, , reason]) => reason).join("\n"),
  };
  const source = `${import.meta.dir}/../src`;
  for await (const file of new Glob("**/*.{ts,html}").scan(source)) {
    // The accepted words of other games are the one place these may appear.
    if (file !== "data/fields.ts") shown[file] = await Bun.file(`${source}/${file}`).text();
  }
  assert(Object.keys(shown).length > 20);
  for (const [name, text] of Object.entries(shown)) {
    for (const word of wrongWords) assert(!word.test(text), `${name} uses ${word}`);
  }
});
