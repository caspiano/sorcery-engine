//! One reviewed declaration per printing, with explicit rule ownership.
use crate::dsl::{
    book,
    traits::{Element::*, Property::*, Row},
};
#[path = "authoring.rs"]
mod authoring;
#[path = "keywords.rs"]
mod keywords;
pub(super) use keywords::PrintedKeyword;
pub(crate) use authoring::Mode;
pub(crate) use authoring::{check_bindings, refresh_headers};

macro_rules! declaration {
    (vanilla) => { Mode::Vanilla };
    (from_text) => { Mode::FromText };
    ({ intrinsic $list:tt; }) => { Mode::Intrinsic };
    ({ intrinsic $list:tt; keywords $kw:tt; }) => { Mode::Intrinsic };
    ({ $(intrinsic $list:tt;)? $(keywords $kw:tt;)? from_text; $($tag:ident => $operand:expr;)* }) => { Mode::FromText };
    ({ intrinsic $list:tt; $($tag:ident => $operand:expr;)+ }) => { Mode::Body };
    ({ intrinsic $list:tt; keywords $kw:tt; $($tag:ident => $operand:expr;)+ }) => { Mode::Body };
    (shared($source:ident)) => { Mode::Shared(book::$source::NAME) };
    ({ keywords $list:tt; }) => { Mode::Keywords };
    ({ keywords $list:tt; shared($source:ident); }) => { declaration!(shared($source)) };
    ({ keywords $list:tt; $($tag:ident => $operand:expr;)+ }) => { Mode::Body };
    ({ $($tag:ident => $operand:expr;)+ }) => { Mode::Body };
    ($($other:tt)*) => { compile_error!("expected a body, = vanilla, = from_text or = shared(Source)") };
}

#[cfg(test)]
pub(super) use declaration;

// Intrinsics are metadata on the printing and do not consume a paragraph.
// Site trap families already imply the disguise and damage-trap flag.
macro_rules! properties {
    ($family:ident intrinsic [$($property:expr),+]; $($rest:tt)*) => { &[$($property),+] };
    (Site damage_traps;) => { &[Trap] };
    (Site movement_trap;) => { &[Trap] };
    (Site trap_rule;) => { &[Trap] };
    (Site shot_trigger;) => { &[Trap] };
    ($($rest:tt)*) => { &[] };
}
macro_rules! keywords {
    (intrinsic $list:tt; $($rest:tt)*) => { keywords!($($rest)*) };
    (keywords [$($keyword:ident $(($amount:expr))?),+]; $($rest:tt)*) => {
        &[$(PrintedKeyword::$keyword $(($amount))?),+]
    };
    ($($rest:tt)*) => { &[] };
}
macro_rules! paragraph_offset {
    (intrinsic $($rest:ident)*) => { 1 };
    ($($rest:ident)*) => { 0 };
}
pub(crate) use paragraph_offset;

// Select text from the catalogue snapshot. Paragraph order comes from the
// declaration itself, including the keyword clause when it owns a paragraph.
macro_rules! source {
    ($family:ident $symbol:ident $tag:ident) => { $crate::dsl::book::$symbol::TEXT };
    ($family:ident $symbol:ident $tag:ident paragraph) => {
        $crate::dsl::cards::$family!(@paragraph $symbol $tag)
    };
    ($family:ident $symbol:ident $tag:ident opening) => {
        $crate::dsl::printed::opening($crate::dsl::book::$symbol::TEXT)
    };
    ($family:ident $symbol:ident $tag:ident closing) => {
        $crate::dsl::printed::closing($crate::dsl::book::$symbol::TEXT)
    };
    ($family:ident $symbol:ident $tag:ident first_sentence) => {
        $crate::dsl::printed::sentences($crate::dsl::book::$symbol::TEXT).0
    };
    ($family:ident $symbol:ident $tag:ident second_sentence) => {
        $crate::dsl::printed::sentences($crate::dsl::book::$symbol::TEXT).1
    };
}
pub(crate) use source;

