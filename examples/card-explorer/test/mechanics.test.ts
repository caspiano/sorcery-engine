import assert from "node:assert/strict";
import { test } from "bun:test";
import { actionName } from "../src/data/mechanics";
import { cardOf, cards, checkSearch, meta, rows, search, testWithExtra } from "./helpers";

testWithExtra("mechanics search by what a card does and who it affects", () => {
  assert.deepEqual(search('does:"limits draws"'), ["Garden of Eden"]);
  const waysToAsk = [
    "does:limits",
    "does:prevents to:everyone",
    "does:draw",
    'does:"stop draws"',
    "to:everyone does:limits",
  ];
  for (const query of waysToAsk) checkSearch(query, { finds: ["Garden of Eden"] });

  const tappers = rows.filter((row) =>
    row.abilities.some(({ terms }) => terms.some((term) => term.does.includes("taps"))),
  );
  const names = tappers.map((row) => row.card.name);
  for (const name of search("does:taps")) assert(names.includes(name), name);
  checkSearch('does:"raises costs"', { finds: ["Tax Collector"], misses: ["Camelot"] });
  // Disintegrate banishes a minion and everything it carries.
  checkSearch("hits:artifact", { finds: ["Dispel", "Disintegrate"], misses: ["Arc Lightning"] });
});

test("mechanics name what a card does, not what might follow or how the engine does it", () => {
  const examples: Record<string, { finds?: string[]; misses?: string[] }> = {
    kills: {
      finds: ["Angry Mob", "Poison Nova", "Mester Stoor Worm", "Death Dealer", "Hellfire", "Boil"],
      misses: ["Abaddon Succubus", "Craterize", "Ignited", "Elder Ruins"],
    },
    "gives movement": {
      finds: ["Seven-League Boots", "Marine Voyage"],
      misses: ["Ancient Dragon", "Cloud Spirit"],
    },
    "gives Ward": { finds: ["Bless"], misses: ["Archangel Gabriel"] },
    "moves cards": {
      finds: [
        "Abaddon Succubus",
        "Lure",
        "Bladedancer",
        "Thunderstorm",
        "Wildfire",
        "Rolling Boulder",
        "Pathfinder",
        "Cerberus in Chains",
      ],
      misses: ["Wall of Ice", "Shapeshift", "Mountain Giant", "Iron Shackles"],
    },
    banishes: { finds: ["Disintegrate"], misses: ["Pollimorph", "Consecrate"] },
    "gains control": { finds: ["Mesmerism"], misses: ["Carrionette"] },
    "submerges or burrows": { finds: ["Drown", "Bury"], misses: ["Spear of Destiny"] },
    "removes Stealth": { misses: ["Siege Ballista", "Holy Water"] },
    heals: {
      finds: [
        "Font of Life",
        "Sawbones",
        "Seirawan Hydra",
        "Gilded Aegis",
        "Divine Healing",
        "Invigorate",
        "Abaddon Succubus",
      ],
      misses: ["Demonic Contract"],
    },
    "can win the game": { finds: ["Wedding Hall"], misses: ["Char Omphalos"] },
    "prevents death": { finds: ["Lady Iseult", "Koschei's Egg"], misses: ["Awakened Mummies"] },
  };
  for (const [mechanic, expected] of Object.entries(examples)) {
    checkSearch(`does="${mechanic}"`, expected);
  }
  checkSearch("does:kill", { misses: ["Abaddon Succubus"] });
  checkSearch("does:heals to:you", { finds: ["Abaddon Succubus"], misses: ["Sawbones"] });
});

test("carrying units is one mechanic however the engine records it", () => {
  const carriers = search('does:"carries units"');
  checkSearch('does:"carries units"', {
    finds: [
      "Zephyranne Airship",
      "Beast of Burden",
      "War Horse",
      "Fine Courser",
      "Haast Eagle",
      "Phantom Steed",
      "Stagecoach",
      "Hyperparasite",
      "Bodach Bogeyman",
      "Tringh Constrictor",
      "Brobdingnag Bullfrog",
      "Cage of Sidrak",
    ],
    misses: ["Iron Shackles", "Telekinesis", "Thieving Magpie", "Sir Tom Thumb"],
  });
  for (const { name, text } of cards) {
    const mayCarry = /\bmay carry\b.*\b(ally|allied|minions?)\b/i.test(text);
    if (mayCarry) assert(carriers.includes(name), name);
  }
  checkSearch("does:carry", { finds: carriers });
  checkSearch("does:carries", { finds: carriers });
});

test("being put into the hands of a unit is not carrying", () => {
  const attached = search('does:"attaches to units"');
  assert.deepEqual(attached, [
    "Iron Shackles",
    "Just a Rock",
    "Magnetic Muzzle",
    "Sir Tom Thumb",
    "Tabula Rasa",
  ]);
  checkSearch("does:carries", { misses: attached });
  checkSearch('does:"carries cards"', {
    finds: ["Lord of Greed", "Sneak Thief", "Telekinesis", "Thieving Magpie", "Spearmarshal"],
  });
});

