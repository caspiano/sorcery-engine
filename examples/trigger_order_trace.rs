// Compile the production queue directly to exercise its crate-private API.
#[allow(dead_code)]
#[path = "../src/turn/order.rs"]
mod turn_order;

use std::io;
use turn_order::TriggerOrder;

fn main() {
    for line in io::stdin().lines() {
        let line = line.unwrap();
        let (ids, ops) = line.split_once('/').unwrap();
        let mut order = TriggerOrder::<u8, 4>::default();
        for id in ids.bytes() {
            order.push(id - b'0');
        }
        print!("{line}");
        for op in ops.bytes() {
            match op {
                b'f' => print!(" {}", order.complete_if_forced()),
                b'n' => match order.next_declared() {
                    Some(id) => print!(" {id}"),
                    None => print!(" empty"),
                },
                digit => match order.choose(|&id| id == digit - b'0') {
                    Ok(()) => print!(" ok"),
                    Err(_) => print!(" invalid"),
                },
            }
        }
        let declared: Vec<_> = std::iter::from_fn(|| order.next_declared()).collect();
        println!(" {:?} {declared:?}", order.remaining());
    }
}
