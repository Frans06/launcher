use std::cell::Cell;
use std::path::PathBuf;

use luncher_admin::{Command, Database, Entropy, Invocation, Row, Target, execute, parse};
use luncher_server::password::Argon2Hasher;
use luncher_server::ports::PasswordHasher;
use rusqlite::Connection;
use rusqlite::functions::FunctionFlags;
use rusqlite::types::ValueRef;
use serde_json::{Value, json};

/// The time the fake database reports for `'now'`: 2026-12-05 12:00:00.123 UTC.
const DB_NOW_MS: i64 = 1_796_472_000_123;

fn assert_changed_at_db_now(row: &Row) {
    assert_eq!(row["password_changed_at"], json!(DB_NOW_MS));
}

fn migrations_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../server/migrations")
}

/// Stands in for `wrangler d1 execute`: an in-memory SQLite with the server's migrations.
struct Sqlite(Connection);

impl Sqlite {
    fn migrated() -> Self {
        Self::migrated_before("~")
    }

    /// The server's migrations whose file names sort before `first_skipped`.
    fn migrated_before(first_skipped: &str) -> Self {
        let connection = Connection::open_in_memory().unwrap();
        // `julianday('now')` reports DB_NOW_MS, so stamps from the database clock are exact.
        let julian_now = DB_NOW_MS as f64 / 86_400_000.0 + 2_440_587.5;
        connection
            .create_scalar_function("julianday", 1, FunctionFlags::SQLITE_UTF8, move |ctx| {
                assert_eq!(
                    ctx.get::<String>(0)?,
                    "now",
                    "only julianday('now') is faked"
                );
                Ok(julian_now)
            })
            .unwrap();
        let db = Self(connection);
        let mut names: Vec<_> = std::fs::read_dir(migrations_dir())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| name.as_str() < first_skipped)
            .collect();
        names.sort();
        for name in names {
            db.apply(&name);
        }
        db
    }

    /// Runs the server migration file `name`.
    fn apply(&self, name: &str) {
        self.0
            .execute_batch(&std::fs::read_to_string(migrations_dir().join(name)).unwrap())
            .unwrap();
    }

    fn members(&self) -> Vec<Row> {
        self.query("SELECT * FROM team_member ORDER BY email")
            .unwrap()
    }
}

impl Database for Sqlite {
    fn query(&self, sql: &str) -> Result<Vec<Row>, String> {
        let mut statement = self.0.prepare(sql).map_err(|error| error.to_string())?;
        let names: Vec<String> = statement.column_names().map(str::to_owned).collect();
        let mut rows = statement.query([]).map_err(|error| error.to_string())?;
        let mut out = Vec::new();
        while let Some(row) = rows.next().map_err(|error| error.to_string())? {
            let mut map = Row::new();
            for (index, name) in names.iter().enumerate() {
                let value = match row.get_ref(index).unwrap() {
                    ValueRef::Null => Value::Null,
                    ValueRef::Integer(n) => json!(n),
                    ValueRef::Real(n) => json!(n),
                    ValueRef::Text(text) => json!(std::str::from_utf8(text).unwrap()),
                    ValueRef::Blob(_) => panic!("no blobs in team_member"),
                };
                map.insert(name.clone(), value);
            }
            out.push(map);
        }
        Ok(out)
    }
}

/// Fills buffers with a counter, so every call yields different bytes.
#[derive(Default)]
struct CountingEntropy(Cell<u8>);

impl Entropy for CountingEntropy {
    fn fill(&self, bytes: &mut [u8]) {
        for byte in bytes {
            *byte = self.0.get();
            self.0.set(self.0.get().wrapping_add(1));
        }
    }
}

fn run(db: &Sqlite, entropy: &CountingEntropy, command: Command) -> Result<String, String> {
    execute(&command, db, entropy)
}

fn create(name: &str, email: &str) -> Command {
    Command::Create {
        name: name.to_owned(),
        email: email.to_owned(),
    }
}

