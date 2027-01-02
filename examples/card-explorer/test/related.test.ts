import assert from "node:assert/strict";
import { test as anyTest } from "bun:test";
import { fold, closestNames } from "../src/data/names";
import type { Card } from "../src/data/types";
import { compile } from "../src/search/compile";
import {
  cardOf,
  cards,
  checkSearch,
  lookup,
  related,
  relatedTo,
  search,
  shortlist,
} from "./helpers";

// Bun only finds the tests of a file that imports `bun:test` itself.
const test = anyTest.skipIf(!related.duels);

const answer = (threat: string, name: string) => relatedTo("counters", threat).get(name);
const answers = (threat: string) => [...relatedTo("counters", threat).keys()];
/** Whether a card answers a threat in one way, such as `removes`. */
const answersBy = (way: string, threat: string, name: string) =>
  relatedTo("counters", `${way} ${threat}`).has(name);
const removes = (threat: string, name: string) => answersBy("removes", threat, name);
const stops = (threat: string, name: string) => answersBy("stops", threat, name);

const byScore = (found: ReturnType<typeof relatedTo>) =>
  [...found].sort(([, a], [, b]) => b.score - a.score);

// Played with and similar rules

test("related-card terms combine with other filters", () => {
  assert.throws(() => compile("with:Shellycoat"), /needs/);
  checkSearch("with:Shellycoat", { finds: ["The Faerie Queene"], misses: ["Shellycoat"] });
  checkSearch('similar:"Coy Nixie"', { finds: ["Guile Sirens"] });
  for (const name of search('with:"Coy Nixie" type:site')) assert.equal(cardOf(name).type, "Site");
  checkSearch("with:deck", { finds: ["The Faerie Queene"], misses: shortlist });
  for (const { rate, usual, players, score, reason } of relatedTo("with", "Coy Nixie").values()) {
    assert(rate! >= usual! || !score);
    assert(rate! <= 100 && players! >= 6);
    assert(reason.startsWith(`${players!.toLocaleString()} of `));
  }
});

test("avatars that change deck construction keep their lists", () => {
  const rarities = new Set(search("with:Duplicator").map((name) => cardOf(name).rarity));
  assert(search("with:Duplicator").length >= 40);
  assert.deepEqual([...rarities], ["Unique"]);
  assert(search("with:Magician").length >= 40);
  assert(search("with:Magician type:site").length);
  assert(search('with:"Grey Wolves"').length >= 40);
});

test("played with keeps partners from other elements", () => {
  assert(search('with:"Coy Nixie" element:air').length > 5);
  const [air, , fire, water, alone] = related.mix![related.names.indexOf("Coy Nixie")];
  assert(water === 100 && air > fire && alone < 50);
});

test("a card is found by part of its name or a close spelling", () => {
  const known = cards.map((card) => fold(card.name));
  const typos = {
    "thorshammer trinket": "Torshammar Trinket",
    thorshammer: "Torshammar Trinket",
    trinket: "Torshammar Trinket",
    "acid rian": "Acid Rain",
    "manmade ice age": "Man-made Ice Age",
    "court jestr": "Court Jester",
    "coy nixie": "Coy Nixie",
  };
  for (const [typed, name] of Object.entries(typos)) {
    assert.deepEqual(closestNames(fold(typed), known), [fold(name)], typed);
  }
  // Ordinary searches are not taken for a name.
  for (const typed of ["destroys all minions", "draw a card", "zzzzzz", "xyz"]) {
    assert.deepEqual(closestNames(typed, known), [], typed);
  }
  assert.equal(lookup.nameOf("thorshammer"), "Torshammar Trinket");
  assert.equal(relatedTo("counters", "trinket"), relatedTo("counters", "torshammar trinket"));
  assert.throws(() => relatedTo("with", "frost"), /Several cards match/);
  assert.throws(() => relatedTo("with", "zzz"), /No card has a name like that/);
  assert.throws(
    () => relatedTo("counters", "fire"),
    /Several cards match: .+ more\. Type more of the name/,
  );
});

// Counters

