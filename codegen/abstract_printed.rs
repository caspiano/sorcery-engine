use super::super::{Printed, printed_attributes};
use super::*;
use sorcery_engine::cards::Keywords;

pub(super) fn project(t: &mut Vec<Term>, card: &Card, clause: &str) -> bool {
    use Printed::*;
    let Some(attrs) = printed_attributes(card, clause) else {
        // The only other routes into generated_cards are the four
        // independently validated cargo flags in core_plans.
        let bits = super::super::keywords(card);
        let flags = bits
            & (Keywords::CANT_DROP
                | Keywords::BLOCKS_CARRYING_HERE
                | Keywords::CARRIES_ALLIED_MINIONS
                | Keywords::CARRIES_ONE_ALLY);
        if flags.count_ones() != 1 {
            return false;
        }
        let rule = match flags {
            Keywords::CANT_DROP => write(Source, R::Cargo, Prevent).when("cannot drop this weapon"),
            Keywords::BLOCKS_CARRYING_HERE => write(Each, R::Cargo, Prevent)
                .at(Scope::Here)
                .when("artifacts cannot be carried"),
            Keywords::CARRIES_ALLIED_MINIONS => {
                write(Source, R::Cargo, Grant).when("any number of allied minions")
            }
            Keywords::CARRIES_ONE_ALLY => write(Source, R::Cargo, Grant).n(1).when("one ally"),
            _ => return false,
        };
        let mut rule = rule.until(Lifetime::Continuous);
        rule.printed_flag = Some(flags);
        t.push(rule);
        return true;
    };
    for attr in attrs {
        let start = t.len();
        if let Flag(mask) = attr
            && card.kind == "Minion"
            && project_entry_marks(t, Keywords(mask))
        {
            continue;
        }
        if !project_attribute(t, attr) {
            return false;
        }
        if let Flag(mask) = attr {
            for term in &mut t[start..] {
                term.printed_flag = Some(mask);
            }
        }
    }
    !t.is_empty()
}

fn project_entry_marks(terms: &mut Vec<Term>, keywords: Keywords) -> bool {
    let marks = keywords.entry_marks();
    for (set, resource) in [(marks.stealth, R::Stealth), (marks.ward, R::Ward)] {
        if set {
            let mut term = write(Source, resource, Set).when("entry");
            term.printed_flag = Some(keywords.0);
            term.exact_at = Some(ExactAt::UnitConstruction);
            terms.push(term);
        }
    }
    marks.stealth || marks.ward
}

fn project_attribute(t: &mut Vec<Term>, attr: Printed) -> bool {
    use Printed::*;
    let rule = match attr {
        Range(n) => write(Source, R::Range, Grant).n(n).when("ranged strike"),
        Movement(n) => write(Source, R::SelfMovement, Add).n(n),
        Flag(Keywords::AIRBORNE) => write(Source, R::Movement, Grant).when("Airborne"),
        Flag(Keywords::BURROWING) => write(Source, R::Region, Grant).when("Burrowing"),
        Flag(Keywords::SUBMERGE) => write(Source, R::Region, Grant).when("Submerge"),
        Flag(Keywords::VOIDWALK) => write(Source, R::Region, Grant).when("Voidwalk"),
        Flag(Keywords::CHARGE) => write(Source, R::Attack, Grant).when("Charge on entry"),
        Flag(Keywords::IMMOBILE) => write(Source, R::SelfMovement, Prevent).when("Immobile"),
        Flag(Keywords::LETHAL) => {
            write(Source, R::Keyword, Grant).when("Lethal on damage to minions")
        }
        Flag(Keywords::WARD) => {
            t.push(write(Source, R::Ward, Set).when("entry"));
            return true;
        }
        Flag(Keywords::LANCE) => write(Source, R::Attack, Grant).when("Lance"),
        Flag(Keywords::SPELLCASTER) => write(Source, R::Spellcasting, Grant)
            .when("printed Spellcaster, applicable element restrictions"),
        Flag(Keywords::WATERBOUND) => {
            write(Source, R::Movement, Prevent).when("Waterbound outside water")
        }
        Flag(Keywords::LANDBOUND) => {
            write(Source, R::Movement, Prevent).when("Landbound outside land")
        }
        Flag(Keywords::MAGIC_PROTECTED) => {
            t.push(
                write(Source, R::Targetable, Prevent)
                    .when("magic")
                    .until(Lifetime::Continuous),
            );
            write(Source, R::Damage, Prevent).when("magic")
        }
        Flag(Keywords::UNIT_CANT_DROP) => {
            write(Source, R::Cargo, Prevent).when("cannot drop artifacts")
        }
        Flag(Keywords::CANNOT_DEFEND) => write(Source, R::Defence, Prevent).when("cannot defend"),
        Flag(Keywords::CANNOT_MOVE_TO_DEFEND) => {
            write(Source, R::Defence, Prevent).when("cannot move to defend")
        }
        Flag(Keywords::CANNOT_BE_DEFENDED) => {
            write(Enemy, R::Defence, Prevent).when("against source's attacks on units")
        }
        Flag(Keywords::CANNOT_INTERCEPT) => write(Source, R::Intercept, Prevent),
        Flag(_) => return false,
    };
    t.push(rule.until(Lifetime::Continuous));
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn construction_assignments_compose_without_claiming_settlement() {
        for stealth in [false, true] {
            for ward in [false, true] {
                let flags = [(stealth, Keywords::STEALTH), (ward, Keywords::WARD)];
                let mut terms = Vec::new();
                let mut bits = Keywords::AIRBORNE;
                for (enabled, mask) in flags {
                    if enabled {
                        bits |= mask;
                        assert!(project_entry_marks(&mut terms, Keywords(mask)));
                    }
                }
                let marks = Keywords(bits).entry_marks();
                assert_eq!((marks.stealth, marks.ward), (stealth, ward));
                assert_eq!(terms.len(), usize::from(stealth) + usize::from(ward));
                for (enabled, resource) in [(stealth, R::Stealth), (ward, R::Ward)] {
                    assert_eq!(terms.iter().any(|t| t.op == Op::Write(resource, Set)
                        && t.exact_at == Some(ExactAt::UnitConstruction)), enabled);
                }
            }
        }
    }

    #[test]
    fn printed_numbers_and_flags_belong_to_their_occurrence() {
        let c:Card=serde_json::from_value(serde_json::json!({"name":"fixture","type":"Minion","text":"Ward, Ranged 2","keywords":{"ward":true,"ranged":2},"script":{}})).unwrap();
        let mut t = vec![];
        assert!(project(&mut t, &c, "Ranged 2"));
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].op, Op::Write(R::Range, Grant));
        assert_eq!(t[0].printed_flag, None);
        assert_eq!(t[0].quantity.unwrap().min, 2);
        t.clear();
        assert!(!project(&mut t, &c, "Ranged 3"));
        assert!(project(&mut t, &c, "Ward"));
        assert_eq!(t[0].op, Op::Write(R::Ward, Set));
        assert_eq!(t[0].printed_flag, Some(Keywords::WARD));
    }
}
