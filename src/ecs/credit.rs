//! Kill credit belongs to one settlement scan. Only marking a minion for
//! death commits the result, so replacements cannot award a kill.

#[derive(Clone, Copy, Debug, PartialOrd, Ord, PartialEq, Eq)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub(crate) enum Cause {
    Ability,
    Magic,
    Damage,
    RedirectDeathDraw,
}

#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub(crate) struct Credit(smallvec::SmallVec<[(Cause, u16, Option<u16>); 2]>);

impl Credit {
    #[cfg(feature = "ecs-replay")]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn record(&mut self, cause: Cause, source: Option<u16>, victim: Option<u16>) {
        if let Some(id) = source
            && !self.0.contains(&(cause, id, victim))
        {
            self.0.push((cause, id, victim));
        }
    }

    pub fn record_redirect_death_draw(&mut self, recipient: u16) {
        self.record(Cause::RedirectDeathDraw, Some(recipient), Some(recipient));
    }

    pub fn has_redirect_death_draw(&self, recipient: u16) -> bool {
        self.0.contains(&(Cause::RedirectDeathDraw, recipient, Some(recipient)))
    }

    pub fn killers(&self, victim: u16) -> impl Iterator<Item = u16> + Clone + '_ {
        let eligible = self.0.iter().filter(move |(cause, _, target)| {
            *cause != Cause::RedirectDeathDraw && target.is_none_or(|id| id == victim)
        });
        let highest = eligible.clone().map(|entry| entry.0).max();
        eligible.filter(move |entry| Some(entry.0) == highest).map(|entry| entry.1)
    }
}
