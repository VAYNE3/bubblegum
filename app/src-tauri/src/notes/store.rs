//! Notes on disk: one SQLite file beside the history. The app and the MCP
//! server (another process) both open it, so every call opens its own
//! connection and SQLite does the sharing.

use anyhow::{anyhow, Result};
use rusqlite::{params, params_from_iter, Connection, OptionalExtension, Row};
use rusqlite_migration::{Migrations, M};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::flow::plain;

const MIGRATIONS: &[M] = &[M::up(
    "CREATE TABLE notes (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        title TEXT NOT NULL DEFAULT '',
        body TEXT NOT NULL DEFAULT '',
        summary TEXT NOT NULL DEFAULT '',
        plain TEXT NOT NULL DEFAULT '',
        created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL,
        duration_ms INTEGER NOT NULL DEFAULT 0
    );
    CREATE INDEX notes_created ON notes (created_at DESC);
    CREATE TABLE segments (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        note_id INTEGER NOT NULL REFERENCES notes (id) ON DELETE CASCADE,
        speaker TEXT NOT NULL,
        start_ms INTEGER NOT NULL,
        end_ms INTEGER NOT NULL,
        text TEXT NOT NULL,
        plain TEXT NOT NULL
    );
    CREATE INDEX segments_note ON segments (note_id, start_ms);",
)];

const PREVIEW_CHARS: usize = 180;

/// Who was talking: this computer's microphone, or its speakers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum Speaker {
    Me,
    Others,
}

impl Speaker {
    fn as_str(self) -> &'static str {
        match self {
            Self::Me => "me",
            Self::Others => "others",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Me => "Me",
            Self::Others => "Others",
        }
    }
}

/// Times are Unix milliseconds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
pub struct Note {
    pub id: i64,
    /// Empty until the user or a summary names it.
    pub title: String,
    /// What the user typed.
    pub body: String,
    /// Markdown.
    pub summary: String,
    pub created_at: i64,
    pub updated_at: i64,
    /// Recorded time; 0 for a note that was only typed.
    pub duration_ms: i64,
}

/// A stretch of speech, placed in the note's recorded time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
pub struct Segment {
    pub id: i64,
    pub note_id: i64,
    pub speaker: Speaker,
    pub start_ms: i64,
    pub end_ms: i64,
    pub text: String,
}

/// A note in a list.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
pub struct NoteCard {
    pub id: i64,
    pub title: String,
    /// The start of the note, or where a search matched.
    pub preview: String,
    pub created_at: i64,
    pub duration_ms: i64,
    pub has_summary: bool,
}

/// What to change; `None` leaves a field alone.
#[derive(Clone, Debug, Default, Serialize, Deserialize, Type)]
pub struct NotePatch {
    pub title: Option<String>,
    pub body: Option<String>,
    pub summary: Option<String>,
}

/// Which notes to list, newest first.
#[derive(Clone, Debug, Default)]
pub struct NoteFilter {
    /// Every word has to be somewhere in the note, its transcript included.
    pub query: String,
    pub since: Option<i64>,
    pub until: Option<i64>,
    pub limit: usize,
    pub offset: usize,
}

#[derive(Clone)]
pub struct NoteStore {
    path: PathBuf,
}

impl NoteStore {
    /// Opens the notes in `dir`, making the file the first time.
    pub fn open(dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(dir)?;
        let store = Self {
            path: dir.join("notes.db"),
        };
        let mut conn = store.connect()?;
        // Readers never wait for a writer, in either process.
        conn.pragma_update(None, "journal_mode", "WAL")?;
        Migrations::from_slice(MIGRATIONS).to_latest(&mut conn)?;
        Ok(store)
    }

    fn connect(&self) -> Result<Connection> {
        let conn = Connection::open(&self.path)?;
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.pragma_update(None, "foreign_keys", true)?;
        Ok(conn)
    }

    pub fn create(&self, title: &str, body: &str) -> Result<Note> {
        let now = now_ms();
        let conn = self.connect()?;
        conn.execute(
            "INSERT INTO notes (title, body, plain, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?4)",
            params![title, body, note_plain(title, body, ""), now],
        )?;
        let id = conn.last_insert_rowid();
        drop(conn);
        self.note(id)
    }

    pub fn note(&self, id: i64) -> Result<Note> {
        read_note(&self.connect()?, id)
    }

    pub fn update(&self, id: i64, patch: NotePatch) -> Result<Note> {
        self.edit(id, |note| {
            if let Some(title) = patch.title {
                note.title = title;
            }
            if let Some(body) = patch.body {
                note.body = body;
            }
            if let Some(summary) = patch.summary {
                note.summary = summary;
            }
        })
    }

