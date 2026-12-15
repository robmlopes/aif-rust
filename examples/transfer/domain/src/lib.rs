//! Balance transfer between accounts (pure logic, amounts in cents).
#![forbid(unsafe_code)]
#![deny(
    clippy::disallowed_types,
    clippy::disallowed_methods,
    clippy::disallowed_macros
)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use aif::contract;
use transfer_ports::DbWrite;

const LIMIT: i64 = 1_000_000_000_000;

#[derive(Debug, Clone, PartialEq)]
pub struct Account {
    pub id: String,
    pub balance: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Transfer {
    pub source: Account,
    pub target: Account,
}

#[cfg(test)]
fn accounts() -> impl proptest::strategy::Strategy<Value = Account> {
    use proptest::strategy::Strategy;
    ("[a-z]{1,8}", 0..LIMIT).prop_map(|(id, balance)| Account { id, balance })
}

/// Moves `amount` from source to target without creating or destroying money.
#[contract(
    requires = amount > 0 && amount <= LIMIT && source.balance >= amount && target.balance <= LIMIT,
    ensures = |r| r.source.balance + r.target.balance == source.balance + target.balance
        && r.source.balance >= 0,
    effects(),
    strategy(source = accounts(), target = accounts(), amount = 1..10_000_i64),
)]
pub fn transfer(source: Account, target: Account, amount: i64) -> Transfer {
    Transfer {
        source: Account {
            balance: source.balance - amount,
            ..source
        },
        target: Account {
            balance: target.balance + amount,
            ..target
        },
    }
}

/// Saves both accounts through the injected capability.
#[contract(effects("db.write"))]
pub fn persist(result: &Transfer, db: &mut dyn DbWrite) {
    db.save(&result.source.id, result.source.balance);
    db.save(&result.target.id, result.target.balance);
}
