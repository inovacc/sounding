//! Pairing an agent by an eight-digit code shown in Sounding's window, the way Hubblr and Prumo pair
//! theirs (operator, 2026-10-26: *"necesito usar aquel pin de conexión, de autorización"*). The
//! agent asks; Lumi's panel shows the code; the person reads it to the agent; the agent presents
//! it and gets a token, which opens every later connection. The code never travels over the pipe.
//!
//! A pairing is permanent: [`PAIRINGS_FILE`] beside the index keeps each paired agent as
//! `{agent, token_sha256, created_at, last_seen}`, never the token. A code lives
//! [`CODE_LIFETIME`], the [`MOST_WRONG`]th wrong code voids it, and at most [`MOST_WAITING`]
//! pairings wait at once; pending codes live in memory only.
//!
//! As built, this is a distance from the Lumi specification (`spec/14` §4.8, recorded in
//! `docs/lumi/`): the spec deprecates the eight-digit code and bearer token for new pairings after
//! 2026-10-22, for a six-digit code derived over X25519, confirmed with the host's credential, and
//! a Noise session bound to the agent's key.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// How long a code may wait for the person.
pub(crate) const CODE_LIFETIME: Duration = Duration::from_secs(600);
/// Wrong codes presented before a pairing is void.
pub(crate) const MOST_WRONG: u32 = 5;
/// Pairings waiting at once.
pub(crate) const MOST_WAITING: usize = 4;
/// The file beside the index that keeps the paired agents (never their tokens).
pub(crate) const PAIRINGS_FILE: &str = "peer-pairings.json";
/// How often a paired agent's `last_seen` is written, at most.
const SEEN_EVERY: Duration = Duration::from_secs(60);

/// A paired agent, as the file keeps it: its token only as a SHA-256.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Peer {
    pub(crate) agent: String,
    pub(crate) token_sha256: String,
    /// Seconds since the Unix epoch.
    pub(crate) created_at: u64,
    pub(crate) last_seen: u64,
}

struct Pending {
    /// The bridge connection that asked; its pairing id lives there only.
    session: String,
    agent: String,
    code: String,
    made: Instant,
    wrong: u32,
}

/// What presenting a code came to.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Claim {
    /// The code matched: the agent's token.
    Paired(String),
    /// No code was presented.
    NeedsCode,
    /// Not the code shown; this many tries are left.
    Wrong(u32),
    /// The pairing expired, was refused, or had too many wrong codes.
    Gone(&'static str),
}

/// The pairings waiting for their code and the paired agents.
#[derive(Default)]
pub(crate) struct Book {
    pending: HashMap<String, Pending>,
    paired: HashMap<String, Peer>,
    file: Option<PathBuf>,
    seen_written: Option<Instant>,
}

pub(crate) fn random_bytes<const N: usize>() -> Option<[u8; N]> {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).ok()?;
    Some(bytes)
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Eight uniform random digits (a draw above the last whole hundred million is drawn again).
fn random_code() -> Option<String> {
    loop {
        let n = u32::from_le_bytes(random_bytes::<4>()?);
        if n < 4_200_000_000 {
            return Some(format!("{:08}", n % 100_000_000));
        }
    }
}

/// The digits presented, whatever spaces or dashes were around them.
fn digits(presented: &str) -> String {
    presented.chars().filter(char::is_ascii_digit).collect()
}