macro_rules! grid_cell {
    (.) => { (0i16, false) };
    (@) => { (0i16, true) };
    ([$n:literal]) => { ($n, true) };
    ($n:literal) => { ($n, false) };
}
pub(crate) use grid_cell;

macro_rules! grid_rows {
    // Split on `;` into bracketed rows
    (@split [$($done:tt)*] [$($cur:tt)*] ; $($rest:tt)*) => {
        $crate::dsl::cards::grid_rows!(@split [$($done)* [$($cur)*]] [] $($rest)*)
    };
    (@split [$($done:tt)*] [$($cur:tt)*] $tok:tt $($rest:tt)*) => {
        $crate::dsl::cards::grid_rows!(@split [$($done)*] [$($cur)* $tok] $($rest)*)
    };
    (@split [$([$($cell:tt)+])+] []) => {{
        const RAW: &[&[(i16, bool)]] = &[$(&[$($crate::dsl::cards::grid_cell!($cell)),+]),+];
        const ROWS: &[&[i16]] = &[$(&[$($crate::dsl::cards::grid_cell!($cell).0),+]),+];
        const ORIGIN: (usize, usize) = {
            let width = RAW[0].len();
            let mut found = None;
            let mut r = 0;
            while r < RAW.len() {
                assert!(RAW[r].len() == width, "grid! rows must have equal length");
                let mut c = 0;
                while c < RAW[r].len() {
                    if RAW[r][c].1 {
                        assert!(found.is_none(), "grid! must have exactly one origin (@ or [N])");
                        found = Some((r, c));
                    }
                    c += 1;
                }
                r += 1;
            }
            match found {
                Some(pos) => pos,
                None => panic!("grid! requires an origin marker (@ or [N])"),
            }
        };
        $crate::catalog::core_plans::Grid { rows: ROWS, origin: ORIGIN }
    }};
}
pub(crate) use grid_rows;

macro_rules! grid {
    ($($tokens:tt)+) => {
        $crate::dsl::cards::grid_rows!(@split [] [] $($tokens)+)
    };
}
pub(crate) use grid;

