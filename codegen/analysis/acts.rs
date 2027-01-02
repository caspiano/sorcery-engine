//! Checks the plain view of each ability, and the records it depends on, against printed text.
use super::{Op, Report, catalogue_report};
use crate::domain::{Act, Change, Event, Need, Resource, Role, Verb};

fn has(report: &Report, id: &str, op: Op) -> bool {
    report.occurrences[id].ability.terms.iter().any(|t| t.op == op)
}

/// `Damage 3 Selected*` deals 3 damage to one chosen card, and the text says "target".
fn tell(act: &Act) -> String {
    let mut words = vec![format!("{:?}", act.verb)];
    words.extend(act.resource.map(|r| format!("{r:?}")));
    words.extend(act.quantity.map(|q| match q.max {
        Some(max) if max == q.min => max.to_string(),
        Some(max) => format!("{}-{max}", q.min),
        None => format!("{}+", q.min),
    }));
    words.push(format!("{:?}{}", act.role, if act.targeted { "*" } else { "" }));
    words.join(" ")
}

#[test]
fn abilities_say_what_they_do() {
    let (_, report) = catalogue_report();
    for (id, expected) in [
        // Checks, payments and triggers are not effects.
        ("Torshammar Trinket#Static/0", "Raise Power 1 Bearer"),
        ("Torshammar Trinket#EndOfTurn/0", "Return Realm 1 Source"),
        ("Fae City#Activated/0", "Damage 1 Selected"),
        // A sacrifice is a cost that other cards can see.
        ("Sinkhole#Activated/0", "Sacrifice Source, Destroy Site Location"),
        // A minion, an artifact and an aura. Each step names its own kind.
        ("Symmetric Suffering#Cast/0", "Sacrifice Ally, Sacrifice Ally, Sacrifice Ally"),
        ("Symmetric Suffering#Cast/1", "Sacrifice Enemy, Sacrifice Enemy, Sacrifice Enemy"),
        ("Algae Bloom#Genesis/0", "Raise Threshold 1 Controller, Raise Threshold 1 Controller, Raise Threshold 1 Controller"),
        // A loss is a positive amount.
        ("Witch#Activated/0", "Raise CastCost 1 Selected*, Lower Life 2 Selected*, Lower Power 3 Selected*"),
        ("Bridge Troll#Triggered/0", "Lower Mana 0+ Enemy, Raise Mana 0+ Controller"),
        ("Shrink#Cast/0", "Change Power 0 Selected*"),
        // One summon for each pile. Artifacts are conjured.
        ("Brother Knight#Genesis/0", "Search Controller, Summon Hand 1 Selected, Summon Spellbook 1 Selected"),
        ("Boneyard#Genesis/0", "Summon Cemetery 1 Each"),
        ("Scavenging Fiend#Genesis/0", "Conjure Cemetery 1 Owner"),
        // Submerging changes the region. Only a pull also moves the minion.
        ("Trial by Water#Cast/0", "Change Region Selected*"),
        ("Into the Abyss#Cast/0", "Change Region Selected*, Move Selected*"),
        ("Bury#Cast/0", "Change Region Selected*"),
        ("Wildfire#EndOfTurn/0", "Damage 3 Each, Move Source, Destroy Source"),
        // The artifact goes into the hands of a unit, or Tom does. The others pick something up.
        ("Iron Shackles#Static/0", "Attach Source*"),
        ("Just a Rock#Cast/0", "Banish Realm 1 Secondary, Attach Source"),
        ("Magnetic Muzzle#EndOfTurn/0", "Attach Source"),
        ("Sir Tom Thumb#Static/0", "Attach Source"),
        ("Tabula Rasa#Cast/0", "Attach Source"),
        ("Cage of Sidrak#Genesis/0", "Give Cargo Each, Tap Each, Disable Each, Move Each"),
        // Units that a card carries are its cargo.
        ("Zephyranne Airship#Static/0", "Give Cargo 0+ Source"),
        ("Lord of Greed#EndOfTurn/1", "Give Equipment Source"),
        ("Thieving Magpie#Static/0", "Give Equipment Source"),
        // A Ward that stops the effect is not an effect. Breaking Wards is.
        ("Shatter#Cast/0", "Destroy Selected*, Kill Selected*"),
        ("Accursed Desert#Genesis/0", "Take Ward Each"),
        // The artifact is destroyed. The enemy carrying it is struck.
        ("Shatter Strike#Cast/0", "Take Equipment Secondary*, Destroy Selected, Strike Ally, Damage 0+ Secondary*"),
        // Here and at an adjacent location.
        ("Pendulum of Peril#EndOfTurn/0", "Kill Each, Kill Each"),
        // Damage already covers the deaths it causes.
        ("Hellfire#Cast/0", "Destroy Each, Kill Each, Damage 2 Each"),
        // A loss with no fixed size is still a loss, and a site's controller can be either player.
        ("City of Souls#Static/1", "Stop Damage Source, Lower Life 1+ Controller, Damage Selected"),
        ("Nadir Seed#EndOfTurn/0", "Lower Life 0+ Any"),
        ("Angel's Egg#EndOfTurn/0", "Heal 1 Any"),
        // A new form does not destroy the old one.
        ("Tombstone Wardens#Static/0", "Change Form Source, Change Power 5 Source, Give Keyword Source, Change Form Source"),
        ("Pollimorph#Cast/0", "Transform Selected*"),
        // The card that leaves, not the owner of the pile it goes to.
        ("Mirage#Static/0", "Return Realm 1 Selected"),
        ("Old Mortimer's Den#SiteMovement/0", "Kill Selected, Return Realm 1 Source, Change Site Location"),
        // A Genesis that happens again, with nobody arriving.
        ("Fenvale Muse#SpellCast/0", "Trigger Location"),
        ("Khamaseen Mummy#Trigger/0", "Trigger Location"),
        ("Shifting Sands#Genesis/0", "Trigger Ally"),
        ("The Geistwood#Static/0", "Trigger Each"),
        ("Sir Perceval#Triggered/0", "Draw Atlas 1 Controller, Draw Spellbook 1 Controller, Trigger Source"),
        ("Trapper's Rest#Genesis/0", "Lower CastCost 1 Controller, Trigger Selected"),
        // A private look is neither a search nor a reveal.
        ("Browse#Cast/0", "Look Spellbook 0-7 Controller"),
        ("Cradle of Etherrum#Static/0", "Look Spellbook Controller"),
        ("Seer#StartOfTurn/0", "Look Atlas Controller, Look Spellbook Controller, Change DeckOrder Controller"),
        ("Forgotten Tomb#Genesis/0", "Search Controller, Discard Spellbook Controller, Change DeckOrder Controller"),
        ("Orb of Ba'al Berith#Trigger/0", "Copy Any"),
        // A copy that is cast is both.
        ("Archimago#Activated/1", "Banish Cemetery 3 Controller, Copy Selected, Cast Selected"),
        // A random spell, then Chaoswish itself.
        ("Chaoswish#Cast/0", "Copy Selected, Cast Controller, Copy Source, Cast Opponent, Change CastCost 0 Controller, Stop CastThreshold Controller"),
        ("Deathspeaker#Static/0", "Change CastCost 0 Controller, Banish Cemetery 1 Owner, Copy Selected, Cast Controller, Summon Ally, Banish Realm 1 Ally"),
        ("Kairos the Archivist#Genesis/0", "Archive Each"),
        // Moss Troll's text takes its Stealth. Frozen Horror pays with it.
        ("Moss Troll#Triggered/0", "Take Stealth Source"),
        ("Frozen Horror#Activated/0", "Disable Each"),
        // The corpses were set aside by the clause before.
        ("Corpse Explosion#Cast/1", "Damage 0+ Each, Banish Cemetery 1 Owner"),
        // These affect both sides.
        ("Avalon#Static/0", "Raise Mana 1 Each, Raise Threshold Each"),
        ("Acid Rain#Static/0", "Silence Location, Silence Each"),
    ] {
        let acts = &report.occurrences[id].does;
        assert_eq!(acts.iter().map(tell).collect::<Vec<_>>().join(", "), expected, "{id}");
        // The step holds the details the act leaves out.
        for act in acts {
            assert!(act.step < report.occurrences[id].ability.terms.len(), "{id}");
        }
    }
    // When an ability kills, destroys or summons twice, each act has its own step.
    let about = |id: &str, verb| -> Vec<_> {
        let row = &report.occurrences[id];
        row.does.iter().filter(|a| a.verb == verb).map(|a| row.ability.terms[a.step].conditions.join(", ")).collect()
    };
    assert_eq!(about("Aria Wraith#Activated/0", Verb::Kill), ["disabled minions"]);
    assert_eq!(about("Aria Wraith#Activated/0", Verb::Destroy), ["artifacts", "disabled minions"]);
    assert_eq!(about("Algae Bloom#Genesis/0", Verb::Raise), ["air", "earth", "fire"]);
    let skeletons = about("Army of the Dead#Trigger/0", Verb::Summon);
    assert!(skeletons.len() == 2 && skeletons[0] != skeletons[1], "{skeletons:?}");
}