fn printed_password(output: &str) -> String {
    output
        .lines()
        .find_map(|line| line.strip_prefix("Password: "))
        .unwrap_or_else(|| panic!("no password in {output:?}"))
        .to_owned()
}

fn text<'a>(row: &'a Row, column: &str) -> &'a str {
    row[column].as_str().unwrap()
}

#[test]
fn create_adds_an_account_whose_printed_password_verifies() {
    let db = Sqlite::migrated();
    let output = run(
        &db,
        &CountingEntropy::default(),
        create("Ada", "ada@example.test"),
    )
    .unwrap();

    let members = db.members();
    assert_eq!(members.len(), 1);
    let ada = &members[0];
    assert_eq!(text(ada, "name"), "Ada");
    assert_eq!(text(ada, "email"), "ada@example.test");
    assert_changed_at_db_now(ada);
    let id = text(ada, "id");
    let groups: Vec<usize> = id.split('-').map(str::len).collect();
    assert_eq!(groups, [8, 4, 4, 4, 12], "{id}");
    assert!(
        id.chars().all(|c| c == '-' || c.is_ascii_hexdigit()),
        "{id}"
    );
    assert_eq!(&id[14..15], "4", "UUID version in {id}");
    let hash = text(ada, "password_hash");
    assert!(
        hash.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"),
        "{hash}"
    );
    let password = printed_password(&output);
    assert!(password.len() >= 20, "{password}");
    assert!(Argon2Hasher.verify(&password, hash));
}

#[test]
fn create_stores_the_email_trimmed_and_lowercased_and_the_name_trimmed() {
    let db = Sqlite::migrated();
    run(
        &db,
        &CountingEntropy::default(),
        create("  Ada ", "  Ada@Example.TEST "),
    )
    .unwrap();

    let ada = &db.members()[0];
    assert_eq!(text(ada, "name"), "Ada");
    assert_eq!(text(ada, "email"), "ada@example.test");
}

#[test]
fn create_stores_names_with_quotes_verbatim() {
    let db = Sqlite::migrated();
    let name = "Ada O'Brien'); DROP TABLE team_member; --";
    run(
        &db,
        &CountingEntropy::default(),
        create(name, "ada@example.test"),
    )
    .unwrap();

    assert_eq!(text(&db.members()[0], "name"), name);
}

#[test]
fn create_refuses_an_email_that_already_has_an_account() {
    let db = Sqlite::migrated();
    let entropy = CountingEntropy::default();
    run(&db, &entropy, create("Ada", "ada@example.test")).unwrap();
    let before = db.members();

    let error = run(&db, &entropy, create("Imposter", "ADA@example.test")).unwrap_err();

    assert!(error.contains("already has an account"), "{error}");
    assert_eq!(db.members(), before);
}

#[test]
fn create_refuses_a_blank_name_or_an_email_without_at() {
    let db = Sqlite::migrated();
    let entropy = CountingEntropy::default();

    let blank = run(&db, &entropy, create("  ", "ada@example.test")).unwrap_err();
    let no_at = run(&db, &entropy, create("Ada", "ada.example.test")).unwrap_err();

    assert!(blank.contains("name is blank"), "{blank}");
    assert!(no_at.contains("not an email address"), "{no_at}");
    assert!(db.members().is_empty());
}

#[test]
fn each_account_gets_its_own_id_and_password() {
    let db = Sqlite::migrated();
    let entropy = CountingEntropy::default();
    let ada = run(&db, &entropy, create("Ada", "ada@example.test")).unwrap();
    let bob = run(&db, &entropy, create("Bob", "bob@example.test")).unwrap();

    let members = db.members();
    assert_ne!(text(&members[0], "id"), text(&members[1], "id"));
    assert_ne!(printed_password(&ada), printed_password(&bob));
}

