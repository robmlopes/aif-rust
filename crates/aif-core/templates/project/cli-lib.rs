//! What the command line does. Adapters are wired in `main.rs`.
#![forbid(unsafe_code)]

use ports::Clock;

pub fn greeting(clock: &dyn Clock) -> String {
    format!("hello at {}", clock.now())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixed;

    impl Clock for Fixed {
        fn now(&self) -> u64 {
            7
        }
    }

    #[test]
    fn greets_with_the_time() {
        assert_eq!(greeting(&Fixed), "hello at 7");
    }
}