test("counters respect printed power, keywords and restrictions", () => {
  // Shellycoat has 2 power, Submerge, and takes 1 less damage.
  assert(removes("Shellycoat", "Minor Explosion"));
  for (const name of ["Firebolts", "Drown", "Poison Nova", "All Mortals Gone"]) {
    assert(!removes("Shellycoat", name), name);
  }
  assert(removes("King Arthur", "All Mortals Gone"));
  assert(!removes("King Arthur", "Begone!") && removes("Asmodeus", "Begone!"));
  // Nobody can control a card that belongs to somebody else while King Arthur is there.
  assert(!removes("King Arthur", "Mesmerism") && removes("Shellycoat", "Mesmerism"));
  assert(!removes("Failed Mutation", "Disintegrate") && !removes("Failed Mutation", "Immolation"));
  assert(!removes("Ignis Rex", "Immolation") && !removes("The Doom of Dilmun", "Disintegrate"));
  assert(!answersBy("slows", "Arctic Fox", "Freeze"));
  // Cherubim loses Airborne, which Shellycoat never had. A flyer does not fall into the pit.
  assert(answersBy("slows", "Cherubim", "Sky Baron") && !answer("Shellycoat", "Sky Baron"));
  assert(!answer("Cherubim", "Bottomless Pit") && answer("Shellycoat", "Bottomless Pit"));
  assert(!answer("Asmodeus", "Asmodeus"));
});

test("the reason for a counter says what it needs", () => {
  const reason = (threat: string, name: string) => answer(threat, name)!.reason;
  assert.match(reason("Cherubim", "Disintegrate"), /Ward absorbs the first try/);
  assert.match(reason("Cherubim", "Arcane Barrage"), /Works through Ward/);
  // It wants Warded minions, and needs no ally beside them. Smite does.
  assert.equal(reason("Cherubim", "Bane of Aventis"), "Gains control of it.");
  assert.match(reason("Shellycoat", "Smite"), /Needs an ally there/);
  assert.doesNotMatch(reason("King Arthur", "Angry Mob"), /Needs an ally/);
  assert.match(reason("Asmodeus", "Disintegrate"), /Once its Stealth is gone/);
  // Killing something that comes back is worth less than banishing it.
  assert.match(reason("Bone Rabble", "Bury"), /It can come back from the cemetery/);
  assert(answer("Bone Rabble", "Disintegrate")!.score > answer("Bone Rabble", "Bury")!.score);
});

test("counters cover sites, artifacts, auras and magic", () => {
  const examples: [threat: string, finds: string, misses: string][] = [
    ["Maelström", "Sinkhole", "Disintegrate"],
    ["Iron Shackles", "Dispel", "Sinkhole"],
    ["Silence", "Disenchant", "Shatter"],
    ["Riptide", "Feast for Crows", "Dispel"],
  ];
  for (const [threat, finds, misses] of examples) {
    assert(answers(threat).includes(finds), `${finds} should answer ${threat}`);
    assert(!answers(threat).includes(misses), `${misses} should not answer ${threat}`);
  }
  // Hemogolem is an artifact and a minion, so both kinds of answer apply.
  assert(answer("Hemogolem", "Dispel") && answer("Hemogolem", "Disintegrate"));
});

test("counters cover avatars and the shortlist", () => {
  const reasons = [...relatedTo("counters", "Waveshaper").values()].map((card) => card.reason);
  assert(reasons.some((reason) => /^Answers \d+ of \d+: /.test(reason)));
  for (const [avatar, rivals] of Object.entries(related.matchups!.rows)) {
    for (const [rival, wins, games, expected] of rivals) {
      assert(games >= 30 && (100 * wins) / games > expected);
      assert.match(answer(avatar, rival)!.reason, /^Won \d+% of \d+ recorded games/);
    }
  }
  const forPicks = relatedTo("counters", "deck", ["Coy Nixie", "Maelström"]);
  assert(forPicks.get("Craterize")!.reason.startsWith("Answers 2 of 2"));
});

test("a card that is gone before your turn lists only what can still reach it", () => {
  const trinket = answers("Torshammar Trinket");
  const reaches = [
    "Acid Rain",
    "Court Jester",
    "The Inquisition",
    "Feast for Crows",
    "Maddening Bells",
    "Hyter Sprites",
  ];
  for (const name of reaches) assert(trinket.includes(name), name);
  // It is back in hand before any of these could act.
  for (const name of ["Shatter", "Dispel", "Thunderstorm", "Atlantean Fate", "Sir Balin"]) {
    assert(!trinket.includes(name), name);
  }
  assert(answer("Ignited", "Bottomless Pit"));
  assert(!answer("Ignited", "Disintegrate") && !answer("Ignited", "Adtonitum"));
  // A new card that leaves this early needs a look, since its list is cut short.
  const limited = cards.map((card) => card.name).filter(lookup.limitOnAnswers);
  assert.deepEqual(limited, ["Ignited", "Torshammar Trinket"]);
});

