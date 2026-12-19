//! The race room's plain-text log: the only source for when someone forfeited.

use chrono::{DateTime, Utc};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEvent {
    /// One-second precision.
    pub at: DateTime<Utc>,
    pub kind: LogEventKind,
}

/// `who` is an index into the names given to [`parse_log`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogEventKind {
    Finished {
        who: usize,
    },
    FinishUndone {
        who: usize,
    },
    Forfeited {
        who: usize,
    },
    ForfeitUndone {
        who: usize,
    },
    Disqualified {
        who: usize,
    },
    DisqualificationUndone {
        who: usize,
    },
    Chat {
        author: String,
        text: String,
    },
    /// Any other system message, e.g. joins and the countdown.
    Other {
        text: String,
    },
}

/// Parse a race log. `names` are the entrants' full names.
///
/// Only exact system phrases about those names become race events, so chat
/// cannot pass for one.
pub fn parse_log(log: &str, names: &[&str]) -> Vec<LogEvent> {
    let mut messages: Vec<(DateTime<Utc>, String)> = Vec::new();
    for line in log.lines() {
        if let Some((at, text)) = split_timestamp(line) {
            messages.push((at, text.to_owned()));
        } else if let Some((_, text)) = messages.last_mut() {
            // Messages can span several lines.
            text.push('\n');
            text.push_str(line);
        }
    }
    messages
        .into_iter()
        .map(|(at, text)| LogEvent {
            at,
            kind: classify(text, names),
        })
        .collect()
}

/// Split `[2026-12-19 04:16:03+00:00] text`.
fn split_timestamp(line: &str) -> Option<(DateTime<Utc>, &str)> {
    let (stamp, text) = line.strip_prefix('[')?.split_once(']')?;
    let at = DateTime::parse_from_str(stamp, "%Y-%m-%d %H:%M:%S%:z").ok()?;
    Some((at.to_utc(), text.strip_prefix(' ').unwrap_or(text)))
}

fn classify(text: String, names: &[&str]) -> LogEventKind {
    let race_event = names.iter().enumerate().find_map(|(who, name)| {
        let phrase = text.strip_prefix(name)?.strip_prefix(' ')?;
        match phrase {
            "is no longer done." => Some(LogEventKind::FinishUndone { who }),
            "has forfeited from the race." => Some(LogEventKind::Forfeited { who }),
            "has un-forfeited from the race." => Some(LogEventKind::ForfeitUndone { who }),
            "has been disqualified from the race." => Some(LogEventKind::Disqualified { who }),
            _ if phrase.starts_with("has finished in ") => Some(LogEventKind::Finished { who }),
            _ if phrase.starts_with("has been disqualified from the race by ") => {
                Some(LogEventKind::Disqualified { who })
            }
            _ if phrase.starts_with("has been un-disqualified from the race by ") => {
                Some(LogEventKind::DisqualificationUndone { who })
            }
            _ => None,
        }
    });
    if let Some(event) = race_event {
        return event;
    }
    match text.split_once(": ") {
        Some((author, message)) => LogEventKind::Chat {
            author: author.to_owned(),
            text: message.to_owned(),
        },
        None => LogEventKind::Other { text },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str = include_str!("../../../fixtures/race-log.txt");
    const NAMES: [&str; 4] = ["Ada#0001", "Brook#0002", "Cleo#0003", "Dev#0004"];

    fn race_events() -> Vec<(String, LogEventKind)> {
        parse_log(LOG, &NAMES)
            .into_iter()
            .filter(|e| {
                !matches!(
                    e.kind,
                    LogEventKind::Chat { .. } | LogEventKind::Other { .. }
                )
            })
            .map(|e| (e.at.format("%H:%M:%S").to_string(), e.kind))
            .collect()
    }

    #[test]
    fn finds_race_events_and_ignores_imitations() {
        use LogEventKind::*;
        let expected = [
            ("03:10:00", Forfeited { who: 1 }),
            ("03:11:00", ForfeitUndone { who: 1 }),
            ("03:50:00", Finished { who: 0 }),
            ("03:50:05", FinishUndone { who: 0 }),
            ("04:00:27", Finished { who: 0 }),
            ("04:13:27", Finished { who: 1 }),
            ("04:16:03", Forfeited { who: 2 }),
            ("04:20:00", Disqualified { who: 3 }),
        ];
        assert_eq!(
            race_events(),
            expected.map(|(at, kind)| (at.to_owned(), kind))
        );
    }

    #[test]
    fn keeps_multi_line_chat_together() {
        let events = parse_log(LOG, &NAMES);
        let password = events.iter().find_map(|e| match &e.kind {
            LogEventKind::Chat { author, text } if author == "RandoBot" => Some(text),
            _ => None,
        });
        assert_eq!(password.unwrap(), "This seed has a password:\nNoteA NoteL");
    }

    #[test]
    fn survives_garbage() {
        assert!(parse_log("", &NAMES).is_empty());
        assert!(parse_log("<html>\n[nope] x\n[", &NAMES).is_empty());
    }
}
