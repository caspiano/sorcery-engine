//! Extra checks for evidence exported to an application checkout.
use super::*;
use std::path::Path;

pub(super) fn verify(app: &Path) {
    let read = |file: &str| fs::read_to_string(app.join("reports/ecs").join(file)).unwrap();
    let ledger = &read("clauses.tsv");
    let index = &read("clause-index.json");
    let pilot = &read("authoring-pilot.tsv");
    let semantics = &read("semantics.jsonl");
    catalog::coverage::verify_direct_operations(pilot);
    review_tracks_renames_and_repeated_handlers(ledger, index);
    pilot_projection_survives_catalogue_reordering(ledger, index, pilot, semantics);
    resolution_programs_bind_by_instruction_and_share_review_data(pilot);
    all_resumable_programs_follow_renamed_instructions_and_project_each_clause(pilot);
    program_and_printed_keyword_projections_verify_actual_emitted_data(ledger, index);
}

fn review_tracks_renames_and_repeated_handlers(ledger: &str, index: &str) {
    let mut cards = catalogue();
    cards
        .iter_mut()
        .find(|c| c.name == "Black Cat")
        .unwrap()
        .name = "Nine".into();
    let ledger = ledger.replace("\tBlack Cat\t", "\tNine\t");
    let mut ids = HashMap::new();
    for (id, c) in cards.iter().enumerate() {
        ids.insert(c.name.as_str(), id);
    }
    let (_, _, evidence) = effects::emit_with_evidence(&cards, &ids, &catalog::bind_cards(&cards));
    let report = catalog::pilot_review(
        &cards,
        &catalog::bind_cards(&cards),
        &ledger,
        index,
        &evidence,
    );
    for (name, keys) in [
        ("Nine", &["Replacement/0", "Replacement/1"][..]),
        (
            "Interrogator",
            &["Triggered/0", "Triggered/1", "Triggered/2"],
        ),
        ("Mismanaged Mortuary", &["Static/0", "Static/1"]),
        ("Flame of the First Ones", &["Triggered/0", "Triggered/1"]),
        ("Realm-Eater", &["Activated/0", "Activated/1"]),
        ("Meteor Shower", &["Cast/0", "Cast/2"]),
    ] {
        for key in keys {
            assert_eq!(
                report
                    .lines()
                    .filter(
                        |l| l.split('\t').next() == Some(name) && l.split('\t').nth(4) == Some(key)
                    )
                    .count(),
                1,
                "expected one row for {name}#{key}",
            );
        }
    }
    assert_eq!(report.lines().count(), ledger.lines().count() + 37);
}

fn pilot_projection_survives_catalogue_reordering(
    ledger: &str,
    index: &str,
    pilot: &str,
    semantics: &str,
) {
    let mut cards = catalogue();
    declarations::apply_printing_corrections(&mut cards);
    let expected = pilot;
    for _ in 0..2 {
        let ids: HashMap<_, _> = cards
            .iter()
            .enumerate()
            .map(|(id, c)| (c.name.as_str(), id))
            .collect();
        let bindings = catalog::bind_cards(&cards);
        let (_, _, evidence) = effects::emit_with_evidence(&cards, &ids, &bindings);
        let (review, analysis, _) =
            catalog::review_and_analysis(&cards, &bindings, ledger, index, &evidence);
        assert_eq!(review, expected);
        let expected_analysis = semantics;
        assert_eq!(analysis.lines().count(), expected_analysis.lines().count());
        for (actual, expected) in analysis.lines().zip(expected_analysis.lines()) {
            assert_eq!(actual, expected);
        }
        let rules = catalog::emit_permissions(&cards, &bindings);
        for (method, expected) in [
            ("death_preventions", "Black Cat"),
            ("controls_opponent_random", "Black Cat"),
            ("controls_all_random", "Kythera Mechanism"),
        ] {
            let body = rules
                .split_once(&format!("fn {method}("))
                .unwrap()
                .1
                .split_once("_ =>")
                .unwrap()
                .0;
            let names: Vec<_> = body
                .lines()
                .filter_map(|l| l.split_once("// ").map(|(_, n)| n))
                .collect();
            assert_eq!(names, [expected]);
        }
        cards.reverse();
    }
}

fn resolution_programs_bind_by_instruction_and_share_review_data(pilot: &str) {
    let mut cards = catalogue();
    for (i, &(line, program)) in declarations::resolutions::DEFINITIONS.iter().enumerate() {
        let card = cards
            .iter_mut()
            .find(|c| c.kind == "Minion" && c.text.lines().any(|l| l == line))
            .unwrap();
        let meaning = format!("{program:?}");
        assert!(
            pilot
                .lines()
                .any(|row| row.split('\t').next() == Some(card.name.as_str())
                    && row.split('\t').nth(6) == Some(meaning.as_str()))
        );
        card.name = format!("Synthetic resolution {i}");
    }
    cards.reverse();
    let rules = catalog::rule_permissions(&cards);
    for (id, card) in cards
        .iter()
        .enumerate()
        .filter(|(_, c)| c.name.starts_with("Synthetic resolution "))
    {
        assert!(
            rules
                .lines()
                .any(|l| l.contains(&format!("{id} => Some(&")) && l.ends_with(&card.name))
        );
    }
}

