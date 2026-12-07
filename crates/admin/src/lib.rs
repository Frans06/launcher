//! The admin CLI's commands: accounts and the office location. `main` parses arguments with
//! [`parse`] and runs the command with [`execute`] against D1 through `wrangler d1 execute`.

use std::path::PathBuf;

use luncher_core::places::Location;

/// A result row: column name to JSON value.
pub type Row = serde_json::Map<String, serde_json::Value>;

/// Runs SQL against the D1 database.
pub trait Database {
    /// Runs `sql` and returns the rows it produced, or the database's error message.
    fn query(&self, sql: &str) -> Result<Vec<Row>, String>;
}

/// Source of random bytes.
pub trait Entropy {
    fn fill(&self, bytes: &mut [u8]);
}

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Create { name: String, email: String },
    Remove { email: String },
    ResetPassword { email: String },
    SetOffice { lat: f64, lng: f64 },
    ClearOffice,
}

/// Which D1 database a command changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// The local database `wrangler dev` uses, optionally under `persist_to`.
    Local { persist_to: Option<PathBuf> },
    /// The deployed database.
    Remote,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Invocation {
    pub command: Command,
    pub target: Target,
}

pub const USAGE: &str = "\
usage: luncher-admin <command> (--local [--persist-to <dir>] | --remote)

commands:
  create --name <name> --email <email>   create an account and print its password
  remove --email <email>                 remove an account
  reset-password --email <email>         set and print a new password
  set-office --lat <lat> --lng <lng>     set the office pin on the map (degrees)
  clear-office                           remove the office pin

--local changes the database `wrangler dev` uses; --remote changes the deployed one.";

/// Reads `args` (without the program name). The error names what is wrong and ends with
/// [`USAGE`].
pub fn parse(args: &[String]) -> Result<Invocation, String> {
    parse_args(args).map_err(|problem| format!("{problem}\n\n{USAGE}"))
}

fn parse_args(args: &[String]) -> Result<Invocation, String> {
    let (command, mut rest) = args.split_first().ok_or("missing command")?;
    let mut name = None;
    let mut email = None;
    let mut lat = None;
    let mut lng = None;
    let mut persist_to = None;
    let mut local = false;
    let mut remote = false;
    while let Some((flag, tail)) = rest.split_first() {
        rest = tail;
        let slot = match flag.as_str() {
            "--local" => {
                local = true;
                continue;
            }
            "--remote" => {
                remote = true;
                continue;
            }
            "--name" => &mut name,
            "--email" => &mut email,
            "--lat" => &mut lat,
            "--lng" => &mut lng,
            "--persist-to" => &mut persist_to,
            _ => return Err(format!("unknown option {flag}")),
        };
        let (value, tail) = rest
            .split_first()
            .filter(|(value, _)| !value.starts_with("--"))
            .ok_or_else(|| format!("{flag} needs a value"))?;
        rest = tail;
        if slot.replace(value.clone()).is_some() {
            return Err(format!("{flag} given twice"));
        }
    }
    let target = match (local, remote) {
        (true, false) => Target::Local {
            persist_to: persist_to.map(PathBuf::from),
        },
        (false, true) if persist_to.is_none() => Target::Remote,
        (false, true) => return Err("--persist-to works only with --local".to_owned()),
        _ => return Err("give exactly one of --local and --remote".to_owned()),
    };
    let given = [
        ("--name", name.is_some()),
        ("--email", email.is_some()),
        ("--lat", lat.is_some()),
        ("--lng", lng.is_some()),
    ];
    let takes = |options: &[&str]| match given
        .iter()
        .find(|(option, set)| *set && !options.contains(option))
    {
        Some((option, _)) => Err(format!("{command} takes no {option}")),
        None => Ok(()),
    };
    let email = email.ok_or("--email is required");
    let command = match command.as_str() {
        "create" => {
            takes(&["--name", "--email"])?;
            Command::Create {
                name: name.ok_or("--name is required")?,
                email: email?,
            }
        }
        "remove" => {
            takes(&["--email"])?;
            Command::Remove { email: email? }
        }
        "reset-password" => {
            takes(&["--email"])?;
            Command::ResetPassword { email: email? }
        }
        "set-office" => {
            takes(&["--lat", "--lng"])?;
            Command::SetOffice {
                lat: degrees("--lat", lat)?,
                lng: degrees("--lng", lng)?,
            }
        }
        "clear-office" => {
            takes(&[])?;
            Command::ClearOffice
        }
        _ => return Err(format!("unknown command {command}")),
    };
    Ok(Invocation { command, target })
}

/// The finite number of degrees `value` of `option` holds.
fn degrees(option: &str, value: Option<String>) -> Result<f64, String> {
    let value = value.ok_or_else(|| format!("{option} is required"))?;
    value
        .parse::<f64>()
        .ok()
        .filter(|degrees| degrees.is_finite())
        .ok_or_else(|| format!("{option} needs a number of degrees, not {value:?}"))
}

