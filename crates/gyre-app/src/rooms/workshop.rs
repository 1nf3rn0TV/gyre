//! Skins made by other people, free to take.

use super::Sheet;
use crate::ui::*;
use gyre_skin::Skin;

pub struct Workshop {}

impl Workshop {
    pub fn new() -> Workshop {
        Workshop {}
    }
    pub fn paint(&mut self, s: &mut Sheet, a: Area) -> Option<Skin> {
        s.title("Workshop", a.x, a.y, a.w, 32.0);
        None
    }
}
