#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShotTrigger {
    DragOnHit { arrival: OnArrival },
    DistinctDirections { mana: u8, shots: u16, damage: i16 },
}
