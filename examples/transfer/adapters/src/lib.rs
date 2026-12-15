//! In-memory implementation of the ports.
#![forbid(unsafe_code)]

use std::collections::HashMap;

use transfer_ports::DbWrite;

#[derive(Debug, Default)]
pub struct MemoryDb {
    pub balances: HashMap<String, i64>,
}

impl DbWrite for MemoryDb {
    fn save(&mut self, id: &str, balance: i64) {
        self.balances.insert(id.to_owned(), balance);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use transfer_domain::{persist, transfer, Account};

    #[test]
    fn saves_both_accounts() {
        let account = |id: &str, balance| Account {
            id: id.to_owned(),
            balance,
        };
        let mut db = MemoryDb::default();
        persist(&transfer(account("a", 10), account("b", 0), 4), &mut db);
        assert_eq!(db.balances["a"], 6);
        assert_eq!(db.balances["b"], 4);
    }
}
