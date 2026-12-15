//! Effects the domain may ask for.
#![forbid(unsafe_code)]

pub trait DbWrite {
    fn save(&mut self, id: &str, balance: i64);
}
