fn prevention_branches(s: &GameState, victim: u16) -> [GameState; 2] {
    use sorcery_engine::ecs::{observation::observe, snapshot::{attempt, capture}};
    use sorcery_engine::engine::DamagePrevention;
    let options = [DamagePrevention::Spend(sorcery_engine::engine::PreventionKind::Printed), DamagePrevention::Ward]
        .map(|effect| Action::ChooseDamagePrevention { unit_id: victim, effect });
    let snapshot = |s: &GameState| (capture(s), [0, 1].map(|p| observe(s, p.try_into().unwrap(), &registry())));
    assert_eq!(actions(s, 1), options);
    let mut refused = s.clone();
    let before = snapshot(s);
    let reply = attempt(&mut refused, 0, 0, options[0], &registry());
    assert_eq!(reply["result"]["variant"], "Refused");
    assert!(reply["random"].as_array().unwrap().is_empty());
    assert_eq!(snapshot(&refused), before);
    assert_eq!(actions(&refused, 1), options);
    options.map(|option| {
        let mut branch = s.clone();
        act(&mut branch, 1, option);
        assert_eq!(unit(&branch, victim).ward, option == options[0]);
        assert_eq!(unit(&branch, victim).damage, 0);
        assert!(!branch.has_pending_response());
        assert_eq!(branch.action_player(), 0);
        branch
    })
}
