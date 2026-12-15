//! Effects the domain may ask for.
#![forbid(unsafe_code)]

/// Seconds since the Unix epoch, read from outside the domain.
pub trait Clock {
    fn now(&self) -> u64;
}