fn all_resumable_programs_follow_renamed_instructions_and_project_each_clause(pilot: &str) {
    let mut cards = catalogue();
    let mut bindings = Vec::new();
    for (index, rule) in crate::dsl::SEQUENCES.iter().enumerate() {
        let card = cards
            .iter_mut()
            .find(|c| c.kind == rule.kind() && c.text == rule.text)
            .unwrap();
        let rows: Vec<_> = pilot
            .lines()
            .filter(|line| line.split('\t').next() == Some(card.name.as_str()))
            .map(|line| line.split('\t').collect::<Vec<_>>())
            .collect();
        let clauses = [rule.first, rule.then];
        assert_eq!(
            rows.len(),
            1 + usize::from(!rule.then.is_empty()),
            "{}",
            card.name
        );
        for (row, actions) in rows.iter().zip(clauses) {
            assert_eq!(row[6], format!("{actions:?}"));
            assert_eq!(row[7], "sequence");
            assert_eq!(row[14], "authored program");
            assert_eq!(row[15], "typed");
        }
        card.name = format!("Renamed {index}");
        bindings.push((card.name.clone(), index));
    }
    cards.reverse();
    let rules = catalog::rule_permissions(&cards);
    for (name, index) in bindings {
        let id = cards.iter().position(|c| c.name == name).unwrap();
        assert!(rules.contains(&format!(" {id} => Some(ProgramId({index})), // {name}")));
        let plan = crate::dsl::SEQUENCES[index].lower();
        assert!(rules.contains(&format!("ops: &{:?}, draw: {}", plan.ops, plan.draw)));
    }
}

fn program_and_printed_keyword_projections_verify_actual_emitted_data(ledger: &str, index: &str) {
    let mut cards = catalogue();
    let mut ids = HashMap::new();
    for (id, c) in cards.iter().enumerate() {
        ids.insert(c.name.as_str(), id);
    }
    let (_, _, evidence) = effects::emit_with_evidence(&cards, &ids, &catalog::bind_cards(&cards));
    let report = catalog::pilot_review(
        &cards,
        &catalog::bind_cards(&cards),
        ledger,
        index,
        &evidence,
    );
    let find = |card: &str, key: &str| {
        report
            .lines()
            .find(|l| {
                let mut cols = l.split('\t');
                cols.next() == Some(card) && cols.nth(3) == Some(key)
            })
            .unwrap()
    };
    // Emitted CAST_PROGRAMS & CARD_IR entries project with exact per-operation semantics.
    assert!(
        find("Arc Lightning", "Cast/0").contains("Damage(4, NearbyUnit, false) target=NearbyUnit")
    );
    assert!(find("Abundance", "Static/0").contains("aura_extra_mana=1"));
    assert!(find("Brocéliande", "Genesis/0").contains("UntapUnit"));
    assert!(find("Brocéliande", "Genesis/1").contains("TapUnit"));
    assert!(find("Brocéliande", "Genesis/2").contains("Grant"));
    assert!(!find("Brocéliande", "Genesis/0").contains("TapUnit"));
    // Companion & printed keyword clauses project to typed from emitted CardDef fields.
    assert!(find("Fallen Angel", "Static/0").ends_with("\tprinted attribute\ttyped"));
    assert!(find("The White Death", "Keyword/0").ends_with("\tprinted attribute\ttyped"));
    assert!(find("Wicked Witch", "Keyword/0").ends_with("\tprinted attribute\ttyped"));
    assert!(find("Ruler of Thul", "Keyword/0").ends_with("\tprinted attribute\ttyped"));
    // Harbinger Setup/0 and Static/0 now derive from MarkedCastPolicy.
    assert!(find("Harbinger", "Setup/0").ends_with("\tshared rule\ttyped"));
    assert!(find("Harbinger", "Static/0").ends_with("\tshared rule\ttyped"));
    assert!(find("Ruler of Thul", "Static/0").ends_with("\tshared rule\ttyped"));
    assert!(find("Dream-Quest", "StartOfTurn/1").ends_with("\tguarded search\ttyped"));
    // Removing a keyword from the card's emitted JSON drops it back to unmapped.
    let fallen = cards.iter_mut().find(|c| c.name == "Fallen Angel").unwrap();
    fallen.keywords = serde_json::json!({});
    let dropped = catalog::pilot_review(
        &cards,
        &catalog::bind_cards(&cards),
        ledger,
        index,
        &evidence,
    );
    let row = dropped
        .lines()
        .find(|l| {
            let mut cols = l.split('\t');
            cols.next() == Some("Fallen Angel") && cols.nth(3) == Some("Static/0")
        })
        .unwrap();
    assert!(row.ends_with("\tunmapped"));
}
