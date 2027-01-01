use super::*;

pub(super) fn project(t: &mut Vec<Term>, slots: &Slots, binding: &str, source: Option<&Bound>) -> Option<bool> {
    match binding {
        "entry_copy_rule" => {
            let Bound::Copy(rule) = source? else { return None };
            entry_copy(t, *rule)
        }
        "death_life_rule" => {
            let rule = slots.printed.death_life?.op;
            let (role, change) = if rule.heal_controller {
                (Controller, i32::from(rule.amount))
            } else {
                (Opponent, -i32::from(rule.amount))
            };
            t.extend([
                listen(Each, E::Death)
                    .at(Scope::Nearby)
                    .when("minion in artifact region"),
                read(Source, R::Existence, Present)
                    .when("artifact still present at trigger resolution"),
                write(role, R::Life, Add).n(change).at(Scope::Nearby),
            ]);
        }
        "unit_transport" => transport(t, slots.printed.unit_transport?.op),
        _ => return None,
    }
    Some(true)
}

fn entry_copy(t: &mut Vec<Term>, rule: d::EntryCopySpec) {
    use d::EntryCopySpec::*;
    let (role, subject, scope, branch) = match rule {
        NearbyMinion => (
            Selected,
            "legal nearby non-avatar minion in matching region",
            Scope::Nearby,
            Branch::Optional,
        ),
        EnemyMinion => (
            Enemy,
            "eligible enemy non-avatar minion",
            Scope::Realm,
            Branch::Always,
        ),
        CarriableArtifact => (
            Selected,
            "carriable artifact in realm",
            Scope::Realm,
            Branch::Optional,
        ),
    };
    t.extend([
        read(role, R::Type, Present)
            .when(subject)
            .at(scope)
            .branch(branch),
        choice(Controller).at(scope).branch(branch),
    ]);
    if rule == CarriableArtifact {
        t.extend([
            read(role, R::Location, Observe).when("artifact position follows bearer while carried"),
            write(role, R::Form, Replace)
                .when("artifact becomes entering minion")
                .branch(Branch::Success),
            write(role, R::Control, Set)
                .when("under caster's control")
                .branch(Branch::Success),
            emit(role, E::Transform).branch(Branch::Success),
        ]);
    } else {
        t.extend([
            read(role, R::Form, Observe).at(scope).when("copy source"),
            write(Source, R::Form, Replace)
                .when("basic copy of selected form")
                .branch(branch),
        ]);
        if rule == EnemyMinion {
            t.extend([
                write(Source, R::Keyword, Grant).when("Evil in copied form"),
                write(Source, R::Attack, Grant).when("strike first when fighting the copied enemy"),
            ]);
        }
    }
}

fn transport(t: &mut Vec<Term>, spec: d::UnitTransportSpec) {
    use d::UnitTransportSpec::*;
    let role = if matches!(spec, OneAnyMinion | AnyMinions) {
        Selected
    } else {
        Ally
    };
    let limit = if matches!(spec, AlliedMinions | AnyMinions) {
        None
    } else {
        Some(1)
    };
    t.extend([
        read(role, R::Type, Present).when("eligible minion other than carrier"),
        read(Source, R::Equipment, Observe).when("existing riders"),
        choice(Controller).branch(Branch::Optional),
    ]);
    if matches!(spec, OneWeakerAlliedMinion) {
        t.extend([
            read(Source, R::Power, Observe),
            read(role, R::Power, Observe).when("rider must be strictly weaker than carrier"),
        ]);
    }
    t.extend([
        write(Source, R::Equipment, Grant)
            .range(0, limit)
            .when("attach eligible minion riders"),
        listen(Source, E::Move).when("move carrier while transporting"),
        write(role, R::Location, Replace)
            .branch(Branch::PerItem)
            .when("rider follows carrier when legal"),
    ]);
    if matches!(spec, OneAnyMinion) {
        t.extend([
            write(role, R::Disabled, Set)
                .until(Lifetime::Continuous)
                .when("attached rider disabled"),
            write(Source, R::Movement, Prevent)
                .until(Lifetime::Continuous)
                .when("carrier has rider")
                .layer(Layer::Restriction),
        ]);
    }
}
