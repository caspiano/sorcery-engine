/// The printed word "target" enables visibility checks and enemy Ward.
/// Both variants retain the same subject predicate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ecs-replay", derive(serde::Serialize))]
pub enum Selection<T> {
    Choose(T),
    Target(T),
}

impl<T: Copy> Selection<T> {
    pub fn subject(self) -> T {
        match self {
            Self::Choose(subject) | Self::Target(subject) => subject,
        }
    }

    pub fn targeted(self) -> bool {
        matches!(self, Self::Target(_))
    }
}
