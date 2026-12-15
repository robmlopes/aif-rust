use aif::contract;

#[contract(requires = value >= 0, ensures = |r| *r > value)]
fn increment(value: i32) -> i32 {
    value.saturating_add(1)
}

#[contract(effects("log.write"), ensures = |r| *r == value)]
fn broken(value: i32) -> i32 {
    value.wrapping_add(1)
}

#[test]
#[should_panic(expected = "precondition")]
fn rejects_a_false_precondition() {
    increment(-1);
}

#[test]
#[should_panic(expected = "postcondition")]
fn reports_a_false_postcondition() {
    broken(1);
}
