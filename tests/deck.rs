use GameFormat::*;
use sorcery_engine::{
    deck::{CopyRule, DeckViolation::*, DeckZone::*},
    session::*,
};

fn id(name: &str) -> CardId {
    card_by_name(name).unwrap()
}
fn pack() -> DeckSpec {
    DeckSpec {
        avatar: id("Magician"),
        spellbook: vec![id("Grey Wolves"); 60],
        atlas: vec![],
        collection: vec![],
    }
}
fn row(zone: DeckZone, name: &str, quantity: usize) -> DeckEntry {
    DeckEntry {
        zone,
        card: id(name),
        quantity,
    }
}

#[test]
fn registration_is_checked_before_deal_and_partial_lists_are_explicit() {
    let mut legal = pack();
    legal.spellbook[0] = id("Valley");
    let mut short = legal.clone();
    short.spellbook.pop();
    let config = GameConfig {
        references: [None; 2],
        decks: [legal, short],
        format: Constructed,
        tournament: Default::default(),
        first_player: Player::P0,
        seed: 42,
    };
    assert_eq!(
        config.validate(),
        Err(SetupError::IllegalDeck {
            seat: Player::P1,
            violations: vec![TooFew(Spellbook, 59, 60)]
        })
    );
    assert!(config.clone().deal().is_err());
    assert!(Session::new(config.clone()).is_err());
    assert!(Session::for_study(config.clone()).is_ok());
    #[cfg(feature = "serde")]
    assert!(Session::recording(config, "test").is_err());
}

#[test]
fn reported_failures_are_ordered_and_unknown_ids_never_index_the_catalogue() {
    let mut deck = pack();
    deck.atlas.push(id("Bosk Troll"));
    deck.spellbook[0] = id("Sorcerer");
    deck.collection = vec![CardId(u16::MAX), id("Bruin"), id("Treasure Map")];
    assert_eq!(
        deck.validate(Constructed).unwrap_err(),
        vec![
            TooMany(Atlas, 1, 0),
            WrongZone(Spellbook, id("Sorcerer")),
            WrongZone(Atlas, id("Bosk Troll")),
            UnknownCard(Collection, u16::MAX),
            Token(Collection, id("Bruin")),
            InvalidMark(Collection, id("Treasure Map"))
        ]
    );
    deck.avatar = CardId(u16::MAX);
    assert!(
        deck.validate(Constructed)
            .unwrap_err()
            .contains(&UnknownCard(Avatar, u16::MAX))
    );
}

#[test]
fn runeling_has_the_exceptional_copy_limit() {
    let mut deck = pack();
    deck.spellbook[..3].fill(id("Runeling"));
    assert_eq!(deck.validate(Constructed), Ok(()));
    deck.spellbook[3] = id("Runeling");
    assert_eq!(deck.validate(Constructed), Err(vec![Copies(id("Runeling"), CopyRule::Rarity, 4, 3)]));
}

#[test]
fn rubble_is_a_token_even_in_zones_that_accept_sites() {
    let rubble = id("Rubble");
    let mut deck = pack();
    deck.spellbook[0] = rubble;
    assert_eq!(deck.validate(Constructed), Err(vec![Token(Spellbook, rubble)]));
    deck.avatar = id("Sorcerer");
    deck.spellbook[0] = id("Grey Wolves");
    deck.atlas.push(rubble);
    assert!(deck.validate(Constructed).unwrap_err().contains(&Token(Atlas, rubble)));
}

#[test]
fn constructed_collection_and_copy_limits_are_independent() {
    let mut deck = pack();
    deck.collection = vec![id("Grey Wolves"); 11];
    assert_eq!(
        deck.validate(Constructed).unwrap_err(),
        vec![
            TooMany(Collection, 11, 10),
            Copies(id("Grey Wolves"), CopyRule::Rarity, 11, 4)
        ]
    );
    assert!(deck.validate(Casual).is_ok());
    deck.collection = vec![id("Valley"); 4];
    deck.spellbook.push(id("Valley"));
    assert_eq!(
        deck.validate(Constructed),
        Err(vec![Copies(id("Valley"), CopyRule::Rarity, 5, 4)])
    );
    deck.collection.pop();
    assert!(deck.validate(Constructed).is_ok());
}

