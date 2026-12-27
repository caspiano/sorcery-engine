//! Review assertions for canonical declarations. Alternate inputs retain their own text.
use super::{ALL, Row, book};
use crate::{
    Card,
    domain::{Ability, Coverage},
};
use std::{
    collections::{BTreeSet, HashMap},
    fs,
    path::Path,
};

#[derive(Clone, Copy)]
pub(crate) enum Mode {
    Vanilla,
    FromText,
    Keywords,
    Intrinsic,
    Shared(&'static str),
    Body,
}

impl Row {
    pub(crate) fn check_header(&self, text: &str) {
        let mut lines = text.lines();
        for (i, doc) in self.header.iter().enumerate() {
            let actual = doc.strip_prefix(' ').unwrap_or(doc);
            assert_eq!(
                Some(actual),
                lines.next(),
                "{} printed text drift at line {}",
                self.name,
                i + 1
            );
        }
        assert_eq!(
            lines.next(),
            None,
            "{} missing printed text at line {}",
            self.name,
            self.header.len() + 1
        );
        match self.mode {
            Mode::Vanilla => assert!(
                text.is_empty() && self.properties.is_empty(),
                "{} has rules but declares vanilla",
                self.name
            ),
            Mode::Intrinsic => assert!(
                !self.properties.is_empty(),
                "{} has no intrinsic properties",
                self.name
            ),
            Mode::FromText => assert!(
                !text.is_empty()
                    && self.properties.iter().all(|property| matches!(
                        property,
                        crate::dsl::traits::Property::Provides(_)
                    )),
                "{} requires a complete text-derived rule",
                self.name
            ),
            Mode::Keywords => assert!(
                !text.is_empty() && self.properties.is_empty(),
                "{} requires a complete text-derived rule",
                self.name
            ),
            _ => {}
        }
    }
}

fn check_keys(card: &str, tag: &str, keys: &[&str], active: &[(&str, &str)]) {
    let binding = if tag == "payments" { "payment" } else { tag };
    let mut declared = BTreeSet::new();
    for &key in keys {
        assert!(declared.insert(key), "{card}#{key} repeated by {tag}");
        let hook = key.split_once('/').map(|(hook, _)| hook);
        match tag {
            "start_turn_policy" => assert!(
                matches!(hook, Some("StartOfTurn" | "StartTrigger")),
                "{card}#{key} requires a start turn hook"
            ),
            "end_turn_policy" => assert_eq!(
                hook, Some("EndOfTurn"), "{card}#{key} requires an end turn hook"
            ),
            _ => {}
        }
    }
    let owned: BTreeSet<_> = active.iter()
        .filter_map(|&(key, owner)| (owner == binding).then_some(key))
        .collect();
    assert_eq!(declared, owned, "{card} {tag} occurrence ownership differs from {active:?}");
}

// Compare per-occurrence ownership after binding. A keyword may be paired
// with a grammar instruction or a shared rule without becoming a second owner.
pub(crate) fn check_bindings(
    rows: &[Ability], cards: &[Card], slots: &[crate::catalog::Slots], instructions: &[(String, String)],
) {
    let selected: HashMap<_, _> = instructions.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    let declarations: HashMap<_, _> = ALL
        .iter()
        .flat_map(|group| group.iter())
        .map(|r| (r.name, r))
        .collect();
    let mut owners = HashMap::<&str, Vec<(&str, &str)>>::new();
    for row in rows {
        if !matches!(row.coverage, Coverage::Inert | Coverage::Characteristics) {
            owners
                .entry(&row.card)
                .or_default()
                .push((&row.key, &row.binding));
        }
    }
    assert_eq!(cards.len(), slots.len());
    for (card, slots) in cards.iter().zip(slots) {
        let row = declarations[card.name.as_str()];
        let active = owners.get(row.name).map(Vec::as_slice).unwrap_or_default();
        match row.mode {
            // A scoped body may already leave a direct hook to the grammar,
            // as with a Genesis draw and an explicit later trigger.
            Mode::Body if active.iter().any(|&(_, binding)| binding == "CARD_IR")
                && row.registrations.iter().all(|tag| !tag.keys.is_empty()) => {
                row.check_text(card, slots, active, &selected);
            }
            Mode::Body => {
                assert!(!active.is_empty(), "{} has a rule body without active bindings", row.name);
                for tag in row.registrations {
                    if tag.selector == "single" {
                        assert!(
                            row.keywords.is_empty() && row.properties.is_empty()
                                && row.registrations.iter().filter(|t| t.name != "printing").count() == 1,
                            "{} {} needs explicit occurrences alongside other declarations", row.name, tag.name
                        );
                        let key = crate::dsl::printed::single_key(row.kind, row.printed);
                        check_keys(row.name, tag.name, &[key], active);
                    } else if !tag.keys.is_empty() {
                        check_keys(row.name, tag.name, tag.keys, active);
                    }
                }
            }
            Mode::Vanilla => assert!(
                active.is_empty(),
                "{} declares vanilla but has {active:?}",
                row.name
            ),
            Mode::Keywords => assert!(
                !active.is_empty()
                    && active.iter().all(|&(key, binding)| {
                        binding == "generated_cards"
                            && (key.starts_with("Keyword/") || key.starts_with("Static/"))
                    }),
                "{} has non-keyword rules",
                row.name
            ),
            Mode::Shared(name) => {
                let source = declarations.get(name).unwrap_or_else(|| {
                    panic!("{} references missing printing {name}", row.name)
                });
                let bindings = owners.get(name).unwrap_or_else(|| {
                    panic!("{} references {name} without active bindings", row.name)
                });
                row.check_shared(source, active, bindings);
            }
            Mode::Intrinsic => row.check_intrinsic(active),
            Mode::FromText => row.check_text(card, slots, active, &selected),
        }
    }
}

impl Row {
    fn check_text(
        &self, card: &Card, slots: &crate::catalog::Slots, active: &[(&str, &str)],
        selected: &HashMap<&str, &str>,
    ) {
        let mut explicit = BTreeSet::new();
        for tag in self.registrations.iter().filter(|tag| tag.name != "printing") {
            assert_ne!(tag.selector, "single", "{} {} needs explicit occurrences alongside from_text", self.name, tag.name);
            let owned: Vec<_> = active.iter().filter_map(|&(key, binding)| (binding == tag.name).then_some(key)).collect();
            let keys = if tag.keys.is_empty() { owned.as_slice() } else { tag.keys };
            assert!(!keys.is_empty(), "{} {} has no owned occurrence", self.name, tag.name);
            check_keys(self.name, tag.name, keys, active);
            for &key in keys {
                assert!(explicit.insert(key), "{}#{key} has two explicit owners", self.name);
            }
        }
        let mut derived = false;
        for &(key, binding) in active {
            if self.companion(key, binding) {
                continue;
            }
            let occurrence = format!("{}#{key}", self.name);
            let clause = selected.get(occurrence.as_str()).copied().unwrap_or_default();
            let grammar = crate::catalog::text_rule(card, slots, binding, key, clause);
            if explicit.contains(key) {
                assert!(!grammar, "{occurrence} has explicit and text-derived owners");
                continue;
            }
            assert!(grammar, "{occurrence} requires an explicit rule for {binding}");
            derived = true;
        }
        assert!(derived, "{} has no text-derived instruction", self.name);
    }

