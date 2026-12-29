// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Who may use a server. The users stand in one file beside the history, one line each: name,
//! role, password hash (Argon2id). Sessions live in memory only: a new start asks again.

mod ask;

pub use ask::ask;

use argon2::Argon2;
use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use std::collections::HashMap;
use std::fmt::{self, Display, Formatter};
use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant, SystemTime};

/// The file in the data folder. Where it exists, everybody has to sign in.
pub const FILE: &str = "users.txt";
/// A session ends after this long, whatever happens: a shift and its handover.
pub const LONGEST: Duration = Duration::from_secs(13 * 3600);
/// … and after this long without a page that is open.
pub const IDLE: Duration = Duration::from_secs(30 * 60);
pub const SHORTEST_PASSWORD: usize = 10;
/// A longer one only costs time.
const LONGEST_PASSWORD: usize = 256;
/// Wrong passwords that are free; after them every one doubles the time to wait.
const FREE: u32 = 3;
const LONGEST_WAIT: Duration = Duration::from_secs(60);
/// Wrong passwords are forgotten after this time.
const FORGET: Duration = Duration::from_secs(15 * 60);
/// Most names with wrong passwords, and most sessions.
const MANY: usize = 1000;

/// In rising order: each may do what the ones before it may.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    View,
    /// Acknowledges and shelves alarms.
    Operate,
    Admin,
}

impl Role {
    pub const ALL: [Role; 3] = [Role::View, Role::Operate, Role::Admin];

    pub fn word(self) -> &'static str {
        match self {
            Role::View => "view",
            Role::Operate => "operate",
            Role::Admin => "admin",
        }
    }

    pub fn from_word(word: &str) -> Option<Role> {
        Role::ALL.into_iter().find(|r| r.word() == word)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct User {
    pub name: String,
    pub role: Role,
    hash: String,
}

impl User {
    /// Tells this user from an earlier or later one of the same name. It is the salt of the
    /// password: no secret, and new with every password.
    pub fn mark(&self) -> &str {
        self.hash.rsplit('$').nth(1).unwrap_or_default()
    }
}

/// Why nobody was signed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Denied {
    /// Name or password; which of them is not said.
    Wrong {
        /// The name is one of the users.
        known: bool,
    },
    /// Too many wrong ones before.
    Wait(Duration),
}

impl Display for Denied {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Denied::Wrong { .. } => write!(f, "the name or the password is wrong"),
            Denied::Wait(time) => write!(
                f,
                "too many wrong passwords, wait {} s",
                time.as_secs_f64().ceil()
            ),
        }
    }
}

struct Session {
    name: String,
    /// The password it was opened with: another one, or another person of that name, ends it.
    hash: String,
    began: Instant,
    seen: Instant,
}

#[derive(Default)]
struct State {
    /// Time and length of the file that was read.
    stamp: Option<(SystemTime, u64)>,
    required: bool,
    users: Vec<User>,
    sessions: HashMap<String, Session>,
    /// By name: how many wrong passwords, and when the last one came.
    wrong: HashMap<String, (u32, Instant)>,
}

/// The users of one server.
pub struct Users {
    file: PathBuf,
    state: Mutex<State>,
    /// A hash costs memory: one at a time.
    hashing: Mutex<()>,
    /// Checked for names that do not exist, so that they take as long as the others.
    /// Made for the first who signs in, whoever it is: a server without users needs none.
    nobody: OnceLock<String>,
}

fn invalid(text: impl Into<String>) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, text.into())
}

fn hold<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn hash(password: &str) -> io::Result<String> {
    let made = Argon2::default().hash_password(password.as_bytes());
    Ok(made.map_err(|e| invalid(e.to_string()))?.to_string())
}

/// A new word that nobody can guess.
pub fn secret() -> io::Result<String> {
    let mut bytes = [0_u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| io::Error::other(e.to_string()))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// Letters, digits and `.`, `-`, `_`, so that a name is the same in every file and program.
fn is_name(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))
}

/// The users in the file of a data folder.
pub fn read(folder: &Path) -> io::Result<Vec<User>> {
    let path = folder.join(FILE);
    let text = match fs::read_to_string(&path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        text => text?,
    };
    let mut users: Vec<User> = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        let user = match words[..] {
            [name, role, hash] if is_name(name) && PasswordHash::new(hash).is_ok() => {
                Role::from_word(role).map(|role| User {
                    name: name.to_string(),
                    role,
                    hash: hash.to_string(),
                })
            }
            _ => None,
        };
        let user = user.filter(|u| users.iter().all(|other| other.name != u.name));
        let wrong = || invalid(format!("{}:{}: not a user line", path.display(), i + 1));
        users.push(user.ok_or_else(wrong)?);
    }
    Ok(users)
}

fn write(folder: &Path, users: &[User]) -> io::Result<()> {
    let mut text = String::from("# name role password-hash; changed by 'stationowl user'\n");
    for user in users {
        text += &format!("{} {} {}\n", user.name, user.role.word(), user.hash);
    }
    fs::create_dir_all(folder)?;
    // all of it or nothing, and only for the owner's eyes
    let draft = folder.join(format!("{FILE}.new"));
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&draft)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    fs::rename(&draft, folder.join(FILE))
}