#[test]
fn counted_rows_use_the_registered_avatar_and_merge_split_stacks() {
    let mut entries = [
        row(Avatar, "Magician", 1),
        row(Spellbook, "Grey Wolves", 60),
        row(Spellbook, "Valley", 2),
        row(Spellbook, "Valley", 3),
    ];
    assert_eq!(
        validate_entries(Constructed, &entries),
        Err(vec![Copies(id("Valley"), CopyRule::Rarity, 5, 4)])
    );
    entries[3].quantity = 2;
    assert!(validate_entries(Constructed, &entries).is_ok());
    entries[0].quantity = 2;
    assert!(
        validate_entries(Constructed, &entries)
            .unwrap_err()
            .contains(&AvatarCount(2))
    );
    entries[0].quantity = 0;
    assert!(
        validate_entries(Constructed, &entries)
            .unwrap_err()
            .contains(&AvatarCount(0))
    );
}

#[test]
fn limited_and_avatar_specific_rules() {
    let mut deck = DeckSpec {
        avatar: id("Sorcerer"),
        spellbook: vec![id("Bosk Troll"); 24],
        atlas: vec![id("Valley"); 12],
        collection: vec![id("Valley"); 11],
    };
    assert!(deck.validate(Limited).is_ok());
    deck.avatar = id("Pathfinder");
    assert!(deck.validate(Constructed).unwrap_err().contains(&Copies(
        id("Valley"),
        CopyRule::Atlas,
        12,
        1
    )));
    deck.avatar = id("Duplicator");
    deck.spellbook = vec![id("Golden Dawn")];
    assert!(
        deck.validate(Constructed)
            .unwrap_err()
            .contains(&IncompletePair(id("Golden Dawn")))
    );
    deck.spellbook.push(id("Golden Dawn"));
    assert!(
        !deck
            .validate(Constructed)
            .unwrap_err()
            .contains(&IncompletePair(id("Golden Dawn")))
    );
    deck.avatar = id("Seeker");
    deck.atlas = sorcery_engine::generated_cards::CARDS
        .iter()
        .filter(|d| !d.is_token && d.card_type == sorcery_engine::cards::CardType::Site)
        .take(30)
        .map(|d| CardId(d.id))
        .collect();
    deck.collection.clear();
    deck.spellbook = vec![id("Relentless Crowd"); 56];
    deck.spellbook.extend([id("Treasure Map [X=A1]"); 3]);
    deck.spellbook.push(id("Treasure Map [X=E4]"));
    assert!(deck.validate(Constructed).is_ok());
    deck.avatar = id("Sorcerer");
    assert_eq!(deck.validate(Constructed).unwrap_err().len(), 1);
}

#[test]
fn study_and_limited_share_mark_validation_without_constructed_caps() {
    let mut deck = pack();
    deck.spellbook = vec![id("Treasure Map [X=A1]"); 24];
    assert!(deck.validate_setup().is_ok());
    assert!(deck.validate(Limited).is_ok());
    assert!(deck.validate_marks().is_err());
    deck.collection.push(id("Treasure Map"));
    assert!(deck.validate_setup().is_err());
    assert!(
        deck.validate(Limited)
            .unwrap_err()
            .contains(&InvalidMark(Collection, id("Treasure Map")))
    );
    let config = GameConfig {
        references: [None; 2],
        decks: [pack(), deck],
        first_player: Player::P0,
        seed: 1,
        format: Limited,
        tournament: Default::default(),
    };
    assert!(matches!(
        config.deal_for_study(),
        Err(SetupError::InvalidDeck { seat: Player::P1, .. })
    ));
}

#[test]
fn registration_identity_preserves_zones_marks_and_multiplicity_without_reordering() {
    let mut deck = pack();
    let first = id("Treasure Map [X=A1]");
    let last = id("Treasure Map [X=E4]");
    assert_eq!(first, last);
    assert_ne!(first.registered(), last.registered());
    for c in [first, last, id("Grey Wolves")] {
        assert_eq!(id(&c.registered().to_string()).registered(), c.registered());
    }
    deck.spellbook = vec![last, first];
    let key = deck.registration_key();
    assert_eq!(deck.spellbook[0].registered(), last.registered());
    deck.spellbook.reverse();
    assert_eq!(deck.registration_key(), key);
    deck.spellbook[0] = last;
    assert_ne!(deck.registration_key(), key);
    deck.spellbook[0] = first;
    deck.collection.push(deck.spellbook.pop().unwrap());
    assert_ne!(deck.registration_key(), key);
    let with_collection = deck.registration_key();
    deck.collection.clear();
    assert_ne!(deck.registration_key(), with_collection);
}