test("no counter is written by hand", async () => {
  const known = new Set(cards.map((card) => card.name));
  // Silence is a card and also one of the engine's words for an effect.
  const actions = cards.flatMap((card) => card.abilities.flatMap((ability) => ability.does));
  const verbs = new Set(actions.map((action) => action.verb));
  for (const file of ["counters", "same-job", "ideas", "index"]) {
    const source = await Bun.file(`${import.meta.dir}/../src/related/${file}.ts`).text();
    const code = source.replace(/^\s*(\/\/|\/?\*).*$/gm, "");
    const quoted = [...code.matchAll(/"([^"\n]+)"/g)].map(([, text]) => text);
    const named = quoted.filter((text) => known.has(text) && !verbs.has(text));
    // The ability heading is also the start of a mechanic, not a card.
    assert.deepEqual(named, [], `${file}.ts names a card`);
  }
  // Every card was played, and each answer points at a real line.
  const { lines, answers } = related.duels!;
  assert.deepEqual(Object.keys(answers).sort(), [...known].sort());
  for (const [name, lists] of Object.entries(answers)) {
    for (const [line] of lists) assert(lines[line], name);
  }
});

test("a card that limits what another one needs is an answer to it", () => {
  // Adept Illusionist has to search, and Haystack limits searching.
  const [[best, { reason }]] = byScore(relatedTo("counters", "Adept Illusionist"));
  assert.equal(best, "Haystack");
  assert.match(reason, /^Limits searching\. .*It can't summon minions\.$/);
  // The compiler gives the reason and the games show that it matters.
  const limits = [
    ["Common Sense", "Haystack", "Limits searching. "],
    ["Mesmerism", "King Arthur", "Limits control. "],
    ["Research", "Garden of Eden", "Limits draws. "],
    ["Recurring Specter", "Kor Crematory", "Limits cemeteries. "],
  ];
  for (const [threat, name, start] of limits) {
    assert(answer(threat, name)?.reason.startsWith(start), `${name} against ${threat}`);
  }
});

test("only an effect of the card itself stops another card", () => {
  // A body or a site in the way is not an effect of the card, and healing does not undo the harm.
  const inTheWay = [
    ["Ball Lightning", "Guards!"],
    ["Cloud City", "Landmass"],
    ["Snowball", "Four Fat Frogs"],
    ["Corruptor Freak", "Horns of Behemoth"],
  ];
  for (const [threat, name] of inTheWay) assert(!stops(threat, name), `${name} stops ${threat}`);
  assert(stops("Cherubim", "Sir Morien"));
  assert.equal(answer("Burning Hands", "Muddy Pigs")!.reason, "Heals what you lose.");
  // Coming back tapped is still coming back.
  assert(!stops("Barrow Wight", "Saint of Redemption") && stops("Barrow Wight", "Carrion Beetles"));
});

test("one way to answer a card can be asked for by name", () => {
  assert(stops("Adept Illusionist", "Haystack") && !stops("Adept Illusionist", "Disintegrate"));
  assert(removes("Adept Illusionist", "Disintegrate"));
  // No card starts with one of those words, so they can't be mistaken for a name.
  const words = Object.values(lookup.counterWays).map((way) => way.word);
  for (const { name } of cards) assert(!words.includes(fold(name).split(" ")[0]), name);
});

test("what only follows from the rules says so, and is never the whole case for a limit", () => {
  interface Stop {
    reason: string;
    limit?: string;
    untested?: boolean;
  }
  /** Answering card and limit to whether any game confirmed it. */
  const confirmed = new Map<string, number>();
  const untested: string[] = [];
  for (const { name } of cards.filter((card) => card.type !== "Avatar")) {
    for (const [stopper, stop] of relatedTo("counters", `stops ${name}`) as Map<string, Stop>) {
      const key = `${stopper}: ${stop.limit}`;
      if (!stop.untested) confirmed.set(key, (confirmed.get(key) ?? 0) + 1);
      else {
        untested.push(key);
        assert.match(stop.reason, /By the rules, not seen in the test games\.$/);
      }
    }
  }
  assert(untested.length);
  for (const key of untested) assert(confirmed.get(key)! > 1, key);
});

// Same job

test("same job compares what cards do, not tags", () => {
  const jobs = (name: string) => [...relatedTo("purpose", name).keys()];
  // Read from the printed text. Each group does the same thing to the same kind of card.
  const groups = [
    ["Bury", "Drown"],
    ["Mesmerism", "Betrayal", "Infiltrate"],
    ["Dispel", "Disenchant"],
    ["Jihad", "Crusade", "Eclipse"],
    ["Amethyst Core", "Ruby Core", "Onyx Core", "Aquamarine Core"],
    ["Barrow Wight", "Fowl Bones", "Bone Jumble", "Zombie Bruiser"],
    ["Dark Tower", "Gothic Tower", "Lone Tower"],
    ["Autumn Unicorn", "Penitent Knight"],
    ["Waveshaper", "Avatar of Water"],
    ["Active Volcano", "Wasteland"],
  ];
  for (const [name, ...others] of groups) {
    const closest = jobs(name).slice(0, others.length + 1);
    for (const other of others) assert(closest.includes(other), `${name} lacks ${other}`);
  }
});

test("same job offers only cards that could take the same slot", () => {
  const slot = ({ type }: Card) => (type === "Avatar" || type === "Site" ? type : "Spell");
  const isToken = ({ art, cost, type }: Card) =>
    !art && cost == null && ["Minion", "Artifact"].includes(type);
  const withoutMatch: string[] = [];
  for (const card of cards) {
    const found = relatedTo("purpose", card.name);
    if (!found.size) withoutMatch.push(card.name);
    for (const [name, { score, reason }] of found) {
      const other = cardOf(name);
      assert(other !== card && slot(other) === slot(card), `${card.name} > ${name}`);
      assert(!isToken(other), name);
      assert(score > 0 && /^(Also |Similar size)/.test(reason), `${name}: ${reason}`);
    }
  }
  // No match is fine for a card with a rule of its own, but not for cards people play every day.
  assert(withoutMatch.length < cards.length / 20, `${withoutMatch.length} cards without a match`);
  const players = (name: string) => related.with![related.names.indexOf(name)]?.[0] ?? 0;
  const popular = [...related.names].sort((a, b) => players(b) - players(a)).slice(0, 100);
  assert.deepEqual(
    popular.filter((name) => withoutMatch.includes(name)),
    ["Valley of Delight"],
  );
});

// Ideas

/** Everything printed about Ward. */
const wardCards = cards
  .filter((card) => "ward" in card.keywords || /\bward(s|ed)?\b/i.test(card.text))
  .map((card) => card.name);

test("interacts gathers everything that touches an idea", () => {
  // Nothing that only breaks a Ward by hitting a warded card.
  assert.deepEqual(search("interacts:ward"), wardCards);
  assert.deepEqual(search("interacts:Wards"), wardCards);
  const sites = search("interacts:ward type:site");
  assert(sites.every((name) => wardCards.includes(name)) && sites.length < wardCards.length);
  assert.throws(() => search('interacts:"Coy Nixie"'), /counters: or with:/);
  assert.throws(() => search("interacts:zzz"), /No card mentions/);
});

test("interacts says how a card touches an idea", () => {
  assert.deepEqual(search('interacts:"breaks ward"'), [
    "Accursed Desert",
    "Accursed Tower",
    "Divine Lance",
    "Heretics of Seth",
    "Holy Nova",
    "Order of the Pale Worm",
    "Seraphim",
  ]);
  checkSearch('interacts:"gives ward"', {
    // The shrine hands its own Ward to a minion, which does not break anybody's.
    finds: ["Bless", "Baptize", "Savior", "Pilgrim's Shrine"],
    misses: ["Paladins of Bazia", "Ophanim", "Accursed Tower"],
  });
  checkSearch('interacts:"depends on ward"', {
    finds: ["Bane of Aventis", "Angel Ascendant", "Faith Incarnate"],
    misses: ["Bless"],
  });
  checkSearch('interacts:"side effect on ward"', {
    finds: ["Bury", "Arc Lightning"],
    misses: ["Bless", "Divine Lance"],
  });
  checkSearch('interacts:"removes artifact"', { finds: ["Dispel", "Shatter"], misses: ["Bless"] });
  checkSearch('interacts:"limits draws"', { finds: ["Garden of Eden"], misses: ["Blink"] });
  checkSearch('interacts:"gives airborne"', {
    finds: ["Power of Flight"],
    misses: ["Ancient Dragon"],
  });
});

test("cards that act on an idea rank above cards that merely have it", () => {
  const found = relatedTo("interacts", "ward");
  const score = (name: string) => found.get(name)!.score;
  assert(score("Bless") > score("Bane of Aventis"));
  assert(score("Bane of Aventis") > score("Ophanim"));
  assert.equal(found.get("Ophanim")!.reason, "Has Ward.");
});

test("each suggested idea finds as many cards as it says", () => {
  const ideas = new Map(lookup.ideasIn());
  assert.equal(ideas.get("Ward"), wardCards.length);
  for (const [idea, count] of ideas) assert.equal(relatedTo("interacts", idea).size, count, idea);
  for (const name of ["cemetery", "Undead", "artifact", "Death's Door"]) {
    assert(ideas.has(name), name);
  }
  for (const idea of ideas.keys()) assert.match(idea, /[a-z]/i);
});
