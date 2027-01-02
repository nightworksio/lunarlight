//! What the guide of sign-in shows of an application's own accounts
//! (`.docs/moth/sign-in.md`), kept in a table of SQLite in memory: held to
//! the suite every application holds its own to.

#[cfg(test)]
mod guide {
    use lunarlight_secret::Secret;
    use lunarlight_signin::{Account, Accounts, AccountsError, NewHash};
    use lunarlight_sql::{Database, SqlError};
    use lunarlight_store_sqlite::SqliteSql;
    use lunarlight_testkit::conformance::{accounts_conformance, first_password};

    const TABLE: &str = "CREATE TABLE accounts (id INTEGER PRIMARY KEY, \
        address TEXT NOT NULL UNIQUE, hash TEXT, verified BOOLEAN NOT NULL DEFAULT FALSE)";

    const FIND: &str = "SELECT id, address, hash, verified FROM accounts WHERE address = $1";
    const OF: &str = "SELECT id, address, hash, verified FROM accounts WHERE id = $1";
    const ADD: &str = "INSERT INTO accounts (address, hash) VALUES ($1, $2) \
        ON CONFLICT (address) DO NOTHING RETURNING id";
    const KEEP: &str = "UPDATE accounts SET hash = $1 \
        WHERE id = $2 AND hash IS NOT DISTINCT FROM $3";
    const VERIFY: &str = "UPDATE accounts SET verified = TRUE WHERE id = $1";

    /// The application's accounts, a row each.
    struct Table(Database<SqliteSql>);

    /// A row of the table: its id, its address, its hash and whether its
    /// address is verified.
    type Row = (i64, String, Option<String>, bool);

    fn account((id, address, hash, verified): Row) -> Account {
        let account = Account::new(id.to_string(), address).verified(verified);
        match hash {
            Some(hash) => account.password(Secret::new(hash)),
            None => account,
        }
    }

    /// The id a subject is the text of.
    fn id(subject: &str) -> Result<i64, AccountsError> {
        subject.parse().map_err(|_| AccountsError)
    }

    /// A fault of the database, whose reason the application logs.
    fn unkept(_: SqlError) -> AccountsError {
        AccountsError
    }

    impl Accounts for Table {
        async fn find(&self, address: &str) -> Result<Option<Account>, AccountsError> {
            let row = self.0.optional(FIND, (address,)).await;
            Ok(row.map_err(unkept)?.map(account))
        }

        async fn of(&self, subject: &str) -> Result<Option<Account>, AccountsError> {
            let row = self.0.optional(OF, (id(subject)?,)).await;
            Ok(row.map_err(unkept)?.map(account))
        }

        async fn add(
            &self,
            address: &str,
            hash: &Secret<String>,
        ) -> Result<Option<String>, AccountsError> {
            let made = self.0.optional::<(i64,)>(ADD, (address, hash.expose()));
            let made = made.await.map_err(unkept)?;
            Ok(made.map(|(id,)| id.to_string()))
        }

        async fn keep(&self, subject: &str, new: NewHash<'_>) -> Result<bool, AccountsError> {
            let was = new.was().map(Secret::expose);
            let params = (new.hash().expose(), id(subject)?, was);
            let changed = self.0.change(KEEP, params).await.map_err(unkept)?;
            Ok(changed == 1)
        }

        async fn verify(&self, subject: &str) -> Result<(), AccountsError> {
            let changed = self.0.change(VERIFY, (id(subject)?,)).await;
            changed.map(|_| ()).map_err(unkept)
        }
    }

    /// The table, with nobody in it.
    async fn table() -> Table {
        let database = Database::new(SqliteSql::in_memory().unwrap());
        database.change(TABLE, ()).await.unwrap();
        Table(database)
    }

    #[tokio::test]
    async fn the_accounts_in_a_table_do_what_every_application_s_do() {
        let accounts = table().await;
        accounts_conformance().run(&accounts).await.unwrap();
    }

    #[tokio::test]
    async fn an_account_with_no_password_is_given_its_first_once() {
        let accounts = table().await;
        let made = "INSERT INTO accounts (address) VALUES ($1) RETURNING id";
        let ada: i64 = accounts
            .0
            .scalar(made, ("ada@example.test",))
            .await
            .unwrap();
        first_password(&accounts, &ada.to_string()).await.unwrap();
    }
}
