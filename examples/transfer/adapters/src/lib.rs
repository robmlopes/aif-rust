//! SQLite implementation of the ports.
#![forbid(unsafe_code)]

use rusqlite::{params, Connection, OptionalExtension};
use transfer_ports::DbWrite;

pub struct SqliteDb {
    connection: Connection,
    /// The first write that failed; the port itself cannot return it.
    failure: Option<rusqlite::Error>,
}

impl SqliteDb {
    pub fn new(connection: Connection) -> rusqlite::Result<Self> {
        connection.execute(
            "CREATE TABLE IF NOT EXISTS accounts (id TEXT PRIMARY KEY, balance INTEGER NOT NULL)",
            [],
        )?;
        Ok(Self {
            connection,
            failure: None,
        })
    }

    pub fn balance(&self, id: &str) -> rusqlite::Result<Option<i64>> {
        let query = "SELECT balance FROM accounts WHERE id = ?1";
        self.connection
            .query_row(query, params![id], |row| row.get(0))
            .optional()
    }

    /// Returns the first failed write since the last call.
    pub fn take_failure(&mut self) -> Option<rusqlite::Error> {
        self.failure.take()
    }
}

impl DbWrite for SqliteDb {
    fn save(&mut self, id: &str, balance: i64) {
        let statement = "INSERT INTO accounts (id, balance) VALUES (?1, ?2) \
                         ON CONFLICT (id) DO UPDATE SET balance = excluded.balance";
        if let Err(error) = self.connection.execute(statement, params![id, balance]) {
            self.failure.get_or_insert(error);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use transfer_domain::{persist, transfer, Account};

    #[test]
    fn saves_both_accounts() -> rusqlite::Result<()> {
        let account = |id: &str, balance| Account {
            id: id.to_owned(),
            balance,
        };
        let mut db = SqliteDb::new(Connection::open_in_memory()?)?;
        persist(&transfer(account("a", 10), account("b", 0), 4), &mut db);
        assert!(db.take_failure().is_none());
        assert_eq!(db.balance("a")?, Some(6));
        assert_eq!(db.balance("b")?, Some(4));
        Ok(())
    }
}
