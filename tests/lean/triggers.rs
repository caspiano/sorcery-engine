// Compile the production queue directly to exercise its crate-private API.
#[allow(dead_code)]
#[path = "../../src/turn/order.rs"]
mod turn_order;

use turn_order::TriggerOrder;
use std::fmt::Write;

pub fn run(input: &str) -> String {
    let mut out = String::new();
    for line in input.lines() {
        let (ids, ops) = line.split_once('/').unwrap();
        let mut order = TriggerOrder::<u8, 4>::default();
        for id in ids.bytes() {
            order.push(id - b'0');
        }
        write!(out, "{line}").unwrap();
        for op in ops.bytes() {
            match op {
                b'f' => write!(out, " {}", order.complete_if_forced()).unwrap(),
                b'n' => match order.next_declared() {
                    Some(id) => write!(out, " {id}").unwrap(),
                    None => write!(out, " empty").unwrap(),
                },
                digit => match order.choose(|&id| id == digit - b'0') {
                    Ok(()) => write!(out, " ok").unwrap(),
                    Err(_) => write!(out, " invalid").unwrap(),
                },
            }
        }
        let declared: Vec<_> = std::iter::from_fn(|| order.next_declared()).collect();
        writeln!(out, " {:?} {declared:?}", order.remaining()).unwrap();
    }
    out
}
