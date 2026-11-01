//! The conversation session of a paired agent's `ask_lumi` commands (Lumi spec `14` section 4.8 step 5,
//! R-14.71; `02` R-02.6, R-02.7, R-02.25 to R-02.27).
//!
//! An agent's consecutive commands continue ONE session, keyed by the identity the host proved (the SHA-256
//! of the pairing token, or `session:<id>` for a granted coding-assistant session of [`crate::sessions`]),
//! never by a name the command wrote. Its history is the last 4 stored messages, oldest first, each cut to
//! 1 500 code points, a failed answer skipped and not counted. Every answer names its `session_id`; a command
//! may name a `session_id` of the same agent (unknown: `turn.session_not_found`; another agent's:
//! `turn.session_other_context`) or ask `new_session`.
//!
//! As built: Sounding keeps no host-side store of Lumi conversations (the panel keeps its own in the window),
//! so these sessions live in memory and end when the app closes; at most [`MAX_CHATS`] sessions and
//! [`MAX_STORED`] messages each are kept, the oldest dropped first. A turn waits for the session's earlier
//! one (R-02.7) on a FIFO lock.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::lumi::Turn;

/// The most earlier messages a request carries back to the model (R-02.25).
pub(crate) const HISTORY_MESSAGES: usize = 4;
/// The most code points of one earlier message that go back to the model (R-02.25).
pub(crate) const HISTORY_CHARS: usize = 1500;
/// Sessions kept at once.
const MAX_CHATS: usize = 32;
/// Messages kept per session.
const MAX_STORED: usize = 16;

