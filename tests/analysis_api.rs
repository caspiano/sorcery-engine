#![cfg(feature = "analysis")]

use serde_json::{Value, json};
use sorcery_engine::analysis::{
    Ability, Analysis, Change, Coverage, Event, Lifetime, Need, Op, Resource, Role, Route, Term,
    emit, read, write,
};

const CAST: &str = "Spark#Cast/0";
const WATCH: &str = "Spark Watcher#Trigger/0";

fn row(card: &str, key: &str, terms: Vec<Term>) -> Value {
    let ability = Ability {
        card: card.into(),
        kind: if card == "Spark" { "Magic" } else { "Minion" }.into(),
        printed_cost: Some(1),
        thresholds: [0; 4],
        key: key.into(),
        binding: "fixture".into(),
        program: key.into(),
        printed_keywords: 0,
        consumer: "fixture.rs#resolve".into(),
        checkpoint: "Resolve".into(),
        tests: "fixture".into(),
        coverage: Coverage::Conservative,
        terms,
    };
    json!({"route":"Native", "ability":ability, "effects":ability.effect_summary()})
}

fn fixture() -> Value {
    let cast = row(
        "Spark",
        "Cast/0",
        vec![
            write(Role::Selected, Resource::Damage, Change::Add).n(1),
            emit(Role::Selected, Event::Damage),
        ],
    );
    let watch = row(
        "Spark Watcher",
        "Trigger/0",
        vec![
            Term::new(Role::Source, Op::Listen(Event::Damage)),
            read(Role::Source, Resource::Damage, Need::Present).until(Lifetime::Continuous),
        ],
    );
    json!({
        "version": 1,
        "occurrences": {(CAST): cast, (WATCH): watch},
        "writers": {"Damage":[CAST]},
        "invalidated_by": {"Damage":[WATCH]},
        "emitters": {"Damage":[CAST]},
        "listeners": {"Damage":[WATCH]}
    })
}

#[test]
fn loads_and_queries_both_directions() {
    let json = serde_json::to_vec(&fixture()).unwrap();
    let report = Analysis::from_reader(json.as_slice()).unwrap();
    assert_eq!(report.version(), 1);
    assert_eq!(report.occurrences().len(), 2);
    assert_eq!(
        report.card("Spark").map(|(id, _)| id).collect::<Vec<_>>(),
        [CAST]
    );
    let cast = report.occurrence(CAST).unwrap();
    assert_eq!(cast.route, Route::Native);
    assert_eq!(cast.ability.terms[1].op, Op::Emit(Event::Damage));
    assert_eq!(report.readers(Resource::Damage), [WATCH, CAST]);
    assert_eq!(report.writers(Resource::Damage), [CAST]);
    assert_eq!(report.invalidated_by(Resource::Damage), [WATCH]);
    assert_eq!(report.emitters(Event::Damage), [CAST]);
    assert_eq!(report.listeners(Event::Damage), [WATCH]);
    assert!(report.writers(Resource::Life).is_empty());
    assert!(report.impact("Spark#Trigger/0").is_empty());
    let impact = report.impact("Spark");
    assert_eq!(impact[CAST].may_invalidate[&Resource::Damage], [WATCH]);
    assert_eq!(impact[CAST].may_trigger[&Event::Damage], [WATCH]);
    let back = report.impact(WATCH);
    assert_eq!(back[WATCH].may_be_invalidated_by[&Resource::Damage], [CAST]);
    assert_eq!(back[WATCH].may_be_triggered_by[&Event::Damage], [CAST]);
    assert_eq!(
        serde_json::to_value(&impact).unwrap(),
        json!({
            (CAST): {
                "effects": cast.effects, "consumer": "fixture.rs#resolve",
                "may_invalidate": {"Damage":[WATCH]}, "may_trigger": {"Damage":[WATCH]},
                "may_be_invalidated_by": {}, "may_be_triggered_by": {}
            }
        })
    );
}