testWithExtra("site removal is found however the engine records it", () => {
  checkSearch('does:"destroys sites"', {
    finds: [
      "The Great Drowning of Men",
      "Sinkhole",
      "Raze",
      "Realm-Eater",
      "Year of the Blaze",
      "Armageddon",
      "Craterize",
      "Scorched Earth",
    ],
    misses: ["Horns of Behemoth", "Geomancer", "Boil", "Hellfire", "Disintegrate"],
  });
  const waterSiteRemoval = ["Armageddon", "The Great Drowning of Men"];
  assert.deepEqual(search("removes:site element:water").sort(), waterSiteRemoval);
  checkSearch("hits:site", { finds: ["Acid Rain"] });
  checkSearch("removes:site", { misses: ["Acid Rain"] });
  assert.deepEqual(search('does:"makes land sites"'), ["Drought"]);
});

test("each ability timing has one name", () => {
  const timings = new Set(rows.flatMap((row) => row.abilities.map((ability) => ability.hook)));
  for (const other of ["Ability", "Activate", "Activation", "Trigger", "StartTrigger"]) {
    assert(!timings.has(other), other);
  }
  checkSearch("hook:Activated", {
    finds: ["Ancient Dragon", "Abaddon Succubus", "Cloud City", "Lavamancer"],
  });
  checkSearch("hook:Triggered", { finds: ["False Idol", "Bottomless Pit"] });
  checkSearch("hook:StartOfTurn", { finds: ["Tooth Faeries"] });
  assert.deepEqual(search('hook:"start of turn"'), search("hook:StartTrigger"));
  // A card that watches other minions die does not have a Deathrite.
  checkSearch("hook:Deathrite", { misses: ["Alabaster Box"] });
  checkSearch("hook:Death", { finds: ["Alabaster Box"] });
});

const symmetric = "symmetry:symmetric";
const asymmetric = "symmetry:asymmetric";

test("symmetry separates effects that treat both players alike from effects that favor one", () => {
  checkSearch(symmetric, {
    finds: [
      "Garden of Eden",
      "Armageddon",
      "Death Dealer",
      "Mortality",
      "Acid Rain",
      "Maddening Bells",
      "Craterize",
    ],
  });
  const favorOne = ["Riptide", "Pied Piper of Hameln", "Sea Raider", "Tax Collector"];
  checkSearch(asymmetric, { finds: favorOne });
  checkSearch(symmetric, { misses: favorOne });

  // The label belongs to an effect. A card has both only when it has an effect of each kind.
  const terms = rows.flatMap((row) => row.abilities.flatMap((ability) => ability.terms));
  assert(terms.every((term) => term.symmetry.length <= 1));
  checkSearch(`${symmetric} ${asymmetric}`, {
    finds: ["King of the Realm", "Midland Army", "Polar Shift"],
  });
});

test("costs and single cards are neither symmetric nor asymmetric", () => {
  // Costs, who may cast a card, where an aura enters and the basic play or draw of an Avatar.
  const onlySymmetric = [
    "Craterize",
    "Payload Trebuchet",
    "Divine Lance",
    "King Krakalak",
    "Burning Hands",
    "Wall of Fire",
    "Waveshaper",
  ];
  checkSearch(symmetric, { finds: onlySymmetric });
  checkSearch(asymmetric, { misses: onlySymmetric });
  // One chosen card, the card itself and whoever holds one particular site.
  const neither = [
    "Zombie Bruiser",
    "Bone Spear",
    "Ironclad",
    "Disintegrate",
    "Ignited",
    "Black Obelisk",
    "Angel's Egg",
  ];
  checkSearch(symmetric, { misses: neither });
  checkSearch(asymmetric, { misses: neither });
  // Discarding as an effect still counts, and so does a life loss that buys nothing.
  checkSearch(asymmetric, {
    finds: ["Cemetery Rats", "Greater Blood Demon", "Sisters of Avalon"],
  });
  checkSearch('does:"casts spells"', { misses: ["Burning Hands"] });
  checkSearch("does:conjures", { finds: ["Forge"], misses: ["Wall of Fire"] });
});