/// An artifact has no hands, so what it does with equipment is attach.
#[test]
fn artifacts_attach_instead_of_carrying() {
    let (_, report) = catalogue_report();
    for (id, row) in &report.occurrences {
        let carries = row.does.iter().any(|a| (a.verb, a.resource, a.role) == (Verb::Give, Some(Resource::Equipment), Role::Source));
        assert!(!carries || row.ability.kind != "Artifact", "{id} carries something");
    }
}

/// Finds effects that no verb covers.
#[test]
fn only_choices_costs_and_restrictions_say_nothing() {
    use {Event as E, Resource as R};
    let (_, report) = catalogue_report();
    for (id, text) in &report.instructions {
        let row = &report.occurrences[id];
        let says = |verbs: &[Verb]| row.does.iter().any(|act| verbs.contains(&act.verb));
        let text = text.to_lowercase();
        let prints = |word| text.split(|c: char| !c.is_alphabetic()).any(|w| w == word);
        // Lookout shows a hand, which The Inquisition can answer.
        assert!(!text.contains("look at") || says(&[Verb::Look, Verb::Reveal]), "{id} doesn't say that it looks");
        assert!(!["reactivate", "trigger the genesis"].iter().any(|words| text.contains(words)) || says(&[Verb::Trigger]),
            "{id} doesn't say that it triggers an ability");
        // These limit a search, or only have it in their name.
        let limits = ["Demonic Contract#Cast/1", "Haystack#Static/0", "Search Party#Static/0"].contains(&id.as_str());
        assert!(!prints("search") || limits || says(&[Verb::Search]), "{id} doesn't say that it searches");
        // Other cards take the form of a copy, or put a token copy into the realm.
        let becomes = row.does.iter().any(|act| (act.verb, act.resource) == (Verb::Change, Some(R::Form)));
        let token = ["Locusts of Illyria#EndOfTurn/0", "Replication#Cast/0"].contains(&id.as_str());
        assert_eq!(says(&[Verb::Copy]), prints("copy") && !becomes && !token, "{id} is wrong about copying a spell");

        assert!(!text.contains("shuffle") || has(&report, id, Op::Rng), "{id} shuffles without chance");

        if row.does.is_empty() {
            for term in &row.ability.terms {
                assert!(matches!(term.op,
                    Op::Listen(_) | Op::Read(..) | Op::Choice | Op::Rng | Op::Emit(E::Random)
                    // Costs, and what the ability records for later.
                    | Op::Write(R::Tapped | R::Activation | R::ReferenceCard, Change::Set)
                    // Where a card goes as it is cast or set up.
                    | Op::Write(R::Location, Change::Set)
                    // Dead minions wait for the next clause.
                    | Op::Transfer(_, R::Escrow) | Op::Transfer(R::Escrow, _)), "{id} says nothing about {:?}", term.op);
            }
        }
    }
}