#[test]
fn guarded_paths_resolve_only_within_the_same_program() {
    use sorcery_engine::analysis::{Condition, Outcome};
    let mut value = fixture();
    let cancel = json!({"when":"InvalidTarget","outcome":"Cancel"});
    value["occurrences"][CAST]["paths"] = json!([cancel]);
    let report: Analysis = serde_json::from_value(value.clone()).unwrap();
    let path = &report.occurrence(CAST).unwrap().paths[0];
    assert_eq!(path.when, Condition::InvalidTarget);
    assert_eq!(path.outcome, Outcome::Cancel);
    for invalid in [
        json!([cancel, cancel]),
        json!([{"when":"InvalidTarget","outcome":{"Continue":"Cast/0"}}]),
        json!([{"when":"NoEligibleUnit","outcome":{"Continue":"Cast/1"}}]),
    ] {
        value["occurrences"][CAST]["paths"] = invalid;
        assert!(serde_json::from_value::<Analysis>(value.clone()).is_err());
    }
}

#[test]
fn rejects_incompatible_or_inconsistent_reports() {
    for (pointer, value) in [
        ("/version", json!(2)),
        ("/occurrences/Spark#Cast~10/ability/card", json!("Other")),
        ("/occurrences/Spark#Cast~10/route", json!("Inert")),
        ("/occurrences/Spark#Cast~10/effects/reads", json!([])),
        ("/writers", json!({})),
        ("/listeners/Damage", json!([WATCH, WATCH])),
        ("/emitters/Damage", json!([WATCH])),
        ("/invalidated_by/Damage", json!(["Missing#Cast/0"])),
    ] {
        let mut invalid = fixture();
        *invalid.pointer_mut(pointer).unwrap() = value;
        let bytes = serde_json::to_vec(&invalid).unwrap();
        assert!(Analysis::from_slice(&bytes).is_err(), "{pointer}");
    }
    for boundary in ["ChoiceCommit", "UnitConstruction"] {
        let mut wrong = fixture();
        wrong["occurrences"][CAST]["ability"]["terms"][0]["exact_at"] = json!(boundary);
        let error = serde_json::from_value::<Analysis>(wrong).unwrap_err();
        assert!(error.to_string().contains("invalid exact operation"));
    }
    let mut timed_write = fixture();
    timed_write["occurrences"][CAST]["ability"]["terms"][0]["read_at"] = json!("Current");
    assert!(Analysis::from_slice(&serde_json::to_vec(&timed_write).unwrap()).is_err());
    let json = fixture().to_string().replace(
        r#""writers":{"Damage":"#,
        r#""writers":{"Damage":[],"Damage":"#,
    );
    let error = serde_json::from_str::<Analysis>(&json).unwrap_err();
    assert!(error.to_string().contains("duplicate key"));
}

#[test]
fn cycle_groups_include_only_return_paths() {
    use sorcery_engine::analysis::cycles::cyclic_components;
    let mut groups = cyclic_components([(3, 1), (2, 3), (1, 2), (3, 4), (4, 5), (5, 5), (4, 5)]);
    groups.sort();
    assert_eq!(groups, [vec![1, 2, 3], vec![5]]);
    assert!(cyclic_components((0..10_000).map(|i| (i, i + 1))).is_empty());
}

#[test]
fn compound_effects_only_close_a_cycle_through_the_consuming_layer() {
    use Resource::{Control, Power, SelfMovement};
    use sorcery_engine::analysis::{Layer, ReadAt, cycles::layer_cycles};
    let ability = |name: &str, terms| {
        serde_json::from_value::<Ability>(row(name, "Static/0", terms)["ability"].take()).unwrap()
    };
    let mut compound = ability(
        "Remote grant",
        vec![
            read(Role::Ally, Control, Need::Present)
                .read_at(ReadAt::Current)
                .layer(Layer::Ability),
            write(Role::Ally, SelfMovement, Change::Grant).layer(Layer::Ability),
            write(Role::Ally, Power, Change::Add)
                .layer(Layer::Power)
                .until(Lifetime::SourcePresent),
        ],
    );
    let conditional = ability(
        "Threshold",
        vec![
            read(Role::Each, Power, Need::AtMost)
                .n(3)
                .read_at(ReadAt::DuringConditionalControl)
                .layer(Layer::Control),
            write(Role::Each, Control, Change::Replace).layer(Layer::Control),
        ],
    );
    let check = |a: &Ability| layer_cycles([(0, a), (1, &conditional)]);
    assert!(check(&compound).is_empty());
    // An instant addition reads the prior value. A grant contributes a modifier.
    compound.terms[2].duration = Lifetime::Instant;
    assert_eq!(check(&compound)[0].occurrences, [0].into());
    compound.terms[2].duration = Lifetime::SourcePresent;
    compound.terms.push(
        read(Role::Ally, Control, Need::Present)
            .read_at(ReadAt::BeforeConditionalControl)
            .layer(Layer::Power),
    );
    let groups = check(&compound);
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].occurrences, [0, 1].into());
    assert_eq!(groups[0].resources, [Control, Power].into());
    compound.terms[2].layer = None;
    assert!(check(&compound).is_empty());
}

