// Writes one HTML file that searches every card by what the engine says it does. See README.md.
import { parseArgs } from "node:util";
import type { AnalysedAbility, Card, PageData } from "./src/data/types";

const example = import.meta.dir;
const engine = `${example}/../..`;

const { values: options } = parseArgs({
  args: Bun.argv.slice(2),
  options: {
    /** Where to write the page. */
    out: { type: "string", default: `${engine}/target/card-explorer.html` },
    /** Address of a card image. `{}` stands for the file name in `art.json`. */
    images: { type: "string", default: "https://d27a44hjr9gen3.cloudfront.net/cards/{}.png" },
    /** A JSON file with data the engine cannot know. */
    extra: { type: "string" },
  },
});

interface ExtraData {
  cards?: Record<string, Partial<Card>>;
  related?: Partial<PageData["related"]>;
  meta?: Partial<PageData["meta"]>;
}

const extra: ExtraData = options.extra ? await Bun.file(options.extra).json() : {};
const data = await collectData();
await Bun.write(options.out, await buildPage(data));
console.log(`${data.cards.length} cards written to ${options.out}`);

/** Joins the card catalogue with what the engine knows about each ability. */
async function collectData(): Promise<PageData> {
  const catalogue: Card[] = await Bun.file(`${engine}/cards/catalogue.json`).json();
  const art: Record<string, string> = await Bun.file(`${example}/art.json`).json();
  const inventory = codegen<Inventory>("--inventory");
  const abilities = readAbilities(inventory);
  const cards = catalogue.map((card) => {
    const own = abilities.get(card.name);
    if (!own) throw Error(`No abilities for ${card.name}`);
    return {
      ...card,
      token: inventory[card.name].token,
      disguise: inventory[card.name].disguise,
      sitesInSpellbook: inventory[card.name].sites_in_spellbook,
      abilities: own,
      seen: [],
      hits: [],
      removes: [],
      art: art[card.name],
      ...extra.cards?.[card.name],
    };
  });
  const names = cards.map((card) => card.name);
  // The extra data names cards by their position in this list.
  if (extra.related && extra.related.names?.join("\n") !== names.join("\n")) {
    throw Error("The card names in the extra data are not those of cards/catalogue.json");
  }
  const commit = run("git", "rev-parse", "--short=8", "HEAD").trim();
  return {
    cards,
    related: { ...extra.related, names },
    meta: { engine: commit, images: options.images, ...extra.meta },
  };
}

interface Inventory {
  [card: string]: {
    token: boolean;
    disguise: string | null;
    sites_in_spellbook: boolean;
    instructions: { key: string; instruction: string }[];
  };
}

interface Analysis {
  occurrences: Record<
    string,
    {
      ability: Omit<AnalysedAbility, "text" | "does"> & { card: string };
      does?: AnalysedAbility["does"];
    }
  >;
}

/** Card name to its abilities, with their printed text. */
function readAbilities(inventory: Inventory): Map<string, AnalysedAbility[]> {
  const text = new Map<string, string>();
  for (const [name, card] of Object.entries(inventory)) {
    for (const { key, instruction } of card.instructions) text.set(`${name}#${key}`, instruction);
  }
  const abilities = new Map<string, AnalysedAbility[]>();
  for (const { ability, does = [] } of Object.values(codegen<Analysis>("--analysis").occurrences)) {
    const { card, key, binding, checkpoint, coverage, terms, consumer } = ability;
    if (!abilities.has(card)) abilities.set(card, []);
    abilities.get(card)!.push({
      key,
      text: text.get(`${card}#${key}`) ?? "",
      does,
      binding,
      checkpoint,
      coverage,
      terms,
      consumer,
    });
  }
  return abilities;
}

function codegen<Output>(mode: string): Output {
  return JSON.parse(run("cargo", "run", "--quiet", "--locked", "--example", "codegen", "--", mode));
}

function run(...command: string[]): string {
  const { exitCode, stdout } = Bun.spawnSync(command, { cwd: engine, stderr: "inherit" });
  if (exitCode) throw Error(`${command.join(" ")} failed`);
  return stdout.toString();
}

/** Bundles the scripts and styles, and puts them in the page with the data. */
async function buildPage(data: PageData): Promise<string> {
  const { outputs } = await Bun.build({
    entrypoints: [`${example}/src/main.ts`, `${example}/src/styles/index.css`],
    target: "browser",
    minify: true,
  });
  const bundled = (extension: string) =>
    outputs.find((output) => output.path.endsWith(extension))!.text();

  let page = await Bun.file(`${example}/src/index.html`).text();
  const replace = (tag: string, replacement: string) => {
    if (!page.includes(tag)) throw Error(`index.html has no ${tag}`);
    page = page.replace(tag, () => replacement);
  };
  const fonts = ["Cinzel", "Enriqueta", "NectoMono"];
  const licenses = await Promise.all(
    fonts.map((font) => Bun.file(`${example}/src/fonts/OFL-${font}.txt`).text()),
  );
  // Bun 1.2 turns `U+3A-10FFFF` into `U3A-10FFFF`, which browsers ignore.
  const css = (await bundled(".css")).replace(/unicode-range:[^;}]+/g, (range) =>
    range.replace(/U(?!\+)/g, "U+"),
  );
  const style = `<style>${css}</style>`;
  replace(
    '<link rel="stylesheet" href="styles/index.css" />',
    `<!-- Fonts\n${licenses.join("\n")}-->\n${style}`,
  );
  // A literal </script> would end the element early.
  const script = (await bundled(".js")).replaceAll("</script", "<\\/script");
  replace('<script type="module" src="main.ts">', `<script type="module">${script}`);
  const json = JSON.stringify(data).replaceAll("<", "\\u003c");
  replace('type="application/json">', `type="application/json">${json}`);
  return page;
}
