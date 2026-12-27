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
    let json = fixture().to_string().replace(
        r#""writers":{"Damage":"#,
        r#""writers":{"Damage":[],"Damage":"#,
    );
    let error = serde_json::from_str::<Analysis>(&json).unwrap_err();
    assert!(error.to_string().contains("duplicate key"));
}
