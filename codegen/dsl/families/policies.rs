//! Each family keeps its declaration order. Cross-kind families stay together.
use super::*;
#[path = "policies/artifact.rs"]
mod artifact;
pub(crate) use artifact::*;
#[path = "policies/aura.rs"]
mod aura;
pub(crate) use aura::*;
#[path = "policies/avatar.rs"]
mod avatar;
pub(crate) use avatar::*;
#[path = "policies/magic.rs"]
mod magic;
pub(crate) use magic::*;
#[path = "policies/minion.rs"]
mod minion;
pub(crate) use minion::*;
#[path = "policies/shared.rs"]
mod shared;
pub(crate) use shared::*;
#[path = "policies/site.rs"]
mod site;
pub(crate) use site::*;

pub(super) fn owners() -> Owners {
    let mut owners = Owners::new();
    artifact::index(&mut owners);
    aura::index(&mut owners);
    avatar::index(&mut owners);
    magic::index(&mut owners);
    minion::index(&mut owners);
    shared::index(&mut owners);
    site::index(&mut owners);
    owners
}
