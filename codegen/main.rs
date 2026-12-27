//! Compile the engine catalogue. Application reports are an explicit export.
use serde::Deserialize;
use serde_json::Value;
use std::{collections::HashMap, fs, path::PathBuf};

macro_rules! has {
    ($text:expr,$pattern:literal) => {{
        static PATTERN: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new($pattern).unwrap());
        PATTERN.is_match($text)
    }};
}
#[path = "tests/reports.rs"]
mod audit;
#[allow(dead_code)]
mod domain;
mod dsl;
mod catalog;
mod compact;
mod declarations;
mod effects;
mod operand;
mod profiles;
mod review;
mod routes;
mod analysis;
mod vendor;

#[derive(Deserialize, Debug)]
struct Card {
    name: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    subtypes: Vec<String>,
    #[serde(default)]
    elements: Vec<String>,
    #[serde(default)]
    sets: Vec<String>,
    rarity: Option<String>,
    cost: Option<u8>,
    attack: Option<u8>,
    defence: Option<u8>,
    life: Option<u8>,
    #[serde(default)]
    thresholds: Value,
    #[serde(default)]
    token: bool,
    keywords: Value,
    #[serde(default)]
    script: Value,
    #[serde(skip)]
    properties: &'static [dsl::traits::Property],
    #[serde(skip)]
    compact: compact::Legacy,
}
impl Card {
    fn subtype(&self, s: &str) -> bool {
        self.subtypes.iter().any(|t| t == s)
    }
}
fn query_error(message: impl std::fmt::Display) -> ! {
    eprintln!("codegen: {message}");
    std::process::exit(2)
}

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let catalogue = root.join("cards/catalogue.json");
    let mut input = catalogue.clone();
    let mut query = None;
    let mut refresh = false;
    let mut dest = root.clone();
    let mut app = None;
    let mut check = false;
    let mut cards_only = false;
    let mut effects_only = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut path = || PathBuf::from(args.next().expect("expected path"));
        match arg.as_str() {
            "--input" => input = path(),
            "--out" => dest = path(),
            "--app" => app = Some(path()),
            "--analysis" => query = Some(analysis::Query::All),
            "--explain" | "--impact" => {
                let name = args.next().filter(|name| !name.is_empty() && !name.starts_with("--"))
                    .unwrap_or_else(|| query_error(format!("{arg} requires a printed name or Rust symbol, optionally followed by #Hook/ordinal")));
                query = Some(if arg == "--explain" {
                    analysis::Query::Explain(name)
                } else {
                    analysis::Query::Impact(name)
                });
            }
            "--audit-custom" => query = Some(analysis::Query::AuditCustom),
            "--inventory" => query = Some(analysis::Query::Inventory),
            "--audit-bindings" => query = Some(analysis::Query::Bindings),
            "--analysis-diff" => query = Some(analysis::Query::Diff(path())),
            "--check" => check = true,
            "--refresh-printings" => refresh = true,
            "--cards" => cards_only = true,
            "--effects" => effects_only = true,
            _ if query.is_some() => query_error("run one query at a time and quote printed names containing spaces"),
            _ => panic!("unknown argument {arg}"),
        }
    }
    assert!(!(cards_only && effects_only), "choose either --cards or --effects");
    assert!(app.is_none() || (!cards_only && !effects_only && input == root.join("cards/catalogue.json") && dest == root),
        "--app requires the complete built-in catalogue and default output directory");
    let raw = fs::read(&input).expect("missing local card catalogue");
    let mut cards: Vec<Card> = serde_json::from_slice(&raw).expect("invalid upstream catalog");
    if refresh {
        assert!(std::env::args().len() == 2, "refresh printings separately from generation");
        // Reject symbol collisions before refreshing any declaration headers.
        let snapshot = dsl::book::snapshot(&cards);
        dsl::cards::refresh_headers(&root, &cards);
        publish(root.join("cards/printed.rs"), snapshot, false);
        return;
    }
    if input == catalogue {
        assert!(dsl::book::snapshot(&cards) == include_str!("../cards/printed.rs"),
            "catalogue changed: review the DSL and run --refresh-printings before generation");
    }
    dsl::traits::bind(&mut cards, input == catalogue);
    declarations::apply_printing_corrections(&mut cards);
    let mut ids = HashMap::new();
    for (id, c) in cards.iter().enumerate() {
        assert!(
            !c.name.is_empty()
                && !c.name.contains(['\n', '\r'])
                && ids.insert(c.name.as_str(), id).is_none(),
            "invalid or duplicate card {}",
            c.name
        );
    }
    let bindings = catalog::bind_cards(&cards);
    let (effects, owners, evidence) = effects::emit_with_evidence(&cards, &ids, &bindings);
    if let Some(q) = &query {
        let expected = if matches!(q, analysis::Query::All | analysis::Query::Inventory | analysis::Query::Bindings | analysis::Query::AuditCustom) { 2 } else { 3 };
        if std::env::args().len() != expected {
            query_error("analysis queries must run separately");
        }
    }
    // Verify the external ledger before publishing reports with a divergent checkpoint.
    let review = (check || app.is_some()) && input == catalogue && !cards_only && !effects_only;
    if query.is_some() || review {
        let report = analysis::compile(&root, &cards, &bindings, &evidence, app.as_deref());
        if let Some(query) = query {
            if let Err(error) = query.run(&report, &cards, &bindings) {
                query_error(error);
            }
            return;
        }
    }
    let catalog = catalog::emit_cards(&cards, &ids, &bindings);
    if let Some(app) = app {
        assert_eq!(
            app.join("../sorcery-engine").canonicalize().expect("missing sibling engine"),
            root.canonicalize().unwrap(),
            "application evidence must refer to this engine checkout",
        );
        let index = review::generate(&app, &catalog, &owners);
        let ledger = fs::read_to_string(app.join("reports/ecs/clauses.tsv")).unwrap();
        let (pilot, semantics, audit) = catalog::review_and_analysis(&cards, &bindings, &ledger, &index, &evidence);
        let tokens: Vec<_> = cards.iter().filter(|card| declarations::token(card))
            .map(|card| &card.name).collect();
        for (name, content) in [
            (
                "crates/sorcery-discovery/src/generated_domain.rs",
                format!("// @generated from engine codegen/domain.rs\n{}", include_str!("domain.rs")),
            ),
            ("crates/sorcery-discovery/src/generated_profiles.rs", profiles::generate(&cards)),
            ("src/generated-tokens.json", serde_json::to_string_pretty(&tokens).unwrap() + "\n"),
            ("reports/ecs/authoring-pilot.tsv", pilot),
            ("reports/ecs/semantics.jsonl", semantics),
            ("reports/ecs/projection-audit.tsv", audit),
            ("reports/ecs/clause-index.json", index),
        ] {
            publish(app.join(name), content, check);
        }
        if check {
            audit::verify(&app);
        }
    }
    let outputs = [
        ("src/generated/effects.rs", effects),
        ("src/generated/cards.rs", catalog),
        ("src/generated/rule_permissions.rs", catalog::emit_permissions(&cards, &bindings)),
        (
            "src/generated/artifact_subtypes.rs",
            catalog::artifact_subtypes(&cards),
        ),
        (
            "src/generated/unit_casting.rs",
            catalog::unit_casting(&cards, &bindings),
        ),
        (
            "src/generated/damage_prevention.rs",
            catalog::damage_prevention(&cards, &bindings),
        ),
        (
            "src/generated/damage_redirect.rs",
            catalog::damage_redirect(&cards, &bindings),
        ),
    ];
    for (relative, content) in outputs {
        let effect = relative == "src/generated/effects.rs";
        if (effects_only && !effect) || (cards_only && effect) {
            continue;
        }
        publish(dest.join(relative), content, check);
    }
}