#[test]
fn old_values_do_not_feed_sibling_writes() {
    use Resource::{Damage, Power};
    use sorcery_engine::analysis::{Layer, ReadAt, cycles::layer_cycles};

    let mut a: Ability =
        serde_json::from_value(fixture()["occurrences"][CAST]["ability"].clone()).unwrap();
    a.terms = vec![
        write(Role::Bearer, Power, Change::Add)
            .n(1)
            .layer(Layer::Power)
            .until(Lifetime::SourcePresent),
        write(Role::Enemy, Damage, Change::Add),
        read(Role::Controller, Resource::Mana, Need::AtLeast)
            .read_at(ReadAt::BeforePayment)
            .local(),
    ];
    let summary = a.effect_summary();
    assert_eq!(summary.reads, [Damage, Resource::Mana].into());
    assert_eq!(summary.depends_on, [Resource::Existence].into());
    assert_eq!(a.layer_dependencies().count(), 0);

    // A layered addition still depends on its own input. An unrelated
    // modifier in that very layer must not inherit it.
    a.terms[1].layer = Some(Layer::Power);
    let edges: Vec<_> = a.layer_dependencies().collect();
    assert_eq!(edges.len(), 1);
    assert_eq!((edges[0].input, edges[0].output), (1, 1));
    assert_eq!((edges[0].reads, edges[0].writes), (Damage, Damage));
    assert_eq!(layer_cycles([(0, &a)])[0].resources, [Damage].into());

    a.terms.push(read(Role::Bearer, Damage, Need::AtLeast));
    assert!(a.effect_summary().depends_on.contains(&Damage));
    assert!(
        a.layer_dependencies()
            .any(|e| e.input == 3 && e.output == 0)
    );
}

#[test]
fn legacy_reports_may_conservatively_index_a_mutation_as_persistent() {
    let mut value = fixture();
    value["occurrences"][CAST] = row(
        "Spark",
        "Cast/0",
        vec![
            write(Role::Selected, Resource::Damage, Change::Add).n(1),
            write(Role::Bearer, Resource::Power, Change::Add)
                .n(1)
                .until(Lifetime::SourcePresent),
            emit(Role::Selected, Event::Damage),
        ],
    );
    value["writers"]["Power"] = json!([CAST]);
    value["invalidated_by"]["Existence"] = json!([CAST]);
    let current = serde_json::from_value::<Analysis>(value.clone()).unwrap();
    assert_eq!(current.invalidated_by(Resource::Damage), [WATCH]);
    value["occurrences"][CAST]["effects"]["depends_on"] = json!(["Existence", "Damage"]);
    assert!(serde_json::from_value::<Analysis>(value.clone()).is_err());
    value["invalidated_by"]["Damage"] = json!([WATCH, CAST]);
    let old = serde_json::from_value::<Analysis>(value).unwrap();
    assert_eq!(old.invalidated_by(Resource::Damage), [WATCH, CAST]);
}

#[test]
fn rejects_a_local_read_assigned_to_a_layer() {
    let mut value = fixture();
    let read = &mut value["occurrences"][WATCH]["ability"]["terms"][1];
    read["local_read"] = json!(true);
    read["layer"] = json!("Power");
    let error = serde_json::from_value::<Analysis>(value).unwrap_err();
    assert!(error.to_string().contains("invalid input scope"));
}