/// The database's current time in Unix milliseconds. The Worker compares it with session
/// issue times from its own clock, so it must not come from the admin's machine.
const DB_NOW_MS: &str = "CAST(ROUND((julianday('now') - 2440587.5) * 86400000) AS INTEGER)";

/// Runs `command` and returns what to print. A created or reset password is printed once
/// and stored only as its argon2id hash. The database's clock becomes the password's change
/// time.
pub fn execute(
    command: &Command,
    db: &impl Database,
    entropy: &impl Entropy,
) -> Result<String, String> {
    match command {
        Command::Create { name, email } => {
            let name = name.trim();
            if name.is_empty() {
                return Err("the name is blank".to_owned());
            }
            let email = checked_email(email)?;
            let password = generate_password(entropy);
            let rows = db.query(&format!(
                "INSERT INTO team_member (id, name, email, password_hash, password_changed_at) \
                 VALUES ({}, {}, {}, {}, {DB_NOW_MS}) ON CONFLICT (email) DO NOTHING RETURNING id",
                quote(&generate_id(entropy)),
                quote(name),
                quote(&email),
                quote(&hash(&password, entropy)),
            ))?;
            if rows.is_empty() {
                return Err(format!("{email} already has an account"));
            }
            Ok(format!(
                "Created {name} <{email}>.\n{}",
                password_notice(&password)
            ))
        }
        Command::Remove { email } => {
            let email = checked_email(email)?;
            let rows = db.query(&format!(
                "DELETE FROM team_member WHERE email = {} RETURNING id",
                quote(&email)
            ))?;
            if rows.is_empty() {
                return Err(no_account(&email));
            }
            Ok(format!(
                "Removed {email}. Their sessions end at their next request.\n"
            ))
        }
        Command::ResetPassword { email } => {
            let email = checked_email(email)?;
            let password = generate_password(entropy);
            let rows = db.query(&format!(
                "UPDATE team_member SET password_hash = {}, password_changed_at = {DB_NOW_MS} \
                 WHERE email = {} RETURNING id",
                quote(&hash(&password, entropy)),
                quote(&email),
            ))?;
            if rows.is_empty() {
                return Err(no_account(&email));
            }
            Ok(format!(
                "Reset the password of {email}. Their sessions have ended.\n{}",
                password_notice(&password)
            ))
        }
        Command::SetOffice { lat, lng } => {
            let office = Location::new(*lat, *lng).map_err(|_| {
                format!(
                    "the office location {lat}, {lng} is out of range: the latitude must be \
                     from -90 to 90 and the longitude from -180 to 180"
                )
            })?;
            db.query(&format!(
                "UPDATE settings SET office_latitude = {:?}, office_longitude = {:?} WHERE id = 1",
                office.lat(),
                office.lng()
            ))?;
            Ok(format!(
                "Set the office location to {}, {}.\n",
                office.lat(),
                office.lng()
            ))
        }
        Command::ClearOffice => {
            db.query(
                "UPDATE settings SET office_latitude = NULL, office_longitude = NULL WHERE id = 1",
            )?;
            Ok("Removed the office location.\n".to_owned())
        }
    }
}

fn no_account(email: &str) -> String {
    format!("there is no account for {email}")
}

fn password_notice(password: &str) -> String {
    format!("Password: {password}\nGive it to them in private. It is not shown again.\n")
}

/// The email as `team_member.email` stores it, or an error when it has no local part and
/// domain around an `@`.
fn checked_email(email: &str) -> Result<String, String> {
    let email = luncher_server::ports::normalize_email(email);
    match email.split_once('@') {
        Some((local, domain)) if !local.is_empty() && !domain.is_empty() => Ok(email),
        _ => Err(format!("{email:?} is not an email address")),
    }
}

/// An SQL string literal.
fn quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

fn hash(password: &str, entropy: &impl Entropy) -> String {
    let mut salt = [0; 16];
    entropy.fill(&mut salt);
    luncher_server::password::hash(password, &salt)
}

/// Letters and digits, without the look-alikes 0, 1, I, O and l.
const PASSWORD_ALPHABET: &[u8] = b"abcdefghijkmnopqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789";
/// 20 characters from 57 carry about 116 bits.
const PASSWORD_LEN: usize = 20;

fn generate_password(entropy: &impl Entropy) -> String {
    // Bytes at or above this limit are skipped, so each character is equally likely.
    let limit = 256 - 256 % PASSWORD_ALPHABET.len();
    let mut password = String::with_capacity(PASSWORD_LEN);
    while password.len() < PASSWORD_LEN {
        let mut byte = [0];
        entropy.fill(&mut byte);
        if usize::from(byte[0]) < limit {
            password.push(char::from(
                PASSWORD_ALPHABET[usize::from(byte[0]) % PASSWORD_ALPHABET.len()],
            ));
        }
    }
    password
}

/// A random UUID v4.
fn generate_id(entropy: &impl Entropy) -> String {
    let mut bytes = [0u8; 16];
    entropy.fill(&mut bytes);
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}