#[test]
fn constructed_collection_treats_avatars_as_unique_even_when_printed_elite() {
    use sorcery_engine::{
        cards::Rarity,
        deck::{Copies as Counts, DeckRules},
    };

    let druid = id("Druid");
    assert_eq!(druid.def().rarity, Rarity::Elite);
    let mut deck = pack();
    deck.collection.extend([druid, id("Sorcerer")]);
    deck.validate(Constructed).unwrap();
    deck.collection.push(druid);
    let expected = Copies(druid, CopyRule::Rarity, 2, 1);
    assert_eq!(deck.validate(Constructed), Err(vec![expected]));
    assert_eq!(
        expected.to_string(),
        "Druid · Unique limit of 1 (2 copies)."
    );
    assert!(deck.validate(Limited).is_ok());
    assert!(deck.validate(Casual).is_ok());

    for avatar in ["Imposter", "Duplicator"] {
        let rules = DeckRules::constructed(Some(id(avatar)));
        let allowed = |collection| {
            rules.within_limits(
                druid,
                Counts {
                    collection,
                    ..Counts::default()
                },
            )
        };
        assert!(allowed(1));
        assert!(!allowed(2));
    }
}

#[test]
fn duplicator_collection_rules_follow_format_while_preserving_main_pile_pairs() {
    use sorcery_engine::{
        cards::{CardType, Rarity},
        deck::{Copies as Counts, DeckRules},
        generated_cards::CARDS,
    };

    let duplicator = id("Duplicator");
    let wolves = id("Grey Wolves");
    let unique_spell = id("Golden Dawn");
    assert_eq!(unique_spell.def().rarity, Rarity::Unique);

    // Build a legal Duplicator main deck (30 Unique spell pairs = 60, 15 Unique site pairs = 30).
    let plain_unique = |c: &sorcery_engine::cards::CardDef| {
        !c.is_token
            && c.rarity == Rarity::Unique
            && DeckSpec {
                avatar: duplicator,
                spellbook: vec![CardId(c.id)],
                atlas: vec![],
                collection: vec![],
            }
            .validate_setup()
            .is_ok()
    };
    let unique_spells: Vec<CardId> = CARDS
        .iter()
        .filter(|c| plain_unique(c) && !matches!(c.card_type, CardType::Avatar | CardType::Site))
        .take(30)
        .map(|c| CardId(c.id))
        .collect();
    let unique_sites: Vec<CardId> = CARDS
        .iter()
        .filter(|c| plain_unique(c) && c.card_type == CardType::Site)
        .take(15)
        .map(|c| CardId(c.id))
        .collect();
    let mut spellbook = Vec::with_capacity(60);
    for &c in &unique_spells {
        spellbook.push(c);
        spellbook.push(c);
    }
    let mut atlas = Vec::with_capacity(30);
    for &c in &unique_sites {
        atlas.push(c);
        atlas.push(c);
    }
    let main_unique = unique_spells[0];

    // 1. Incremental builder edits (`DeckRules::for_format` + `within_limits` / `check` / `incomplete_pair`).
    let five_wolves = Counts {
        collection: 5,
        ..Counts::default()
    };
    let matching_unique = Counts {
        spellbook: 2,
        collection: 1,
        ..Counts::default()
    };
    let single_unique = Counts {
        spellbook: 1,
        ..Counts::default()
    };
    let non_unique_in_main = Counts {
        spellbook: 1,
        ..Counts::default()
    };
    for format in [Constructed, Casual, Limited] {
        let rules = DeckRules::for_format(format, Some(duplicator));
        let expect_collection_allowed = format != Constructed;
        assert_eq!(
            rules.check(wolves, five_wolves, CopyRule::Collection).is_none(),
            expect_collection_allowed,
            "Collection rule applicability for {format:?}"
        );
        assert_eq!(
            rules.within_limits(wolves, five_wolves),
            expect_collection_allowed,
            "5 Grey Wolves in Collection for {format:?}"
        );
        assert_eq!(
            rules.within_limits(main_unique, matching_unique),
            expect_collection_allowed,
            "matching Unique in Collection for {format:?}"
        );
        // Main-pile pairing restriction holds in every format.
        assert!(rules.incomplete_pair(unique_spell, single_unique));
        assert!(!rules.within_limits(wolves, non_unique_in_main));
    }

    // 2. Final registration (`DeckSpec::validate` and `validate_entries`).
    let mut deck = DeckSpec {
        avatar: duplicator,
        spellbook,
        atlas,
        collection: vec![wolves; 5],
    };
    deck.collection.push(main_unique);
    assert_eq!(
        deck.validate(Constructed),
        Err(vec![
            Copies(main_unique, CopyRule::Collection, 1, 0),
            Copies(wolves, CopyRule::Collection, 5, 4),
        ])
    );
    assert!(deck.validate(Casual).is_ok());
    assert!(deck.validate(Limited).is_ok());

    // Main-pile pairing still fails final registration in Casual and Limited.
    let mut broken_pair = deck.clone();
    broken_pair.spellbook.pop();
    for format in [Constructed, Casual, Limited] {
        assert!(
            broken_pair
                .validate(format)
                .unwrap_err()
                .contains(&IncompletePair(*unique_spells.last().unwrap())),
            "incomplete pair must fail in {format:?}"
        );
    }
    let mut non_unique_main = deck;
    non_unique_main.spellbook.push(wolves);
    for format in [Constructed, Casual, Limited] {
        assert!(
            non_unique_main
                .validate(format)
                .unwrap_err()
                .contains(&Copies(wolves, CopyRule::Pair, 1, 0)),
            "non-Unique in main pile must fail in {format:?}"
        );
    }
}

