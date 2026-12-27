use crate::dsl::cards;
use super::*;

cards::register! {
    pub ARTIFACT_RULES: (&str, &str, ArtifactAbilitySpec) => artifact;
}