/// Equal without stopping at the first difference.
pub(crate) fn same(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

/// The SHA-256 of a token, lowercase hex: all that is kept of it.
pub(crate) fn token_hash(token: &str) -> String {
    hex(&Sha256::digest(token.as_bytes()))
}

/// A code as the window shows it: two groups of four.
pub(crate) fn shown(code: &str) -> String {
    format!("{}-{}", &code[..4], &code[4..])
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl Book {
    /// The book kept in `file`, read now. A file that cannot be read starts it empty: the agents
    /// then pair again.
    pub(crate) fn open(file: PathBuf) -> Self {
        let paired = match std::fs::read(&file) {
            Ok(bytes) => serde_json::from_slice::<Vec<Peer>>(&bytes).map_or_else(
                |e| {
                    eprintln!(
                        "lumi agents: the paired agents could not be read ({e}); they pair again"
                    );
                    HashMap::new()
                },
                |peers| {
                    peers
                        .into_iter()
                        .filter(|p| p.token_sha256.len() == 64)
                        .map(|p| (p.token_sha256.clone(), p))
                        .collect()
                },
            ),
            Err(_) => HashMap::new(),
        };
        Self {
            paired,
            file: Some(file),
            ..Self::default()
        }
    }

    /// Writes the paired agents (a whole new file, then renamed over the old).
    fn save(&self) {
        let Some(file) = &self.file else { return };
        let tmp = file.with_extension("json.tmp");
        let peers = self.peers();
        let done = serde_json::to_vec_pretty(&peers)
            .map_err(std::io::Error::other)
            .and_then(|bytes| std::fs::write(&tmp, bytes))
            .and_then(|()| std::fs::rename(&tmp, file));
        if let Err(e) = done {
            eprintln!("lumi agents: the paired agents were not written: {e}");
        }
    }

    /// The paired agents, oldest first.
    pub(crate) fn peers(&self) -> Vec<Peer> {
        let mut peers: Vec<Peer> = self.paired.values().cloned().collect();
        peers.sort_by(|a, b| {
            a.created_at
                .cmp(&b.created_at)
                .then(a.token_sha256.cmp(&b.token_sha256))
        });
        peers
    }

    /// Forgets the agent whose token has SHA-256 `token_sha256`: its token is refused from now on.
    pub(crate) fn forget(&mut self, token_sha256: &str) -> bool {
        let gone = self.paired.remove(token_sha256).is_some();
        if gone {
            self.save();
        }
        gone
    }

    fn sweep(&mut self, now: Instant) {
        self.pending
            .retain(|_, p| now.duration_since(p.made) < CODE_LIFETIME);
    }

    /// A new pairing for `agent`, asked over connection `session`: its id and its code, or why
    /// none was made.
    pub(crate) fn begin(
        &mut self,
        session: &str,
        agent: &str,
        now: Instant,
    ) -> Result<(String, String), &'static str> {
        self.sweep(now);
        if self.pending.len() >= MOST_WAITING {
            return Err("too many agents are waiting");
        }
        let (Some(id), Some(code)) = (random_bytes::<16>().map(|b| hex(&b)), random_code()) else {
            return Err("no random numbers");
        };
        self.pending.insert(
            id.clone(),
            Pending {
                session: session.to_owned(),
                agent: agent.to_owned(),
                code: code.clone(),
                made: now,
                wrong: 0,
            },
        );
        Ok((id, code))
    }

    /// Voids the pairings connection `session` asked for, now closed: their ids and agents.
    pub(crate) fn close(&mut self, session: &str) -> Vec<(String, String)> {
        let ids: Vec<String> = self
            .pending
            .iter()
            .filter(|(_, p)| p.session == session)
            .map(|(id, _)| id.clone())
            .collect();
        ids.into_iter()
            .filter_map(|id| self.pending.remove(&id).map(|p| (id, p.agent)))
            .collect()
    }

    /// The agents whose request to pair waits for the person now, by name.
    pub(crate) fn waiting(&self, now: Instant) -> Vec<String> {
        let mut names: Vec<String> = self
            .pending
            .values()
            .filter(|p| now.duration_since(p.made) < CODE_LIFETIME)
            .map(|p| p.agent.clone())
            .collect();
        names.sort();
        names.dedup();
        names
    }

    /// The agent waiting on pairing `id`.
    pub(crate) fn asking(&self, id: &str) -> Option<String> {
        self.pending.get(id).map(|p| p.agent.clone())
    }

    /// The person refused pairing `id`: the agent that asked.
    pub(crate) fn deny(&mut self, id: &str) -> Option<String> {
        self.pending.remove(id).map(|p| p.agent)
    }

    /// The agent presents `code` for pairing `id`. A match gives it a token and ends the pairing;
    /// a wrong code counts, and the [`MOST_WRONG`]th voids the pairing.
    pub(crate) fn claim(&mut self, id: &str, code: Option<&str>, now: Instant) -> Claim {
        self.sweep(now);
        let Some(pending) = self.pending.get_mut(id) else {
            return Claim::Gone("expired or refused");
        };
        let Some(code) = code.map(digits).filter(|c| !c.is_empty()) else {
            return Claim::NeedsCode;
        };
        if !same(&code, &pending.code) {
            pending.wrong += 1;
            if pending.wrong >= MOST_WRONG {
                self.pending.remove(id);
                return Claim::Gone("too many wrong codes");
            }
            return Claim::Wrong(MOST_WRONG - pending.wrong);
        }
        let Some(token) = random_bytes::<32>().map(|b| hex(&b)) else {
            return Claim::Gone("no random numbers");
        };
        let Some(pending) = self.pending.remove(id) else {
            return Claim::Gone("expired or refused");
        };
        let at = now_secs();
        let peer = Peer {
            agent: pending.agent,
            token_sha256: token_hash(&token),
            created_at: at,
            last_seen: at,
        };
        self.paired.insert(peer.token_sha256.clone(), peer);
        self.save();
        Claim::Paired(token)
    }

    /// Whether the agent whose token has this SHA-256 is still paired.
    pub(crate) fn holds(&self, token_sha256: &str) -> bool {
        self.paired.contains_key(token_sha256)
    }

    /// The agent a token was given to, its `last_seen` brought up to now.
    pub(crate) fn agent_of(&mut self, token: &str, now: Instant) -> Option<String> {
        let peer = self.paired.get_mut(&token_hash(token))?;
        peer.last_seen = now_secs();
        let agent = peer.agent.clone();
        if self
            .seen_written
            .is_none_or(|at| now.duration_since(at) >= SEEN_EVERY)
        {
            self.seen_written = Some(now);
            self.save();
        }
        Some(agent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wrong_of(code: &str) -> String {
        let first = if code.starts_with('0') { '1' } else { '0' };
        format!("{first}{}", &code[1..])
    }

    #[test]
    fn the_shown_code_pairs_and_its_token_opens_later_connections() {
        let mut book = Book::default();
        let now = Instant::now();
        let (id, code) = book.begin("s", "claude-code", now).expect("begin");
        assert_eq!(code.len(), 8);
        assert_eq!(book.claim(&id, None, now), Claim::NeedsCode);
        let Claim::Paired(token) = book.claim(&id, Some(&shown(&code)), now) else {
            panic!("the shown code did not pair");
        };
        assert_eq!(token.len(), 64);
        assert_eq!(book.agent_of(&token, now).as_deref(), Some("claude-code"));
        assert!(book.peers().iter().all(|p| p.token_sha256 != token));
        assert_eq!(
            book.claim(&id, Some(&code), now),
            Claim::Gone("expired or refused")
        );
    }

    #[test]
    fn the_fifth_wrong_code_voids_the_pairing() {
        let mut book = Book::default();
        let now = Instant::now();
        let (id, code) = book.begin("s", "a", now).expect("begin");
        let wrong = wrong_of(&code);
        for left in (1..MOST_WRONG).rev() {
            assert_eq!(book.claim(&id, Some(&wrong), now), Claim::Wrong(left));
        }
        assert_eq!(
            book.claim(&id, Some(&wrong), now),
            Claim::Gone("too many wrong codes")
        );
        assert_eq!(
            book.claim(&id, Some(&code), now),
            Claim::Gone("expired or refused")
        );
    }

    #[test]
    fn a_code_expires_and_few_wait_at_once() {
        let mut book = Book::default();
        let now = Instant::now();
        let (id, code) = book.begin("s", "a", now).expect("begin");
        let later = now + CODE_LIFETIME;
        assert_eq!(
            book.claim(&id, Some(&code), later),
            Claim::Gone("expired or refused")
        );
        for _ in 0..MOST_WAITING {
            book.begin("s", "b", later).expect("begin");
        }
        assert!(book.begin("s", "c", later).is_err());
    }

    #[test]
    fn closing_the_connection_voids_its_codes_only() {
        let mut book = Book::default();
        let now = Instant::now();
        let (mine, code) = book.begin("s1", "a", now).expect("begin");
        let (theirs, _) = book.begin("s2", "b", now).expect("begin");
        assert_eq!(book.close("s1"), vec![(mine.clone(), "a".to_owned())]);
        assert_eq!(
            book.claim(&mine, Some(&code), now),
            Claim::Gone("expired or refused")
        );
        assert_eq!(book.asking(&theirs).as_deref(), Some("b"));
    }

    #[test]
    fn a_forgotten_agent_is_refused_and_the_file_survives_a_restart() {
        let file =
            std::env::temp_dir().join(format!("sounding-pairings-{}.json", std::process::id()));
        let now = Instant::now();
        let mut book = Book::open(file.clone());
        let (id, code) = book.begin("s", "a", now).expect("begin");
        let Claim::Paired(token) = book.claim(&id, Some(&code), now) else {
            panic!("no pairing");
        };
        let mut again = Book::open(file.clone());
        assert_eq!(again.agent_of(&token, now).as_deref(), Some("a"));
        assert!(
            !std::fs::read_to_string(&file)
                .expect("file")
                .contains(&token)
        );
        assert!(again.forget(&token_hash(&token)));
        assert_eq!(Book::open(file.clone()).agent_of(&token, now), None);
        let _ = std::fs::remove_file(file);
    }
}
