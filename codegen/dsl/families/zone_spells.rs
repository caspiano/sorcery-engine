//! Authoring surface. Printed text selects a reviewed declaration.
//! Engine instructions and evidence keys belong in the compiler.
use crate::dsl::{cards, printed::instruction, vocabulary::*};

cards::register! {
    pub(crate) LOOK_RULES: (&str, BottomRest) => look;
    pub(crate) SLEEP_RULES: (&str, SleepRule) => sleep + [
        (
            "An allied minion falls asleep and is disabled until hurt. At the start of your next turn, if it's still asleep, you may wake it up to search your spellbook for a card and put it into your hand. Shuffle if needed.",
            offer_wake(Allied(Minion), wake(Selected).then(
                search(YourSpellbook).take_one_into(YourHand).shuffle_after_pick(),
            )),
        ),
        (
            "An allied Spellcaster falls asleep and is disabled until hurt.",
            sleep(Allied(Spellcaster)),
        ),
        (
            "An allied minion falls asleep and is disabled until hurt.",
            sleep(Allied(Minion)),
        ),
        (
            "An allied Spellcaster falls asleep and is disabled until hurt. At the start of your next turn, if it's still asleep, you may wake it up.",
            offer_wake(Allied(Spellcaster), wake(Selected)),
        ),
        (
            "An allied minion falls asleep and is disabled until hurt. At the start of your next turn, if it's still asleep, you may wake it up.",
            offer_wake(Allied(Minion), wake(Selected)),
        ),
        (
            "An allied Spellcaster falls asleep and is disabled until hurt. At the start of your next turn, if it's still asleep, you may wake it up to search your spellbook for a minion and put it into your hand.",
            wake_to_find_minion(Allied(Spellcaster)),
        ),
        (
            "An allied minion falls asleep and is disabled until hurt. At the start of your next turn, if it's still asleep, you may wake it up to search your spellbook for a minion and put it into your hand.",
            wake_to_find_minion(Allied(Minion)),
        ),
    ];
}

const fn sleep(target: Allied) -> SleepRule {
    spell().choose(target).apply(Sleep.until(Hurt))
}
const fn offer_wake(target: Allied, action: Wake) -> SleepRule {
    let offer = at(StartOfYourNextTurn)
        .when(Selected.is(Asleep))
        .may(action);
    spell()
        .choose(target)
        .apply(Sleep.until(Hurt).on_applied(offer))
}
const fn wake_to_find_minion(target: Allied) -> SleepRule {
    let find_minion = search(YourSpellbook).minions().take_one_into(YourHand);
    offer_wake(target, wake(Selected).then(find_minion))
}