fn publish(path: PathBuf, content: String, check: bool) {
    if fs::read_to_string(&path).ok().as_ref() == Some(&content) {
        return;
    }
    assert!(!check, "stale output {}", path.display());
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn catalogue() -> Vec<Card> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut cards: Vec<Card> = serde_json::from_slice(&fs::read(root.join("cards/catalogue.json")).unwrap()).unwrap();
    dsl::traits::bind(&mut cards, true);
    cards
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prompted_routes_follow_rules_and_reject_ambiguity() {
        let mut card = catalogue().into_iter().find(|c| c.name == "Vile Imp").unwrap();
        card.name = "Renamed".into();
        assert_eq!(effects::prompted_genesis(&card), Some("catalog::minion_triggers::genesis"));
        card.text.push('\n');
        card.text.push_str(declarations::MINION_ENTRY_RULES.iter().find(|(_,_,r)|
            matches!(r, declarations::MinionEntryRuleSpec::GenesisTaxOpponentSpells { .. })).unwrap().1);
        assert!(std::panic::catch_unwind(|| effects::prompted_genesis(&card)).is_err());
        card.text.clear();
        assert_eq!(effects::prompted_genesis(&card), None);
    }

    #[test]
    fn grants_keep_print_order_but_apply_control_first() {
        let mut cards = catalogue();
        let groups = catalog::bind_cards(&cards);
        let mut out = String::new();
        catalog::ongoing_grants(&mut out, &cards, &groups);
        assert_eq!(out.matches("=> const").count(), 9);
        assert_eq!(out.matches(".control()").count() + out.matches(".gain_power(").count(), 11);
        let c = cards.iter_mut().find(|c| c.name == "Wicked Witch").unwrap();
        c.name = "New combination".into();
        c.text = "Other nearby allies have -3 power.\nYou control all minions with 2 or less power.".into();
        let mut generated = String::new();
        catalog::ongoing_grants(&mut generated, &cards, &catalog::bind_cards(&cards));
        assert!(generated.contains("minions().power_at_most(2).control(), nearby().other().allies().gain_power(-3)"));
    }

    #[test]
    fn zone_domains_are_exclusive_and_follow_printed_text() {
        let mut cards = catalogue();
        let ids = |name| cards.iter().position(|c| c.name == name).unwrap();
        let (look, sleep, site) = (ids("Browse"), ids("Dream-Quest"), ids("Stream"));
        let slots = catalog::bind_cards(&cards);
        assert_eq!(slots.iter().filter(|s| s.zone_handler().is_some()).count(), 2);
        cards[look].name = "Renamed look".into();
        cards[site].text = cards[look].text.clone();
        cards.swap(look, sleep);
        let slots = catalog::bind_cards(&cards);
        assert_eq!(slots[look].zone_handler().unwrap(), "run_delayed::<TRACE, R>");
        assert_eq!(slots[sleep].zone_handler().unwrap(), "take_then_bottom::<TRACE, R, 7>");
        assert!(slots[site].zone_handler().is_none());
        cards[sleep].text.push_str(" Draw again.");
        assert!(std::panic::catch_unwind(|| catalog::bind_cards(&cards)).is_err());
    }

    #[test]
    fn casting_restrictions_and_costs_follow_independent_instructions() {
        let mut cards = catalogue();
        let id = |name: &str| cards.iter().position(|c| c.name == name).unwrap();
        let meph = id("Mephistopheles");
        let wolf = cards.len();
        let (cast, summon) = cards[meph].text.split_once("\n\n").unwrap();
        let lines = [cast.to_owned(), summon.to_owned()];
        cards.push(serde_json::from_value(serde_json::json!({"name":"Renamed source","type":"Minion","keywords":{},"script":{}})).unwrap());
        for mask in 0..4 {
            cards[wolf].text = lines.iter().enumerate().filter(|(i,_)| mask & (1 << i) != 0)
                .map(|(_,s)| s.as_str()).collect::<Vec<_>>().join("\n");
            let rules = catalog::rule_permissions(&cards);
            let emitted = |method: &str| rules.split_once(&format!("fn {method}(")).unwrap().1
                .split_once("_ =>").unwrap().0.contains(&format!("{wolf} =>"));
            assert_eq!(emitted("replaces_avatar_on_cast"), mask & 1 != 0);
            assert_eq!(emitted("summons_evil_from_hand"), mask & 2 != 0);
        }
    }

    #[test]
    fn shared_dispel_declaration_keeps_distinct_reordered_printings() {
        let mut cards = catalogue();
        cards.reverse();
        let mut printings = vec![];
        for (id, c) in cards.iter_mut().enumerate() {
            if effects::reviewed_cast(c) == Some(declarations::Cast::Dispel) {
                c.name = format!("Renamed {id}");
                printings.push(id);
            }
        }
        assert_eq!(printings.len(), 2);
        let ids = cards.iter().enumerate().map(|(id,c)| (c.name.as_str(),id)).collect();
        let (_,_,ev) = effects::emit_with_evidence(&cards, &ids, &catalog::bind_cards(&cards));
        for id in printings {
            assert_eq!(ev[id].cast, Some(declarations::Cast::Dispel));
            assert_eq!(ev[id].domain, "LocationWithinTwoSteps");
            assert_eq!(ev[id].operations[0], [operand::Operand::Dispel]);
        }
    }

    #[test]
    fn standalone_genesis_follows_ability_headers() {
        let cards = catalogue();
        for (name, expected) in [
            ("Sir Yvain", true), ("Sinterfee", true), ("Archangel Gabriel", true),
            ("Apprentice Wizard", true), ("Hemogoblin", false), ("Sir Mordred", false),
            ("Rat King", false), ("Khamaseen Mummy", false), ("Fenvale Muse", false),
        ] {
            let card = cards.iter().find(|card| card.name == name).unwrap();
            assert_eq!(catalog::has_standalone_genesis(card), expected, "{name}");
        }
    }

    #[test]
    #[should_panic(expected = "review cast rule for Call to War")]
    fn a_changed_search_filter_requires_review() {
        let mut cards = catalogue();
        let spell = cards.iter_mut().find(|card| card.name == "Call to War").unwrap();
        spell.text = spell.text.replace("Exceptional Mortal", "Exceptional Beast");
        let ids = cards.iter().enumerate().map(|(i, c)| (c.name.as_str(), i)).collect();
        effects::generate(&cards, &ids);
    }

    #[test]
    #[should_panic(expected = "review companion clause on King of the Realm: You control all nearby Mortals.")]
    fn another_source_cannot_mask_an_unrecognised_control_clause() {
        let mut cards = catalogue();
        let other = cards.iter_mut().find(|c| c.name == "Returned King").unwrap();
        other.text.push_str("\n\nYou control all Mortals.");
        let king = cards.iter_mut().find(|c| c.name == "King of the Realm").unwrap();
        king.text = king.text.replace("all Mortals.", "all nearby Mortals.");
        let ids = cards.iter().enumerate().map(|(i, c)| (c.name.as_str(), i)).collect();
        catalog::cards(&cards, &ids);
    }

    #[test]
    #[should_panic(expected = "review site transformation on Island Leviathan")]
    fn unsupported_rubble_condition_requires_review() {
        let mut cards = catalogue();
        let site = cards.iter_mut().find(|card| card.name == "Island Leviathan").unwrap();
        site.text = site.text.replace("flooded Rubble", "possibly flooded Rubble");
        catalog::rule_permissions(&cards);
    }

    #[test]
    #[should_panic(expected = "review Harvest Festival named summons")]
    fn named_summons_cannot_silently_become_a_group() {
        let mut cards = catalogue();
        let spell = cards.iter_mut().find(|c| c.name == "Harvest Festival").unwrap();
        spell.text = spell.text.replace("Eltham and Serava", "two");
        catalog::rule_permissions(&cards);
    }

    #[test]
    #[should_panic(expected = "review Townsfolk choices for Troubled Town")]
    fn additional_townsfolk_require_review_of_seeded_choice_order() {
        let mut cards = catalogue();
        let mut extra = catalogue().into_iter().find(|c| c.name == "Serava Townsfolk").unwrap();
        extra.name = "New Townsfolk".into();
        cards.push(extra);
        catalog::rule_permissions(&cards);
    }

    #[test]
    fn attack_triggers_follow_text_and_minion_kind() {
        let mut cards = catalogue();
        let id = |name| cards.iter().position(|c| c.name == name).unwrap();
        let (kay, captain, magic) = (id("Sir Kay"), id("Captain Baldassare"), id("Fireball"));
        cards[magic].text = cards[kay].text.clone();
        cards[kay].name = "Another attacker".into();
        cards.swap(kay, captain);
        let rules = catalog::rule_permissions(&cards);
        assert!(rules.contains(&format!("{captain} => weaker().then_some(AttackTrigger::UntapAgainstWeaker)")));
        assert!(rules.contains(&format!("{kay} => Some(AttackTrigger::Plunder(3))")));
        assert_eq!(rules.matches("AttackTrigger::").count(), 2);
    }

    #[test]
    fn damage_policies_follow_scope_and_independent_riders() {
        let mut cards = catalogue();
        let id = |name| cards.iter().position(|c| c.name == name).unwrap();
        let (knight, goat, armor, magic) = (id("Sir Gawain"), id("Goat for Azazel"), id("Plate of the Whale"), id("Fireball"));
        let (guard, draw) = cards[knight].text.split_once(". ").unwrap();
        let (guard, draw) = (format!("{guard}."), draw.to_owned());
        cards[knight].text = guard;
        cards[goat].text.push_str(&format!(" {draw}"));
        cards[knight].name = "Other guard".into();
        cards[magic].text = cards[goat].text.clone();
        cards.swap(knight, goat);
        let rules = catalog::damage_redirect(&cards, &catalog::bind_cards(&cards));
        assert!(rules.contains(&format!(" {goat} => Some(Rule::required(Ally, Adjacent))")));
        assert!(rules.contains(&format!(" {knight} => Some(Rule::required(Ally, Anywhere).draw_on_death())")));
        assert_eq!(rules.matches("=> Some(Rule::").count(), 4);
        cards[armor].name = "Other armor".into();
        cards[armor].text = "If it has more than 5 power, prevent the first instance of damage it would take each turn.".into();
        cards[magic].text = cards[armor].text.clone();
        cards.swap(armor, goat);
        let rules = catalog::damage_prevention(&cards, &catalog::bind_cards(&cards));
        assert!(rules.contains(&format!(" {goat} => Some(5)")));
        assert!(!rules.contains(&format!(" {magic} => Some(5)")));
    }

    #[test]
    fn directional_patterns_and_extra_casters_vary_independently() {
        let mut cards = catalogue();
        let id = |name| cards.iter().position(|c| c.name == name).unwrap();
        let (a, b) = (id("Frost Breath"), id("Burning Hands"));
        let (site, near) = (id("Stream"), id("Fireball"));
        let rules = catalog::rule_permissions(&cards);
        assert!(rules.contains(&format!(" {a} => Some(const {{ &Area::grid(&[(0, 1, 2), (-1, 1, 1), (1, 1, 1), (0, 2, 1)]).disable().casters(BEAST_MINION_TYPE | SPIRIT_MINION_TYPE)")));
        cards[site].text = cards[a].text.clone();
        cards[near].text = cards[b].text.replace("two", "three");
        cards[a].name = "Changed".into();
        cards[a].text = cards[a].text.replace("a Beast or Spirit", "an allied Mortal");
        cards[b].text = cards[b].text.split_once(". ").unwrap().1.into();
        cards.swap(a, b);
        let rules = catalog::rule_permissions(&cards);
        assert_eq!(rules.matches("=> Some(const { &Area::").count(), 7);
        assert!(rules.contains(&format!(" {b} => Some(const {{ &Area::grid(&[(0, 1, 2), (-1, 1, 1), (1, 1, 1), (0, 2, 1)]).disable().casters(MORTAL_MINION_TYPE)")));
        assert!(rules.contains(&format!(" {a} => Some(const {{ &Area::grid(&[(0, 1, 2), (0, 2, 1)]).twice() }})")));
    }

    #[test]
    fn walk_policies_follow_the_instruction_and_kind() {
        let mut cards = catalogue();
        let id = |name| cards.iter().position(|c| c.name == name).unwrap();
        let (a, b) = (id("Whirling Blades"), id("Tactical Move"));
        let (wrong, near) = (id("Stream"), id("Fireball"));
        let check = |cards: &[Card], one, each| {
            let rules = catalog::rule_permissions(cards);
            use crate::declarations::sequences::ops::{
                Actors::{Each, One}, Audience::Enemies,
                Op::{ChooseWalker, StartPath, OfferStep}, Strikes::{AlongPath, NoStrikes},
            };
            for (id, actors, strikes) in [(one, One, AlongPath(Enemies)), (each, Each, NoStrikes)] {
                let prefix = [ChooseWalker(actors), StartPath(strikes), OfferStep(2)];
                let index = crate::dsl::SEQUENCES.iter().position(|r| r.lower().ops.starts_with(&prefix)).unwrap();
                assert!(rules.contains(&format!(" {id} => Some(ProgramId({index})),")));
                assert_eq!(rules.matches(&format!("=> Some(ProgramId({index})),")).count(),1);
            }
        };
        check(&cards, a, b);
        cards[wrong].text = cards[a].text.clone();
        cards[near].text = cards[b].text.replace("two", "three");
        cards[a].name = "Single".into();
        cards[b].name = "Group".into();
        cards.swap(a, b);
        check(&cards, b, a);
    }

    #[test]
    fn sequences_follow_instructions_and_card_type() {
        let mut cards = catalogue();
        let card = |name: &str| cards.iter().position(|c| c.name == name).unwrap();
        let source = card("Scatter");
        let copy = card("Fireball");
        let site = card("Stream");
        for id in [copy, site] {
            cards[id].text = cards[source].text.clone();
        }
        cards[source].name = "Renamed".into();
        let rules = catalog::rule_permissions(&cards);
        let index = crate::dsl::SEQUENCES.iter().position(|r| r.text == cards[source].text).unwrap();
        let bound = |id: usize| rules.contains(&format!(" {id} => Some(ProgramId({index})),"));
        assert!(bound(source) && bound(copy) && !bound(site));
    }

    #[test]
    fn timed_aura_effects_accept_only_one_valid_duration() {
        let mut cards = catalogue();
        let mut checked = 0;
        for &(_, pattern, _) in declarations::AURA_BEHAVIORS {
            if !pattern.contains("Lasts ") { continue; }
            let c = cards.iter_mut().find(|c| catalog::aura_matches(c, pattern)).unwrap();
            let amount = format!("Lasts {} of your turns.", catalog::aura_duration(c).unwrap());
            let with_duration = |turns: &str| pattern.replace(&amount, &format!("Lasts {turns} of your turns."));
            for invalid in ["0", "02", "256", "-1", "2 of your turns. Lasts 4"] {
                c.text = with_duration(invalid);
                assert!(!catalog::aura_matches(c, pattern));
                assert_eq!(catalog::aura_duration(c), None);
            }
            c.text = with_duration("5");
            assert_eq!(catalog::aura_duration(c), Some(5));
            assert!(catalog::aura_matches(c, pattern));
            checked += 1;
        }
        assert_eq!(checked, 4);
        catalog::rule_permissions(&cards);
    }

    #[test]
    fn aura_behaviors_follow_instructions_and_card_type() {
        let mut cards = catalogue();
        let card = |name: &str| cards.iter().position(|c| c.name == name).unwrap();
        let source = card("Entangle Terrain");
        let magic = card("Fireball");
        let copy = cards.len();
        cards.push(catalogue().into_iter().find(|c| c.name == "Entangle Terrain").unwrap());
        for id in [copy, magic] {
            cards[id].text = cards[source].text.clone();
        }
        cards[source].name = "Renamed".into();
        let rules = catalog::rule_permissions(&cards);
        let bound = |id: usize| rules.contains(&format!(" {id} => Some(Behavior::EntangleTerrain),"));
        assert!(bound(source) && bound(copy) && !bound(magic));
    }

    #[test]
    #[should_panic(expected = "conflicting rules on Falling Star at rows 0 and 1")]
    fn ambiguous_aura_behavior_declaration_is_rejected() {
        let cards = catalogue();
        let falling_star = cards.iter().find(|c| c.name == "Falling Star").unwrap();
        let entries = [
            ("Aura", crate::dsl::book::FallingStar::TEXT, "FallingStar"),
            ("Aura", crate::dsl::book::FallingStar::TEXT, "Invasion"),
        ];
        catalog::PrintedRule::exact(falling_star, &entries);
    }

    #[test]
    #[should_panic(expected = "review aura behavior OnExpiry")]
    fn changed_aura_instructions_require_review() {
        let mut cards = catalogue();
        let falling_star = cards.iter_mut().find(|c| c.name == "Falling Star").unwrap();
        falling_star.text = "Changed instructions.".into();
        catalog::rule_permissions(&cards);
    }

    #[test]
    #[should_panic(expected = "review single-site placement AnySite")]
    fn changed_single_site_placement_instructions_require_review() {
        let mut cards = catalogue();
        let salt = cards.iter_mut().find(|c| c.name == "Salt the Earth").unwrap();
        salt.text = "Changed instructions.".into();
        catalog::rule_permissions(&cards);
    }

    #[test]
    fn placement_and_border_rules_follow_printed_instructions() {
        let mut cards = catalogue();
        let slots = catalog::bind_cards(&cards);
        for (id, c) in cards.iter_mut().enumerate() {
            if slots[id].printed.placement.is_some() || slots[id].printed.wall.is_some() {
                c.name = format!("Renamed printing {id}");
            }
        }
        let permissions = catalog::rule_permissions(&cards);
        let mut seen = (0, 0);
        for (id, c) in cards.iter_mut().enumerate() {
            if let Some(rule) = slots[id].printed.placement.map(|r| r.op) {
                assert!(permissions.contains(&format!("{id} => SitePlacement::{rule}, // {}", c.name)));
                seen.0 += 1;
            } else if let Some(rule) = slots[id].printed.wall.map(|r| r.op) {
                assert!(permissions.contains(&format!("{id} => WallRule::{rule}, // {}", c.name)));
                seen.1 += 1;
            } else {
                continue;
            }
            let kind = std::mem::replace(&mut c.kind, "Magic".into());
            let invalid = catalog::instructions(c);
            assert!(invalid.printed.wall.is_none() && invalid.printed.placement.is_none());
            c.kind = kind;
            c.text.push_str(" Draw a spell.");
            let invalid = catalog::instructions(c);
            assert!(invalid.printed.wall.is_none() && invalid.printed.placement.is_none());
        }
        assert_eq!(seen, (6, 4));
    }

    #[test]
    fn site_aura_triggers_and_placement_follow_instructions_and_card_type() {
        let mut cards = catalogue();
        let card = |name: &str| cards.iter().position(|c| c.name == name).unwrap();
        let wildfire = card("Wildfire");
        let magic = card("Fireball");
        let copy = cards.len();
        cards.push(catalogue().into_iter().find(|c| c.name == "Wildfire").unwrap());
        cards[copy].name = "Wildfire Copy".into();
        cards[magic].text = cards[wildfire].text.clone();
        cards[wildfire].name = "Renamed Wildfire".into();
        let rules = catalog::rule_permissions(&cards);
        let end_bound = |id: usize| {
            rules.contains(&format!(
                " {id} => Some(AuraEndTrigger {{ timing: AuraEndTiming::EveryTurn, effect: AuraEndEffect::DamageThenMove(UnitsHere(3), UnvisitedAdjacentOrDispel) }}),"
            ))
        };
        let place_bound = |id: usize| {
            rules.contains(&format!(" {id} => Some(SingleSitePlacement::NearbySite),"))
        };
        assert!(end_bound(wildfire) && end_bound(copy) && !end_bound(magic));
        assert!(place_bound(wildfire) && place_bound(copy) && !place_bound(magic));
    }

    #[test]
    fn rarity_and_unrestricted_single_site_placements_follow_instructions_and_card_type() {
        let mut cards = catalogue();
        let card = |cards: &[Card], name: &str| {
            cards.iter().position(|c| c.name == name).unwrap()
        };
        let castle = card(&cards, "Castle's Ablaze!");
        let hamlet = card(&cards, "Hamlet's Ablaze!");
        let rite = card(&cards, "Rite of Eruption");
        let magic = card(&cards, "Fireball");
        cards[magic].text = cards[castle].text.clone();
        cards[castle].name = "Renamed Castle".into();
        cards[hamlet].name = "Renamed Hamlet".into();
        cards[rite].name = "Renamed Rite".into();
        let mut other_magic = catalogue().into_iter().find(|c| c.name == "Rite of Eruption").unwrap();
        other_magic.kind = "Magic".into();
        cards.push(other_magic);
        let rules = catalog::rule_permissions(&cards);
        assert!(rules.contains(&format!(
            " {castle} => Some(SingleSitePlacement::EliteOrUniqueSite),"
        )));
        assert!(rules.contains(&format!(
            " {hamlet} => Some(SingleSitePlacement::OrdinaryOrExceptionalSite),"
        )));
        assert!(rules.contains(&format!(
            " {rite} => Some(SingleSitePlacement::AnySite),"
        )));
        assert!(rules.contains(&format!(
            "fn erupts_at_turn_start(self) -> bool {{ matches!(self.0, {rite}) }}"
        )));
        assert!(!rules.contains(&format!(" {magic} => Some(SingleSitePlacement::")));
    }

    #[test]
    fn start_destroy_auras_follow_instructions_and_card_type() {
        let mut cards = catalogue();
        let card = |cards: &[Card], name: &str| {
            cards.iter().position(|c| c.name == name).unwrap()
        };
        let year = card(&cards, "Year of the Blaze");
        let drowning = card(&cards, "The Great Drowning of Men");
        let magic = card(&cards, "Fireball");
        cards[magic].text = cards[year].text.clone();
        cards[year].name = "Renamed Blaze".into();
        cards[drowning].name = "Renamed Drowning".into();
        let rules = catalog::rule_permissions(&cards);
        assert!(rules.contains(&format!(
            " {year} => Some(StartDestroyAura::AllAndArtifacts),"
        )));
        assert!(rules.contains(&format!(
            " {drowning} => Some(StartDestroyAura::DestroyFloodSubmerge),"
        )));
        assert!(!rules.contains(&format!(" {magic} => Some(StartDestroyAura::")));
    }

    #[test]
    fn aura_field_rules_follow_instructions_and_card_type() {
        let mut cards = catalogue();
        let card = |cards: &[Card], name: &str| {
            cards.iter().position(|c| c.name == name).unwrap()
        };
        let crusade = card(&cards, "Crusade");
        let jihad = card(&cards, "Jihad");
        let eclipse = card(&cards, "Eclipse");
        let sphere = card(&cards, "Summoning Sphere");
        let midsummer = card(&cards, "A Midsummer Night's Dream");
        let magic = card(&cards, "Fireball");
        cards[magic].text = cards[crusade].text.clone();
        cards[crusade].name = "Renamed Crusade".into();
        cards[jihad].name = "Renamed Jihad".into();
        cards[eclipse].name = "Renamed Eclipse".into();
        cards[sphere].name = "Renamed Sphere".into();
        cards[midsummer].name = "Renamed Midsummer".into();
        let rules = catalog::rule_permissions(&cards);
        assert!(rules.contains(&format!(
            " {crusade} => Some(AuraFieldRule::AlliedEarthBuff),"
        )));
        assert!(rules.contains(&format!(
            " {jihad} => Some(AuraFieldRule::AlliedFireBuff),"
        )));
        assert!(rules.contains(&format!(
            " {eclipse} => Some(AuraFieldRule::AlliedEvilBuff),"
        )));
        assert!(rules.contains(&format!(
            " {sphere} => Some(AuraFieldRule::SummonAnyMinion),"
        )));
        assert!(rules.contains(&format!(
            " {midsummer} => Some(AuraFieldRule::MidsummerFaerieMortal),"
        )));
        assert!(!rules.contains(&format!(" {magic} => Some(AuraFieldRule::")));
    }

    #[test]
    fn aura_summon_and_power_clauses_move_independently() {
        let mut cards = catalogue();
        let earth = cards.iter().position(|c| c.name == "Crusade").unwrap();
        let fire = cards.iter().position(|c| c.name == "Jihad").unwrap();
        let (a, b) = cards[earth].text.split_once("\n\n").unwrap();
        let (c, d) = cards[fire].text.split_once("\n\n").unwrap();
        let texts = (format!("{d}\n\n{a}"), format!("{c}\n\n{b}"));
        cards[earth].text = texts.0;
        cards[fire].text = texts.1;
        cards.swap(earth, fire);
        let rules = catalog::rule_permissions(&cards);
        let body = |method: &str| rules.split_once(method).unwrap().1.split_once("_ => None").unwrap().0;
        let summon = body("fn aura_summon_rule");
        let power = body("fn aura_field_rule");
        for (id, grant, buff) in [(earth, "Fire", "Earth"), (fire, "Earth", "Fire")] {
            assert!(summon.contains(&format!(" {id} => Some(AuraFieldRule::Allied{grant}Buff)")));
            assert!(power.contains(&format!(" {id} => Some(AuraFieldRule::Allied{buff}Buff)")));
        }
    }

    #[test]
    fn site_static_and_genesis_rules_follow_instructions_and_card_type() {
        let mut cards = catalogue();
        let card = |cards: &[Card], name: &str| {
            cards.iter().position(|c| c.name == name).unwrap()
        };
        let river = card(&cards, "River of Blood");
        let scoria = card(&cards, "Scoria");
        let holy = card(&cards, "Holy Ground");
        let magic = card(&cards, "Fireball");
        cards[magic].text = cards[river].text.clone();
        cards[river].name = "Renamed River".into();
        cards[scoria].name = "Renamed Scoria".into();
        cards[holy].name = "Renamed Holy".into();
        let rules = catalog::rule_permissions(&cards);
        assert!(rules.contains(&format!(
            " {river} => Some(SiteStaticRule::HalveHealing),"
        )));
        assert!(rules.contains(&format!(
            " {scoria} => Some(SiteStaticRule::EqualizeEarthFire),"
        )));
        assert!(rules.contains(&format!(
            " {holy} => Some(SiteGenesisRule::HealNearbyAvatars3),"
        )));
        assert!(!rules.contains(&format!(" {magic} => Some(SiteStaticRule::")));
    }

    #[test]
    fn water_aura_and_site_board_rules_follow_instructions_and_card_type() {
        let mut cards = catalogue();
        let card = |cards: &[Card], name: &str| {
            cards.iter().position(|c| c.name == name).unwrap()
        };
        let fate = card(&cards, "Atlantean Fate");
        let flood = card(&cards, "Flood");
        let drought = card(&cards, "Drought");
        let smokestacks = card(&cards, "Smokestacks of Gnaak");
        let vindictive = card(&cards, "Vindictive Nation");
        let magic = card(&cards, "Fireball");
        cards[magic].text = cards[flood].text.clone();
        cards[fate].name = "Renamed Fate".into();
        cards[flood].name = "Renamed Flood".into();
        cards[drought].name = "Renamed Drought".into();
        cards[smokestacks].name = "Renamed Smokestacks".into();
        cards[vindictive].name = "Renamed Vindictive".into();
        let rules = catalog::rule_permissions(&cards);
        assert!(rules.contains(&format!(
            " {fate} => Some(WaterAuraRule::AtlanteanFate),"
        )));
        assert!(rules.contains(&format!(
            " {flood} => Some(WaterAuraRule::Flood),"
        )));
        assert!(rules.contains(&format!(
            " {drought} => Some(WaterAuraRule::Drought),"
        )));
        assert!(rules.contains(&format!(
            " {smokestacks} => Some(SiteBoardRule::SilenceNearbyOtherSites),"
        )));
        assert!(rules.contains(&format!(
            " {vindictive} => Some(SiteBoardRule::PunishNearbyAllyChange),"
        )));
        assert!(!rules.contains(&format!(" {magic} => Some(WaterAuraRule::")));
    }

    #[test]
    fn site_activation_rules_follow_instructions_and_card_type() {
        let mut cards = catalogue();
        let card = |cards: &[Card], name: &str| {
            cards.iter().position(|c| c.name == name).unwrap()
        };
        let fair = card(&cards, "Annual Fair");
        let vesuvius = card(&cards, "Vesuvius");
        let moloch = card(&cards, "Temple of Moloch");
        let manor = card(&cards, "The Manor at Daperyll Hill");
        let hut = card(&cards, "Baba Yaga's Hut");
        let magic = card(&cards, "Fireball");
        cards[magic].text = cards[fair].text.clone();
        cards[fair].name = "Renamed Fair".into();
        cards[vesuvius].name = "Renamed Vesuvius".into();
        cards[moloch].name = "Renamed Moloch".into();
        cards[manor].name = "Renamed Manor".into();
        cards[hut].name = "Renamed Hut".into();
        let rules = catalog::rule_permissions(&cards);
        assert!(rules.contains(&format!(
            " {fair} => Some(SiteActivation {{ requires_control: true, once_per_turn: false, mana_cost: 1, fire_threshold: 0, air_threshold: 0, effect: SiteActivationEffect::AddTemporaryAffinity }}),"
        )));
        assert!(rules.contains(&format!(
            " {vesuvius} => Some(SiteActivation {{ requires_control: true, once_per_turn: false, mana_cost: 0, fire_threshold: 3, air_threshold: 0, effect: SiteActivationEffect::DestroyAndDamageNearby {{ damage: 3 }} }}),"
        )));
        assert!(rules.contains(&format!(
            " {moloch} => Some(SiteActivation {{ requires_control: false, once_per_turn: true, mana_cost: 0, fire_threshold: 0, air_threshold: 0, effect: SiteActivationEffect::SacrificeMinionHereForMana {{ mana: 2 }} }}),"
        )));
        assert!(rules.contains(&format!(
            " {manor} => Some(SiteActivation {{ requires_control: true, once_per_turn: true, mana_cost: 0, fire_threshold: 0, air_threshold: 4, effect: SiteActivationEffect::DamageEnemyHereAndHeal {{ damage: 3, life: 3 }} }}),"
        )));
        assert!(rules.contains(&format!(
            " {hut} => Some(SiteActivation {{ requires_control: true, once_per_turn: true, mana_cost: 0, fire_threshold: 0, air_threshold: 0, effect: SiteActivationEffect::SwapWithUnoccupiedBackRowSite }}),"
        )));
        assert!(!rules.contains(&format!(" {magic} => Some(SiteActivation {{")));
    }

    #[test]
    fn site_modifier_rules_follow_instructions_and_card_type() {
        let mut cards = catalogue();
        let card = |cards: &[Card], name: &str| {
            cards.iter().position(|c| c.name == name).unwrap()
        };
        let glass = card(&cards, "City of Glass");
        let mortal_soil = card(&cards, "Mortal Soil");
        let dark_tower = card(&cards, "Dark Tower");
        let magic = card(&cards, "Fireball");
        cards[magic].text = cards[glass].text.clone();
        cards[glass].name = "Renamed Glass".into();
        cards[mortal_soil].name = "Renamed Mortal Soil".into();
        cards[dark_tower].name = "Renamed Dark Tower".into();
        let rules = catalog::rule_permissions(&cards);
        assert!(rules.contains(&format!(
            " {glass} => Some(SiteModifier::ThresholdBonusMana {{ element: Element::Air, bonus: 1, drawback: SiteDrawback::DestroyWhenDamaged }}),"
        )));
        assert!(rules.contains(&format!(
            " {mortal_soil} => Some(TerrainRule::BanishDeadMinionToPreventSiteDamage),"
        )));
        assert!(rules.contains(&format!(
            " {dark_tower} => Some(SiteModifierGenesis::GainManaIfUniqueControlled {{ amount: 1 }}),"
        )));
        assert!(!rules.contains(&format!(" {magic} => Some(SiteModifier::")));
    }

    #[test]
    fn site_trigger_rules_follow_instructions_and_card_type() {
        let mut cards = catalogue();
        let card = |cards: &[Card], name: &str| {
            cards.iter().position(|c| c.name == name).unwrap()
        };
        let dock = card(&cards, "Innsmouth Dock");
        let bonfire = card(&cards, "Bonfire");
        let magic = card(&cards, "Fireball");
        cards[magic].text = cards[dock].text.clone();
        cards[dock].name = "Renamed Dock".into();
        cards[bonfire].name = "Renamed Bonfire".into();
        let rules = catalog::rule_permissions(&cards);
        assert!(rules.contains(&format!(
            " {dock} => Some(SiteTrigger::ActivateLureAdjacentMinion),"
        )));
        assert!(rules.contains(&format!(
            " {bonfire} => Some(SiteTriggerGenesis::MayDestroyNearbyEquipment),"
        )));
        assert!(!rules.contains(&format!(" {magic} => Some(SiteTrigger::")));
    }

    #[test]
    fn artifact_rules_follow_instructions_and_card_type() {
        let mut cards = catalogue();
        let card = |cards: &[Card], name: &str| {
            cards.iter().position(|c| c.name == name).unwrap()
        };
        let talus = card(&cards, "Iron Man Talus");
        let sword = card(&cards, "Flaming Sword");
        let wardens = card(&cards, "Tombstone Wardens");
        let magic = card(&cards, "Fireball");
        cards[magic].text = cards[talus].text.clone();
        cards[talus].name = "Renamed Talus".into();
        cards[sword].name = "Renamed Sword".into();
        cards[wardens].name = "Renamed Wardens".into();
        let rules = catalog::rule_permissions(&cards);
        assert!(rules.contains(&format!(
            " {talus} => Some(ArtifactAbility::ImmuneToDisableAndForcedMove),"
        )));
        assert!(rules.contains(&format!(
            " {sword} => Some(ArtifactAbility::SplashPowerWeapon),"
        )));
        assert!(rules.contains(&format!(
            " {wardens} => Some(ArtifactAbility::AnimateOnOpponentTurn),"
        )));
        assert!(!rules.contains(&format!(" {magic} => Some(ArtifactAbility::")));
    }

    #[test]
    fn prompted_genesis_follows_instructions_and_card_type() {
        let mut cards = catalogue();
        let card = |cards: &[Card], name: &str| {
            cards.iter().position(|c| c.name == name).unwrap()
        };
        let mob = card(&cards, "Angry Mob");
        let fey = card(&cards, "Fey Changeling");
        let hail = card(&cards, "Hailstriker");
        let magic = card(&cards, "Fireball");
        cards[magic].text = cards[mob].text.clone();
        cards[mob].name = "Renamed Mob".into();
        cards[fey].name = "Renamed Fey".into();
        cards[hail].name = "Renamed Hail".into();
        let rules = catalog::rule_permissions(&cards);
        assert!(rules.contains(&format!(
            " {mob} => Some(PromptedGenesis::Select {{ reach: Adjacent, select: Target(Rare), optional: false, outcome: Kill }}),"
        )));
        assert!(rules.contains(&format!(
            " {fey} => Some(PromptedGenesis::Select {{ reach: Here, select: Choose(Minion), optional: true, outcome: ReturnToHand }}),"
        )));
        assert!(rules.contains(&format!(
            " {hail} => Some(PromptedGenesis::AdjacentArea {{ damage: 1, disable: true }}),"
        )));
        assert!(!rules.contains(&format!(" {magic} => Some(PromptedGenesis::")));
    }

    #[test]
    fn minion_deathrite_rules_follow_instructions_and_card_type() {
        let mut cards = catalogue();
        let card = |cards: &[Card], name: &str| {
            cards.iter().position(|c| c.name == name).unwrap()
        };
        let knight = card(&cards, "The Green Knight");
        let loner = card(&cards, "Estranged Loner");
        let squeakers = card(&cards, "Squeakers");
        let magic = card(&cards, "Fireball");
        cards[magic].text = cards[knight].text.clone();
        // The original definition is also a named target of a separate Charge rule.
        let mut renamed = catalogue().swap_remove(squeakers);
        renamed.name = "Renamed Squeakers".into();
        let copy = cards.len();
        cards.push(renamed);
        let rules = catalog::rule_permissions(&cards);
        assert!(rules.contains(&format!(
            " {knight} => Some(MinionDeathrite::DeathriteStrikeNearbyEnemy),"
        )));
        assert!(rules.contains(&format!(
            " {loner} => Some(MinionDeathrite::MaySummonFromCollection(named::HorribleHybrids)),"
        )));
        assert!(rules.contains(&format!(
            " {squeakers} => Some(MinionDeathrite::RevealAndSummon {{ count: 5, target: named::PigsoftheSounder }}),"
        )));
        assert!(rules.contains(&format!(
            " {copy} => Some(MinionDeathrite::RevealAndSummon {{ count: 5, target: named::PigsoftheSounder }}),"
        )));
        assert!(rules.contains(&format!("const Squeakers: CardId = CardId({squeakers});")));
        assert!(!rules.contains(&format!(" {magic} => Some(MinionDeathrite::")));
    }

    #[test]
    fn keyword_conditions_stack_independently_of_adjacent_power() {
        let mut cards = catalogue();
        let id = |name| cards.iter().position(|c| c.name == name).unwrap();
        let (bear, hunter) = (id("Nanurluk"), id("The White Death"));
        let (magic, near, ally) = (id("Fireball"), id("Brown Bears"), id("Profane Revenant"));
        let rules = catalog::rule_permissions(&cards);
        assert!(rules.contains(&format!(" {bear} => &[(BearOrSiteInCemetery, Keywords::CHARGE)],")));
        assert!(rules.contains(&format!(" {hunter} => &[(Stealthed, Keywords::LETHAL)],")));
        cards[magic].text = cards[bear].text.clone();
        cards[near].text = cards[hunter].text.replace("Stealthed.", "Warded.");
        cards[bear].text = format!("{}\n{}\n{}", cards[bear].text, cards[hunter].text, cards[ally].text);
        cards[bear].name = "Changed source".into();
        cards[hunter].name = "Changed hunter".into();
        cards.swap(bear, hunter);
        let rules = catalog::rule_permissions(&cards);
        let body = rules.split_once("fn conditional_keywords").unwrap().1.split_once("_ =>").unwrap().0;
        assert_eq!(body.matches("=> &[").count(), 2);
        assert!(body.contains(&format!(" {hunter} => &[(BearOrSiteInCemetery, Keywords::CHARGE), (Stealthed, Keywords::LETHAL)],")));
        assert!(rules.contains(&format!(" {hunter} => Some(AdjacentAlly::Evil)")));
    }

    #[test]
    fn movement_sources_combine_only_complete_clauses_of_the_right_kind() {
        let mut cards = catalogue();
        let id = |name| cards.iter().position(|c| c.name == name).unwrap();
        let (salt, root, eel, stop) = (id("Old Salt Anchorman"), id("Driftwood Marrows"), id("Unland Eel"), id("Adtonitum"));
        let (magic, near) = (id("Fireball"), id("Brown Bears"));
        let rules = catalog::rule_permissions(&cards);
        for (i, rule) in [(salt, "ProtectNearby(EnemyMove)"), (root, "ProtectNearby(Submerge)"),
                          (eel, "DragOnSubmerge"), (stop, "DamageOtherOnStop(3)")] {
            assert!(rules.contains(&format!(" {i} => &[{rule}],")));
            cards[i].name = format!("Source {i}");
        }
        cards[magic].text = cards[eel].text.clone();
        cards[near].text = cards[salt].text.replace("Nearby", "Adjacent");
        cards[salt].text = format!("{}\n\n{}\n\n{}", cards[salt].text, cards[eel].text, cards[stop].text);
        cards.swap(salt, root);
        let rules = catalog::rule_permissions(&cards);
        let body = rules.split_once("fn movement_rules").unwrap().1.split_once("_ =>").unwrap().0;
        assert_eq!(body.matches("=> &[").count(), 4);
        assert!(body.contains(&format!(" {root} => &[ProtectNearby(EnemyMove), DragOnSubmerge, DamageOtherOnStop(3)],")));
        assert!(body.contains(&format!(" {salt} => &[ProtectNearby(Submerge)],")));
    }

    #[test]
    fn copy_sources_follow_the_complete_instruction_and_minion_kind() {
        let mut cards = catalogue();
        let id = |name| cards.iter().position(|c| c.name == name).unwrap();
        let (a, b, c) = (id("Mimic"), id("Selfsame Simulacrum"), id("Evil Twin"));
        let (magic, near) = (id("Fireball"), id("Brown Bears"));
        let check = |cards: &[Card], artifact, nearby, enemy| {
            let rules = catalog::rule_permissions(cards);
            assert_eq!(rules.matches("=> Some(CopySource::").count(), 3);
            for (id, kind) in [(artifact, "CarriableArtifact"), (nearby, "NearbyMinion"), (enemy, "EnemyMinion")] {
                assert!(rules.contains(&format!(" {id} => Some(CopySource::{kind}),")));
            }
        };
        check(&cards, a, b, c);
        cards[magic].text = cards[a].text.clone();
        cards[near].text = cards[b].text.replace("nearby", "adjacent");
        for i in [a, b, c] {
            cards[i].name = format!("Alternative {i}");
            cards[i].text.push_str("\n\nGenesis → Draw a spell.");
        }
        cards.swap(a, b);
        cards.swap(a, c);
        check(&cards, b, c, a);
    }

    #[test]
    fn adjacent_power_requirements_are_independent_of_names_order_and_draws() {
        let mut cards = catalogue();
        let id = |name: &str| cards.iter().position(|c| c.name == name).unwrap();
        let (evil, ward, magic, near) = (id("Profane Revenant"), id("Revered Revenant"), id("Fireball"), id("Brown Bears"));
        let bindings = |cards: &[Card]| {
            catalog::rule_permissions(cards).lines()
                .filter(|line| line.contains("=> Some(AdjacentAlly::"))
                .map(|line| line.trim().split_once(", //").unwrap().0.to_owned())
                .collect::<Vec<_>>()
        };
        let expected = |a, b| vec![
            format!("{a} => Some(AdjacentAlly::Evil)"),
            format!("{b} => Some(AdjacentAlly::Ward)"),
        ];
        assert_eq!(bindings(&cards), expected(evil, ward));
        cards[evil].text.push_str("\n\nGenesis → Draw a spell.");
        let ids = cards.iter().enumerate().map(|(i, c)| (c.name.as_str(), i)).collect();
        let (program, _) = effects::generate(&cards, &ids);
        let combined = program.lines().find(|l| l.ends_with("// Profane Revenant")).unwrap();
        assert!(combined.contains("genesis: &[EffectOp::DrawSpellbook { count: 1, who: Who::Controller }]"));
        cards[magic].text = cards[evil].text.clone();
        cards[near].text = cards[ward].text.replace("adjacent", "nearby");
        cards[evil].name = "Synthetic one".into();
        cards[ward].name = "Synthetic two".into();
        cards.swap(evil, ward);
        assert_eq!(bindings(&cards), expected(ward, evil));
    }

    #[test]
    #[should_panic(expected = "review adjacent power requirement Ward")]
    fn missing_adjacent_requirement_fails_closed() {
        let mut cards = catalogue();
        cards.iter_mut().find(|c| c.name == "Revered Revenant").unwrap().text.clear();
        catalog::rule_permissions(&cards);
    }

    #[test]
    #[should_panic(expected = "ambiguous adjacent power requirement")]
    fn conflicting_adjacent_requirements_fail_closed() {
        let mut cards = catalogue();
        let card = cards.iter_mut().find(|c| c.name == "Profane Revenant").unwrap();
        card.text.push_str("\nHas 0 power unless adjacent to an allied Ward.");
        catalog::rule_permissions(&cards);
    }

    #[test]
    fn minion_passive_rules_follow_instructions_and_card_type() {
        let mut cards = catalogue();
        let card = |cards: &[Card], name: &str| {
            cards.iter().position(|c| c.name == name).unwrap()
        };
        let black = card(&cards, "Black Knight");
        let morien = card(&cards, "Sir Morien");
        let dilmun = card(&cards, "The Doom of Dilmun");
        let magic = card(&cards, "Fireball");
        cards[magic].text = cards[black].text.clone();
        cards[black].name = "Renamed Black".into();
        cards[morien].name = "Renamed Morien".into();
        cards[dilmun].name = "Renamed Dilmun".into();
        let rules = catalog::rule_permissions(&cards);
        assert!(rules.contains(&format!(
            " {black} => Some(MinionPassive::LifeCompareCastDiscount {{ discount: 2, more_life: true }}),"
        )));
        assert!(rules.contains(&format!(
            " {morien} => Some(MinionPassive::GenesisSummonAndBlockProjectiles),"
        )));
        assert!(rules.contains(&format!(
            " {dilmun} => Some(MinionPassive::ImmuneToBanishDestroyModify),"
        )));
        assert!(!rules.contains(&format!(" {magic} => Some(MinionPassive::")));
    }

    #[test]
    fn minion_condition_rules_follow_instructions_and_card_type() {
        let mut cards = catalogue();
        let card = |cards: &[Card], name: &str| {
            cards.iter().position(|c| c.name == name).unwrap()
        };
        let hollow = card(&cards, "Hollow One");
        let haunt = card(&cards, "Castle Haunt");
        let wight = card(&cards, "Barrow Wight");
        let magic = card(&cards, "Fireball");
        cards[magic].text = cards[hollow].text.clone();
        cards[hollow].name = "Renamed Hollow".into();
        cards[haunt].name = "Renamed Haunt".into();
        cards[wight].name = "Renamed Wight".into();
        let rules = catalog::rule_permissions(&cards);
        assert!(rules.contains(&format!(
            " {hollow} => Some(MinionCondition::DisabledUntilNearbyMortalOrBeastDies),"
        )));
        assert!(rules.contains(&format!(
            " {haunt} => Some(MinionCondition::CastEliteOrUniqueDiesIfLeaves),"
        )));
        assert!(rules.contains(&format!(
            " {wight} => Some(MinionCondition::SacrificeSkeletonToSummonFromCemetery {{ mana_cost: 2, use_skeleton_region: false }}),"
        )));
        assert!(!rules.contains(&format!(" {magic} => Some(MinionCondition::")));
    }

    #[test]
    fn all_declarations_follow_catalog_reordering() {
        let mut cards = catalogue();
        cards.reverse();
        let names: Vec<_> = cards.iter().map(|c| c.name.clone()).collect();
        let ids = names
            .iter()
            .enumerate()
            .map(|(i, name)| (name.as_str(), i))
            .collect::<HashMap<_, _>>();
        let permissions = catalog::rule_permissions(&cards);
        for &(kind, text, behavior) in declarations::AURA_BEHAVIORS {
            for (id, c) in cards.iter().enumerate().filter(|(_, c)| c.kind == kind && catalog::aura_matches(c, text)) {
                assert!(permissions.contains(&format!(" {id} => Some(Behavior::{behavior}), // {}", c.name)));
            }
        }
        for &(kind, text, timing, effect) in declarations::SITE_AURA_END_TRIGGERS {
            for (id, c) in cards.iter().enumerate().filter(|(_, c)| c.kind == kind && c.text == text) {
                assert!(permissions.contains(&format!(
                    " {id} => Some(AuraEndTrigger {{ timing: AuraEndTiming::{timing}, effect: AuraEndEffect::{effect} }}), // {}",
                    c.name
                )));
            }
        }
        for &(kind, text, placement) in declarations::SINGLE_SITE_PLACEMENTS {
            for (id, c) in cards.iter().enumerate().filter(|(_, c)| c.kind == kind && c.text == text) {
                assert!(permissions.contains(&format!(" {id} => Some(SingleSitePlacement::{placement}), // {}", c.name)));
            }
        }
        for (name, tribe) in [("Island Leviathan", "Monster"), ("Horns of Behemoth", "Demon")] {
            let prefix = format!("{} => Some(SiteTransform", ids[name]);
            assert!(permissions.lines().any(|row| row.trim_start().starts_with(&prefix)
                && row.contains(&format!("tribe: crate::tribes::{tribe},"))));
        }
        for &(name, _, rule) in declarations::ARTIFACT_ACTIVATIONS {
            assert!(permissions.contains(&format!("{} => Some({}), // {name}", ids[name], rule.emit())));
        }
        for (name, element) in [("Mix Aer", "AIR"), ("Mix Aqua", "WATER"), ("Mix Ignis", "FIRE"), ("Mix Terra", "EARTH")] {
            assert!(permissions.contains(&format!("{} => Some(Ability::Relic(Relic::Discount {{ elements: Elements::{element}, amount: 3 }})), // {name}", ids[name])));
        }
        assert!(permissions.contains("Elements::AIR | Elements::EARTH | Elements::FIRE | Elements::WATER, amount: 4 })), // Four Waters of Paradise"));
        let target = |name: &str| {
            let symbol = name.replace(' ', "");
            assert!(permissions.contains(&format!("pub const {symbol}: CardId = CardId({});", ids[name])));
            format!("named::{symbol}")
        };
        for &(printed, choices) in declarations::COLLECTION_GENESIS {
            let site=cards.iter().find(|c|c.kind=="Site" && c.text==printed).unwrap().name.as_str();
            let targets = choices.iter().map(|name| target(name)).collect::<Vec<_>>().join(", ");
            assert!(permissions.contains(&format!("{} => (const {{ &[{targets}] }},", ids[site])));
        }
        for &(_, name) in declarations::NAMED_TARGETS { target(name); }
        assert!(!permissions.contains("pub(crate) const CITY_OF_SOULS: Self"));
        assert!(permissions.contains("WardAndTransformSite { form: named::ConsecratedGround }"));
        assert!(permissions.contains("StrikeAndTransformSite { form: named::DesecratedGround }"));
        let polar = ids["Polar Bears"];
        assert!(permissions.contains(&format!("{polar} => Some(AlphaPrinting {{ cost: 2, power_delta: -1 }})")));
        let pool = permissions.lines().find(|line| line.contains("const ALPHA_BEASTS")).unwrap();
        assert!(pool.contains(&format!("CardId({polar})")));
        assert!(!pool.contains(&format!("CardId({})", ids["Bruin"])));

        for (id, slot) in catalog::bind_cards(&cards).iter().enumerate() {
            if let Some(rule) = slot.printed.placement.map(|r| r.op) {
                assert!(permissions.contains(&format!("{id} => SitePlacement::{rule},")));
            }
            if let Some(rule) = slot.printed.wall.map(|r| r.op) {
                assert!(permissions.contains(&format!("{id} => WallRule::{rule},")));
            }
        }
        for (name, op) in [("Bearserker","TransformMortalOrBearFromHand"),("Arctic Fox","BanishFromCemeteryForStealthAndDisableImmunity")] {
            assert!(permissions.contains(&format!("{} => Some(SpecialAction::{op}",ids[name])));
        }
        let (result, owners) = effects::generate(&cards, &ids);
        for owner in owners {
            assert_eq!(owner.id, ids[owner.card()]);
        }
        let mut counts = (0, 0);
        for (id, card) in cards.iter().enumerate() {
            let cast = routes::cast(card);
            let genesis = routes::genesis(card);
            if let Some(rule) = cast {
                counts.0 += 1;
                assert!(result.contains(&format!("{id} => TargetSpec::{:?}, // {}\n", rule.target(), card.name)));
            }
            counts.1 += usize::from(genesis.is_some());
            for path in cast.map(routes::CastRoute::handler).into_iter().chain(genesis) {
                assert!(result.contains(&format!("{id} => crate::{path}::<TRACE, R>, // {}\n", card.name)));
            }
        }
        assert_eq!(counts, (20, 22));
        let shared: Vec<_> = cards.iter().filter(|c| routes::shared_genesis(c)).collect();
        assert_eq!(shared.len(), 2);
        for card in shared {
            assert!(!catalog::has_standalone_genesis(card));
            assert_eq!(routes::genesis(card), Some("hooks::minions::deathrite::genesis"));
        }
        let mut prompted = 0;
        for (id, card) in cards.iter().enumerate() {
            if let Some((_, rule)) = catalog::prompted_genesis::bind(card) {
                assert!(routes::genesis(card).is_none());
                let selected = format!("{id} => Some(PromptedGenesis::{rule:?}), // {}", card.name);
                assert!(permissions.contains(&selected), "missing {selected}");
                prompted += 1;
            }
        }
        assert_eq!(prompted, 13);
        assert!(result.contains(&format!("TransformChosen(const {{ CardId({}) }})", ids["Frog (Blue)"])));

        let start = ids["Mother Nature"];
        let end = ids["Lilith"];
        let top = |id, deck: &str| format!("{id} => Some(reveal_top({deck}).");
        assert!(permissions.contains(&top(start, "Controller")));
        assert!(permissions.contains(&top(end, "Opponent")));

        // Change only catalogue text. The compiled selectors retain their scope.
        let changes = [
            ("Pied Piper of Hameln", "1 or less", "3 or less", "minions().power_at_most(3).control()"),
            ("House Arn Bannerman", "+1 power", "+2 power", "nearby().other().allies().gain_power(2)"),
            ("Wicked Witch", "-2 power", "-3 power", "nearby().other().minions().gain_power(-3)"),
            ("Death Knight", "+1 power", "+2 power", "nearby().other().allies().of_type(UNDEAD_MINION_TYPE).gain_power(2)"),
            ("Fallen Angel", "+1 power", "+3 power", "nearby().allies().of_type(DEMON_MINION_TYPE).gain_power(3)"),
            ("Mayor of Milborne", "+1 power", "-1 power", "nearby().other().of_type(MORTAL_MINION_TYPE).gain_power(-1)"),
            ("King of the Realm", "+1 power", "+2 power", "minions().of_type(MORTAL_MINION_TYPE).control(), minions().other().of_type(MORTAL_MINION_TYPE).gain_power(2)"),
            ("Returned King", "+1 power", "+4 power", "minions().of_type(UNDEAD_MINION_TYPE).control(), minions().other().of_type(UNDEAD_MINION_TYPE).gain_power(4)"),
        ];
        for (name, old, new, _) in changes {
            let id = ids[name];
            cards[id].text = cards[id].text.replace(old, new);
        }
        // An independently compiled reveal may coexist with a continuous grant.
        let banner = ids["House Arn Bannerman"];
        let reveal = cards[end].text.clone();
        cards[banner].text.push_str(&format!("\n\n{reveal}\nGenesis → Draw a site.\nDeathrite → Draw a spell."));
        let (program, _) = effects::generate(&cards, &ids);
        let combined = program.lines().find(|line| line.ends_with("// House Arn Bannerman")).unwrap();
        assert!(combined.contains("genesis: &[EffectOp::DrawAtlas { count: 1, who: Who::Controller }]"));
        assert!(combined.contains("deathrite: &[EffectOp::DrawSpellbook { count: 1, who: Who::Controller }]"));
        assert!(catalog::rule_permissions(&cards).contains(&top(banner, "Opponent")));
        let generated = catalog::cards(&cards, &ids);
        for (name, _, _, grant) in changes {
            let id = ids[name];
            assert!(generated.contains(&format!("{id} => const {{ &[{grant}] }}, // {name}")));
        }

        // Moving a clause to another minion must move the rule with it.
        let temp = cards[start].text.clone();
        cards[start].text = cards[end].text.clone();
        cards[end].text = temp;
        let moved = catalog::rule_permissions(&cards);
        assert!(moved.contains(&top(start, "Opponent")));
        assert!(moved.contains(&top(end, "Controller")));
        assert!(!moved.contains(&top(start, "Controller")));
        assert!(!moved.contains(&top(end, "Opponent")));
    }

    #[test]
    fn deck_look_rules_follow_instructions_and_card_type() {
        let mut cards = catalogue();
        let card = |cards: &[Card], name: &str| {
            cards.iter().position(|c| c.name == name).unwrap()
        };
        let obs = card(&cards, "Observatory");
        let cross = card(&cards, "Crossroads");
        let kelp = card(&cards, "Kelp Cavern");
        let magic = card(&cards, "Fireball");
        cards[magic].text = cards[obs].text.clone();
        cards[obs].name = "Renamed Observatory".into();
        cards[cross].name = "Renamed Crossroads".into();
        cards[kelp].name = "Renamed Kelp Cavern".into();
        let rules = catalog::rule_permissions(&cards);
        assert!(rules.contains(&format!(" {obs} => Some(OrderRule::OrderTopSpells),")));
        assert!(rules.contains(&format!(" {cross} => Some(OrderRule::KeepTopSite),")));
        assert!(rules.contains(&format!(" {kelp} => Some(OrderRule::RaiseBottomSpell),")));
        assert!(!rules.contains(&format!(" {magic} => Some(OrderRule::")));
        // Reversing catalogue order must keep each rule bound to its card's new index.
        cards.reverse();
        let rev = catalog::rule_permissions(&cards);
        assert!(rev.contains(&format!(
            " {} => Some(OrderRule::OrderTopSpells),",
            card(&cards, "Renamed Observatory")
        )));
    }

    #[test]
    #[should_panic(expected = "conflicting rules on Observatory at rows 0 and 1")]
    fn duplicate_deck_look_binding_is_rejected() {
        let cards = catalogue();
        let obs = cards.iter().find(|c| c.name == "Observatory").unwrap();
        let entries = [
            ("Site", crate::dsl::book::Observatory::TEXT, "OrderTopSpells"),
            ("Site", crate::dsl::book::Observatory::TEXT, "KeepTopSite"),
        ];
        catalog::PrintedRule::exact(obs, &entries);
    }

    #[test]
    fn water_flood_rules_follow_instructions_and_card_type() {
        let mut cards = catalogue();
        let card = |cards: &[Card], name: &str| {
            cards.iter().position(|c| c.name == name).unwrap()
        };
        let aow = card(&cards, "Avatar of Water");
        let wave = card(&cards, "Waveshaper");
        let magic = card(&cards, "Fireball");
        cards[magic].text = cards[aow].text.clone();
        cards[aow].name = "Renamed Water Avatar".into();
        cards[wave].name = "Renamed Waveshaper".into();
        let rules = catalog::rule_permissions(&cards);
        assert!(rules.contains(&format!(
            " {aow} => Some(WaterFloodRule {{ diagonal_reach: false, teleport: true, tap_non_submerged: false }}),"
        )));
        assert!(rules.contains(&format!(
            " {wave} => Some(WaterFloodRule {{ diagonal_reach: true, teleport: false, tap_non_submerged: true }}),"
        )));
        assert!(!rules.contains(&format!(" {magic} => Some(WaterFloodRule")));
        cards.reverse();
        let rev = catalog::rule_permissions(&cards);
        assert!(rev.contains(&format!(
            " {} => Some(WaterFloodRule {{ diagonal_reach: false, teleport: true, tap_non_submerged: false }}),",
            card(&cards, "Renamed Water Avatar")
        )));
    }

    #[test]
    #[should_panic(expected = "conflicting rules on Avatar of Water at rows 0 and 1")]
    fn duplicate_water_flood_binding_is_rejected() {
        let cards = catalogue();
        let aow = cards.iter().find(|c| c.name == "Avatar of Water").unwrap();
        let entries = [
            ("Avatar", crate::dsl::book::AvatarOfWater::TEXT, "WaterFloodRule { diagonal_reach: false, teleport: true, tap_non_submerged: false }"),
            ("Avatar", crate::dsl::book::AvatarOfWater::TEXT, "WaterFloodRule { diagonal_reach: true, teleport: false, tap_non_submerged: true }"),
        ];
        catalog::PrintedRule::exact(aow, &entries);
    }

    #[test]
    fn artifact_life_rules_follow_instructions_and_card_type() {
        let mut cards = catalogue();
        let card = |cards: &[Card], name: &str| {
            cards.iter().position(|c| c.name == name).unwrap()
        };
        let obelisk = card(&cards, "Black Obelisk");
        let nadir = card(&cards, "Nadir Seed");
        let blade = card(&cards, "Blade of Thorns");
        let box_card = card(&cards, "Alabaster Box");
        let skull = card(&cards, "Bleeding Skull");
        let angel = card(&cards, "Angel's Egg");
        let devil = card(&cards, "Devil's Egg");
        let magic = card(&cards, "Fireball");
        cards[magic].text = cards[skull].text.clone();
        cards[obelisk].name = "Renamed Obelisk".into();
        cards[nadir].name = "Renamed Nadir".into();
        cards[blade].name = "Renamed Blade".into();
        cards[box_card].name = "Renamed Box".into();
        cards[skull].name = "Renamed Skull".into();
        cards[angel].name = "Renamed Angel Egg".into();
        cards[devil].name = "Renamed Devil Egg".into();
        let rules = catalog::rule_permissions(&cards);
        assert!(rules.contains(&format!(" {obelisk} => Some(SiteUpkeep::LoseLifeGainMana {{ loss: 2, mana: 2 }}),")));
        assert!(rules.contains(&format!(" {nadir} => Some(Liability::SiteControllerUnspent {{ loss_per_mana: 1 }}),")));
        assert!(rules.contains(&format!(" {blade} => Some(Liability::ControllerLoss {{ life: 2 }}),")));
        assert!(rules.contains(&format!(
            " {box_card} => Some(DeathLifeRule {{ heal_controller: true, amount: 1 }}),"
        )));
        assert!(rules.contains(&format!(
            " {skull} => Some(DeathLifeRule {{ heal_controller: false, amount: 1 }}),"
        )));
        assert!(rules.contains(&format!(" {angel} => Some(Egg {{ life_delta: 1 }}),")));
        assert!(rules.contains(&format!(" {devil} => Some(Egg {{ life_delta: -1 }}),")));
        assert!(!rules.contains(&format!(" {magic} => Some(DeathLifeRule")));
        cards.reverse();
        let rev = catalog::rule_permissions(&cards);
        assert!(rev.contains(&format!(
            " {} => Some(Egg {{ life_delta: 1 }}),",
            card(&cards, "Renamed Angel Egg")
        )));
    }

    #[test]
    fn unit_transport_rules_follow_instructions_and_card_type() {
        let mut cards = catalogue();
        let card = |cards: &[Card], name: &str| {
            cards.iter().position(|c| c.name == name).unwrap()
        };
        let bullfrog = card(&cards, "Brobdingnag Bullfrog");
        let eagle = card(&cards, "Haast Eagle");
        let hyper = card(&cards, "Hyperparasite");
        let steed = card(&cards, "Phantom Steed");
        let airship = card(&cards, "Zephyranne Airship");
        let stage = card(&cards, "Stagecoach");
        let bogey = card(&cards, "Bodach Bogeyman");
        let magic = card(&cards, "Fireball");
        cards[magic].text = cards[stage].text.clone();
        cards[eagle].name = "Renamed Eagle".into();
        cards[steed].name = "Renamed Steed".into();
        cards[airship].name = "Renamed Airship".into();
        cards[stage].name = "Renamed Stagecoach".into();
        cards[bogey].name = "Renamed Bogeyman".into();
        let rules = catalog::rule_permissions(&cards);
        assert!(rules.contains(&format!(" {bullfrog} => Some(UnitTransport::Belly),")));
        assert!(rules.contains(&format!(" {eagle} => Some(UnitTransport::OneWeakerAlliedMinion),")));
        assert!(rules.contains(&format!(" {hyper} => Some(UnitTransport::OneAnyMinion),")));
        assert!(rules.contains(&format!(" {steed} => Some(UnitTransport::OneAlliedMinion),")));
        assert!(rules.contains(&format!(" {airship} => Some(UnitTransport::AlliedMinions),")));
        assert!(rules.contains(&format!(" {stage} => Some(UnitTransport::AnyMinions),")));
        assert!(rules.contains(&format!(" {bogey} => Some(UnitTransport::AdjacentEnemies {{ weaker_only: true, disable: true }}),")));
        assert!(!rules.contains(&format!(" {magic} => Some(UnitTransport::")));
        cards.reverse();
        let rev = catalog::rule_permissions(&cards);
        assert!(rev.contains(&format!(
            " {} => Some(UnitTransport::AnyMinions),",
            card(&cards, "Renamed Stagecoach")
        )));
    }

    #[test]
    fn movement_trap_rules_follow_instructions_and_card_type() {
        let mut cards = catalogue();
        let card = |cards: &[Card], name: &str| {
            cards.iter().position(|c| c.name == name).unwrap()
        };
        let spring = card(&cards, "Springstem Meadow");
        let land = card(&cards, "Landslide");
        let av = card(&cards, "Avalanche");
        let magic = card(&cards, "Fireball");
        cards[magic].text = cards[land].text.clone();
        cards[spring].name = "Renamed Springstem".into();
        cards[land].name = "Renamed Landslide".into();
        cards[av].name = "Renamed Avalanche".into();
        let rules = catalog::rule_permissions(&cards);
        assert!(rules.contains(&format!(" {spring} => Some(MovementTrap::FlingAtopUnit {{ mana: 1, diagonal: true }}),")));
        assert!(rules.contains(&format!(" {land} => Some(MovementTrap::ExchangeSites {{ mana: 2, diagonal: false }}),")));
        assert!(rules.contains(&format!(" {av} => Some(MovementTrap::SweepSurface {{ mana: 2, forward: true }}),")));
        assert!(!rules.contains(&format!(" {magic} => Some(MovementTrap::")));
        cards.reverse();
        let rev = catalog::rule_permissions(&cards);
        assert!(rev.contains(&format!(
            " {} => Some(MovementTrap::ExchangeSites {{ mana: 2, diagonal: false }}),",
            card(&cards, "Renamed Landslide")
        )));
    }

    #[test]
    fn trap_reactivation_site_follows_instructions_and_card_type() {
        let mut cards = catalogue();
        let card = |cards: &[Card], name: &str| {
            cards.iter().position(|c| c.name == name).unwrap()
        };
        let rest = card(&cards, "Trapper's Rest");
        let magic = card(&cards, "Fireball");
        cards[magic].text = cards[rest].text.clone();
        cards[rest].name = "Renamed Trapper's Rest".into();
        let rules = catalog::rule_permissions(&cards);
        assert!(rules.contains(&format!(" {rest} => Some(SiteEvent::ReactivateAdjacentTrap")));
        assert!(!rules.contains(&format!(" {magic} => true,")));
        cards.reverse();
        let rev = catalog::rule_permissions(&cards);
        assert!(rev.contains(&format!(
            " {} => Some(SiteEvent::ReactivateAdjacentTrap",
            card(&cards, "Renamed Trapper's Rest")
        )));
    }

    #[test]
    fn site_play_rules_follow_instructions_and_card_type() {
        let mut cards = catalogue();
        let card = |cards: &[Card], name: &str| {
            cards.iter().position(|c| c.name == name).unwrap()
        };
        let overflow = card(&cards, "Overflow");
        let valley = card(&cards, "Valley of Delight");
        let well = card(&cards, "Poisoned Well");
        let site = card(&cards, "Aqueduct");
        let magic = card(&cards, "Fireball");
        cards[site].text = cards[overflow].text.clone();
        cards[magic].text = cards[valley].text.clone();
        cards[overflow].name = "Renamed Overflow".into();
        cards[valley].name = "Renamed Valley".into();
        cards[well].name = "Renamed Well".into();
        let rules = catalog::rule_permissions(&cards);
        assert!(rules.contains(&format!(" {overflow} => Some(AtlasSpell::DrawThenMayPlay {{ draw: 1, water: true }}), // Renamed Overflow")));
        assert!(rules.contains(&format!(" {valley} => Some(SiteArrival::ChoosePermanentAffinity {{ elements: 15 }}), // Renamed Valley")));
        assert!(rules.contains(&format!(" {well} => Some(SiteArrival::EnemyLifePerNearbySite {{ loss: 1 }}), // Renamed Well")));
        assert!(!rules.contains(&format!(" {site} => Some(AtlasSpell::")));
        assert!(!rules.contains(&format!(" {magic} => Some(SiteArrival::")));
        cards.reverse();
        let rev = catalog::rule_permissions(&cards);
        assert!(rev.contains(&format!(
            " {} => Some(SiteArrival::ChoosePermanentAffinity {{ elements: 15 }}), // Renamed Valley",
            card(&cards, "Renamed Valley")
        )));
    }

    #[test]
    fn vaults_and_doomsday_follow_instructions_and_card_type() {
        let mut cards = catalogue();
        let card = |cards: &[Card], name: &str| {
            cards.iter().position(|c| c.name == name).unwrap()
        };
        let vaults = card(&cards, "Vaults of Zul");
        let device = card(&cards, "Doomsday Device");
        let magic = card(&cards, "Fireball");
        cards[magic].text = cards[vaults].text.clone();
        cards[vaults].name = "Renamed Vaults".into();
        cards[device].name = "Renamed Device".into();
        let rules = catalog::rule_permissions(&cards);
        assert!(rules.contains(&format!(" {vaults} => Some(SiteEvent::FirstAvatarStopDrawAndSkip")));
        assert!(rules.contains(&format!(" {device} => Some(RelicEvent::EndTurnCountdown")));
        assert!(!rules.contains(&format!(" {magic} => true,")));
        cards.reverse();
        let rev = catalog::rule_permissions(&cards);
        assert!(rev.contains(&format!(
            " {} => Some(RelicEvent::EndTurnCountdown",
            card(&cards, "Renamed Device")
        )));
    }

    #[test]
    fn avatar_availability_predicates_follow_instructions_and_card_type() {
        let mut cards = catalogue();
        let card = |cards: &[Card], name: &str| {
            cards.iter().position(|c| c.name == name).unwrap()
        };
        let animist = card(&cards, "Animist");
        let archimago = card(&cards, "Archimago");
        let druid = card(&cards, "Druid");
        let witch = card(&cards, "Witch");
        let meph = card(&cards, "Mephistopheles");
        let magic = card(&cards, "Fireball");
        cards[magic].text = cards[animist].text.clone();
        cards[animist].name = "Renamed Animist".into();
        cards[archimago].name = "Renamed Archimago".into();
        cards[druid].name = "Renamed Druid".into();
        cards[witch].name = "Renamed Witch".into();
        let rules = catalog::rule_permissions(&cards);
        assert!(rules.contains(&format!(" {animist} => Some(AvatarCastMode::HandMagicAsSpirit")));
        assert!(rules.contains(&format!(" {archimago} => Some(AvatarCastMode::BanishCemeteryMagicCopyOne")));
        assert!(rules.contains(&format!(" {druid} => Some(CompanionRule::SummonThenFlip")));
        assert!(rules.contains(&format!(" {witch} => Some(RelicEvent::TapCurseAvatar")));
        assert!(rules.contains(&format!(" {meph} => true, // Mephistopheles")));
        assert!(!rules.contains(&format!(" {magic} => true,")));
        cards.reverse();
        let rev = catalog::rule_permissions(&cards);
        assert!(rev.contains(&format!(
            " {} => Some(RelicEvent::TapCurseAvatar",
            card(&cards, "Renamed Witch")
        )));
    }

    #[test]
    fn rift_maelstrom_rack_cloud_city_and_boulder_follow_instructions_and_card_type() {
        let mut cards = catalogue();
        let card = |cards: &[Card], name: &str| {
            cards.iter().position(|c| c.name == name).unwrap()
        };
        let lava = card(&cards, "Lavamancer");
        let mael = card(&cards, "Maelström");
        let rack = card(&cards, "The Rack");
        let cloud = card(&cards, "Cloud City");
        let boulder = card(&cards, "Rolling Boulder");
        let magic = card(&cards, "Fireball");
        cards[magic].text = cards[rack].text.clone();
        cards[lava].name = "Renamed Lavamancer".into();
        cards[mael].name = "Renamed Maelstrom".into();
        cards[rack].name = "Renamed Rack".into();
        cards[cloud].name = "Renamed Cloud City".into();
        cards[boulder].name = "Renamed Boulder".into();
        let rules = catalog::rule_permissions(&cards);
        assert!(rules.contains(&format!(" {lava} => Some(RiftAction::SplitAndDamageNearRubble {{ earth: 2, fire: 2, mana: 3, damage: 1 }}), // Renamed Lavamancer")));
        assert!(rules.contains(&format!(" {mael} => Some(SiteEvent::PullWaterBodyOneStep")));
        assert!(rules.contains(&format!(" {rack} => Some(RelicEvent::StretchStruckAvatar")));
        assert!(rules.contains(&format!(" {cloud} => Some(SiteFlight::ToVacancy {{ air: 3, diagonal: true, once_per_turn: true }}), // Renamed Cloud City")));
        assert!(rules.contains(&format!(" {boulder} => Some(RelicEvent::TapHereToRoll")));
        assert!(!rules.contains(&format!(" {magic} => true,")));
        cards.reverse();
        let rev = catalog::rule_permissions(&cards);
        assert!(rev.contains(&format!(
            " {} => Some(RelicEvent::TapHereToRoll",
            card(&cards, "Renamed Boulder")
        )));
    }

    #[test]
    fn omphalos_cradle_and_deathspeaker_follow_instructions_and_card_type() {
        let mut cards = catalogue();
        let card = |cards: &[Card], name: &str| {
            cards.iter().position(|c| c.name == name).unwrap()
        };
        let algor = card(&cards, "Algor Omphalos");
        let char_o = card(&cards, "Char Omphalos");
        let dank = card(&cards, "Dank Omphalos");
        let torrid = card(&cards, "Torrid Omphalos");
        let cradle = card(&cards, "Cradle of Etherrum");
        let ds = card(&cards, "Deathspeaker");
        let magic = card(&cards, "Fireball");
        cards[magic].text = cards[algor].text.clone();
        cards[algor].name = "Renamed Algor".into();
        cards[char_o].name = "Renamed Char".into();
        cards[dank].name = "Renamed Dank".into();
        cards[torrid].name = "Renamed Torrid".into();
        cards[cradle].name = "Renamed Cradle".into();
        cards[ds].name = "Renamed Deathspeaker".into();
        let rules = catalog::rule_permissions(&cards);
        assert!(rules.contains(&format!(" {algor} => Elements::EARTH | Elements::WATER,")));
        assert!(rules.contains(&format!(" {char_o} => Elements::AIR | Elements::FIRE,")));
        assert!(rules.contains(&format!(" {dank} => Elements::AIR | Elements::WATER,")));
        assert!(rules.contains(&format!(" {torrid} => Elements::EARTH | Elements::FIRE,")));
        assert!(rules.contains(&format!(" {cradle} => true, // Renamed Cradle")));
        assert!(rules.contains(&format!(" {ds} => true, // Renamed Deathspeaker")));
        assert!(!rules.contains(&format!(" {magic} => Elements::")));
        cards.reverse();
        let rev = catalog::rule_permissions(&cards);
        assert!(rev.contains(&format!(
            " {} => Elements::EARTH | Elements::FIRE,",
            card(&cards, "Renamed Torrid")
        )));
    }

    #[test]
    fn random_rules_follow_instructions_and_card_type() {
        let mut cards = catalogue();
        let card = |cards: &[Card], name: &str| {
            cards.iter().position(|c| c.name == name).unwrap()
        };
        let kythera = card(&cards, "Kythera Mechanism");
        let cat = card(&cards, "Black Cat");
        let charm = card(&cards, "Lucky Charm");
        let haunt = card(&cards, "Headless Haunt");
        let head = card(&cards, "Hauntless Head");
        let salmon = card(&cards, "Salmon of Knowledge");
        let pookas = card(&cards, "Pookas");
        let jester = card(&cards, "Court Jester");
        let magic = card(&cards, "Fireball");
        cards[magic].text = cards[charm].text.clone();
        cards[kythera].name = "Renamed Kythera".into();
        cards[cat].name = "Renamed Cat".into();
        cards[charm].name = "Renamed Charm".into();
        cards[haunt].name = "Renamed Haunt".into();
        cards[head].name = "Renamed Head".into();
        cards[salmon].name = "Renamed Salmon".into();
        cards[pookas].name = "Renamed Pookas".into();
        cards[jester].name = "Renamed Jester".into();
        let rules = catalog::rule_permissions(&cards);
        assert!(rules.contains(&format!(" {kythera} => true, // Renamed Kythera")));
        assert!(rules.contains(&format!(" {cat} => true, // Renamed Cat")));
        assert!(rules.contains(&format!(" {charm} => Some(RandomEvent::BearerExtraRolls")));
        assert!(rules.contains(&format!(" {haunt} => Some(RandomEvent::StartTeleport")));
        assert!(rules.contains(&format!(" {head} => Some(RandomEvent::StartTeleport")));
        assert!(rules.contains(&format!(" {salmon} => Some(RandomEvent::TapOtherHereD20")));
        assert!(rules.contains(&format!(" {pookas} => Some(RandomEvent::DeathDiscard")));
        assert!(rules.contains(&format!(" {jester} => Some(RandomEvent::EndDiscardNearbyAvatars")));
        assert!(!rules.contains(&format!(" {magic} => true,")));
        assert!(!rules.contains(&format!(" {magic} => Some(RandomEvent::")));
        cards.reverse();
        let rev = catalog::rule_permissions(&cards);
        assert!(rev.contains(&format!(
            " {} => Some(RandomEvent::EndDiscardNearbyAvatars",
            card(&cards, "Renamed Jester")
        )));
    }

    #[test]
    fn projectile_ranged_and_kite_rules_follow_instructions_and_card_type() {
        let mut cards = catalogue();
        let card = |cards: &[Card], name: &str| {
            cards.iter().position(|c| c.name == name).unwrap()
        };
        let bow = card(&cards, "Fail-not Bow");
        let cross = card(&cards, "Truesight Crossbow");
        let arb = card(&cards, "Peacemaker Arbalest");
        let hills = card(&cards, "Vantage Hills");
        let kite = card(&cards, "Kite Archer");
        let magic = card(&cards, "Fireball");
        cards[magic].text = cards[bow].text.clone();
        cards[bow].name = "Renamed Bow".into();
        cards[cross].name = "Renamed Crossbow".into();
        cards[hills].name = "Renamed Hills".into();
        cards[kite].name = "Renamed Kite".into();
        let rules = catalog::rule_permissions(&cards);
        assert!(rules.contains(&format!(" {bow} => 3, // Renamed Bow")));
        assert!(rules.contains(&format!(" {cross} => 1, // Renamed Crossbow")));
        assert!(rules.contains(&format!(" {arb} => 1, // Peacemaker Arbalest")));
        assert!(rules.contains(&format!(" {hills} => true, // Renamed Hills")));
        assert!(rules.contains(&format!(" {kite} => true, // Renamed Kite")));
        assert!(!rules.contains(&format!(" {magic} => 3,")));
        cards.reverse();
        let rev = catalog::rule_permissions(&cards);
        assert!(rev.contains(&format!(
            " {} => 3, // Renamed Bow",
            card(&cards, "Renamed Bow")
        )));
    }

    #[test]
    fn minion_cast_rules_follow_instructions_and_card_type() {
        let mut cards = catalogue();
        let card = |cards: &[Card], name: &str| {
            cards.iter().position(|c| c.name == name).unwrap()
        };
        let dig = card(&cards, "Dwarven Digging Team");
        let harb = card(&cards, "Harbinger");
        let dorm = card(&cards, "Dormant Monstrosity");
        let krak = card(&cards, "Hearkening Kraken");
        let mum = card(&cards, "Awakened Mummies");
        let cat = card(&cards, "Lugbog Cat");
        let wolf = card(&cards, "Lone Wolf");
        let fors = card(&cards, "Forsaken");
        let ninth = card(&cards, "The Ninth Legion");
        let rats = card(&cards, "Sewer Rats");
        let magic = card(&cards, "Fireball");
        cards[magic].text = cards[rats].text.clone();
        cards[dig].name = "Renamed Digging".into();
        cards[harb].name = "Renamed Harbinger".into();
        cards[dorm].name = "Renamed Dormant".into();
        cards[krak].name = "Renamed Kraken".into();
        cards[mum].name = "Renamed Mummies".into();
        cards[cat].name = "Renamed Cat".into();
        cards[wolf].name = "Renamed Wolf".into();
        cards[fors].name = "Renamed Forsaken".into();
        cards[ninth].name = "Renamed Ninth".into();
        cards[rats].name = "Renamed Rats".into();
        let rules = catalog::rule_permissions(&cards);
        assert!(rules.contains(&format!(" {dig} => Some(DiggingGrant::AlliedOnSites {{ diagonal: true }}), // Renamed Digging")));
        assert!(rules.contains(&format!(" {harb} => Some(MarkedCastPolicy {{ setup_squares: 3, discount: 1 }}), // Renamed Harbinger")));
        assert!(rules.contains(&format!(" {dorm} => true, // Renamed Dormant")));
        assert!(rules.contains(&format!(" {krak} => Some((crate::casting::minion::Population::EnemiesInWaterBody, 1)), // Renamed Kraken")));
        assert!(rules.contains(&format!(" {mum} => Some(SummonModifier::UndergroundAmbush {{ safe: true, enemy_only: true }}), // Renamed Mummies")));
        assert!(rules.contains(&format!(" {cat} => true, // Renamed Cat")));
        assert!(rules.contains(&format!(" {wolf} => true, // Renamed Wolf")));
        assert!(rules.contains(&format!(" {fors} => true, // Renamed Forsaken")));
        assert!(rules.contains(&format!(" {ninth} => true, // Renamed Ninth")));
        assert!(rules.contains(&format!(" {rats} => true, // Renamed Rats")));
        assert!(!rules.contains(&format!(" {magic} => true,")));
        cards.reverse();
        let rev = catalog::rule_permissions(&cards);
        assert!(rev.contains(&format!(
            " {} => true, // Renamed Rats",
            card(&cards, "Renamed Rats")
        )));
    }

}