#[test]
fn remove_deletes_the_account() {
    let db = Sqlite::migrated();
    let entropy = CountingEntropy::default();
    run(&db, &entropy, create("Ada", "ada@example.test")).unwrap();
    run(&db, &entropy, create("Bob", "bob@example.test")).unwrap();

    let remove = Command::Remove {
        email: " ADA@example.test".to_owned(),
    };
    run(&db, &entropy, remove).unwrap();

    let members = db.members();
    assert_eq!(members.len(), 1);
    assert_eq!(text(&members[0], "email"), "bob@example.test");
}

#[test]
fn remove_of_an_unknown_email_is_an_error() {
    let db = Sqlite::migrated();
    let remove = Command::Remove {
        email: "nobody@example.test".to_owned(),
    };

    let error = run(&db, &CountingEntropy::default(), remove).unwrap_err();

    assert!(error.contains("no account"), "{error}");
}

#[test]
fn reset_password_replaces_the_password_and_records_when() {
    let db = Sqlite::migrated();
    let entropy = CountingEntropy::default();
    let created = run(&db, &entropy, create("Ada", "ada@example.test")).unwrap();
    db.query("UPDATE team_member SET password_changed_at = 0")
        .unwrap();

    let reset = Command::ResetPassword {
        email: "Ada@example.test".to_owned(),
    };
    let output = run(&db, &entropy, reset).unwrap();

    let ada = &db.members()[0];
    let hash = text(ada, "password_hash");
    assert!(Argon2Hasher.verify(&printed_password(&output), hash));
    assert!(!Argon2Hasher.verify(&printed_password(&created), hash));
    assert_changed_at_db_now(ada);
}

#[test]
fn reset_password_of_an_unknown_email_is_an_error() {
    let db = Sqlite::migrated();
    let reset = Command::ResetPassword {
        email: "nobody@example.test".to_owned(),
    };

    let error = run(&db, &CountingEntropy::default(), reset).unwrap_err();

    assert!(error.contains("no account"), "{error}");
}

fn args(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_owned).collect()
}

#[test]
fn parse_reads_each_command_and_its_target() {
    assert_eq!(
        parse(&args("create --name Ada --email ada@example.test --remote")),
        Ok(Invocation {
            command: create("Ada", "ada@example.test"),
            target: Target::Remote,
        })
    );
    assert_eq!(
        parse(&args("remove --email ada@example.test --local")),
        Ok(Invocation {
            command: Command::Remove {
                email: "ada@example.test".to_owned()
            },
            target: Target::Local { persist_to: None },
        })
    );
    assert_eq!(
        parse(&args(
            "reset-password --local --persist-to /tmp/d1 --email ada@example.test"
        )),
        Ok(Invocation {
            command: Command::ResetPassword {
                email: "ada@example.test".to_owned()
            },
            target: Target::Local {
                persist_to: Some(PathBuf::from("/tmp/d1"))
            },
        })
    );
}

#[test]
fn parse_requires_exactly_one_of_local_and_remote() {
    for line in [
        "remove --email a@b",
        "remove --email a@b --local --remote",
        "remove --email a@b --remote --persist-to /tmp/d1",
    ] {
        assert!(parse(&args(line)).is_err(), "{line}");
    }
}

#[test]
fn parse_refuses_unknown_or_incomplete_input() {
    for line in [
        "",
        "promote --email a@b --local",
        "create --email a@b --local",
        "create --name Ada --local",
        "remove --local",
        "remove --email --local",
        "remove --email a@b --local --force",
        "remove --email a@b --email c@d --local",
        "remove --name Ada --email a@b --local",
        "create --name --remote --email a@b --local",
    ] {
        assert!(parse(&args(line)).is_err(), "{line:?}");
    }
}

fn office(db: &Sqlite) -> (Value, Value) {
    let rows = db
        .query("SELECT office_latitude, office_longitude FROM settings WHERE id = 1")
        .unwrap();
    (
        rows[0]["office_latitude"].clone(),
        rows[0]["office_longitude"].clone(),
    )
}

