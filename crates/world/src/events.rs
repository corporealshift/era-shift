//! Special offers, as the tile game's events.rs (ported in the next step).

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Offers {
    /// A streetcar company runs the lines and keeps the fares.
    pub franchise: bool,
}

impl crate::game::Game {
    pub(crate) fn offers_month(&mut self) {}
}
