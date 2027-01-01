use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use sona::Term;
use std::path::Path;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Preferences {
    pub sounds: bool,
    pub glow: bool,
    pub eco: bool,
    pub panel_size: u8,
    pub panel_alpha: u8,
    pub palette: String,
    pub onboarded: bool,
    pub microphone: String,
    pub language: String,
    pub favorites: Vec<String>,
    pub auto_languages: Vec<String>,
    pub mixed_languages: Vec<String>,
    pub hold: bool,
    pub shortcut: String,
    pub history: bool,
    pub paste: bool,
    pub clean_text: bool,
    pub smart_numbers: bool,
    pub tech_terms: bool,
    pub denoise: bool,
    pub engine: String,
    pub voice_layout: bool,
    pub auto_stop: u8,
    pub terms: Vec<Term>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            sounds: true,
            glow: true,
            eco: false,
            panel_size: 100,
            panel_alpha: 100,
            palette: "coral".into(),
            onboarded: false,
            microphone: String::new(),
            language: "en".into(),
            favorites: vec![],
            auto_languages: vec![],
            mixed_languages: vec!["ru".into(), "en".into()],
            hold: true,
            shortcut: if cfg!(target_os = "macos") {
                "Fn"
            } else {
                "Ctrl+Shift+Space"
            }
            .into(),
            history: true,
            paste: true,
            clean_text: true,
            smart_numbers: false,
            tech_terms: false,
            denoise: false,
            engine: "tinyasr".into(),
            voice_layout: false,
            auto_stop: 0,
            terms: vec![],
        }
    }
}