    /// Reads, changes and writes a note as one step, so an edit made in the
    /// other process in between is never lost.
    pub fn edit(&self, id: i64, change: impl FnOnce(&mut Note)) -> Result<Note> {
        let mut conn = self.connect()?;
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let mut note = read_note(&tx, id)?;
        change(&mut note);
        note.updated_at = now_ms();
        tx.execute(
            "UPDATE notes SET title = ?2, body = ?3, summary = ?4, plain = ?5,
                updated_at = ?6, duration_ms = ?7 WHERE id = ?1",
            params![
                id,
                note.title,
                note.body,
                note.summary,
                note_plain(&note.title, &note.body, &note.summary),
                note.updated_at,
                note.duration_ms
            ],
        )?;
        tx.commit()?;
        Ok(note)
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        self.connect()?
            .execute("DELETE FROM notes WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Whether there is nothing in the note worth keeping.
    pub fn is_blank(&self, id: i64) -> Result<bool> {
        let note = self.note(id)?;
        Ok(note.title.trim().is_empty()
            && note.body.trim().is_empty()
            && note.summary.trim().is_empty()
            && self.segments(id)?.is_empty())
    }

    pub fn add_segment(
        &self,
        note_id: i64,
        speaker: Speaker,
        (start_ms, end_ms): (i64, i64),
        text: &str,
    ) -> Result<Segment> {
        let conn = self.connect()?;
        conn.execute(
            "INSERT INTO segments (note_id, speaker, start_ms, end_ms, text, plain)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                note_id,
                speaker.as_str(),
                start_ms,
                end_ms,
                text,
                plain(text)
            ],
        )?;
        let id = conn.last_insert_rowid();
        conn.execute(
            "UPDATE notes SET updated_at = ?2, duration_ms = MAX(duration_ms, ?3) WHERE id = ?1",
            params![note_id, now_ms(), end_ms],
        )?;
        Ok(Segment {
            id,
            note_id,
            speaker,
            start_ms,
            end_ms,
            text: text.to_string(),
        })
    }

    pub fn remove_segment(&self, id: i64) -> Result<()> {
        self.connect()?
            .execute("DELETE FROM segments WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn segments(&self, note_id: i64) -> Result<Vec<Segment>> {
        let conn = self.connect()?;
        let mut statement = conn.prepare(
            "SELECT id, note_id, speaker, start_ms, end_ms, text FROM segments
             WHERE note_id = ?1 ORDER BY start_ms, id",
        )?;
        let rows = statement.query_map([note_id], |row| {
            Ok(Segment {
                id: row.get(0)?,
                note_id: row.get(1)?,
                speaker: match row.get::<_, String>(2)?.as_str() {
                    "me" => Speaker::Me,
                    _ => Speaker::Others,
                },
                start_ms: row.get(3)?,
                end_ms: row.get(4)?,
                text: row.get(5)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn list(&self, filter: &NoteFilter) -> Result<Vec<NoteCard>> {
        let terms: Vec<String> = plain(&filter.query)
            .split_whitespace()
            .map(like_pattern)
            .collect();
        let mut sql = String::from(
            "SELECT n.id, n.title, n.body, n.summary, n.created_at, n.duration_ms,
                (SELECT text FROM segments s WHERE s.note_id = n.id ORDER BY start_ms LIMIT 1)
             FROM notes n WHERE n.created_at >= ? AND n.created_at <= ?",
        );
        let mut values: Vec<rusqlite::types::Value> = vec![
            filter.since.unwrap_or(i64::MIN).into(),
            filter.until.unwrap_or(i64::MAX).into(),
        ];
        for term in &terms {
            sql.push_str(
                " AND (n.plain LIKE ? ESCAPE '\\' OR EXISTS (SELECT 1 FROM segments s
                   WHERE s.note_id = n.id AND s.plain LIKE ? ESCAPE '\\'))",
            );
            values.push(term.clone().into());
            values.push(term.clone().into());
        }
        sql.push_str(" ORDER BY n.created_at DESC, n.id DESC LIMIT ? OFFSET ?");
        values.push((filter.limit as i64).into());
        values.push((filter.offset as i64).into());

        let conn = self.connect()?;
        let mut statement = conn.prepare(&sql)?;
        let mut cards = statement
            .query_map(params_from_iter(values), |row| {
                let summary: String = row.get(3)?;
                let body: String = row.get(2)?;
                let first: Option<String> = row.get(6)?;
                let source = [&summary, &body]
                    .into_iter()
                    .find(|text| !text.trim().is_empty())
                    .cloned()
                    .or(first)
                    .unwrap_or_default();
                Ok(NoteCard {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    preview: preview(&source),
                    created_at: row.get(4)?,
                    duration_ms: row.get(5)?,
                    has_summary: !summary.trim().is_empty(),
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        // A match in the transcript shows the words that matched.
        if let Some(term) = terms.first() {
            let mut hit = conn.prepare(
                "SELECT text FROM segments WHERE note_id = ?1 AND plain LIKE ?2 ESCAPE '\\'
                 ORDER BY start_ms LIMIT 1",
            )?;
            for card in &mut cards {
                let text: Option<String> = hit
                    .query_row(params![card.id, term], |row| row.get(0))
                    .optional()?;
                if let Some(text) = text {
                    card.preview = preview(&text);
                }
            }
        }
        Ok(cards)
    }
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn read_note(conn: &Connection, id: i64) -> Result<Note> {
    conn.query_row(
        "SELECT id, title, body, summary, created_at, updated_at, duration_ms
         FROM notes WHERE id = ?1",
        [id],
        |row: &Row| {
            Ok(Note {
                id: row.get(0)?,
                title: row.get(1)?,
                body: row.get(2)?,
                summary: row.get(3)?,
                created_at: row.get(4)?,
                updated_at: row.get(5)?,
                duration_ms: row.get(6)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| anyhow!("There is no note {id}"))
}

fn note_plain(title: &str, body: &str, summary: &str) -> String {
    plain(&format!("{title}\n{body}\n{summary}"))
}

fn like_pattern(term: &str) -> String {
    let mut pattern = String::from("%");
    for c in term.chars() {
        if matches!(c, '%' | '_' | '\\') {
            pattern.push('\\');
        }
        pattern.push(c);
    }
    pattern.push('%');
    pattern
}

/// The first words of `text` on one line, without Markdown marks.
fn preview(text: &str) -> String {
    let words = text
        .lines()
        .map(|line| line.trim_start_matches(['#', '-', '*', '>', ' ']))
        .map(|line| {
            line.trim_start_matches("[ ] ")
                .trim_start_matches("[x] ")
                .replace("**", "")
        })
        .filter(|line| !line.trim().is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    match words.char_indices().nth(PREVIEW_CHARS) {
        Some((end, _)) => format!("{}…", words[..end].trim_end()),
        None => words,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, NoteStore) {
        let dir = tempfile::tempdir().unwrap();
        let store = NoteStore::open(dir.path()).unwrap();
        (dir, store)
    }

    fn find(store: &NoteStore, query: &str) -> Vec<NoteCard> {
        store
            .list(&NoteFilter {
                query: query.into(),
                limit: 50,
                ..Default::default()
            })
            .unwrap()
    }

    #[test]
    fn search_reads_the_transcript_whatever_the_persian_spelling() {
        let (_dir, store) = store();
        let a = store.create("Budget", "").unwrap();
        let b = store.create("Other", "100% done").unwrap();
        store
            .add_segment(a.id, Speaker::Others, (0, 900), "من نمی‌خوام پرداختی رو عوض کنم")
            .unwrap();
        assert_eq!(find(&store, "نميخوام")[0].id, a.id);
        assert_eq!(find(&store, "budget پرداختی").len(), 1);
        assert_eq!(find(&store, "budget missing").len(), 0);
        assert_eq!(find(&store, "100%")[0].id, b.id);
        assert_eq!(find(&store, "1_0").len(), 0);
        assert_eq!(find(&store, "").len(), 2);
    }

    #[test]
    fn segments_set_the_length_and_go_with_their_note() {
        let (_dir, store) = store();
        let note = store.create("", "").unwrap();
        assert!(store.is_blank(note.id).unwrap());
        store
            .add_segment(note.id, Speaker::Others, (5_000, 7_000), "second")
            .unwrap();
        store
            .add_segment(note.id, Speaker::Me, (1_000, 2_000), "first")
            .unwrap();
        assert!(!store.is_blank(note.id).unwrap());
        assert_eq!(store.note(note.id).unwrap().duration_ms, 7_000);
        assert_eq!(store.segments(note.id).unwrap()[0].text, "first");
        store.delete(note.id).unwrap();
        assert!(store.segments(note.id).unwrap().is_empty());
        assert!(store.note(note.id).is_err());
    }

    #[test]
    fn a_patch_leaves_the_rest_alone() {
        let (_dir, store) = store();
        let note = store.create("Title", "Body").unwrap();
        let patch = NotePatch {
            summary: Some("## Decisions\n- [ ] **Ship** it".into()),
            ..Default::default()
        };
        let note = store.update(note.id, patch).unwrap();
        assert_eq!((note.title.as_str(), note.body.as_str()), ("Title", "Body"));
        assert_eq!(find(&store, "ship")[0].preview, "Decisions Ship it");
    }

    #[test]
    fn two_openers_share_one_file() {
        let (dir, store) = store();
        let other = NoteStore::open(dir.path()).unwrap();
        let note = other.create("From the other side", "").unwrap();
        assert_eq!(store.note(note.id).unwrap().title, "From the other side");
    }
}
