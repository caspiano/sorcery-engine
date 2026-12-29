use crate::dsl::cards;
use super::*;
use ArtifactAbilitySpec::*;

cards::register! {
    pub ARTIFACT_RULES: (&str, &str, ArtifactAbilitySpec) => artifact;
}