impl Preferences {
    pub fn reconcile(&mut self, codes: &[String]) {
        if !matches!(self.language.as_str(), "auto" | "mixed") && !codes.contains(&self.language) {
            self.language = "ru".into()
        }
        for list in [
            &mut self.favorites,
            &mut self.auto_languages,
            &mut self.mixed_languages,
        ] {
            list.retain(|c| codes.contains(c));
        }
        if self.mixed_languages.len() < 2 {
            self.mixed_languages = vec!["ru".into(), "en".into()]
        }
    }
    pub fn validate(&self) -> Result<(), String> {
        if !(80..=110).contains(&self.panel_size) || !(60..=100).contains(&self.panel_alpha) {
            return Err("Проверь параметры панели.".into());
        }
        if self.engine != "tinyasr" && !crate::engines::valid(&self.engine) {
            return Err("Неизвестная модель".into());
        }
        if !matches!(self.language.as_str(), "auto" | "mixed")
            && !sona::packs::known(&self.language)
        {
            return Err("Неизвестный язык".into());
        }
        for list in [&self.favorites, &self.auto_languages, &self.mixed_languages] {
            let mut seen = std::collections::HashSet::new();
            if list
                .iter()
                .any(|c| !sona::packs::known(c) || !seen.insert(c))
            {
                return Err("Проверь список языков.".into());
            }
        }
        if self.mixed_languages.len() < 2 {
            return Err("Выбери хотя бы два языка для смены после паузы.".into());
        }
        if !matches!(self.auto_stop, 0 | 2 | 3 | 5) {
            return Err("Недоступная длительность паузы".into());
        }
        crate::shortcut::validate(&self.shortcut)?;
        if self.terms.len() > 200 {
            return Err("В словаре может быть до 200 правил".into());
        }
        let mut keys = std::collections::HashSet::new();
        for t in &self.terms {
            if [&t.spoken, &t.written]
                .into_iter()
                .any(|s| s.trim().is_empty() || s.chars().count() > 80)
            {
                return Err("Укажи от 1 до 80 символов в каждом поле".into());
            }
            if !t.language.is_empty() && !sona::packs::known(&t.language) {
                return Err("Неизвестный язык словаря".into());
            }
            if !keys.insert((&t.language, t.spoken.trim().to_lowercase())) {
                return Err("Такое слово уже есть в словаре".into());
            }
        }
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
pub struct Entry {
    pinned: bool,
    favorite: bool,
    source: String,
    id: i64,
    time: i64,
    language: String,
    duration: u64,
    text: String,
    original: Option<String>,
}
pub struct Store(Connection);

impl Store {
    pub fn open(path: &Path) -> Result<Self, String> {
        Self::initialize(Connection::open(path).map_err(err)?)
    }

    fn initialize(c: Connection) -> Result<Self, String> {
        c.execute_batch("PRAGMA secure_delete=ON;
          CREATE TABLE IF NOT EXISTS settings(id INTEGER PRIMARY KEY, data TEXT NOT NULL);
          CREATE TABLE IF NOT EXISTS history(id INTEGER PRIMARY KEY AUTOINCREMENT, created INTEGER NOT NULL DEFAULT (unixepoch()), language TEXT NOT NULL, duration INTEGER NOT NULL, content TEXT NOT NULL);").map_err(err)?;
        if !c
            .prepare("SELECT * FROM history")
            .map_err(err)?
            .column_names()
            .contains(&"original")
        {
            c.execute("ALTER TABLE history ADD COLUMN original TEXT", [])
                .map_err(err)?;
        }
        for (name, definition) in [
            ("pinned", "INTEGER NOT NULL DEFAULT 0"),
            ("favorite", "INTEGER NOT NULL DEFAULT 0"),
            ("source", "TEXT NOT NULL DEFAULT ''"),
        ] {
            if !c
                .prepare("SELECT * FROM history")
                .map_err(err)?
                .column_names()
                .contains(&name)
            {
                c.execute(
                    &format!("ALTER TABLE history ADD COLUMN {name} {definition}"),
                    [],
                )
                .map_err(err)?;
            }
        }
        Ok(Self(c))
    }
    fn settings_json(&self) -> Result<Option<String>, String> {
        use rusqlite::OptionalExtension;
        self.0
            .query_row("SELECT data FROM settings WHERE id=1", [], |r| r.get(0))
            .optional()
            .map_err(err)
    }
    pub fn load(&self) -> Result<Preferences, String> {
        self.settings_json()?
            .map(|s| serde_json::from_str(&s).map_err(err))
            .unwrap_or_else(|| Ok(Preferences::default()))
    }
    // Only recover a malformed preferences document. SQLite errors must not
    // trigger a reset. Keep the original in the same database, atomically.
    pub fn load_at_startup(&mut self) -> Result<(Preferences, bool), String> {
        let Some(raw) = self.settings_json()? else {
            return Ok((Preferences::default(), false));
        };
        if let Ok(prefs) = serde_json::from_str(&raw) {
            return Ok((prefs, false));
        }
        let safe = Preferences {
            history: false,
            paste: false,
            ..Preferences::default()
        };
        let tx = self.0.transaction().map_err(err)?;
        tx.execute(
            "CREATE TABLE IF NOT EXISTS settings_recovery (data TEXT NOT NULL)",
            [],
        )
        .map_err(err)?;
        tx.execute("INSERT INTO settings_recovery(data) VALUES (?1)", [&raw])
            .map_err(err)?;
        if tx
            .execute(
                "UPDATE settings SET data=?1 WHERE id=1 AND data=?2",
                params![serde_json::to_string(&safe).map_err(err)?, raw],
            )
            .map_err(err)?
            != 1
        {
            return Err("Settings changed during recovery".into());
        }
        tx.commit().map_err(err)?;
        Ok((safe, true))
    }
    pub fn save(&self, p: &Preferences) -> Result<(), String> {
        p.validate()?;
        self.0
            .execute(
                "INSERT OR REPLACE INTO settings VALUES (1,?1)",
                [serde_json::to_string(p).map_err(err)?],
            )
            .map_err(err)?;
        Ok(())
    }
    #[cfg(test)]
    pub fn record(
        &self,
        lang: &str,
        duration: u64,
        text: &str,
        original: Option<&str>,
    ) -> Result<(), String> {
        self.record_from(lang, duration, text, original, "")
    }
    pub fn record_from(
        &self,
        lang: &str,
        duration: u64,
        text: &str,
        original: Option<&str>,
        source: &str,
    ) -> Result<(), String> {
        self.0
            .execute(
                "INSERT INTO history(language,duration,content,original,source) VALUES (?1,?2,?3,?4,?5)",
                params![lang, duration, text, original,source],
            )
            .map_err(err)?;
        Ok(())
    }
    pub fn history(&self) -> Result<Vec<Entry>, String> {
        let mut query = self
            .0
            .prepare(
                "SELECT id, created, language, duration, content, original,pinned,favorite,source FROM history ORDER BY id DESC",
            )
            .map_err(err)?;
        let rows = query
            .query_map([], |r| {
                Ok(Entry {
                    id: r.get(0)?,
                    time: r.get(1)?,
                    language: r.get(2)?,
                    duration: r.get(3)?,
                    text: r.get(4)?,
                    original: r.get(5)?,
                    pinned: r.get(6)?,
                    favorite: r.get(7)?,
                    source: r.get(8)?,
                })
            })
            .map_err(err)?;
        rows.collect::<Result<_, _>>().map_err(err)
    }
    pub fn edit(&self, id: i64, text: &str) -> Result<(), String> {
        if text.trim().is_empty() {
            return Err("Введи текст диктовки.".into());
        }
        let count = self
            .0
            .execute(
                "UPDATE history SET content=?1 WHERE id=?2",
                params![text.trim(), id],
            )
            .map_err(err)?;
        if count == 0 {
            return Err("Диктовка уже удалена.".into());
        }
        Ok(())
    }
    pub fn restore(&self, e: Entry) -> Result<(), String> {
        self.0.execute("INSERT INTO history(id,created,language,duration,content,original,pinned,favorite,source) VALUES (?,?,?,?,?,?,?,?,?)",params![e.id,e.time,e.language,e.duration,e.text,e.original,e.pinned,e.favorite,e.source]).map_err(err)?;
        Ok(())
    }
    pub fn mark(&self, id: i64, pin: bool) -> Result<(), String> {
        self.0
            .execute(
                if pin {
                    "UPDATE history SET pinned=NOT pinned WHERE id=?"
                } else {
                    "UPDATE history SET favorite=NOT favorite WHERE id=?"
                },
                [id],
            )
            .map_err(err)?;
        Ok(())
    }
    pub fn delete(&self, id: Option<i64>) -> Result<(), String> {
        self.0
            .execute("DELETE FROM history WHERE ?1 IS NULL OR id=?1", [id])
            .map_err(err)?;
        Ok(())
    }
}
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[test]
fn legacy_history_survives_migration_and_reopen() {
    let c = Connection::open_in_memory().unwrap();
    c.execute_batch("CREATE TABLE history(id INTEGER PRIMARY KEY, created INTEGER, language TEXT, duration INTEGER, content TEXT);
        INSERT INTO history VALUES(7,123,'ru',2,'Первая запись');").unwrap();
    let store = Store::initialize(c).unwrap();
    let reopened = Store::initialize(store.0).unwrap();
    let entries = reopened.history().unwrap();
    assert_eq!(entries[0].id, 7);
    assert_eq!(entries[0].text, "Первая запись");
    assert!(entries[0].original.is_none());
}

#[test]
fn upgrades_old_preferences_and_edits_only_one_record() {
    let mut p: Preferences = serde_json::from_str(r#"{"language":"en","history":false}"#).unwrap();
    assert!(p.microphone.is_empty() && !p.history);
    assert!(p.clean_text && !p.voice_layout && p.auto_stop == 0);
    assert_eq!(p.palette, "coral");
    p.language = "mixed".into();
    p.auto_stop = 3;
    p.voice_layout = true;
    let store = Store::open(Path::new(":memory:")).unwrap();
    p.microphone = "USB Mic".into();
    store.save(&p).unwrap();
    assert_eq!(store.load().unwrap().microphone, "USB Mic");
    assert_eq!(store.load().unwrap().auto_stop, 3);
    p.auto_stop = 1;
    assert!(store.save(&p).is_err());
    store.record("ru", 4, "Раз", Some("Эм, раз")).unwrap();
    store.record("en", 8, "Two", None).unwrap();
    assert!(store.edit(2, " ").is_err());
    assert!(store.edit(3, "Missing").is_err());
    store.edit(1, "Один").unwrap();
    let rows = store.history().unwrap();
    assert_eq!(rows[1].text, "Один");
    assert_eq!(rows[1].duration, 4);
    assert_eq!(rows[1].original.as_deref(), Some("Эм, раз"));
    assert!(rows[0].original.is_none());
    assert_eq!(rows[0].text, "Two");
}

#[test]
fn settings_and_history_round_trip() {
    let store = Store::open(Path::new(":memory:")).unwrap();
    let mut p = store.load().unwrap();
    p.language = "auto".into();
    p.history = false;
    store.save(&p).unwrap();
    assert!(!store.load().unwrap().history);
    p.language = "invalid".into();
    assert!(store.save(&p).is_err());
    store.record("ru", 3, "Привет", None).unwrap();
    store.record("en", 5, "Hi", None).unwrap();
    let rows = store.history().unwrap();
    assert_eq!(rows[0].text, "Hi");
    store.delete(Some(rows[0].id)).unwrap();
    assert_eq!(store.history().unwrap()[0].text, "Привет");
    store.delete(None).unwrap();
    assert!(store.history().unwrap().is_empty());
}

#[test]
fn palette_survives_reopen_without_changing_other_preferences() {
    let store = Store::open(Path::new(":memory:")).unwrap();
    let mut prefs = store.load().unwrap();
    prefs.glow = false;
    prefs.palette = "mint".into();
    store.save(&prefs).unwrap();
    let restored = Store::initialize(store.0).unwrap().load().unwrap();
    assert_eq!(restored.palette, "mint");
    assert!(!restored.glow);
}

#[test]
fn platform_shortcut_default_preserves_saved_preferences() {
    let fresh: Preferences = serde_json::from_str("{}").unwrap();
    assert_eq!(
        fresh.shortcut,
        if cfg!(target_os = "macos") {
            "Fn"
        } else {
            "Ctrl+Shift+Space"
        }
    );
    assert!(fresh.hold);
    let saved: Preferences =
        serde_json::from_str(r#"{"shortcut":"Ctrl+Shift+Space","hold":false}"#).unwrap();
    assert_eq!(saved.shortcut, "Ctrl+Shift+Space");
    assert!(!saved.hold);
}

#[test]
fn undo_keeps_metadata() {
    let store = Store::initialize(Connection::open_in_memory().unwrap()).unwrap();
    store
        .record_from("en", 8, "Hello", Some("Um, hello"), "Safari")
        .unwrap();
    store.mark(1, true).unwrap();
    store.mark(1, false).unwrap();
    let e = store.history().unwrap().pop().unwrap();
    store.delete(Some(1)).unwrap();
    store.restore(e).unwrap();
    let e = store.history().unwrap().pop().unwrap();
    assert!(e.pinned && e.favorite && e.source == "Safari" && e.original.is_some());
}

#[test]
fn startup_recovers_only_invalid_preferences_and_keeps_history() {
    let mut store = Store::open(Path::new(":memory:")).unwrap();
    let (fresh, recovered) = store.load_at_startup().unwrap();
    assert!(!fresh.onboarded && !recovered);
    assert_eq!(fresh.language, "en");
    store.record("ru", 1, "Привет", None).unwrap();
    store
        .0
        .execute("INSERT INTO settings VALUES (1,'{broken')", [])
        .unwrap();
    let (prefs, recovered) = store.load_at_startup().unwrap();
    assert!(recovered && !prefs.history && !prefs.paste && !prefs.onboarded);
    assert_eq!(store.history().unwrap().len(), 1);
    let backup: String = store
        .0
        .query_row("SELECT data FROM settings_recovery", [], |row| row.get(0))
        .unwrap();
    assert_eq!(backup, "{broken");
    assert!(!store.load_at_startup().unwrap().1);
    store.0.execute("DROP TABLE settings", []).unwrap();
    assert!(store.load_at_startup().is_err());
}