#[test]
fn a_fresh_database_has_the_default_office() {
    let db = Sqlite::migrated();

    assert_eq!(office(&db), (json!(43.6465784), json!(-79.3938846)));
}

#[test]
fn the_default_office_migration_keeps_an_office_already_set() {
    let db = Sqlite::migrated_before("0009");
    let set = Command::SetOffice {
        lat: 43.6448,
        lng: -79.3965,
    };
    run(&db, &CountingEntropy::default(), set).unwrap();

    db.apply("0009_default_office.sql");

    assert_eq!(office(&db), (json!(43.6448), json!(-79.3965)));
}

#[test]
fn set_office_writes_the_office_location() {
    let db = Sqlite::migrated();
    let set = Command::SetOffice {
        lat: 43.6448,
        lng: -79.3965,
    };

    let output = run(&db, &CountingEntropy::default(), set).unwrap();

    assert_eq!(office(&db), (json!(43.6448), json!(-79.3965)));
    assert!(output.contains("43.6448"), "{output}");
}

#[test]
fn set_office_accepts_the_range_edges() {
    let db = Sqlite::migrated();
    for (lat, lng) in [(90.0, 180.0), (-90.0, -180.0)] {
        run(
            &db,
            &CountingEntropy::default(),
            Command::SetOffice { lat, lng },
        )
        .unwrap();

        assert_eq!(office(&db), (json!(lat), json!(lng)));
    }
}

#[test]
fn set_office_refuses_a_location_out_of_range() {
    let db = Sqlite::migrated();
    let entropy = CountingEntropy::default();
    run(
        &db,
        &entropy,
        Command::SetOffice {
            lat: 43.6448,
            lng: -79.3965,
        },
    )
    .unwrap();
    for (lat, lng) in [
        (90.0001, 0.0),
        (-90.0001, 0.0),
        (0.0, 180.0001),
        (0.0, -180.0001),
    ] {
        let error = run(&db, &entropy, Command::SetOffice { lat, lng }).unwrap_err();

        assert!(error.contains("out of range"), "{lat} {lng}: {error}");
        assert_eq!(office(&db), (json!(43.6448), json!(-79.3965)));
    }
}

#[test]
fn clear_office_removes_the_office_location() {
    let db = Sqlite::migrated();
    let entropy = CountingEntropy::default();
    run(
        &db,
        &entropy,
        Command::SetOffice {
            lat: 43.6448,
            lng: -79.3965,
        },
    )
    .unwrap();

    run(&db, &entropy, Command::ClearOffice).unwrap();

    assert_eq!(office(&db), (Value::Null, Value::Null));
}

#[test]
fn parse_reads_the_office_commands() {
    assert_eq!(
        parse(&args("set-office --lat 43.6448 --lng -79.3965 --local")),
        Ok(Invocation {
            command: Command::SetOffice {
                lat: 43.6448,
                lng: -79.3965
            },
            target: Target::Local { persist_to: None },
        })
    );
    assert_eq!(
        parse(&args("clear-office --remote")),
        Ok(Invocation {
            command: Command::ClearOffice,
            target: Target::Remote,
        })
    );
}

#[test]
fn parse_refuses_incomplete_or_foreign_office_options() {
    for line in [
        "set-office --lat 43.6 --local",
        "set-office --lng -79.3 --local",
        "set-office --lat north --lng -79.3 --local",
        "set-office --lat 43.6 --lng NaN --local",
        "set-office --lat 43.6 --lng -79.3 --email a@b --local",
        "clear-office --lat 43.6 --local",
        "clear-office --email a@b --local",
        "remove --email a@b --lat 43.6 --local",
        "create --name Ada --email a@b --lng 1 --local",
    ] {
        assert!(parse(&args(line)).is_err(), "{line:?}");
    }
}
