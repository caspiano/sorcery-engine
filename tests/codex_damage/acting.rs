//! Codex, Interact, Stealth and Drop. Which units an activation is an action of.
//! Every activation has a row, so a new one has to say whose ability it is.
use super::*;
use sorcery_engine::effects::conjure_artifact_for;
use sorcery_engine::engine::{Activation, LaunchCost, PullApartSource, SiteTarget, SummonSource};
use std::collections::BTreeSet;

type Pick = Box<dyn Fn(&Action) -> bool>;

/// An offered action, the units that act and the units that are only involved.
struct Deed {
    pick: Pick,
    acts: Vec<u16>,
    idle: Vec<u16>,
    stays_stealthed: bool,
}

fn deed(pick: impl Fn(&Action) -> bool + 'static, acts: &[u16], idle: &[u16]) -> Deed {
    Deed { pick: Box::new(pick), acts: acts.to_vec(), idle: idle.to_vec(), stays_stealthed: false }
}

fn with(source: u16, ability: fn(&Activation) -> bool) -> impl Fn(&Action) -> bool {
    move |action| matches!(action, Action::ActivateAbility { source_id, ability: chosen } if *source_id == source && ability(chosen))
}

fn avatar(s: &GameState) -> u16 {
    s.players[0].avatar_unit_id
}

fn be(s: &mut GameState, name: &str) -> u16 {
    let id = avatar(s);
    get_mut(s, id).card = card(name);
    id
}

fn land(s: &mut GameState, name: &str, sq: u8) {
    s.sites[usize::from(sq)] = Some(Site::played(card(name), u8::from(sq >= 10), sq));
}

fn carry(s: &mut GameState, name: &str, bearer: u16) -> u16 {
    let at = *get(s, bearer);
    conjure_artifact_for(s, name, at.controller, at.sq, at.region, Some(bearer));
    s.artifacts.last().unwrap().id
}

fn printed(ability: &Activation) -> bool {
    matches!(ability, Activation::Printed { .. })
}

fn aims(ability: &Activation) -> bool {
    matches!(ability, Activation::Aim(_))
}

/// Alone with an artifact that it carries.
fn bearer(s: &mut GameState, name: &str) -> (u16, u16) {
    let id = minion(s, "Foot Soldier", 0, 7);
    let item = carry(s, name, id);
    (id, item)
}

fn transform(s: &mut GameState, form: &str, host: &str) -> Deed {
    land(s, "Spire", 3);
    land(s, "Pond", 4);
    land(s, "Pond", 5);
    let host = minion(s, host, 0, 7);
    s.players[0].hand = vec![card(form)];
    let me = avatar(s);
    deed(with(host, |a| matches!(a, Activation::TransformFromHand { .. })), &[], &[host, me])
}

fn settlers(s: &mut GameState, top: &str, ability: fn(&Activation) -> bool) -> Deed {
    let id = minion(s, "Frontier Settlers", 0, 6);
    s.players[0].atlas = vec![card(top)].into();
    let me = avatar(s);
    deed(with(id, ability), &[id], &[me])
}

fn crew(s: &mut GameState, name: &str) -> Deed {
    let (id, item) = bearer(s, name);
    let helper = minion(s, "Foot Soldier", 0, 7);
    let other = minion(s, "Foot Soldier", 0, 6);
    let enemy = minion(s, "Bosk Troll", 1, 12);
    s.players[0].hand = vec![card("Firebolts")];
    s.players[0].cemetery = vec![card("Bosk Troll")].into();
    deed(
        move |action| match action {
            Action::ActivateAbility { source_id, ability } if *source_id == item => match ability {
                Activation::LaunchAt { helper_id, sq, cost: LaunchCost::Discard | LaunchCost::Banish { .. }, .. } => {
                    *helper_id == helper && *sq == 12
                }
                Activation::WithUnit { unit_id, target_id } => *unit_id == helper && *target_id == enemy,
                _ => false,
            },
            _ => false,
        },
        &[id, helper],
        &[other],
    )
}

fn site_ability(s: &mut GameState, pick: impl Fn(&Action) -> bool + 'static) -> Deed {
    let me = avatar(s);
    deed(pick, &[me], &[])
}