test("symmetry and a mechanic describe one effect wherever they stand", () => {
  const draws = ["Garden of Eden", "Seelie Court", "The Immortal Throne"];
  assert.deepEqual(search(`does:draws ${symmetric}`), draws);

  const wipes = search(`does:destroys ${symmetric} type:Magic`);
  const isSymmetric = new Set(search(symmetric));
  const loosely = search("does:destroys type:Magic").filter((name) => isSymmetric.has(name));
  assert(wipes.includes("Armageddon") && wipes.length < loosely.length);
  assert.deepEqual(search(`does:destroys type:Magic ${symmetric}`), wipes);
  assert.deepEqual(search(`${symmetric} type:Magic does:destroys`), wipes);

  // Alternatives are still that effect.
  const either = new Set([
    ...search(`does:kills ${symmetric}`),
    ...search(`does:destroys ${symmetric}`),
  ]);
  const inOrder = cards.map((card) => card.name).filter((name) => either.has(name));
  assert.deepEqual(search(`(does:kills | does:destroys) ${symmetric}`), inOrder);

  // An exclamation mark excludes one filter. Brackets exclude the pair.
  assert.equal(search(`!(does:draws ${symmetric})`).length, rows.length - draws.length);
  const drawsWithoutSymmetry = search("does:draws").filter((name) => !isSymmetric.has(name));
  assert.deepEqual(search(`does:draws !${symmetric}`), drawsWithoutSymmetry);
});

test("symmetry can be asked for in other words", () => {
  for (const word of ["symetric", "both", '"both players"', "even"]) {
    assert.deepEqual(search(`symmetry:${word}`), search(symmetric), word);
  }
  for (const word of ["asymetric", "assymetric", "one-sided", '"one side"']) {
    assert.deepEqual(search(`symmetry:${word}`), search(asymmetric), word);
  }
});

test("every effect has a name to search by, apart from a reviewed list", () => {
  // A card that ends, moves or marks itself, puts cards back after looking, or has a rule no other
  // card shares.
  const reviewed = `
    Archive, Banish Realm, Change Attack, Change Cargo, Change Cemetery, Change Counter,
    Change Disabled, Change Equipment, Change Location, Change SelfMovement, Change Stealth,
    Change Tapped, Change Threshold, Change Ward, Conjure, Destroy, Give Abilities, Give Attack,
    Give CastCost, Give Keyword, Give Location, Give Region, Give Spellbook, Give Spellcasting,
    Give Threshold, Give TurnEnd, Kill, Lower Counter, Raise Counter, Raise Facing, Return Atlas,
    Return Hand, Return Spellbook, Stop Banished, Stop Existence, Stop Initiative, Stop Mana,
    Stop TurnEnd, Stop Water, Take Counter, Take Disabled, Take Equipment, Take SkipUntap, Tap`
    .split(",")
    .map((name) => name.trim());

  const unnamed = new Set<string>();
  const abilities = rows.flatMap((row) => row.abilities);
  for (const { does, terms } of abilities.filter((ability) => ability.hook !== "Keyword")) {
    for (const action of does) {
      const term = terms[action.step];
      // Riders moving with their carrier are part of carrying units.
      const isRider = term.condition.some((text) => text.startsWith("rider follows carrier"));
      if (!term.does.length && !isRider) unnamed.add(actionName(action));
    }
  }
  assert.deepEqual(
    [...unnamed].filter((name) => !reviewed.includes(name)),
    [],
  );
});

test.skipIf(!meta.boards)("labels follow what test games saw cards do", () => {
  const seen = (name: string, ...start: string[]) =>
    cardOf(name).seen.find((change) => start.every((value, i) => change[i] === value));
  const range = (change?: unknown[]) => change?.slice(3, 5);
  // Exactly 2 damage to an enemy, 2 healed, and it never kills outright.
  assert.deepEqual(range(seen("Abaddon Succubus", "damage", "enemy", "Minion")), [2, 2]);
  assert.deepEqual(range(seen("Abaddon Succubus", "gain life", "ally", "Avatar")), [2, 2]);
  assert(!seen("Abaddon Succubus", "kill"));
  assert.equal(seen("Begone!", "banish", "enemy", "Minion")?.[5], "evil");
  assert.equal(seen("Angry Mob", "kill", "enemy", "Minion")?.[5], "rarity:Unique/Elite");
  // "If you cast" is a condition, so a kill is still the card's own work. A Skeleton Mage's belongs
  // to the spell it cast.
  assert.deepEqual(cardOf("Panorama Manticore").removes, ["Minion"]);
  assert.deepEqual(cardOf("Skeleton Mage").removes, []);

  checkSearch("does:kills", {
    finds: ["Bury", "Symmetric Suffering"],
    misses: ["Abaddon Succubus", "Quarrelsome Kobolds", "Plague Rat"],
  });
  checkSearch("does:banishes", { finds: ["The Void"], misses: ["Mimic"] });
  checkSearch('does:"destroys sites"', { finds: ["Terraform"], misses: ["Polar Shift"] });
  checkSearch("does:heals", { misses: ["Candlemas Monks"] });
  checkSearch('does:"lowers power"', { finds: ["Shrink"], misses: ["Armageddon"] });
  checkSearch("hits:minion", {
    finds: ["The Void", "Arc Lightning"],
    misses: ["Amazon Warriors", "Chaoswish"],
  });
});
