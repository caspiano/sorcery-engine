//! Build-only ownership checks. The ledger supplies evidence, never instructions.
use crate::dsl::printed::exact;
use crate::{
    Card,
    declarations::{
        DAMAGE_SITE, END_TURN_AREA, EndTurnAreaDamage, EndTurnSiteDamage,
        GENESIS_RULES, GenesisMill, MILL, SITE_DRAIN, Target,
    },
    operand::{Hook, Operand, Subject},
};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{collections::HashMap, fs, path::Path};

const MILL_HANDLER: &str = "EffectOp::MillSpellbook";
const EFFECTS_SOURCE: &str = "../sorcery-engine/src/effects.rs";
const GENERATED_EFFECTS_SOURCE: &str = "../sorcery-engine/src/generated/effects.rs";
const TURN_END_SOURCE: &str = "../sorcery-engine/src/turn/end.rs";
pub const LEDGER: &str = "reports/ecs/clauses.tsv";
const HEADER: &str = "catalog_sha256\tcard\thook\tordinal\tprinted_clause\tcard_sha256\truling_refs\truling_sha256\tsource\tsource_sha256\troute\thandler\ttarget_policy\twindow\tscenarios\tproof_scope\tgap";

pub enum OwnerKind {
    Mill(&'static GenesisMill),
    SiteDamage(&'static EndTurnSiteDamage),
    EndTurnArea(&'static EndTurnAreaDamage),
}

pub struct Owner {
    pub id: usize,
    pub kind: OwnerKind,
    text: String,
}

impl Owner {
    #[cfg(test)]
    pub fn card(&self) -> &'static str {
        match self.kind {
            OwnerKind::Mill(r) => r.card,
            OwnerKind::SiteDamage(r) => r.card,
            OwnerKind::EndTurnArea(r) => r.card,
        }
    }

    fn clause_text(&self) -> &str {
        match self.kind {
            OwnerKind::Mill(_) => &self.text,
            OwnerKind::SiteDamage(_) | OwnerKind::EndTurnArea(_) => {
                self.text.lines().last().unwrap_or("")
            }
        }
    }
}

pub struct Sources<'a> {
    pub effects: &'a str,
    pub generated_effects: &'a str,
    pub turn_end: &'a str,
}

// Inspect typed operands before rendering, including slots with no declaration.
#[cfg(test)]
fn owner(id: usize, card: &Card, domain: Target, hooks: &[Hook; 5]) -> Option<Owner> {
    bound_owner(id, card, &crate::catalog::instructions(card), domain, hooks)
}

pub fn bound_owner(id: usize, card: &Card, slots: &crate::catalog::Slots, domain: Target, hooks: &[Hook; 5]) -> Option<Owner> {
    let name = card.name.as_str();
    let [cast, genesis, death, start, end] = hooks;
    let all_ops = || {
        [cast, genesis, death, start, end]
            .into_iter()
            .flat_map(|h| &h.ops)
    };
    let mill_count = all_ops()
        .filter(|op| matches!(op, Operand::MillSpellbook(_)))
        .count();
    let site_damage_count = all_ops()
        .filter(|op| matches!(op, Operand::DamageSite(_)))
        .count();
    let area_count = all_ops()
        .filter(|op| {
            matches!(
                op,
                Operand::Area(_, Subject::OtherAdjacentUnits | Subject::OtherUnitsHere)
            )
        })
        .count();

    // The report attests to each reviewed printing, even when several names
    // supply the same instruction. These identities never choose the hook.
    let mill = MILL.iter().find(|r| r.card == name);
    let site_damage = DAMAGE_SITE.iter().find(|r| r.card == name);
    let area = END_TURN_AREA.iter().find(|r| r.card == name);
    let matches = usize::from(mill.is_some())
        + usize::from(site_damage.is_some())
        + usize::from(area.is_some());
    assert!(matches <= 1, "duplicate family owner for {name}");

    if let Some(rule) = mill {
        assert_eq!(card.kind, "Site", "wrong type for {name}");
        assert_eq!(card.text, rule.printed, "changed printing for {name}");
        assert!(
            crate::routes::genesis_route(card, slots).is_none()
                && exact(card, GENESIS_RULES).is_none(),
            "duplicate Genesis owner for {name}"
        );
        assert_eq!(
            domain,
            Target::None,
            "unsupported declaration domain for {name}"
        );
        assert_eq!(mill_count, 1, "expected one mill instruction for {name}");
        assert!(
            !genesis.incomplete
                && matches!(genesis.ops.as_slice(), [Operand::MillSpellbook(n)] if *n == rule.count),
            "invalid Genesis body for {name}"
        );
        return Some(Owner {
            id,
            kind: OwnerKind::Mill(rule),
            text: card.text.trim().into(),
        });
    }

    if let Some(rule) = site_damage {
        assert_eq!(card.kind, "Minion", "wrong type for {name}");
        assert_eq!(card.text, rule.printed, "changed printing for {name}");
        assert!(
            exact(card, SITE_DRAIN).is_none(),
            "duplicate site damage owner for {name}"
        );
        assert_eq!(
            domain,
            Target::None,
            "unsupported declaration domain for {name}"
        );
        assert_eq!(
            site_damage_count, 1,
            "expected one site damage instruction for {name}"
        );
        assert!(
            !end.incomplete
                && matches!(end.ops.as_slice(), [Operand::DamageSite(n)] if *n == rule.amount),
            "invalid EndOfTurn site damage body for {name}"
        );
        return Some(Owner {
            id,
            kind: OwnerKind::SiteDamage(rule),
            text: card.text.trim().into(),
        });
    }

    if let Some(rule) = area {
        assert_eq!(card.kind, "Minion", "wrong type for {name}");
        assert_eq!(card.text, rule.printed, "changed printing for {name}");
        assert_eq!(
            domain,
            Target::None,
            "unsupported declaration domain for {name}"
        );
        assert_eq!(
            area_count, 1,
            "expected one end-turn area instruction for {name}"
        );
        assert!(
            !end.incomplete
                && matches!(
                    end.ops.as_slice(),
                    [Operand::Area(n, s)] if *n == rule.amount && *s == rule.subject
                ),
            "invalid EndOfTurn area damage body for {name}"
        );
        return Some(Owner {
            id,
            kind: OwnerKind::EndTurnArea(rule),
            text: card.text.trim().into(),
        });
    }

    assert_eq!(mill_count, 0, "orphaned mill program for {name}");
    if exact(card, SITE_DRAIN).is_none() {
        assert_eq!(
            site_damage_count, 0,
            "orphaned site damage program for {name}"
        );
    }
    assert_eq!(area_count, 0, "orphaned end-turn area program for {name}");
    None
}

fn sha(bytes: &str) -> String {
    format!("{:x}", Sha256::digest(bytes.as_bytes()))
}

/// Brings the columns that locate engine code up to date with `spec`, the engine's clauses.
/// The rest is the application's own review, including the text, route and checkpoint.
fn relocate(ledger: &str, spec: &str, catalog: &str) -> String {
    let engine: HashMap<_, _> = spec.lines().skip(1).map(|line| {
        let fields: Vec<_> = line.split('\t').collect();
        ((fields[0], fields[1], fields[2]), (fields[4], fields[5], fields[6]))
    }).collect();
    let mut lines = ledger.lines();
    assert_eq!(lines.next(), Some(HEADER), "unsupported clause ledger schema");
    let mut out = format!("{HEADER}\n");
    for line in lines {
        let mut fields: Vec<_> = line.split('\t').collect();
        let located = engine.get(&(fields[1], fields[2], fields[3]));
        let source = located.filter(|(source, ..)| *source != "-")
            .map(|(source, ..)| format!("../sorcery-engine/{source}"));
        fields[0] = catalog;
        if let (Some(source), Some((_, digest, handler))) = (&source, located) {
            (fields[8], fields[9], fields[11]) = (source, digest, handler);
        }
        out.push_str(&fields.join("\t"));
        out.push('\n');
    }
    out
}

/// The application's ledger for this engine checkout.
pub fn ledger(app: &Path, catalog: &str) -> String {
    let spec = Path::new(env!("CARGO_MANIFEST_DIR")).join("spec/clauses.tsv");
    relocate(
        &fs::read_to_string(app.join(LEDGER)).expect("read clause ledger"),
        &fs::read_to_string(spec).expect("read engine clauses"),
        &sha(catalog),
    )
}

pub fn generate(ledger: &str, catalog: &str, owners: &[Owner]) -> String {
    let engine = Path::new(env!("CARGO_MANIFEST_DIR"));
    let effects = fs::read_to_string(engine.join(EFFECTS_SOURCE.strip_prefix("../sorcery-engine/").unwrap())).expect("read operation handler");
    let generated_effects =
        fs::read_to_string(engine.join(GENERATED_EFFECTS_SOURCE.strip_prefix("../sorcery-engine/").unwrap())).expect("read generated effects");
    let turn_end = fs::read_to_string(engine.join(TURN_END_SOURCE.strip_prefix("../sorcery-engine/").unwrap())).expect("read turn_end handler");
    index(
        &sha(catalog),
        owners,
        ledger,
        &Sources {
            effects: &effects,
            generated_effects: &generated_effects,
            turn_end: &turn_end,
        },
    )
}

fn find_line(source: &str, needle: &str, label: &str) -> usize {
    source
        .lines()
        .position(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("missing {label}"))
        + 1
}

fn index(catalog: &str, owners: &[Owner], ledger: &str, sources: &Sources<'_>) -> String {
    let mut lines = ledger.lines();
    assert_eq!(
        lines.next(),
        Some(HEADER),
        "unsupported clause ledger schema"
    );
    let mut rows = HashMap::new();
    for (line_no, line) in lines.enumerate() {
        let fields: Vec<_> = line.split('\t').collect();
        let [digest, name, hook, ordinal, ..] = fields.as_slice() else {
            panic!("invalid ledger row {}", line_no + 2)
        };
        assert_eq!(fields.len(), 17, "invalid ledger row {}", line_no + 2);
        let key = (
            *digest,
            *name,
            *hook,
            ordinal.parse::<u16>().expect("clause ordinal"),
        );
        assert_eq!(key.3.to_string(), *ordinal, "noncanonical clause ordinal");
        assert!(
            rows.insert(key, fields).is_none(),
            "duplicate ledger key {key:?}"
        );
    }

    let effects_hash = sha(sources.effects);
    let generated_effects_hash = sha(sources.generated_effects);
    let turn_end_hash = sha(sources.turn_end);
    let mill_line = find_line(
        sources.effects,
        "EffectOp::MillSpellbook { count } => {",
        "MillSpellbook executor",
    );
    let turn_end_line = find_line(sources.turn_end, "fn resolve", "turn_end::resolve");

    let mut entries = vec![];
    for owner in owners {
        let (
            card,
            hook,
            ordinal,
            scenario,
            exp_source,
            exp_hash,
            exp_route,
            exp_handler,
            exp_window,
        ) = match owner.kind {
            OwnerKind::Mill(r) => (
                r.card,
                "Genesis",
                r.ordinal,
                r.scenario,
                EFFECTS_SOURCE,
                effects_hash.as_str(),
                "Program",
                MILL_HANDLER,
                "AfterInstruction",
            ),
            OwnerKind::SiteDamage(r) => (
                r.card,
                "EndOfTurn",
                r.ordinal,
                r.scenario,
                GENERATED_EFFECTS_SOURCE,
                generated_effects_hash.as_str(),
                "Program",
                r.card,
                "EndOfTurn",
            ),
            OwnerKind::EndTurnArea(r) => (
                r.card,
                "EndOfTurn",
                r.ordinal,
                r.scenario,
                TURN_END_SOURCE,
                turn_end_hash.as_str(),
                "Native",
                "fn resolve",
                "EndOfTurn",
            ),
        };

        let key = (catalog, card, hook, ordinal);
        let fields = rows
            .remove(&key)
            .unwrap_or_else(|| panic!("missing or duplicate owner for {key:?}"));
        let [
            _,
            _,
            _,
            _,
            printed,
            _,
            _,
            _,
            file,
            hash,
            route,
            handler,
            policy,
            window,
            scenarios,
            scope,
            gap,
        ] = fields.as_slice()
        else {
            unreachable!()
        };
        assert_eq!(
            *printed,
            owner.clause_text(),
            "stale clause text for {key:?}"
        );
        assert_eq!(
            (*route, *handler),
            (exp_route, exp_handler),
            "wrong executable owner for {key:?}"
        );
        assert_eq!(*window, exp_window, "illegal window for {key:?}");
        assert_eq!(
            (*file, *hash),
            (exp_source, exp_hash),
            "stale executor for {key:?}"
        );
        assert!(
            scenarios.split(',').any(|s| s == scenario),
            "missing declared scenario for {key:?}"
        );
        assert!(
            [policy, scope, gap].iter().all(|s| !s.trim().is_empty())
                && *policy != "-"
                && *scope != "-",
            "missing evidence for {key:?}"
        );

        let (target, body, declaration, column, line) = match owner.kind {
            OwnerKind::Mill(r) => (
                "None".to_owned(),
                json!({"route":route,"handler":handler,"count":r.count,
                    "from":"controller.spellbook.top","to":"controller.cemetery"}),
                "MILL", "genesis", mill_line,
            ),
            OwnerKind::SiteDamage(r) => (
                "SourceSq".to_owned(),
                json!({"route":route,"handler":"EffectOp::DamageSite","amount":r.amount,"at":"OpLoc::SourceSq"}),
                "DAMAGE_SITE", "end_of_turn",
                find_line(sources.generated_effects, &format!("// {}", r.card), "CARD_IR entry"),
            ),
            OwnerKind::EndTurnArea(r) => (
                format!("{:?}", r.subject),
                json!({"route":route,"handler":handler,"op":"EffectOp::DealDamage","amount":r.amount,
                    "target":format!("OpTarget::{:?}", r.subject)}),
                "END_TURN_AREA", "end_of_turn", turn_end_line,
            ),
        };
        let entry = json!({
            "key":{"catalog_sha256":catalog,"card":card,"hook":hook,"ordinal":ordinal},
            "card_id":owner.id,
            "mode":"triggered","timing":{"event":hook,"window":window},
            "domain":{"owner":"EffectCtx.controller","target":target,"policy":policy},
            "body":body,
            "declaration":format!("../sorcery-engine/codegen/dsl/families/draw_and_damage.rs#{declaration}"),
            "generated_owner":format!("CARD_IR[{}].{column}",owner.id),
            "source":{"file":file,"line":line},
            "scenarios":scenarios.split(',').collect::<Vec<_>>(),"proof_scope":scope,"gap":gap
        });
        entries.push(entry);
    }
    assert_eq!(
        entries.len(),
        MILL.len() + DAMAGE_SITE.len() + END_TURN_AREA.len(),
        "missing generated review owner"
    );
    for (key, row) in rows {
        assert_ne!(row[11], MILL_HANDLER, "orphaned ledger owner for {key:?}");
    }
    serde_json::to_string_pretty(&json!({"schema":1,"ledger":LEDGER,"clauses":entries})).unwrap()
        + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Value;
    use std::panic::catch_unwind;

    fn reviewed() -> Vec<Owner> {
        let mut out = Vec::new();
        for (id, rule) in MILL.iter().enumerate() {
            out.push(Owner {
                id,
                kind: OwnerKind::Mill(rule),
                text: "printed".into(),
            });
        }
        for (id, rule) in DAMAGE_SITE.iter().enumerate() {
            out.push(Owner {
                id: 100 + id,
                kind: OwnerKind::SiteDamage(rule),
                text: "Keyword\n\nprinted".into(),
            });
        }
        for (id, rule) in END_TURN_AREA.iter().enumerate() {
            out.push(Owner {
                id: 200 + id,
                kind: OwnerKind::EndTurnArea(rule),
                text: "printed".into(),
            });
        }
        out
    }

    const EFFECTS_EXEC: &str = "EffectOp::MillSpellbook { count } => {";
    const TURN_END_EXEC: &str = "fn resolve() {}";
    fn generated_effects_exec() -> String {
        DAMAGE_SITE
            .iter()
            .map(|r| format!("// {}", r.card))
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn test_sources(gen_eff: &str) -> Sources<'_> {
        Sources {
            effects: EFFECTS_EXEC,
            generated_effects: gen_eff,
            turn_end: TURN_END_EXEC,
        }
    }

    fn fixture(gen_eff: &str) -> String {
        let mut s = format!("{HEADER}\n");
        let eff_hash = sha(EFFECTS_EXEC);
        let gen_hash = sha(gen_eff);
        let te_hash = sha(TURN_END_EXEC);
        for rule in MILL {
            s.push_str(&format!(
                "catalog\t{}\tGenesis\t{}\tprinted\t-\t\t\t{EFFECTS_SOURCE}\t{eff_hash}\tProgram\t{MILL_HANDLER}\tcontroller\tAfterInstruction\t{}\twitness\topen\n",
                rule.card, rule.ordinal, rule.scenario
            ));
        }
        for rule in DAMAGE_SITE {
            s.push_str(&format!(
                "catalog\t{}\tEndOfTurn\t{}\tprinted\t-\t\t\t{GENERATED_EFFECTS_SOURCE}\t{gen_hash}\tProgram\t{}\tcontroller\tEndOfTurn\t{}\twitness\topen\n",
                rule.card, rule.ordinal, rule.card, rule.scenario
            ));
        }
        for rule in END_TURN_AREA {
            s.push_str(&format!(
                "catalog\t{}\tEndOfTurn\t{}\tprinted\t-\t\t\t{TURN_END_SOURCE}\t{te_hash}\tNative\tfn resolve\tcontroller\tEndOfTurn\t{}\twitness\topen\n",
                rule.card, rule.ordinal, rule.scenario
            ));
        }
        s
    }

    #[test]
    fn engine_locations_replace_stale_ones_and_leave_the_review_alone() {
        let row = |catalog, source, digest, handler| format!(
            "{catalog}\tSeer\tStartOfTurn\t0\tLook.\tcard\tref\truling\t{source}\t{digest}\tNative\t{handler}\tpolicy\tBeforePhaseDraw\ttest\tscope\tgap\n"
        );
        let spec = "header\nSeer\tStartOfTurn\t0\tProgram\tsrc/new.rs\tnew\trespond_to_look\tother\t\tother\n\
            Cave\tStatic\t0\tInert\t-\t\t-\t\t\t\n";
        let inert = |catalog| format!("{catalog}\tCave\tStatic\t0\tDark.\tcard\t\t\t-\t\tInert\t-\t-\t-\t\tscope\t-\n");
        let unknown = |catalog| row(catalog, "old.rs", "old", "old").replace("Seer", "Unknown");
        let ledger = |catalog, seer: String| [format!("{HEADER}\n"), seer, inert(catalog), unknown(catalog)].concat();
        let stale = ledger("before", row("before", "../sorcery-engine/src/old.rs", "old", "respond_to_seer"));
        let fresh = ledger("after", row("after", "../sorcery-engine/src/new.rs", "new", "respond_to_look"));
        assert_eq!(relocate(&stale, spec, "after"), fresh);
        assert_eq!(relocate(&fresh, spec, "after"), fresh);
    }

    #[test]
    fn join_keeps_provenance_and_ignores_unrelated_hooks() {
        let gen_eff = generated_effects_exec();
        let mut ledger = fixture(&gen_eff);
        let other = ledger
            .lines()
            .nth(1)
            .unwrap()
            .replace("Genesis", "Deathrite")
            .replace(MILL_HANDLER, "different");
        ledger.push_str(&other);
        let j: Value = serde_json::from_str(&index(
            "catalog",
            &reviewed(),
            &ledger,
            &test_sources(&gen_eff),
        ))
        .unwrap();
        let clauses = j["clauses"].as_array().unwrap();
        assert_eq!(
            clauses.len(),
            MILL.len() + DAMAGE_SITE.len() + END_TURN_AREA.len()
        );
        let row = &clauses[0];
        assert_eq!(row["key"]["ordinal"], MILL[0].ordinal);
        assert_eq!(row["body"]["count"], MILL[0].count);
        assert_eq!(row["gap"], "open");
        assert_eq!(row["proof_scope"], "witness");
        assert_eq!(row["scenarios"][0], MILL[0].scenario);

        let site_row = &clauses[MILL.len()];
        assert_eq!(site_row["key"]["card"], DAMAGE_SITE[0].card);
        assert_eq!(site_row["body"]["amount"], DAMAGE_SITE[0].amount);
        assert_eq!(
            site_row["declaration"],
            "../sorcery-engine/codegen/dsl/families/draw_and_damage.rs#DAMAGE_SITE"
        );

        let area_row = &clauses[MILL.len() + DAMAGE_SITE.len()];
        assert_eq!(area_row["key"]["card"], END_TURN_AREA[0].card);
        assert_eq!(area_row["body"]["amount"], END_TURN_AREA[0].amount);
        assert_eq!(
            area_row["declaration"],
            "../sorcery-engine/codegen/dsl/families/draw_and_damage.rs#END_TURN_AREA"
        );
    }

    #[test]
    fn reject_wrong_keys_routes_windows_and_missing_evidence() {
        let gen_eff = generated_effects_exec();
        let original = fixture(&gen_eff);
        let owners = reviewed();
        let sources = test_sources(&gen_eff);
        for (old, new) in [
            ("catalog\t", "other\t"),
            (MILL[0].card, "unbound"),
            (DAMAGE_SITE[0].card, "unbound"),
            (END_TURN_AREA[0].card, "unbound"),
            ("\tGenesis\t", "\tCast\t"),
            ("\t0\t", "\t1\t"),
            ("Program", "Unresolved"),
            ("Program", "Native"),
            (MILL_HANDLER, "missing"),
            ("AfterInstruction", "AfterGroup"),
            ("EndOfTurn", "AfterInstruction"),
            ("printed", "changed"),
            (MILL[0].scenario, "unknown"),
            (DAMAGE_SITE[0].scenario, "unknown"),
            (END_TURN_AREA[0].scenario, "unknown"),
            ("witness", "-"),
        ] {
            let bad = original.replacen(old, new, 1);
            assert!(
                catch_unwind(|| index("catalog", &owners, &bad, &sources)).is_err(),
                "accepted {old} -> {new}"
            );
        }
        for bad_effects in ["", "changed\nEffectOp::MillSpellbook { count } => {"] {
            assert!(
                catch_unwind(|| index(
                    "catalog",
                    &owners,
                    &original,
                    &Sources {
                        effects: bad_effects,
                        generated_effects: &gen_eff,
                        turn_end: TURN_END_EXEC,
                    },
                ))
                .is_err()
            );
        }
        assert!(
            catch_unwind(|| index(
                "catalog",
                &owners,
                &original,
                &Sources {
                    effects: EFFECTS_EXEC,
                    generated_effects: &format!("changed\n{gen_eff}"),
                    turn_end: TURN_END_EXEC,
                },
            ))
            .is_err()
        );
        assert!(
            catch_unwind(|| index(
                "catalog",
                &owners,
                &original,
                &Sources {
                    effects: EFFECTS_EXEC,
                    generated_effects: &gen_eff,
                    turn_end: "changed\nfn resolve() {}",
                },
            ))
            .is_err()
        );
    }

    #[test]
    fn reject_duplicate_and_orphaned_ownership() {
        let gen_eff = generated_effects_exec();
        let ledger = fixture(&gen_eff);
        let mut owners = reviewed();
        let sources = test_sources(&gen_eff);
        for extra in [
            ledger.lines().nth(1).unwrap().to_owned(),
            ledger
                .lines()
                .nth(1)
                .unwrap()
                .replace(MILL[0].card, "orphan"),
        ] {
            assert!(
                catch_unwind(|| index("catalog", &owners, &format!("{ledger}{extra}"), &sources))
                    .is_err()
            );
        }
        owners.extend(reviewed());
        assert!(catch_unwind(|| index("catalog", &owners, &ledger, &sources)).is_err());
        assert!(catch_unwind(|| index("catalog", &[], &ledger, &sources)).is_err());
    }

    #[test]
    fn reject_unbound_wrong_slot_or_incomplete_operations() {
        let rule = &MILL[0];
        let mut card: Card = serde_json::from_value(
            json!({"name":rule.card,"type":"Site","text":rule.printed,"keywords":[],"script":{}}),
        )
        .unwrap();
        let mut hooks: [Hook; 5] = Default::default();
        hooks[1] = Hook::fixed(&[Operand::MillSpellbook(rule.count)]);
        assert!(owner(0, &card, Target::None, &hooks).is_some());
        assert!(catch_unwind(|| owner(0, &card, Target::Unit, &hooks)).is_err());
        card.text.clear();
        assert!(catch_unwind(|| owner(0, &card, Target::None, &hooks)).is_err());
        card.text = rule.printed.into();
        hooks[1].incomplete = true;
        assert!(catch_unwind(|| owner(0, &card, Target::None, &hooks)).is_err());
        hooks[1].incomplete = false;
        hooks.swap(1, 2);
        assert!(catch_unwind(|| owner(0, &card, Target::None, &hooks)).is_err());
        card.name = "undeclared".into();
        assert!(catch_unwind(|| owner(0, &card, Target::None, &hooks)).is_err());

        // SiteDamage positive and negative checks
        let site_rule = &DAMAGE_SITE[0];
        let mut site_card: Card = serde_json::from_value(
            json!({"name":site_rule.card,"type":"Minion","text":site_rule.printed,"keywords":[],"script":{}}),
        )
        .unwrap();
        let mut site_hooks: [Hook; 5] = Default::default();
        site_hooks[4] = Hook::fixed(&[Operand::DamageSite(site_rule.amount)]);
        assert!(owner(1, &site_card, Target::None, &site_hooks).is_some());
        assert!(catch_unwind(|| owner(1, &site_card, Target::Unit, &site_hooks)).is_err());
        site_card.text.push_str(" Changed.");
        assert!(catch_unwind(|| owner(1, &site_card, Target::None, &site_hooks)).is_err());
        site_card.text = site_rule.printed.into();
        site_hooks[4].incomplete = true;
        assert!(catch_unwind(|| owner(1, &site_card, Target::None, &site_hooks)).is_err());
        site_hooks[4].incomplete = false;
        site_hooks.swap(4, 1);
        assert!(catch_unwind(|| owner(1, &site_card, Target::None, &site_hooks)).is_err());
        site_card.name = "undeclared".into();
        assert!(catch_unwind(|| owner(1, &site_card, Target::None, &site_hooks)).is_err());

        // EndTurnArea positive and negative checks
        let area_rule = &END_TURN_AREA[0];
        let mut area_card: Card = serde_json::from_value(
            json!({"name":area_rule.card,"type":"Minion","text":area_rule.printed,"keywords":[],"script":{}}),
        )
        .unwrap();
        let mut area_hooks: [Hook; 5] = Default::default();
        area_hooks[4] = Hook::fixed(&[Operand::Area(area_rule.amount, area_rule.subject)]);
        assert!(owner(2, &area_card, Target::None, &area_hooks).is_some());
        assert!(catch_unwind(|| owner(2, &area_card, Target::Unit, &area_hooks)).is_err());
        area_hooks[4].incomplete = true;
        assert!(catch_unwind(|| owner(2, &area_card, Target::None, &area_hooks)).is_err());
        area_hooks[4].incomplete = false;
        area_hooks.swap(4, 1);
        assert!(catch_unwind(|| owner(2, &area_card, Target::None, &area_hooks)).is_err());
        area_card.name = "undeclared".into();
        assert!(catch_unwind(|| owner(2, &area_card, Target::None, &area_hooks)).is_err());
    }
}