type Row = (&'static str, fn(&mut GameState) -> Deed);

const ABILITIES: &[Row] = &[
    // The card in hand or in the cemetery has the ability.
    ("Sir Gareth", |s| transform(s, "Sir Gareth", "Castle Servants")),
    ("Slimy Mutants", |s| transform(s, "Slimy Mutants", "Coy Nixie")),
    ("Bearserker", |s| transform(s, "Bearserker", "Castle Servants")),
    ("Moon Clan Werewolf", |s| {
        let offering = minion(s, "Castle Servants", 0, 7);
        let other = minion(s, "Bosk Troll", 0, 7);
        s.players[0].hand = vec![card("Moon Clan Werewolf")];
        let me = avatar(s);
        deed(
            with(offering, |a| matches!(a, Activation::SacrificeToSummon { from: SummonSource::Hand, .. })),
            &[],
            &[other, me],
        )
    }),
    ("Bone Jumble", |s| {
        let skeleton = minion(s, "Skeleton", 0, 7);
        s.players[0].cemetery = vec![card("Bone Jumble")].into();
        let me = avatar(s);
        deed(
            with(skeleton, |a| matches!(a, Activation::SacrificeToSummon { from: SummonSource::Cemetery, .. })),
            &[],
            &[me],
        )
    }),
    ("Arctic Fox", |s| {
        let ally = minion(s, "Bosk Troll", 0, 7);
        s.players[0].cemetery = vec![card("Arctic Fox")].into();
        let me = avatar(s);
        deed(with(me, |a| matches!(a, Activation::BanishFromCemetery { .. })), &[], &[me, ally])
    }),
    // The artifact has the ability.
    ("Pile of Skulls", |s| {
        let (id, item) = bearer(s, "Pile of Skulls");
        s.players[0].cemetery = vec![card("Firebolts")].into();
        deed(with(item, |a| matches!(a, Activation::BanishFromCemetery { .. })), &[], &[id])
    }),
    ("Hemogoblet, filled", |s| {
        let (id, item) = bearer(s, "Hemogoblet");
        let offering = minion(s, "Bosk Troll", 0, 7);
        deed(
            move |action| *action == Action::activate(item, Activation::StorePower { unit_id: offering }),
            &[],
            &[id],
        )
    }),
    ("Hemogoblet, emptied", |s| {
        let (id, item) = bearer(s, "Hemogoblet");
        let offering = minion(s, "Bosk Troll", 0, 7);
        act(s, 0, Action::activate(item, Activation::StorePower { unit_id: offering }));
        s.turn += 2;
        deed(with(item, |a| matches!(a, Activation::SpendPower(_))), &[], &[id])
    }),
    ("Mix Aer", |s| {
        let (id, item) = bearer(s, "Mix Aer");
        deed(with(item, printed), &[], &[id])
    }),
    ("Wiccan Tools", |s| {
        let (id, item) = bearer(s, "Wiccan Tools");
        deed(with(item, printed), &[], &[id])
    }),
    ("Ferryman's Coin", |s| {
        let (id, item) = bearer(s, "Ferryman's Coin");
        deed(with(item, printed), &[], &[id])
    }),
    ("Toolbox", |s| {
        let (id, item) = bearer(s, "Toolbox");
        deed(with(item, printed), &[], &[id])
    }),
    ("Erik's Curiosa", |s| {
        let (id, item) = bearer(s, "Erik's Curiosa");
        s.players[0].collection = vec![card("Firebolts")].into();
        deed(with(item, printed), &[], &[id])
    }),
    // The artifact's ability, which two units tap to pay for.
    ("Payload Trebuchet", |s| crew(s, "Payload Trebuchet")),
    ("Corpse Catapult", |s| crew(s, "Corpse Catapult")),
    ("Siege Ballista", |s| crew(s, "Siege Ballista")),
    // The artifact gives the ability to its bearer.
    ("Love Potion", |s| {
        let (id, item) = bearer(s, "Love Potion");
        minion(s, "Bosk Troll", 1, 7);
        deed(with(item, printed), &[id], &[])
    }),
    ("Bull Whip", |s| {
        let (id, item) = bearer(s, "Bull Whip");
        let enemy = minion(s, "Bosk Troll", 1, 12);
        deed(
            move |action| matches!(action, Action::ActivateAbility { source_id, ability: Activation::Printed { target_unit, .. } }
                if *source_id == item && *target_unit == Some(enemy)),
            &[id],
            &[],
        )
    }),
    ("Pnakotic Manuscript", |s| {
        let me = avatar(s);
        let item = carry(s, "Pnakotic Manuscript", me);
        deed(with(item, printed), &[me], &[])
    }),
    ("Meat Hook", |s| {
        let (id, item) = bearer(s, "Meat Hook");
        deed(with(item, printed), &[id], &[])
    }),
    ("Silver Bullet", |s| {
        let (id, item) = bearer(s, "Silver Bullet");
        deed(with(item, printed), &[id], &[])
    }),
    ("Holy Water", |s| {
        let (id, item) = bearer(s, "Holy Water");
        deed(with(item, aims), &[id], &[])
    }),
    ("Rhongomyniad", |s| {
        let (id, item) = bearer(s, "Rhongomyniad");
        deed(with(item, aims), &[id], &[])
    }),
    ("Spear of Destiny", |s| {
        let (id, item) = bearer(s, "Spear of Destiny");
        minion(s, "Mountain Giant", 1, 12);
        deed(with(item, |a| matches!(a, Activation::UnitAt { .. })), &[id], &[])
    }),
    // The artifact gives the ability to each unit here.
    ("Battering Ram", |s| {
        let (id, item) = bearer(s, "Battering Ram");
        let user = minion(s, "Foot Soldier", 0, 7);
        conjure_artifact_for(s, "Black Obelisk", 1, 12, Region::Surface, None);
        deed(
            move |action| matches!(action, Action::ActivateAbility { source_id, ability: Activation::WithUnit { unit_id, .. } }
                if *source_id == item && *unit_id == user),
            &[user],
            &[id],
        )
    }),
    ("Rolling Boulder", |s| {
        let pusher = minion(s, "Foot Soldier", 0, 7);
        conjure_artifact_for(s, "Rolling Boulder", 0, 7, Region::Surface, None);
        let item = s.artifacts[0].id;
        deed(
            move |action| matches!(action, Action::ActivateAbility { source_id, ability: Activation::Push { pusher_id, .. } }
                if *source_id == item && *pusher_id == pusher),
            &[pusher],
            &[],
        )
    }),
    // Another card gives the ability to the unit.
    ("Salmon of Knowledge", |s| {
        land(s, "Pond", 7);
        let salmon = minion(s, "Salmon of Knowledge", 1, 7);
        let fisher = minion(s, "Bosk Troll", 0, 7);
        assert!(s.unit_index(salmon).is_some());
        deed(with(fisher, |a| matches!(a, Activation::TapForRoll { .. })), &[fisher], &[])
    }),
    ("Homecoming", |s| {
        let id = minion(s, "Bosk Troll", 0, 6);
        let other = minion(s, "Foot Soldier", 0, 6);
        s.players[0].hand = vec![card("Homecoming")];
        act(s, 0, Action::CastAura { hand_idx: 0, anchor_sq: 6 });
        deed(with(id, |a| matches!(a, Activation::TapForMana)), &[id], &[other])
    }),
    ("Seasoned Sellsword", |s| {
        let me = avatar(s);
        minion(s, "Seasoned Sellsword", 1, 1);
        s.players[0].hand = vec![card("Firebolts")];
        deed(with(me, |a| matches!(a, Activation::DiscardForControl { .. })), &[me], &[])
    }),
    ("Gargantula", |s| {
        let enemy = minion(s, "Bosk Troll", 1, 7);
        s.players[0].hand = vec![card("Gargantula")];
        act(s, 0, Action::CastMinion { hand_idx: 0, sq: 6, region: Region::Surface });
        act(s, 0, Action::ChooseEntity { entity_id: Some(enemy) });
        let rescuer = minion(s, "Foot Soldier", 0, 6);
        deed(with(rescuer, |a| matches!(a, Activation::FreeCaptive { .. })), &[rescuer], &[])
    }),
    ("Vivien the Enchantress", |s| {
        let vivien = minion(s, "Vivien the Enchantress", 0, 6);
        s.players[0].atlas.push(card("Valley"));
        let me = avatar(s);
        deed(with(vivien, |a| matches!(a, Activation::PlayOrDrawSite)), &[vivien], &[me])
    }),
    ("Vivien the Enchantress, as an Avatar of Water", |s| {
        let me = be(s, "Avatar of Water");
        land(s, "Pond", 0);
        let vivien = minion(s, "Vivien the Enchantress", 0, 7);
        deed(with(vivien, |a| matches!(a, Activation::FloodAndTeleport { .. })), &[vivien], &[me])
    }),
    ("Vivien the Enchantress, as a Lavamancer", |s| {
        let me = be(s, "Lavamancer");
        land(s, "Molten Maar", 3);
        land(s, "Molten Maar", 4);
        s.sites[9] = None;
        let vivien = minion(s, "Vivien the Enchantress", 0, 7);
        deed(with(vivien, |a| matches!(a, Activation::PullApart { .. })), &[vivien], &[me])
    }),
    // The unit's own ability.
    ("Queen Guinevere", |s| {
        let queen = minion(s, "Queen Guinevere", 0, 7);
        let knight = minion(s, "Foot Soldier", 0, 7);
        get_mut(s, knight).tapped = true;
        deed(with(queen, printed), &[queen], &[knight])
    }),
    ("Book Burners", |s| {
        let id = minion(s, "Book Burners", 0, 7);
        s.players[0].cemetery = vec![card("Firebolts")].into();
        let me = avatar(s);
        deed(with(id, |a| matches!(a, Activation::BanishFromCemetery { .. })), &[id], &[me])
    }),
    ("Stiff-pitch Witch", |s| {
        let id = minion(s, "Stiff-pitch Witch", 0, 7);
        s.players[0].cemetery = vec![card("Brother Knight")].into();
        deed(with(id, |a| matches!(a, Activation::BanishAt { .. })), &[id], &[])
    }),
    ("Nimbus Jinn", |s| {
        let id = minion(s, "Nimbus Jinn", 0, 7);
        minion(s, "Bosk Troll", 1, 7);
        s.players[0].hand = vec![card("Firebolts")];
        deed(with(id, |a| matches!(a, Activation::Discard { .. })), &[id], &[])
    }),
    ("Pudge Butcher", |s| {
        let id = minion(s, "Pudge Butcher", 0, 7);
        deed(with(id, |a| matches!(a, Activation::LaunchProjectile)), &[id], &[])
    }),
    ("Druid", |s| {
        let me = be(s, "Druid");
        deed(with(me, |a| matches!(a, Activation::SummonCompanion)), &[me], &[])
    }),
    // "And stay Stealthed". It has still interacted.
    ("Sneak Thief", |s| {
        let thief = minion(s, "Sneak Thief", 0, 7);
        let victim = minion(s, "Foot Soldier", 1, 7);
        carry(s, "Meat Hook", victim);
        Deed {
            stays_stealthed: true,
            ..deed(with(thief, |a| matches!(a, Activation::StealArtifact { .. })), &[thief], &[])
        }
    }),
    ("Siege Giant", |s| {
        let giant = minion(s, "Siege Giant", 0, 7);
        let ally = minion(s, "Foot Soldier", 0, 7);
        deed(with(giant, |a| matches!(a, Activation::ThrowUnit { .. })), &[giant], &[ally])
    }),
    ("Ormund Harpooneers", |s| {
        land(s, "Stream", 8);
        let id = minion(s, "Ormund Harpooneers", 0, 7);
        minion(s, "Bosk Troll", 1, 8);
        deed(with(id, |a| matches!(a, Activation::PullUnit { .. })), &[id], &[])
    }),
    ("Assimilator Snail", |s| {
        let id = minion(s, "Assimilator Snail", 0, 7);
        s.players[0].cemetery = vec![card("Bosk Troll")].into();
        deed(with(id, |a| matches!(a, Activation::CopyDeadMinion { .. })), &[id], &[])
    }),
    ("Dragonlord", |s| {
        let me = be(s, "Dragonlord");
        assert!(sorcery_engine::catalog::borrowed_abilities::set_aside_dragon(s, 0, card("Ignis Rex")));
        for sq in 2..6 {
            land(s, "Molten Maar", sq);
        }
        deed(with(me, |a| matches!(a, Activation::BorrowSetAside)), &[me], &[])
    }),
    ("Imposter", |s| {
        let me = be(s, "Imposter");
        s.players[0].collection = vec![card("Geomancer")].into();
        deed(with(me, |a| matches!(a, Activation::BanishForAbilities { .. })), &[me], &[])
    }),
    ("Realm-Eater", |s| {
        let me = be(s, "Realm-Eater");
        get_mut(s, me).sq = 12;
        act(s, 0, Action::AttackSite { attacker_id: me, sq: 12 });
        finish(s);
        next_turn(s);
        deed(with(me, |a| matches!(a, Activation::DigestSite)), &[me], &[])
    }),
    ("Lord of Lies", |s| {
        let lord = minion(s, "Lord of Lies", 0, 7);
        minion(s, "Bosk Troll", 1, 12);
        minion(s, "Foot Soldier", 1, 12);
        deed(with(lord, |a| matches!(a, Activation::StartFight)), &[lord], &[])
    }),
    ("Ignis Rex", |s| {
        let rex = minion(s, "Ignis Rex", 0, 7);
        s.players[0].hand = vec![card("Firebolts")];
        deed(with(rex, |a| matches!(a, Activation::DiscardAt { sq: 12, .. })), &[rex], &[])
    }),
    ("Mover of Mountains", |s| {
        let id = minion(s, "Mover of Mountains", 0, 7);
        deed(with(id, |a| matches!(a, Activation::SwapSites { .. })), &[id], &[])
    }),
    ("Adept Illusionist", |s| {
        let id = minion(s, "Adept Illusionist", 0, 7);
        deed(with(id, |a| matches!(a, Activation::Search)), &[id], &[])
    }),
    ("Frontier Settlers", |s| {
        s.sites[5] = None;
        settlers(s, "Valley", |a| matches!(a, Activation::PlayAtlas { .. }))
    }),
    ("Frontier Settlers, in a rift", |s| {
        s.sites[9] = None;
        settlers(s, "Rift Valley", |a| matches!(a, Activation::PlayAtlasInRift { .. }))
    }),
    ("Pathfinder, with nowhere to play", |s| {
        let me = be(s, "Pathfinder");
        s.players[0].atlas = vec![card("Molten Maar")].into();
        deed(with(me, |a| matches!(a, Activation::RevealAtlas)), &[me], &[])
    }),
    ("Witch", |s| {
        let me = be(s, "Witch");
        deed(with(me, |a| matches!(a, Activation::ApplyPenalty { .. })), &[me], &[])
    }),
    ("Frozen Horror", |s| {
        let id = minion(s, "Frozen Horror", 0, 7);
        deed(with(id, |a| matches!(a, Activation::BreakStealth | Activation::Printed { .. })), &[id], &[])
    }),
    ("Asmodeus", |s| {
        let id = minion(s, "Asmodeus", 0, 7);
        deed(with(id, |a| matches!(a, Activation::BreakStealth)), &[id], &[])
    }),
    ("Cherubim", |s| {
        let id = minion(s, "Cherubim", 0, 7);
        deed(with(id, aims), &[id], &[])
    }),
    ("Far East Assassin", |s| {
        let id = minion(s, "Far East Assassin", 0, 7);
        carry(s, "Meat Hook", id);
        minion(s, "Bosk Troll", 1, 12);
        deed(with(id, |a| matches!(a, Activation::ThrowArtifact { .. })), &[id], &[])
    }),
    // Abilities with an action of their own.
    ("Sorcerer, drawing a site", |s| {
        s.players[0].atlas.push(card("Valley"));
        site_ability(s, |a| *a == Action::AvatarDrawSite)
    }),
    ("Sorcerer, playing a site", |s| {
        s.sites[7] = None;
        s.players[0].hand = vec![card("Valley")];
        site_ability(s, |a| matches!(a, Action::AvatarPlaySite { .. }))
    }),
    ("Pathfinder, playing a site", |s| {
        be(s, "Pathfinder");
        s.sites[1] = None;
        s.players[0].atlas = vec![card("Valley")].into();
        site_ability(s, |a| matches!(a, Action::AvatarPlayAtlasSite { .. }))
    }),
    ("Ersatz Platz", |s| {
        land(s, "Ersatz Platz", 7);
        s.players[0].collection = vec![card("Cornerstone")].into();
        site_ability(s, |a| matches!(a, Action::PlayCollectionSite { .. }))
    }),
    ("Mirror Realm", |s| {
        s.sites[7] = None;
        s.players[0].hand = vec![card("Mirror Realm")];
        site_ability(s, |a| matches!(a, Action::PlaySiteCopy { .. }))
    }),
    ("Rift Valley", |s| {
        s.sites[9] = None;
        s.players[0].hand = vec![card("Rift Valley")];
        site_ability(s, |a| matches!(a, Action::PullApart { source: PullApartSource::Site { .. }, .. }))
    }),
    ("Lavamancer", |s| {
        be(s, "Lavamancer");
        land(s, "Molten Maar", 3);
        land(s, "Molten Maar", 4);
        s.sites[9] = None;
        site_ability(s, |a| matches!(a, Action::PullApart { source: PullApartSource::Avatar, .. }))
    }),
    ("Avatar of Water", |s| {
        be(s, "Avatar of Water");
        land(s, "Pond", 0);
        site_ability(s, |a| matches!(a, Action::FloodAndTeleport { .. }))
    }),
    ("Waveshaper", |s| {
        let me = be(s, "Waveshaper");
        land(s, "Pond", 0);
        deed(with(me, printed), &[me], &[])
    }),
    ("Archimago", |s| {
        be(s, "Archimago");
        s.players[0].cemetery = vec![card("Firebolts"); 3].into();
        site_ability(s, |a| matches!(a, Action::CopyFromCemetery { .. }))
    }),
    ("Mephistopheles", |s| {
        be(s, "Mephistopheles");
        s.players[0].hand = vec![card("Accursed Albatross"), card("Vile Imp")];
        site_ability(s, |a| matches!(a, Action::SummonEvil { .. }))
    }),
    ("Tringh Constrictor", |s| {
        let id = minion(s, "Tringh Constrictor", 0, 7);
        minion(s, "Bosk Troll", 1, 7);
        deed(|a| matches!(a, Action::Constrict { .. }), &[id], &[])
    }),
    ("Kite Archer", |s| {
        let id = minion(s, "Kite Archer", 0, 7);
        deed(|a| matches!(a, Action::ShootRanged { .. }), &[id], &[])
    }),
    ("Fae City", |s| {
        land(s, "Fae City", 7);
        land(s, "Spire", 3);
        let faerie = minion(s, "Sling Pixies", 0, 7);
        let other = minion(s, "Sling Pixies", 0, 7);
        deed(
            move |a| matches!(a, Action::ActivateSite { sq: 7, target: SiteTarget::Aim { unit_id, .. } } if *unit_id == faerie),
            &[faerie],
            &[other],
        )
    }),
    ("Annual Fair", |s| {
        land(s, "Annual Fair", 7);
        let id = minion(s, "Foot Soldier", 0, 7);
        let me = avatar(s);
        deed(|a| matches!(a, Action::ActivateSite { sq: 7, .. }), &[], &[id, me])
    }),
];

/// One number for each activation. A new one needs a number and a row.
fn kind(ability: Activation) -> usize {
    match ability {
        Activation::TransformFromHand { .. } => 0,
        Activation::BanishFromCemetery { .. } => 1,
        Activation::BanishAt { .. } => 2,
        Activation::Discard { .. } => 3,
        Activation::LaunchAt { .. } => 4,
        Activation::StorePower { .. } => 5,
        Activation::SpendPower(_) => 6,
        Activation::TapForRoll { .. } => 7,
        Activation::LaunchProjectile => 8,
        Activation::SacrificeToSummon { .. } => 9,
        Activation::SummonCompanion => 10,
        Activation::StealArtifact { .. } => 11,
        Activation::ThrowUnit { .. } => 12,
        Activation::UnitAt { .. } => 13,
        Activation::WithUnit { .. } => 14,
        Activation::PullUnit { .. } => 15,
        Activation::CopyDeadMinion { .. } => 16,
        Activation::DiscardForControl { .. } => 17,
        Activation::BorrowSetAside => 18,
        Activation::BanishForAbilities { .. } => 19,
        Activation::DigestSite => 20,
        Activation::StartFight => 21,
        Activation::TapForMana => 22,
        Activation::DiscardAt { .. } => 23,
        Activation::SwapSites { .. } => 24,
        Activation::Printed { .. } => 25,
        Activation::Search => 26,
        Activation::PlayOrDrawSite => 27,
        Activation::PlayAtlas { .. } => 28,
        Activation::PlayAtlasInRift { .. } => 29,
        Activation::RevealAtlas => 30,
        Activation::Push { .. } => 31,
        Activation::ApplyPenalty { .. } => 32,
        Activation::FreeCaptive { .. } => 33,
        Activation::BreakStealth => 34,
        Activation::Aim(_) => 35,
        Activation::ThrowArtifact { .. } => 36,
        Activation::FloodAndTeleport { .. } => 37,
        Activation::PullApart { .. } => 38,
    }
}

const KINDS: usize = 39;

/// Whether the reply takes back an ability that isn't paid for yet.
fn takes_back(reply: &Action) -> bool {
    matches!(reply, Action::ChooseTarget { target_id: None } | Action::ChooseCemeteryCard { card: None })
}

/// Take the first choice until nothing is open, and go through with what was declared.
fn finish(s: &mut GameState) {
    for _ in 0..40 {
        if !s.has_pending_response() {
            return;
        }
        let (player, reply) = (0..2)
            .find_map(|player| {
                let replies = choices(s, player);
                let reply = replies.iter().find(|reply| !takes_back(reply)).or(replies.first())?;
                Some((player, *reply))
            })
            .expect("an open choice has a reply");
        apply_action_with::<false, _>(s, player, reply, &*CARDS, &mut vec![]).unwrap();
    }
    panic!("the choices don't end");
}

fn next_turn(s: &mut GameState) {
    for player in [0, 1] {
        act(s, player, Action::EndTurn);
        finish(s);
        let draw = choices(s, 1 - player)[0];
        act(s, 1 - player, draw);
        finish(s);
    }
}

fn can_drop(s: &GameState, id: u16) -> bool {
    choices(s, 0).iter().any(|action| {
        matches!(action, Action::Drop { unit_id, .. } | Action::DropCargo { unit_id, .. } if *unit_id == id)
    })
}

#[test]
fn only_the_unit_with_the_ability_or_tapped_for_it_acts() {
    let mut seen = BTreeSet::new();
    let mut wrong = Vec::new();
    for (name, set_up) in ABILITIES {
        let mut s = realm(0);
        s.gain_mana(0, 8);
        let Deed { pick, acts, idle, stays_stealthed } = set_up(&mut s);
        for &id in acts.iter().chain(&idle) {
            let unit = *get(&s, id);
            conjure_artifact_for(&mut s, "Amethyst Core", 0, unit.sq, unit.region, Some(id));
            get_mut(&mut s, id).stealth = !unit.is_avatar;
            assert!(can_drop(&s, id), "{name}: {} has nothing to drop", unit.card.def().name);
        }
        let action = choices(&s, 0).into_iter().find(|action| pick(action))
            .unwrap_or_else(|| panic!("{name}: no such action in {:?}", choices(&s, 0)));
        if let Action::ActivateAbility { ability, .. } = action {
            seen.insert(kind(ability));
        }
        act(&mut s, 0, action);
        finish(&mut s);
        for (ids, acted) in [(&acts, true), (&idle, false)] {
            for &id in ids {
                let unit = *get(&s, id);
                let stealth = !unit.is_avatar && (!acted || stays_stealthed);
                if can_drop(&s, id) == acted || unit.stealth != stealth {
                    wrong.push(format!(
                        "{name}: {} should have {}, drops {}, Stealth {}",
                        unit.card.def().name,
                        if acted { "acted" } else { "stayed out of it" },
                        can_drop(&s, id),
                        unit.stealth,
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    let missing: Vec<_> = (0..KINDS).filter(|kind| !seen.contains(kind)).collect();
    assert!(missing.is_empty(), "no row for the activations numbered {missing:?}");
}

// An ability is activated once it is paid for. Until then the player can take it back.
#[test]
fn an_ability_that_is_taken_back_is_not_an_action() {
    for name in ["Archimago", "Lord of Lies"] {
        let (_, set_up) = ABILITIES.iter().find(|(row, _)| *row == name).unwrap();
        for answers in 0..3 {
            let mut s = realm(0);
            let Deed { pick, acts, .. } = set_up(&mut s);
            let id = acts[0];
            carry(&mut s, "Amethyst Core", id);
            let minion = !get(&s, id).is_avatar;
            get_mut(&mut s, id).stealth = minion;
            let declare = choices(&s, 0).into_iter().find(|action| pick(action)).unwrap();
            act(&mut s, 0, declare);
            for _ in 0..answers {
                let replies = choices(&s, 0);
                if let Some(&reply) = replies.iter().find(|reply| !takes_back(reply)).filter(|_| replies.iter().any(takes_back)) {
                    act(&mut s, 0, reply);
                }
            }
            let Some(back) = choices(&s, 0).into_iter().find(takes_back) else {
                assert!((name, answers) == ("Lord of Lies", 2), "{name} can be taken back after {answers} answers");
                continue;
            };
            act(&mut s, 0, back);
            assert!(!s.has_pending_response(), "{name}");
            assert!(can_drop(&s, id), "{name} after {answers} answers");
            assert_eq!(get(&s, id).stealth, minion, "{name} after {answers} answers");
            assert!(choices(&s, 0).contains(&declare), "{name} can still use the ability");
        }
    }
}

// Codex, Drop and Turn Overview. The draw that starts a turn is the player's, not the Avatar's ability.
#[test]
fn the_draw_at_the_start_of_a_turn_is_not_an_action_of_the_avatar() {
    let mut s = realm(0);
    let me = avatar(&s);
    carry(&mut s, "Amethyst Core", me);
    next_turn(&mut s);
    assert!(!get(&s, me).tapped);
    assert!(can_drop(&s, me));
    act(&mut s, 0, Action::AvatarDrawSite);
    assert!(get(&s, me).tapped);
    assert!(!can_drop(&s, me));
}

// Codex, At Rest. A unit isn't at rest while its activated ability resolves, so a Basilisk that it
// drags here can't disable it before the fight. It is at rest again afterwards.
#[test]
fn a_unit_that_drags_a_basilisk_here_may_fight_it_on_arrival() {
    for name in ["Foot Soldier", "Pudge Butcher"] {
        let mut s = realm(0);
        let id = minion(&mut s, name, 0, 7);
        let basilisk = minion(&mut s, "Hillock Basilisk", 1, 8);
        let (source, ability): (_, fn(&Activation) -> bool) = if name == "Foot Soldier" {
            (carry(&mut s, "Meat Hook", id), printed)
        } else {
            (id, |a| matches!(a, Activation::LaunchProjectile))
        };
        let shoot = choices(&s, 0).into_iter().find(with(source, ability)).unwrap();
        act(&mut s, 0, shoot);
        act(&mut s, 0, Action::ChooseDirection { direction: sorcery_engine::grid::CardinalDirection::East });
        assert_eq!(get(&s, basilisk).sq, 7, "{name}");
        assert!(!get(&s, id).is_disabled(), "{name}");
        assert!(choices(&s, 0).contains(&Action::ChooseTarget { target_id: Some(basilisk) }), "{name} may fight");
        act(&mut s, 0, Action::ChooseTarget { target_id: None });
        assert!(get(&s, id).is_disabled(), "{name} is at rest again");
    }
}