/// Adds a user to a data folder; a server that runs notices it by itself.
pub fn add(folder: &Path, name: &str, role: Role, password: &str) -> io::Result<()> {
    if !is_name(name) {
        return Err(invalid(
            "a name has up to 64 letters, digits, '.', '-' and '_'",
        ));
    }
    let length = password.chars().count();
    if length < SHORTEST_PASSWORD || password.len() > LONGEST_PASSWORD {
        return Err(invalid(format!(
            "a password has {SHORTEST_PASSWORD} to {LONGEST_PASSWORD} characters"
        )));
    }
    let mut users = read(folder)?;
    if users.iter().any(|u| u.name == name) {
        return Err(invalid(format!("there is a user {name} already")));
    }
    users.push(User {
        name: name.to_string(),
        role,
        hash: hash(password)?,
    });
    write(folder, &users)
}

/// Takes a user away; open sessions of that user end at once. Gives how many are left.
pub fn remove(folder: &Path, name: &str) -> io::Result<usize> {
    let mut users = read(folder)?;
    let before = users.len();
    users.retain(|u| u.name != name);
    if users.len() == before {
        return Err(invalid(format!("there is no user {name}")));
    }
    write(folder, &users)?;
    Ok(users.len())
}

impl Users {
    pub fn open(folder: &Path) -> io::Result<Users> {
        let users = Users {
            file: folder.join(FILE),
            state: Mutex::default(),
            hashing: Mutex::default(),
            nobody: OnceLock::new(),
        };
        users.refresh(&mut hold(&users.state))?;
        Ok(users)
    }

    /// Reads the file again after a change.
    fn refresh(&self, state: &mut State) -> io::Result<()> {
        let stamp = match fs::metadata(&self.file) {
            Ok(meta) => Some((meta.modified()?, meta.len())),
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        if stamp != state.stamp {
            let folder = self.file.parent().unwrap_or(Path::new("."));
            state.users = read(folder)?;
            state.stamp = stamp;
            // a file that gets lost does not open the doors of a running server
            state.required |= stamp.is_some();
        }
        Ok(())
    }

    /// The state as the file says now. A file that cannot be read leaves nobody in.
    fn state(&self) -> MutexGuard<'_, State> {
        let mut state = hold(&self.state);
        if self.refresh(&mut state).is_err() {
            state.stamp = None;
            state.required = true;
            state.users.clear();
        }
        state
    }

    /// Whether everybody has to sign in.
    pub fn required(&self) -> bool {
        self.state().required
    }

    /// The secret of a new session.
    pub fn sign_in(&self, name: &str, password: &str, now: Instant) -> Result<String, Denied> {
        // nobody guesses in parallel: the count is right when the next one is checked
        let _one = hold(&self.hashing);
        let nobody = self.nobody.get_or_init(|| {
            let made = secret().and_then(|secret| hash(&secret));
            made.unwrap_or_default()
        });
        let user = {
            let mut state = self.state();
            state
                .wrong
                .retain(|_, (_, last)| now.saturating_duration_since(*last) < FORGET);
            if let Some((count, last)) = state.wrong.get(name)
                && *count >= FREE
            {
                let wait = Duration::from_secs(1 << (count - FREE).min(6)).min(LONGEST_WAIT);
                let left = wait.saturating_sub(now.saturating_duration_since(*last));
                if !left.is_zero() {
                    return Err(Denied::Wait(left));
                }
            }
            if state.wrong.len() >= MANY && !state.wrong.contains_key(name) {
                return Err(Denied::Wait(LONGEST_WAIT));
            }
            state.users.iter().find(|u| u.name == name).cloned()
        };
        let known = user.is_some();
        let text = user.map_or(nobody.clone(), |u| u.hash);
        let right = password.len() <= LONGEST_PASSWORD
            && PasswordHash::new(&text).is_ok_and(|hash| {
                Argon2::default()
                    .verify_password(password.as_bytes(), &hash)
                    .is_ok()
            });
        let mut state = self.state();
        let token = secret().ok().filter(|_| right && known);
        let Some(token) = token else {
            let wrong = state.wrong.entry(name.to_string()).or_insert((0, now));
            *wrong = (wrong.0.saturating_add(1), now);
            return Err(Denied::Wrong { known });
        };
        state.wrong.remove(name);
        state.sessions.retain(|_, s| s.lives(now));
        if state.sessions.len() >= MANY {
            return Err(Denied::Wait(LONGEST_WAIT));
        }
        let session = Session {
            name: name.to_string(),
            hash: text,
            began: now,
            seen: now,
        };
        state.sessions.insert(token.clone(), session);
        Ok(token)
    }

    /// Who a session belongs to; asking keeps it alive.
    pub fn who(&self, token: &str, now: Instant) -> Option<User> {
        let mut state = self.state();
        let session = state.sessions.get_mut(token)?;
        if !session.lives(now) {
            state.sessions.remove(token);
            return None;
        }
        session.seen = now;
        let (name, hash) = (session.name.clone(), session.hash.clone());
        let same = |u: &&User| u.name == name && u.hash == hash;
        let user = state.users.iter().find(same).cloned();
        if user.is_none() {
            state.sessions.remove(token);
        }
        user
    }

    /// Ends a session and says whose it was.
    pub fn sign_out(&self, token: &str) -> Option<String> {
        self.state().sessions.remove(token).map(|s| s.name)
    }
}

impl Session {
    fn lives(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.began) < LONGEST
            && now.saturating_duration_since(self.seen) < IDLE
    }
}
