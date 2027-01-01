//! Write synthetic cards that combine printed instructions, for codegen/tests/composition.sh.
use crate::files::{read, write};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::path::Path;

struct Cards(Vec<Value>);

impl Cards {
    fn card(&mut self, name: &str) -> Result<&mut Value> {
        let mut cards = self.0.iter_mut();
        cards
            .find(|card| card["name"] == name)
            .with_context(|| format!("Missing card {name}"))
    }

    fn text(&mut self, name: &str) -> Result<String> {
        let text = self.card(name)?["text"].as_str();
        Ok(text
            .with_context(|| format!("Missing text for {name}"))?
            .to_owned())
    }

    fn append(&mut self, name: &str, text: &str) -> Result<()> {
        let text = self.text(name)? + text;
        self.card(name)?["text"] = text.into();
        Ok(())
    }

    /// Give text to a card that has none, so a catalogue change cannot be overwritten.
    fn fill(&mut self, name: &str, text: impl Into<Value>) -> Result<()> {
        ensure!(self.text(name)?.is_empty(), "{name} already has text");
        self.card(name)?["text"] = text.into();
        Ok(())
    }
}

fn replace(text: &str, from: &str, to: &str) -> Result<String> {
    ensure!(text.contains(from), "Missing {from:?}");
    Ok(text.replace(from, to))
}

fn compose(cards: &mut Cards) -> Result<()> {
    let lilith = cards.text("Lilith")?;
    let extra = format!("\nGenesis → Draw a site.\n{lilith}\nDeathrite → Draw a spell.");
    cards.append("House Arn Bannerman", &extra)?;
    // Reverse independent instructions to catch a lost keyword or hook.
    let newt = cards.text("Flametongue Newt")?;
    let mut entry = [
        "Ward",
        "Stealth",
        "Lance, Lance, Lance",
        "Genesis → Draw a site.",
        &newt,
    ];
    for name in ["Hellhounds", "Ghoul"] {
        cards.fill(name, entry.join("\n"))?;
        let keywords = &mut cards.card(name)?["keywords"];
        for keyword in ["ward", "stealth", "lance"] {
            keywords[keyword] = true.into();
        }
        keywords["lanceCount"] = 3.into();
        entry.reverse();
    }
    let optional = replace(&lilith, "summon it here.", "you may summon it here.")?;
    cards.fill("Autumn Unicorn", optional)?;
    for (name, subject) in [
        ("Snow Leopard", "an Undead or Beast,"),
        ("Amazon Warriors", "both Undead and Beast,"),
        ("Ogre Goons", "a non-Undead minion,"),
        ("Swamp Buffalo", "a minion that's neither Undead nor Beast,"),
    ] {
        cards.fill(name, replace(&lilith, "a minion,", subject)?)?;
    }
    cards.fill(
        "Penitent Knight",
        "At the end of your turn, untap all allies here, then if no enemies are nearby, this gains Stealth.\n\
         Whenever this minion takes damage, it leaves a Foot Soldier token behind.",
    )?;
    cards.append(
        "Autumn Unicorn",
        "\nDeathrite → Reveal your next three spells, then summon all Foot Soldiers \
         from among them to this site. Put the rest on the bottom in a random order.",
    )?;
    let boots = cards.card("Seven-League Boots")?;
    boots["text"] = "Bearer has Movement +4.".into();
    boots["script"]["bearerKeywords"] = json!([{"movement": 4}]);
    cards.card("Dream-Quest")?["text"] =
        "An allied minion falls asleep and is disabled until hurt. \
         At the start of your next turn, if it's still asleep, you may wake it up \
         to search your spellbook for a minion and put it into your hand."
            .into();
    Ok(())
}

/// Generate the alternate continuous table separately. The production evidence
/// ledger is keyed to the real catalogue and must never attest to these cards.
fn compose_layers(cards: &mut Cards) -> Result<()> {
    let bannerman = cards.text("House Arn Bannerman")?;
    let bonus = bannerman.lines().next().context("Missing bonus")?;
    let control = cards.text("Pied Piper of Hameln")?;
    cards.fill("Bosk Troll", format!("{bonus}\n{control}"))?;
    cards.fill("Brown Bears", format!("{control}\n{bonus}"))?;
    let subtypes = &mut cards.card("Wild Boars")?["subtypes"];
    ensure!(
        *subtypes == json!(["Beast"]),
        "Unexpected Wild Boars subtypes"
    );
    *subtypes = json!(["Beast", "Undead"]);
    cards.fill(
        "Steppe",
        "(A)(E) — May transform into a Beast. Place flooded Rubble underneath.",
    )?;
    let steppe = cards.card("Steppe")?;
    steppe["attack"] = 3.into();
    steppe["defence"] = 3.into();
    cards.append(
        "Seven-League Boots",
        "\nSacrifice Seven-League Boots → This turn, bearer's next Fire spell requires no threshold and costs (2) less to cast.",
    )?;
    cards.card("Army of the Dead")?["text"] =
        "Whenever this Army takes damage, it leaves a Foot Soldier token behind.".into();
    let terrain = replace(&cards.text("Entangle Terrain")?, "Lasts 3", "Lasts 1")?;
    cards.card("Entangle Terrain")?["text"] = terrain.into();
    Ok(())
}

/// Rewrite a copy of the catalogue, and write layers.json beside it.
pub fn run(input: &Path) -> Result<()> {
    let mut cards = Cards(serde_json::from_str(&read(input)?)?);
    compose(&mut cards)?;
    write(input, serde_json::to_vec(&cards.0)?)?;
    compose_layers(&mut cards)?;
    write(
        input.with_file_name("layers.json"),
        serde_json::to_vec(&cards.0)?,
    )
}

#[test]
fn the_catalogue_still_has_the_cards_to_combine() {
    let catalogue = read(crate::files::ROOT.join("cards/catalogue.json")).unwrap();
    let mut cards = Cards(serde_json::from_str(&catalogue).unwrap());
    compose(&mut cards).unwrap();
    compose_layers(&mut cards).unwrap();
}