// Preserve the existing compiler column types while moving registration out
// of the cards. Each selector derives its own kind, name and instruction.
macro_rules! operand {
    ($family:ident $symbol:ident sequence => $value:expr) => {
        sequence!($family $symbol $value)
    };
    ($family:ident $symbol:ident on_cast => $value:expr) => {
        sequence!($family $symbol $value)
    };
    ($family:ident $symbol:ident on_genesis => $value:expr) => {
        sequence!($family $symbol $value)
    };
    ($family:ident $symbol:ident $tag:ident : text => $value:expr) => {{
        let () = $value;
        $crate::dsl::book::$symbol::TEXT
    }};
    (Site $symbol:ident mill.scenario($scenario:literal) => $count:expr) => {
        GenesisMill {
            card: $crate::dsl::book::$symbol::NAME, printed: $crate::dsl::book::$symbol::TEXT,
            ordinal: 0, count: $count, scenario: $scenario,
        }
    };
    (Minion $symbol:ident damage_site.scenario($scenario:literal) => $amount:expr) => {
        EndTurnSiteDamage {
            card: $crate::dsl::book::$symbol::NAME, printed: $crate::dsl::book::$symbol::TEXT,
            ordinal: 0, amount: $amount, scenario: $scenario,
        }
    };
    (Minion $symbol:ident end_turn_area.scenario($scenario:literal).to($subject:expr) => $amount:expr) => {
        EndTurnAreaDamage {
            card: $crate::dsl::book::$symbol::NAME, printed: $crate::dsl::book::$symbol::TEXT,
            ordinal: 0, amount: $amount, subject: $subject, scenario: $scenario,
        }
    };
    ($family:ident $symbol:ident rule_permissions : named => $value:expr) => {
        (stringify!($family), $crate::dsl::book::$symbol::NAME, $crate::dsl::book::$symbol::TEXT, $value)
    };
    ($family:ident $symbol:ident $tag:ident : named => $value:expr) => {
        $crate::dsl::printed::named($crate::dsl::book::$symbol::NAME).when($crate::dsl::book::$symbol::TEXT).apply($value)
    };
    ($family:ident $symbol:ident $tag:ident : pattern => $value:expr) => {
        ($value, $crate::dsl::book::$symbol::TEXT)
    };
    ($family:ident $symbol:ident unlimited_spells : paragraph => $value:expr) => {
        { let () = $value;
          named($crate::dsl::book::$symbol::NAME).apply($crate::dsl::cards::source!($family $symbol unlimited_spells paragraph)) }
    };
    ($family:ident $symbol:ident carried_by_beast : paragraph => $value:expr) => {
        { let () = $value;
          (stringify!($family), $crate::dsl::cards::source!($family $symbol carried_by_beast paragraph)) }
    };
    ($family:ident $symbol:ident genesis_counted_draw => $value:expr) => {
        GenesisCountedDraw {
            kind: stringify!($family),
            instruction: $crate::dsl::book::$symbol::TEXT,
            rule: $value,
        }
    };
    ($family:ident $symbol:ident $tag:ident : turn $(($part:ident))? $(.occurrence($key:literal))? => $value:expr) => {
        (stringify!($family), TurnText::line($crate::dsl::cards::source!($family $symbol $tag $($part)?))
            $(.occurrence($crate::dsl::book::$symbol::TEXT, $key))?, $value)
    };
    ($family:ident $symbol:ident $tag:ident : hook $(($part:ident))? .at($timing:ident) => $value:expr) => {
        $crate::dsl::printed::whole(stringify!($family), $crate::dsl::cards::source!($family $symbol $tag $($part)?))
            .at($timing).perform($value)
    };
    ($family:ident $symbol:ident immediate_magic .$selection:ident $args:tt => $value:expr) => {
        instruction($crate::dsl::book::$symbol::TEXT).$selection $args .immediate($value)
    };
    ($family:ident $symbol:ident conditional_keywords : instruction $(($part:ident))? .when($condition:expr) => $value:expr) => {
        instruction($crate::dsl::cards::source!($family $symbol conditional_keywords $($part)?))
            .when($condition).grant($value)
    };
    ($family:ident $symbol:ident cast_rules $(: $part:ident)? => $value:expr) => {
        instruction($crate::dsl::cards::source!($family $symbol cast_rules $($part)?)).apply($value)
    };
    ($family:ident $symbol:ident summon_rules $(: $part:ident)? => $value:expr) => {
        instruction($crate::dsl::cards::source!($family $symbol summon_rules $($part)?)).apply($value)
    };
    ($family:ident $symbol:ident site_drain => $value:expr) => {
        default_selector(stringify!($family), $crate::dsl::book::$symbol::TEXT).apply($value as &[Operand])
    };
    ($family:ident $symbol:ident $tag:ident : instruction $(($part:ident))? $(.$method:ident $args:tt)* => $value:expr) => {
        instruction($crate::dsl::cards::source!($family $symbol $tag $($part)?)) $(.$method $args)* .apply($value)
    };
    ($family:ident $symbol:ident $tag:ident => $value:expr) => {
        default_selector(stringify!($family), $crate::dsl::book::$symbol::TEXT).with_tag(stringify!($tag)).apply($value)
    };
    ($family:ident $symbol:ident $tag:ident $(: $part:ident)? $(.$method:ident $args:tt)* => $value:expr) => {
        $crate::dsl::printed::whole(stringify!($family), $crate::dsl::cards::source!($family $symbol $tag $($part)?))
            $(.$method $args)* .apply($value)
    };
}
pub(crate) use operand;

