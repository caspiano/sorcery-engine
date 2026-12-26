//! Intrinsic properties by printing. An empty row inherits only its printed
//! characteristics and composable abilities from the shared rule families.
use crate::dsl::{
    book,
    traits::{Element::*, Property::*, Row, Target as Domain, Timing::*},
};
use crate::operand::{Duration::*, Operand::*, Recipient::*, Subject::ChosenUnit};
use std::borrow::Cow;
// Each card exports its typed operands into the compiler module that owns
// that family. The selector always uses this declaration's catalogue symbol.
macro_rules! printings {
    ($family:ident; $($symbol:ident [$($property:expr),* $(,)?] $({
        $($tag:ident $(: $selector:ident($line:ident) $(.$method:ident $args:tt)*)? => $operand:expr;)+
    })?),* $(,)?) => {
        pub(super) const ROWS: &[Row] = &[$(
            Row { name: book::$symbol::NAME, kind: stringify!($family), properties: &[$($property),*] },
        )*];
        $($(
            #[deny(unused_macros, unused_macro_rules)]
            macro_rules! $symbol {
                $(($tag) => {
                    $( $selector($crate::dsl::book::$symbol::$line) $(.$method $args)* .apply )? ($operand)
                };)+
            }
            pub(crate) use $symbol;
        )?)*
    };
}
mod artifact;
mod aura;
mod avatar;
mod magic;
mod minion;
mod site;
pub(crate) const ALL: &[&[Row]] = &[
    artifact::ROWS,
    aura::ROWS,
    avatar::ROWS,
    magic::ROWS,
    minion::ROWS,
    site::ROWS,
];

pub(crate) use artifact::*;
pub(crate) use aura::*;
pub(crate) use avatar::*;
pub(crate) use magic::*;
pub(crate) use minion::*;
pub(crate) use site::*;
