// bun play.ts SEAT [REVISION INDEX] — submit one choice and await your next offer.
import init, { cardByName } from "../../bindings/wasm/pkg/sorcery_engine_wasm.js";
const [seat, revision, index] = Bun.argv.slice(2).map(Number);
if (seat !== 0 && seat !== 1) throw Error("Choose seat 0 or 1");
const url = "http://127.0.0.1:8788/mcp?token=" + ["seat-0-alpha", "seat-1-beta"][seat];
async function call(name: string, args = {}) {
  const response = await fetch(url, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name, arguments: args } }),
  });
  const data = await response.json();
  if (data.error) throw Error(data.error.message);
  return JSON.parse(data.result.content[0].text);
}
if (Number.isInteger(index)) {
  const { match } = await call("observe_match");
  await call("submit_choice", { match, revision, choice: { Visible: index } });
}
await init({
  module_or_path: await Bun.file(
    new URL("../../bindings/wasm/pkg/sorcery_engine_wasm_bg.wasm", import.meta.url),
  ).arrayBuffer(),
});
const cards = await Bun.file(new URL("../../cards/catalogue.json", import.meta.url)).json();
const names = new Map(cards.map((c: any) => [cardByName(c.name), c.name]));
for (;;) {
  const { view: v, revision: r, pending, match } = await call("observe_match");
  if (v?.phase.variant === "Over") {
    console.log("Winner", v.winner);
    break;
  }
  if (!pending?.includes(seat)) {
    await Bun.sleep(250);
    continue;
  }
  const choices = v.visible_choices;
  if (choices.length === 1) {
    await call("submit_choice", { match, revision: r, choice: { Visible: 0 } });
    continue;
  }
  console.log(
    "Revision",
    r,
    "turn",
    v.turn,
    "mana",
    v.players[seat].mana,
    "hand",
    v.hand.map((id: number) => names.get(id)).join(", "),
  );
  console.log(
    "sites",
    v.sites
      .flatMap((s: any, i: number) => (s ? [i + " P" + s.controller + " " + names.get(s.card)] : []))
      .join(", "),
  );
  for (const u of v.units)
    console.log(
      "P" + u.controller,
      names.get(u.card),
      "#" + u.id,
      "sq" + u.location.sq,
      u.tapped ? "tapped" : "",
      u.life ?? "-" + u.damage,
    );
  for (const [i, c] of choices.entries()) {
    if (c.variant === "Mulligan" && c.fields.count > 1) continue;
    console.log(i, c.variant, JSON.stringify(c.fields ?? {}));
  }
  if (!Bun.argv.includes("--interactive")) break;
  const answer = prompt("Index");
  if (answer == null) break;
  const selected = Number(answer);
  if (choices[selected]) await call("submit_choice", { match, revision: r, choice: { Visible: selected } });
}