// Keep explicit evidence keys as data for ownership checks. These checks
// never parse the selector text displayed in the inventory.
macro_rules! evidence_keys {
    (clauses($keys:expr)) => { $keys };
    (occurrence($key:literal)) => { &[$key] };
    ($method:ident $args:tt $($rest:tt)*) => { evidence_keys!($($rest)*) };
    () => { &[] };
}

// Keep operands in their family’s scope. Each printing kind exports one flat
// visitor, so a new card only needs its declaration in this file’s child modules.
macro_rules! printings {
    ($family:ident; $(
        $(#[doc = $doc:literal])* $symbol:ident
        $(with $first:ident $params:tt $(.$correction:ident $arguments:tt)*)?
        $(= $mode:ident $(($reference:ident))?)? $({
            $($tag:ident $([$($keyword:ident $(($amount:expr))?),+])? $(($source:ident))?
                $($(: $selector:ident $(($line:ident))?)? $(.$method:ident $args:tt)* => $operand:expr)?;)+
    })?),* $(,)?) => {
        pub(super) const ROWS: &[Row] = &[$(
            Row {
                name: book::$symbol::NAME,
                registrations: &[
                    $(Tag::printing.selected(stringify!($first $params $(.$correction $arguments)*), &[]),)?
                    $($($(
                        Tag::$tag.selected(
                            stringify!($($selector $(($line))?)? $(.$method $args)*),
                            evidence_keys!($($method $args)*),
                        ),
                    )?)+)?
                ],
                printed: book::$symbol::TEXT,
                kind: stringify!($family),
                properties: properties!($family $($($tag $([$($keyword $(($amount))?),+])?;)+)?),
                header: &[$($doc),*],
                keywords: keywords!($($($tag $([$($keyword $(($amount))?),+])?;)+)?),
                mode: declaration!($($mode $(($reference))?)? $({
                    $($tag $([$($keyword),+])? $(($source))? $(=> $operand)?;)+
                })?),
            },
        )*];
        // A local constant per operand makes duplicate tags fail at the second
        // declaration. Tag checks that exactly one family owns each spelling.
        $($(
            const _: () = {
                $($(
                    #[allow(dead_code, non_upper_case_globals)]
                    const $tag: () = {
                        let _ = stringify!($operand);
                    };
                )?)+
            };
        )?)*
        macro_rules! $family {
            ($visit:ident) => {
                $(
                    $($visit!(printing, $symbol, (printing(stringify!($family), $crate::dsl::book::$symbol::NAME)
                        .$first $params $(.$correction $arguments)*));)?
                    $($(
                        $($visit!($tag, $symbol, ({
                            // References to the printing itself follow its declaration.
                            #[allow(unused_imports)]
                            use $crate::dsl::book::$symbol as this;
                            $crate::dsl::cards::operand!($family $symbol $tag $(: $selector $(($line))?)? $(.$method $args)* => $operand)
                        }));)?
                    )+)?
                )*
            };
            $($(
                (@paragraph $symbol $slot:ident) => {{
                    #[allow(non_camel_case_types, dead_code)]
                    enum Slot { $($tag,)+ Count }
                    let skip = $crate::dsl::cards::paragraph_offset!($($tag)+);
                    $crate::dsl::printed::paragraph(
                        $crate::dsl::book::$symbol::TEXT, Slot::$slot as usize - skip, Slot::Count as usize - skip
                    )
                }};
            )?)*
        }
        pub(crate) use $family;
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

pub(crate) use artifact::Artifact;
pub(crate) use aura::Aura;
pub(crate) use avatar::Avatar;
pub(crate) use magic::Magic;
pub(crate) use minion::Minion;
pub(crate) use site::Site;

macro_rules! each {
    ($visit:ident) => {
        $crate::dsl::cards::Artifact!($visit);
        $crate::dsl::cards::Aura!($visit);
        $crate::dsl::cards::Avatar!($visit);
        $crate::dsl::cards::Magic!($visit);
        $crate::dsl::cards::Minion!($visit);
        $crate::dsl::cards::Site!($visit);
    }
}
pub(crate) use each;

// A tag must be registered exactly once, even when several cards use it.
#[derive(Clone, Copy)]
pub(crate) struct Tag {
    pub name: &'static str,
    pub selector: &'static str,
    pub keys: &'static [&'static str],
    pub owner: &'static str,
    pub table: &'static str,
    pub rust_type: fn() -> &'static str,
}

impl Tag {
    const fn selected(mut self, selector: &'static str, keys: &'static [&'static str]) -> Self {
        self.keys = keys;
        if !selector.is_empty() {
            self.selector = selector;
        }
        self
    }
}

// Compute exact array sizes first, then fill the same typed slices as the old
// family modules. Keep extra grammar patterns outside the printing declarations.
// A family can accept several tag spellings and share one output table.
macro_rules! register {
    (@$default:ident; $($vis:vis $name:ident: $ty:ty => $tag:ident $(| $alias:ident)* $(+ [$($extra:expr,)+])?;)+) => {
        #[allow(non_upper_case_globals)]
        impl $crate::dsl::cards::Tag {
            $(
                pub(crate) const $tag: Self = Self {
                    name: stringify!($tag),
                    selector: stringify!($default),
                    keys: &[],
                    owner: module_path!(),
                    table: stringify!($name),
                    rust_type: std::any::type_name::<$ty>,
                };
                $(pub(crate) const $alias: Self = Self { name: stringify!($alias), ..Self::$tag };)*
            )+
        }

        #[allow(non_camel_case_types)]
        struct Tables<$($name),+> { $($tag: $name),+ }

        struct Counts { $($tag: usize),+ }
        const SIZES: Counts = {
            let mut counts = Counts { $($tag: 0),+ };
            macro_rules! count {
                $(
                    ($tag, $symbol:ident, $value:tt) => { counts.$tag += 1; };
                    $(($alias, $symbol:ident, $value:tt) => { counts.$tag += 1; };)*
                )+
                ($other:ident, $symbol:ident, $value:tt) => {};
            }
            $crate::dsl::cards::each!(count);
            $($($(let _ = stringify!($extra); counts.$tag += 1;)+)?)+
            counts
        };
        const TABLES: Tables<$([$ty; SIZES.$tag]),+> = {
            #[allow(unused_imports)]
            use $crate::dsl::printed::$default as default_selector;
            let mut tables: Tables<$(Option<[$ty; SIZES.$tag]>),+> = Tables { $($tag: None),+ };
            let mut next = Counts { $($tag: 0),+ };
            macro_rules! append {
                ($field:ident, $value:expr) => {{
                    // Inline const supports non-Copy operands. Every slot is filled below.
                    if tables.$field.is_none() {
                        tables.$field = Some([const { $value }; SIZES.$field]);
                    }
                    let values = tables.$field.as_mut().unwrap();
                    values[next.$field] = $value;
                    next.$field += 1;
                }};
            }
            macro_rules! visit {
                $(
                    ($tag, $symbol:ident, $value:tt) => { append!($tag, $value); };
                    $(($alias, $symbol:ident, $value:tt) => { append!($tag, $value); };)*
                )+
                ($other:ident, $symbol:ident, $value:tt) => {};
            }
            $crate::dsl::cards::each!(visit);
            $($($(append!($tag, $extra);)+)?)+
            $(assert!(next.$tag == SIZES.$tag);)+
            Tables { $($tag: tables.$tag.unwrap()),+ }
        };
        $($vis const $name: &[$ty] = &TABLES.$tag;)+
    };
    (@$default:ident; $($invalid:tt)*) => { compile_error!("invalid family registration") };
    ($($rows:tt)*) => { $crate::dsl::cards::register!(@whole; $($rows)*); };
}
pub(crate) use register;