#[test]
fn checked_indices_preserve_catalogue_identity_and_reject_truncation() {
    use sorcery_engine::{cards::UnknownCardId, generated_cards::CARDS};

    for (index, def) in CARDS.iter().enumerate() {
        let card = CardId::try_from(index).unwrap();
        assert_eq!(usize::from(card.0), index);
        assert_eq!(CardId::try_from(def.id), Ok(card));
        assert_eq!(card.try_def().unwrap().id, def.id);
    }
    for index in [CARDS.len(), usize::from(u16::MAX) + 1, usize::MAX] {
        assert_eq!(CardId::try_from(index), Err(UnknownCardId(index)));
    }
    assert_eq!(
        CardId::try_from(u16::MAX),
        Err(UnknownCardId(usize::from(u16::MAX)))
    );
    assert!(CardId(u16::MAX).try_def().is_none());
}

#[test]
fn typed_registration_marks_agree_with_labels_and_reject_invalid_placements() {
    use sorcery_engine::cards::{CardMark, MarkError, UnknownCardId};

    let map = id("Treasure Map");
    let first = CardMark::try_from(*b"A1").unwrap();
    let last = CardMark::try_from(19u8).unwrap();
    assert_eq!(last, CardMark::try_from(*b"E4").unwrap());
    let marked = map.with_mark(first).unwrap();
    assert_eq!(marked.marked_square(), Some(0));
    assert_eq!(
        marked.with_mark(last).unwrap().registered(),
        id("Treasure Map [X=E4]").registered()
    );
    assert_eq!(map.marked_square(), None);
    for label in ["A0", "E5", "F1", "a1", "A", "A10", "C2"] {
        assert!(card_by_name(&format!("Treasure Map [X={label}]")).is_none());
    }
    assert_eq!(CardMark::try_from(*b"F1"), Err(MarkError::InvalidCoordinate));
    assert_eq!(CardMark::try_from(20u8), Err(MarkError::InvalidCoordinate));
    assert_eq!(
        map.with_mark(CardMark::try_from(*b"C2").unwrap()),
        Err(MarkError::CenterColumn)
    );
    assert_eq!(id("Grey Wolves").with_mark(first), Err(MarkError::NotMarkable));
    assert_eq!(
        CardId(u16::MAX).with_mark(first),
        Err(MarkError::UnknownCard(UnknownCardId(usize::from(u16::MAX))))
    );
}
