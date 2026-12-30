// Generated from upstream artifact subtypes.
impl crate::cards::CardId {
    pub(crate) fn is_instrument(self) -> bool {
        matches!(self.0, 283 | 404 | 468 | 682)
    }
    pub fn is_document(self) -> bool {
        matches!(self.0, 128 | 129 | 231 | 535 | 716 | 975 | 1182)
    }
    pub fn is_weapon_or_armor(self) -> bool {
        matches!(self.0, 21 | 101 | 147 | 200 | 310 | 316 | 347 | 395 | 407 | 423 | 534 | 583 | 588 | 594 | 684 | 686 | 714 | 719 | 773 | 834 | 850 | 907 | 944 | 947 | 996 | 1010)
    }
}