/// A command's refusal: the Lumi code and the sentence.
pub(crate) type Refusal = (&'static str, String);

struct Stored {
    user: bool,
    text: String,
    /// An answer that failed: stored, never replayed (R-02.26).
    failed: bool,
}

struct Chat {
    id: u64,
    owner: String,
    stored: Vec<Stored>,
    /// Held for the length of a turn, so two turns of one session never run at once and run in arrival order.
    turn: Arc<tokio::sync::Mutex<()>>,
}

/// The sessions of this run.
pub(crate) struct Chats {
    next: u64,
    chats: Vec<Chat>,
}

/// The earlier messages a request carries (R-02.25, R-02.26): the last [`HISTORY_MESSAGES`] that did not fail,
/// oldest first, each cut to [`HISTORY_CHARS`] code points. Tool results and attachments were never stored
/// (R-02.27), and Sounding proposes no cards, so there are no status lines.
fn replay(stored: &[Stored]) -> Vec<Turn> {
    let mut kept: Vec<Turn> = stored
        .iter()
        .rev()
        .filter(|m| !m.failed && !m.text.trim().is_empty())
        .take(HISTORY_MESSAGES)
        .map(|m| Turn {
            role: if m.user { "user" } else { "assistant" }.to_owned(),
            content: m.text.chars().take(HISTORY_CHARS).collect(),
        })
        .collect();
    kept.reverse();
    kept
}

impl Chats {
    pub(crate) const fn new() -> Self {
        Self { next: 1, chats: Vec::new() }
    }

    /// The session a command of `owner` runs in. Without a `requested` id the owner's latest session continues,
    /// or one is made when it has none or `fresh` asks for it. A named id must exist and be the owner's own.
    pub(crate) fn settle(&mut self, owner: &str, requested: Option<u64>, fresh: bool) -> Result<u64, Refusal> {
        if let Some(id) = requested {
            return match self.chats.iter().find(|c| c.id == id) {
                None => Err(("turn.session_not_found", "Esa conversación ya no existe.".to_owned())),
                Some(c) if c.owner != owner => Err((
                    "turn.session_other_context",
                    "Esa conversación pertenece a otro contexto.".to_owned(),
                )),
                Some(c) => Ok(c.id),
            };
        }
        if !fresh && let Some(c) = self.chats.iter().rev().find(|c| c.owner == owner) {
            return Ok(c.id);
        }
        let id = self.next;
        self.next += 1;
        if self.chats.len() >= MAX_CHATS {
            self.chats.remove(0);
        }
        self.chats.push(Chat {
            id,
            owner: owner.to_owned(),
            stored: Vec::new(),
            turn: Arc::new(tokio::sync::Mutex::new(())),
        });
        Ok(id)
    }

    /// The lock a turn of session `id` holds while it runs.
    pub(crate) fn turn_lock(&self, id: u64) -> Option<Arc<tokio::sync::Mutex<()>>> {
        self.chats.iter().find(|c| c.id == id).map(|c| Arc::clone(&c.turn))
    }

    /// The history of session `id` for the next request.
    pub(crate) fn history(&self, id: u64) -> Vec<Turn> {
        self.chats.iter().find(|c| c.id == id).map(|c| replay(&c.stored)).unwrap_or_default()
    }

    /// Stores a turn: the question, and the answer or, when it failed, the failure.
    pub(crate) fn record(&mut self, id: u64, question: &str, answer: Result<&str, &str>) {
        let Some(chat) = self.chats.iter_mut().find(|c| c.id == id) else {
            return;
        };
        chat.stored.push(Stored { user: true, text: question.to_owned(), failed: false });
        chat.stored.push(match answer {
            Ok(text) => Stored { user: false, text: text.to_owned(), failed: false },
            Err(why) => Stored { user: false, text: why.to_owned(), failed: true },
        });
        let excess = chat.stored.len().saturating_sub(MAX_STORED);
        chat.stored.drain(..excess);
    }
}

static CHATS: Mutex<Chats> = Mutex::new(Chats::new());

fn chats() -> MutexGuard<'static, Chats> {
    CHATS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// [`Chats::settle`] over this run's sessions.
pub(crate) fn settle(owner: &str, requested: Option<u64>, fresh: bool) -> Result<u64, Refusal> {
    chats().settle(owner, requested, fresh)
}

/// [`Chats::turn_lock`] over this run's sessions.
pub(crate) fn turn_lock(id: u64) -> Option<Arc<tokio::sync::Mutex<()>>> {
    chats().turn_lock(id)
}

/// [`Chats::history`] over this run's sessions.
pub(crate) fn history(id: u64) -> Vec<Turn> {
    chats().history(id)
}

/// [`Chats::record`] over this run's sessions.
pub(crate) fn record(id: u64, question: &str, answer: Result<&str, &str>) {
    chats().record(id, question, answer);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(turns: &[Turn]) -> Vec<&str> {
        turns.iter().map(|t| t.content.as_str()).collect()
    }

    #[test]
    fn an_agents_commands_continue_one_session_keyed_by_its_identity() {
        let mut chats = Chats::new();
        let a = chats.settle("key-a", None, false).expect("a session");
        assert_eq!(chats.settle("key-a", None, false), Ok(a));
        let b = chats.settle("key-b", None, false).expect("its own");
        assert_ne!(a, b);
    }

    #[test]
    fn a_named_session_must_exist_and_be_the_agents_own() {
        let mut chats = Chats::new();
        let mine = chats.settle("key-a", None, false).expect("a session");
        let theirs = chats.settle("key-b", None, false).expect("a session");
        assert_eq!(chats.settle("key-a", Some(mine), false), Ok(mine));
        assert_eq!(chats.settle("key-a", Some(theirs), false).map_err(|r| r.0), Err("turn.session_other_context"));
        assert_eq!(chats.settle("key-a", Some(999), false).map_err(|r| r.0), Err("turn.session_not_found"));
    }

    #[test]
    fn new_session_starts_another_which_continues_and_the_old_one_stays_named() {
        let mut chats = Chats::new();
        let first = chats.settle("key-a", None, false).expect("a session");
        let fresh = chats.settle("key-a", None, true).expect("a new one");
        assert_ne!(first, fresh);
        assert_eq!(chats.settle("key-a", None, false), Ok(fresh));
        assert_eq!(chats.settle("key-a", Some(first), false), Ok(first));
    }

    #[test]
    fn a_second_command_sees_the_first_exchange_and_a_new_session_does_not() {
        let mut chats = Chats::new();
        let id = chats.settle("key-a", None, false).expect("a session");
        chats.record(id, "first command", Ok("first answer"));
        let same = chats.settle("key-a", None, false).expect("the same session");
        assert_eq!(said(&chats.history(same)), ["first command", "first answer"]);
        let fresh = chats.settle("key-a", None, true).expect("a new one");
        assert!(chats.history(fresh).is_empty());
    }

    #[test]
    fn the_history_is_the_last_four_oldest_first_and_a_failed_answer_is_skipped_and_not_counted() {
        let mut chats = Chats::new();
        let id = chats.settle("k", None, false).expect("a session");
        chats.record(id, "q1", Ok("a1"));
        chats.record(id, "q2", Err("boom"));
        chats.record(id, "q3", Ok("a3"));
        // Stored: q1 a1 q2 (failed) q3 a3. Without the failure counting: a1 q2 q3 a3.
        assert_eq!(said(&chats.history(id)), ["a1", "q2", "q3", "a3"]);
        assert_eq!(
            chats.history(id).iter().map(|t| t.role.as_str()).collect::<Vec<_>>(),
            ["assistant", "user", "user", "assistant"]
        );
    }

    #[test]
    fn a_message_is_cut_to_1500_code_points_not_bytes() {
        let mut chats = Chats::new();
        let id = chats.settle("k", None, false).expect("a session");
        chats.record(id, &"\u{e9}\u{1f600}".repeat(1000), Ok("short"));
        let history = chats.history(id);
        assert_eq!(history[0].content.chars().count(), HISTORY_CHARS);
        assert!(history[0].content.starts_with("\u{e9}\u{1f600}\u{e9}"));
        assert_eq!(history[1].content, "short");
    }

    #[test]
    fn sessions_and_stored_messages_are_bounded() {
        let mut chats = Chats::new();
        let first = chats.settle("owner-0", None, false).expect("a session");
        for n in 1..=MAX_CHATS {
            chats.settle(&format!("owner-{n}"), None, false).expect("a session");
        }
        assert_eq!(chats.chats.len(), MAX_CHATS);
        assert_eq!(chats.settle("owner-0", Some(first), false).map_err(|r| r.0), Err("turn.session_not_found"));
        let id = chats.settle("busy", None, false).expect("a session");
        for n in 0..MAX_STORED {
            chats.record(id, &format!("q{n}"), Ok("a"));
        }
        assert_eq!(chats.chats.iter().find(|c| c.id == id).map(|c| c.stored.len()), Some(MAX_STORED));
    }

    #[test]
    fn two_turns_of_one_session_run_in_arrival_order() {
        let mut chats = Chats::new();
        let id = chats.settle("k", None, false).expect("a session");
        let lock = chats.turn_lock(id).expect("the lock");
        tauri::async_runtime::block_on(async {
            let first = lock.lock().await;
            let second = tauri::async_runtime::spawn({
                let lock = Arc::clone(&lock);
                async move {
                    let _held = lock.lock().await;
                }
            });
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            assert!(!second.inner().is_finished(), "the later turn waits while the earlier one runs");
            drop(first);
            second.await.expect("the later turn runs once the earlier ends");
        });
    }
}