/// A query by effect finds a card only if its record is complete.
#[test]
fn records_name_the_trigger_the_target_and_the_cards_affected() {
    use {Change::Remove, Event as E, Resource as R};
    let (_, report) = catalogue_report();
    let mut aimed = 0;
    for (id, text) in &report.instructions {
        let row = &report.occurrences[id];
        let terms = &row.ability.terms;
        if terms.is_empty() {
            continue;
        }
        // Blasted Oak talks about other cards' targets. Love Potion aims when it is activated.
        let prints_target = text.split(|c: char| !c.is_alphabetic()).any(|w| w.eq_ignore_ascii_case("target"));
        if prints_target && !["Blasted Oak#Static/0", "Love Potion#Static/0"].contains(&id.as_str()) {
            assert!(has(&report, id, Op::Read(R::Targetable, Need::Present)), "{id} never checks its target");
            aimed += 1;
        }

        let hook = id.split_once('#').unwrap().1.split('/').next().unwrap();
        let event = match hook {
            "Activated" | "Activation" | "Activate" | "Ability" => Some(E::Activated),
            "Summon" => Some(E::Summoned),
            "Enter" => Some(E::Entry),
            _ => None,
        };
        // Rift Valley's choice is part of playing the site.
        if let Some(event) = event.filter(|_| id != "Rift Valley#Ability/0") {
            assert!(row.effects.listens.contains(&event), "{id} never waits for {event:?}");
        }

        // A player who looks alone reveals nothing. Trade Encampment shows cards outside the game.
        if has(&report, id, Op::Reveal) && !has(&report, id, Op::Emit(E::Reveal)) {
            let card = id.split('#').next().unwrap();
            assert!(card.ends_with(" River") || card == "Trade Encampment", "{id} reveals without an event");
        }

        let on = |role, op| terms.iter().any(|t| t.role == role && t.op == op);
        for role in [Role::Controller, Role::Owner, Role::Any, Role::Each] {
            assert!(!on(role, Op::Emit(E::Summoned)) || id == "Boneyard#Genesis/0", "{id} summons for {role:?}");
        }
        // You can sacrifice only your own cards. Krampus Crew takes Treasures.
        for role in [Role::Selected, Role::Ally, Role::Enemy, Role::Any, Role::Each] {
            if on(role, Op::Emit(E::Sacrifice)) {
                assert_ne!(role, Role::Selected, "{id} does not say who sacrifices");
                assert!(on(role, Op::Emit(E::Death)) || id == "Krampus Crew#Cast/0", "{id} sacrifices without a death");
            }
        }
        let sites = [Op::Write(R::Site, Remove), Op::Write(R::Site, Change::Replace)];
        for term in terms.iter().filter(|t| t.op == Op::Emit(E::Destroy)) {
            let gone = on(term.role, Op::Write(R::Existence, Remove)) || sites.iter().any(|&op| on(term.role, op));
            assert!(gone, "{id} destroys a card that stays in the realm");
        }
        // The pile belongs to the owner, so another step has to say which card goes there.
        let leaves = terms.iter().any(|t| t.role == Role::Owner && matches!(t.op, Op::Transfer(R::Realm, _)));
        let named = terms.iter().any(|t| matches!(t.op,
            Op::Write(R::Existence, Remove) | Op::Write(R::Site | R::Form, Remove | Change::Replace)));
        assert!(!leaves || named, "{id} does not say which card leaves");
    }
    assert!(aimed > 100);
}