    fn companion(&self, key: &str, binding: &str) -> bool {
        use crate::dsl::traits::Property;
        match binding {
            "generated_cards" => !self.keywords.is_empty() && key.starts_with("Keyword/"),
            "affinity_bonus" => self
                .properties
                .iter()
                .any(|p| matches!(p, Property::Provides(_))),
            _ => false,
        }
    }

    fn check_shared(&self, source: &Row, active: &[(&str, &str)], source_owners: &[(&str, &str)]) {
        assert!(
            matches!(source.mode, Mode::Body) && self.kind == source.kind,
            "{} requires an explicit {} rule on {}",
            self.name,
            self.kind,
            source.name
        );
        let same = self.printed == source.printed;
        assert!(
            same || (!self.keywords.is_empty()
                && self
                    .printed
                    .split_once("\n\n")
                    .is_some_and(|(_, rest)| rest == source.printed)),
            "{} no longer shares the text of {}",
            self.name,
            source.name
        );
        let shared: Vec<_> = active
            .iter()
            .copied()
            .filter(|&(key, binding)| same || !self.companion(key, binding))
            .collect();
        assert!(
            !shared.is_empty() && shared == source_owners,
            "{} no longer shares the bindings of {}",
            self.name,
            source.name
        );
    }

    fn check_intrinsic(&self, active: &[(&str, &str)]) {
        use crate::dsl::traits::Property::*;
        let mut expected = BTreeSet::new();
        for property in self.properties {
            expected.insert(match property {
                Provides(_) => "affinity_bonus",
                BearerMovement(_) => "artifact_ability",
                SummonUnderground | SummonUnderwater => "required_cast_region",
                CastFromCemetery if self.properties.contains(&SummonUnderground) => {
                    "required_cast_region"
                }
                CastFromCemetery => "casts_minion_from_cemetery",
                CantAttackSites => "printed_keywords",
                MagicProtected | CantBeDefended | CantDefend | CantDefendEver | CantIntercept => {
                    "generated_cards"
                }
                _ => panic!("{} requires a rule body for {property:?}", self.name),
            });
        }
        if !self.keywords.is_empty() && !expected.contains("printed_keywords") {
            expected.insert("generated_cards");
        }
        let actual = active
            .iter()
            .map(|&(_, binding)| binding)
            .collect::<BTreeSet<_>>();
        assert_eq!(actual, expected, "{} has non-intrinsic rules", self.name);
    }
}

fn headers(source: &str, printed: &HashMap<String, &str>) -> String {
    let mut output = String::new();
    let mut docs = String::new();
    for line in source.split_inclusive('\n') {
        if line.starts_with("    ///") {
            docs.push_str(line);
            continue;
        }
        if let Some((symbol, _)) = line.strip_prefix("    ").and_then(|s| s.split_once(' '))
            && let Some(text) = printed.get(symbol)
        {
            for printed_line in text.lines() {
                output.push_str("    ///");
                if !printed_line.is_empty() {
                    output.push(' ');
                    output.push_str(printed_line);
                }
                output.push('\n');
            }
        } else {
            output.push_str(&docs);
        }
        output.push_str(line);
        docs.clear();
    }
    output.push_str(&docs);
    output
}

pub(crate) fn refresh_headers(root: &Path, cards: &[Card]) {
    let printed = cards
        .iter()
        .map(|card| (book::symbol(&card.name), card.text.as_str()))
        .collect();
    for kind in ["artifact", "aura", "avatar", "magic", "minion", "site"] {
        let path = root.join(format!("codegen/dsl/cards/{kind}.rs"));
        let source = fs::read_to_string(&path).unwrap();
        crate::publish(path, headers(&source, &printed), false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_keys_allow_reordering_but_require_exact_ownership() {
        let owners = [("Cast/0", "payment"), ("Cast/1", "payment"), ("Kill/0", "kill_rule")];
        check_keys("Test", "payments", &["Cast/1", "Cast/0"], &owners);
        for keys in [&["Cast/1"][..], &["Cast/2", "Cast/0"], &["Cast/0", "Kill/0"]] {
            assert!(std::panic::catch_unwind(|| check_keys("Test", "payments", keys, &owners)).is_err());
        }
    }

    #[test]
    #[should_panic(expected = "Test#Cast/0 repeated by payments")]
    fn duplicate_evidence_cannot_mask_a_missing_clause() {
        check_keys("Test", "payments", &["Cast/0", "Cast/0"], &[("Cast/0", "payment")]);
    }

    #[test]
    #[should_panic(expected = "Test#EndOfTurn/0 requires a start turn hook")]
    fn turn_trigger_evidence_requires_the_right_phase() {
        check_keys("Test", "start_turn_policy", &["EndOfTurn/0"], &[("EndOfTurn/0", "start_turn_policy")]);
    }

    #[test]
    fn refresh_is_a_noop_for_reviewed_declarations() {
        let printed = ALL
            .iter()
            .flat_map(|group| group.iter())
            .map(|row| (book::symbol(row.name), row.printed))
            .collect();
        for kind in ["artifact", "aura", "avatar", "magic", "minion", "site"] {
            let path =
                Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("codegen/dsl/cards/{kind}.rs"));
            let source = fs::read_to_string(path).unwrap();
            assert!(
                headers(&source, &printed) == source,
                "refresh changed {kind}"
            );
        }
    }

    #[test]
    fn refresh_preserves_blank_lines_indentation_and_operands() {
        let text = "Airborne\n\n Tap → Draw a spell.";
        let source = "    /// old\n    Wizard {\n        spell => 1;\n    },\n";
        let printed = HashMap::from([("Wizard".into(), text)]);
        let updated = headers(source, &printed);
        assert_eq!(
            updated,
            "    /// Airborne\n    ///\n    ///  Tap → Draw a spell.\n    Wizard {\n        spell => 1;\n    },\n"
        );
        assert_eq!(headers(&updated, &printed), updated);
    }

    #[test]
    #[should_panic(expected = "Wizard printed text drift at line 3")]
    fn header_drift_identifies_the_first_changed_line() {
        Row {
            name: "Wizard",
            printed: "",
            registrations: &[],
            kind: "Minion",
            properties: &[],
            header: &[" Airborne", "", " Draw two spells."],
            keywords: &[],
            mode: Mode::Body,
        }
        .check_header("Airborne\n\nDraw a spell.");
    }

    fn declaration(name: &str) -> &'static Row {
        ALL.iter()
            .flat_map(|group| group.iter())
            .find(|r| r.name == name)
            .unwrap()
    }

    fn check_printing(name: &str, key: &str, binding: &str) {
        let card = crate::catalogue()
            .into_iter()
            .find(|c| c.name == name)
            .unwrap();
        let row = Ability {
            card: card.name.clone(),
            kind: card.kind.clone(),
            printed_cost: None,
            thresholds: [0; 4],
            printed_keywords: 0,
            key: key.into(),
            binding: binding.into(),
            program: String::new(),
            consumer: String::new(),
            checkpoint: String::new(),
            tests: String::new(),
            coverage: Coverage::Conservative,
            terms: vec![],
        };
        check_bindings(&[row], &[card], &[Default::default()], &[]);
    }

    #[test]
    #[should_panic(expected = "Riptide has a rule body without active bindings")]
    fn a_registered_body_needs_an_active_binding() {
        let card = crate::catalogue().into_iter().find(|c| c.name == "Riptide").unwrap();
        check_bindings(&[], &[card], &[Default::default()], &[]);
    }

    #[test]
    #[should_panic(expected = "declares vanilla")]
    fn vanilla_cannot_hide_a_handler() {
        check_printing("Amazon Warriors", "Static/0", "aura_behavior");
    }

    #[test]
    #[should_panic(expected = "has non-keyword rules")]
    fn a_carry_instruction_is_not_a_keyword_even_when_it_uses_the_same_binding() {
        check_printing("Pit Vipers", "Carry/0", "generated_cards");
    }

    #[test]
    #[should_panic(expected = "requires an explicit rule")]
    fn from_text_cannot_hide_an_extra_handler() {
        check_printing("Apprentice Wizard", "Trigger/0", "aura_duration");
    }

    #[test]
    #[should_panic(expected = "no text-derived instruction")]
    fn a_keyword_alone_does_not_satisfy_from_text() {
        check_printing("Apprentice Wizard", "Keyword/0", "generated_cards");
    }

    #[test]
    #[should_panic(expected = "no longer shares the text")]
    fn matching_bindings_cannot_hide_different_printed_instructions() {
        let rules = [("Genesis/0", "site_genesis")];
        declaration("Accursed Tower").check_shared(declaration("Arid Desert"), &rules, &rules);
    }

    #[test]
    #[should_panic(expected = "Magic Missiles references Firebolts without active bindings")]
    fn missing_shared_owner_reports_both_printings() {
        check_printing("Magic Missiles", "Cast/0", "shot_rule");
    }

    #[test]
    #[should_panic(expected = "no longer shares the bindings")]
    fn matching_text_cannot_hide_a_missing_shared_instruction() {
        declaration("Magic Missiles").check_shared(
            declaration("Firebolts"),
            &[],
            &[("Cast/0", "shot_rule")],
        );
    }

    #[test]
    #[should_panic(expected = "non-intrinsic rules")]
    fn intrinsic_properties_cannot_hide_an_extra_handler() {
        declaration("Blacksmith Family").check_intrinsic(&[
            ("Static/0", "affinity_bonus"),
            ("Activated/0", "unit_activated"),
        ]);
    }

    #[test]
    fn grammar_uses_the_selected_trigger_not_a_draw_elsewhere_on_the_card() {
        let cards = crate::catalogue();
        let wizard = cards.iter().find(|c| c.name == "Apprentice Wizard").unwrap();
        let slots = crate::catalog::instructions(wizard);
        let accepts = |key, clause| crate::catalog::text_rule(wizard, &slots, "CARD_IR", key, clause);
        assert!(accepts("Genesis/0", "Draw a spell."));
        assert!(accepts("Genesis/1", "Genesis → Draw a spell."));
        assert!(!accepts("Genesis/0", "Spellcaster"));
        assert!(!accepts("Genesis/0", "Draw a site."));
        assert!(!accepts("Deathrite/0", "Draw a spell."));
        assert!(!accepts("EndOfTurn/0", "Genesis → Draw a spell."));
    }

    #[test]
    fn mixed_draw_and_activation_require_disjoint_owners() {
        use crate::dsl::cards::{PrintedKeyword, Tag, declaration};
        let mut card = crate::catalogue().into_iter().find(|c| c.name == "Apprentice Wizard").unwrap();
        let line = book::MaidenMotherCrone::TEXT.lines().nth(2).unwrap();
        card.name = "Compound".into();
        card.text.push_str("\n\n");
        card.text.push_str(line);
        let slots = crate::catalog::instructions(&card);
        let row = Row {
            name: "Compound", printed: "", kind: "Minion", properties: &[], header: &[],
            keywords: &[PrintedKeyword::Spellcaster],
            registrations: &[Tag::unit_activated],
            mode: declaration!({ keywords [Spellcaster]; from_text; unit_activated => (); }),
        };
        assert!(matches!(row.mode, Mode::FromText));
        let mut selection = HashMap::from([
            ("Compound#Keyword/0", "Spellcaster"),
            ("Compound#Genesis/0", "Genesis → Draw a spell."),
            ("Compound#Ability/0", line),
        ]);
        let mut evidence = crate::effects::ProgramEvidence::default();
        let (_, draw) = crate::effects::grammar_draw(&card, crate::declarations::DrawHook::Genesis).unwrap();
        evidence.hooks[1].push(format!("{draw:?}"));
        evidence.operations[1].push(draw);
        let ledger = [("Keyword", "Native"), ("Genesis", "Program"), ("Ability", "Native")].map(|(hook, route)| {
            crate::catalog::Clause {
                card: &card.name, hook, route, ordinal: "0",
                clause: selection[format!("Compound#{hook}/0").as_str()],
                ..Default::default()
            }
        });
        let projection = crate::catalog::project(
            std::slice::from_ref(&card), std::slice::from_ref(&slots), ledger, &[], &[evidence],
        );
        let active: Vec<_> = projection.rows.iter().map(|r| (r.key.as_str(), r.binding.as_str())).collect();
        assert_eq!(active, [("Keyword/0", "generated_cards"), ("Genesis/0", "CARD_IR"), ("Ability/0", "unit_activated")]);
        let check = |bindings: &[(&str, &str)], selection: &HashMap<&str, &str>| {
            row.check_text(&card, &slots, bindings, selection);
        };
        check(&active, &selection);
        assert!(std::panic::catch_unwind(|| check(&active[..2], &selection)).is_err());
        assert!(std::panic::catch_unwind(|| check(&active[2..], &selection)).is_err());
        selection.insert("Compound#Genesis/0", line);
        assert!(std::panic::catch_unwind(|| check(&active, &selection)).is_err());
    }

    #[test]
    fn a_registered_spell_is_not_a_grammar_rule() {
        let cards = crate::catalogue();
        let card = cards.iter().find(|c| c.name == "Firebolts").unwrap();
        assert!(!crate::catalog::text_rule(
            card,
            &Default::default(),
            "shot_rule", "Cast/0", &card.text
        ));
    }
}
