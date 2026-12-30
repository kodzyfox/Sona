//! Offline, UI-independent dictation. Input is mono PCM at the device rate.
mod normalize;
pub mod packs;
mod quality;
mod signal;

#[derive(Default, Clone, Copy)]
pub struct Processing {
    pub denoise: bool,
    pub smart_numbers: bool,
    pub tech_terms: bool,
    pub second_pass: bool,
}
use regex::RegexBuilder;
use rubato::{FftFixedInOut, Resampler};
use serde::{Deserialize, Serialize};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
};
use tinyasr::{Event, Models, Options, SAMPLE_RATE, Session, Vad, VadState, Word, lid};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Term {
    #[serde(default)]
    pub language: String,
    pub spoken: String,
    pub written: String,
}

// A TinyASR session borrows its model. Keep the model pinned for this
// session even when the single-entry cache moves to another pack.
self_cell::self_cell!(
    struct LoadedSession {
        owner: Rc<Models>,
        #[not_covariant]
        dependent: Session,
    }
);

pub struct Engine {
    models: Rc<Models>,
    dir: PathBuf,
    extras: PathBuf,
    cache: RefCell<Option<(String, Rc<Models>)>>,
    threads: usize,
    detector: lid::Model,
    vad: Vad,
}

impl Engine {
    pub fn load(dir: &Path) -> Result<Self, String> {
        Self::with_packs(dir, dir)
    }
    pub fn with_packs(dir: &Path, extras: &Path) -> Result<Self, String> {
        let vad = dir.join("silero_vad.onnx");
        let mut models = Models::load_file(dir.join("en-ru-uk.tzf"), &vad)?;
        models.set_para_file(Some(&dir.join("tinypar.tpar")))?;
        let mut detector = lid::Model::from_file(dir.join("tinylid.bin"))?;
        let bytes = std::fs::read(vad).map_err(|e| e.to_string())?;
        detector.set_vad(&bytes)?;
        let vad = Vad::from_onnx(&bytes)?;
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
        detector.set_threads(threads);
        models.set_threads(threads);
        Ok(Self {
            models: Rc::new(models),
            dir: dir.into(),
            extras: extras.into(),
            cache: RefCell::new(None),
            threads,
            detector,
            vad,
        })
    }

    pub fn begin(&self, rate: u32, lang: &str, terms: Vec<Term>) -> Result<Dictation<'_>, String> {
        let codes = if lang == "mixed" {
            vec!["ru".to_owned(), "en".to_owned()]
        } else {
            packs::default_candidates(packs::available(&packs::installed(&self.extras)))
        };
        self.begin_with(rate, lang, terms, codes)
    }
    pub fn unload_extra(&self) {
        self.cache.borrow_mut().take();
    }
    fn model_for(&self, code: &str) -> Result<Rc<Models>, String> {
        if self.models.langs().contains(&code) {
            return Ok(self.models.clone());
        }
        let pack = packs::CATALOG
            .packs
            .iter()
            .find(|p| p.id != packs::BASE && p.has(code) && p.file(&self.extras).is_file())
            .ok_or_else(|| format!("Установи языковой пакет для «{code}» в настройках."))?;
        let mut cache = self.cache.borrow_mut();
        if let Some((id, model)) = &*cache
            && *id == pack.id
        {
            return Ok(model.clone());
        }
        *cache = None;
        let mut models =
            Models::load_file(pack.file(&self.extras), self.dir.join("silero_vad.onnx")).map_err(
                |_| {
                    format!(
                        "Не удалось открыть пакет {}. Переустанови его в настройках.",
                        pack.id
                    )
                },
            )?;
        models.set_para_file(Some(&self.dir.join("tinypar.tpar")))?;
        models.set_threads(self.threads);
        let rc = Rc::new(models);
        *cache = Some((pack.id.clone(), rc.clone()));
        Ok(rc)
    }
    pub fn begin_with(
        &self,
        rate: u32,
        lang: &str,
        terms: Vec<Term>,
        candidates: Vec<String>,
    ) -> Result<Dictation<'_>, String> {
        self.begin_processed(rate, lang, terms, candidates, Processing::default())
    }
    pub fn begin_processed(
        &self,
        rate: u32,
        lang: &str,
        terms: Vec<Term>,
        candidates: Vec<String>,
        options: Processing,
    ) -> Result<Dictation<'_>, String> {
        if matches!(lang, "auto" | "mixed") && candidates.is_empty() {
            return Err("Выбери языки распознавания.".into());
        }
        let mut d = Dictation {
            candidates,
            segments: vec![],
            engine: self,
            session: None,
            terms,
            // 350 ms of zero input helps the VAD catch speech starting in frame one.
            pcm: vec![0.; 5600],
            next_detection: 37600,
            resampler: Converter::new(rate)?,
            final_text: String::new(),
            draft: String::new(),
            mixed: lang == "mixed",
            completed: String::new(),
            language: String::new(),
            activity: Activity::default(),
            pending: vec![],
            options,
            filter: signal::Filter::default(),
            quiet: std::collections::VecDeque::new(),
            audio: Vec::new(),
            tail: 0,
        };
        if !matches!(lang, "auto" | "mixed") {
            d.choose(lang)?;
        }
        Ok(d)
    }
}

// Silero consumes exactly 512 mono samples (32 ms). Require sustained speech
// before timing a pause so silence on startup cannot finish a recording.
#[derive(Default)]
struct Activity {
    state: VadState,
    voiced: usize,
    heard: bool,
    quiet: usize,
}
impl Activity {
    fn observe(&mut self, p: f32) {
        if p > 0.5 || (self.voiced > 0 && p > 0.35) {
            self.voiced += 1;
            self.heard |= self.voiced >= 8;
            self.quiet = 0;
        } else {
            self.voiced = 0;
            if self.heard {
                self.quiet += 1;
            }
        }
    }
    fn should_stop(&self, seconds: u8) -> bool {
        seconds != 0 && self.quiet * 32 >= usize::from(seconds) * 1000
    }
}

struct Converter {
    fft: FftFixedInOut<f32>,
    remainder: Vec<f32>,
}

impl Converter {
    fn new(rate: u32) -> Result<Self, String> {
        let fft = FftFixedInOut::new(rate as usize, SAMPLE_RATE as usize, (rate / 50) as usize, 1)
            .map_err(|e| e.to_string())?;
        Ok(Self {
            fft,
            remainder: vec![],
        })
    }
    fn convert(&mut self, data: &[f32], flush: bool) -> Result<Vec<f32>, String> {
        self.remainder.extend_from_slice(data);
        let n = self.fft.input_frames_next();
        if flush {
            // Complete the last frame and drain the overlap-add filter.
            self.remainder
                .resize(self.remainder.len().div_ceil(n) * n + n, 0.);
        }
        let count = self.remainder.len() / n * n;
        let mut out = vec![];
        for chunk in self.remainder[..count].chunks_exact(n) {
            let frame = self
                .fft
                .process(&[chunk], None)
                .map_err(|e| e.to_string())?;
            out.extend_from_slice(&frame[0]);
        }
        self.remainder.drain(..count);
        Ok(out)
    }
}

pub struct Dictation<'a> {
    engine: &'a Engine,
    session: Option<LoadedSession>,
    candidates: Vec<String>,
    segments: Vec<(String, String)>,
    terms: Vec<Term>,
    pcm: Vec<f32>,
    next_detection: usize,
    resampler: Converter,
    final_text: String,
    draft: String,
    mixed: bool,
    completed: String,
    language: String,
    activity: Activity,
    pending: Vec<f32>,
    options: Processing,
    filter: signal::Filter,
    quiet: std::collections::VecDeque<[f32; 512]>,
    audio: Vec<f32>,
    tail: u8,
}

fn append(text: &mut String, words: &[Word]) {
    for w in words {
        if !text.is_empty() && !text.ends_with('\n') && !w.join {
            text.push(' ');
        }
        text.push_str(&w.text);
    }
}
impl Dictation<'_> {
    fn choose(&mut self, lang: &str) -> Result<(), String> {
        let start = std::time::Instant::now();
        let opts = Options {
            clock: Some(Box::new(move || start.elapsed().as_secs_f64())),
            ..Default::default()
        };
        let terms = self.terms_for(lang);
        let mut phrases: Vec<_> = terms
            .iter()
            .flat_map(|t| [t.spoken.as_str(), t.written.as_str()])
            .collect();
        if self.options.tech_terms && lang == "ru" {
            phrases.extend([
                "GitHub",
                "Telegram",
                "ChatGPT",
                "JavaScript",
                "TypeScript",
                "Python",
            ]);
        }
        self.session = Some(LoadedSession::try_new(
            self.engine.model_for(lang)?,
            |models| {
                let mut session = Session::new(models, lang, opts)?;
                session.set_context_phrases(&phrases, 0.);
                Ok::<_, String>(session)
            },
        )?);
        Ok(())
    }

    fn terms_for(&self, lang: &str) -> Vec<Term> {
        let mut terms: Vec<_> = self
            .terms
            .iter()
            .filter(|t| t.language == lang)
            .cloned()
            .collect();
        for t in self.terms.iter().filter(|t| t.language.is_empty()) {
            if !terms
                .iter()
                .any(|local| local.spoken.to_lowercase() == t.spoken.to_lowercase())
            {
                terms.push(t.clone());
            }
        }
        terms
    }
    fn events(&mut self, events: Vec<Event>) {
        for event in events {
            match event {
                Event::Commit(words) => {
                    append(&mut self.final_text, &words);
                    self.draft.clear();
                }
                Event::Replace(words) => {
                    self.final_text.clone_from(&self.completed);
                    append(&mut self.final_text, &words);
                    self.draft.clear();
                }
                Event::Partial { open, tail } => {
                    self.draft.clone_from(&self.final_text);
                    append(&mut self.draft, &open);
                    append(&mut self.draft, &tail);
                }
                Event::Eou { .. } => {}
            }
        }
    }

    fn decode(&mut self, flush: bool) -> Result<(), String> {
        if self.session.is_none() && (flush || self.pcm.len() >= self.next_detection) {
            let candidates: Vec<_> = self.candidates.iter().map(String::as_str).collect();
            if let Some((lang, confidence)) = self.engine.detector.detect(&self.pcm, &candidates) {
                // Wait for one more second on ambiguous openings, never delay finalization.
                if !flush && confidence < 0.70 && self.pcm.len() < 3 * 16000 {
                    self.next_detection = self.pcm.len() + 16000;
                    return Ok(());
                }
                self.choose(&lang)?;
            } else {
                // Keep a short pre-roll while the microphone is silent.
                let trim = self.pcm.len().saturating_sub(16000);
                self.pcm.drain(..trim);
                self.next_detection = self.pcm.len() + 16000;
            }
        }
        if let Some(session) = self.session.as_mut() {
            let events = session.with_dependent_mut(|_, s| s.push(&self.pcm));
            self.pcm.clear();
            self.events(events);
        }
        Ok(())
    }

    fn close_segment(&mut self) -> Result<(), String> {
        self.decode(true)?;
        if let Some(mut session) = self.session.take() {
            let (events, code) =
                session.with_dependent_mut(|_, s| (s.finish(), s.lang().to_owned()));
            self.events(events);
            let segment = self.final_text[self.completed.len()..].trim();
            if !segment.is_empty() {
                self.segments.push((code.clone(), segment.to_owned()));
            }
            if self.final_text != self.completed || !self.mixed {
                if self.language.is_empty() {
                    self.language = code;
                } else if self.language != code {
                    self.language = "mixed".into();
                }
            }
        }
        self.draft.clear();
        Ok(())
    }

    fn feed(&mut self, samples: &[f32], flush: bool) -> Result<(), String> {
        self.pending.extend(self.resampler.convert(samples, flush)?);
        // Preserve the last partial VAD frame. Extra zeros only enter the
        // detector, never extend the microphone capture after key-up.
        if flush && !self.pending.len().is_multiple_of(512) {
            self.pending
                .resize(self.pending.len().next_multiple_of(512), 0.);
        }
        let n = self.pending.len() / 512 * 512;
        for at in (0..n).step_by(512) {
            let frame = &mut self.pending[at..at + 512];
            if self.options.denoise {
                self.filter.high_pass(frame);
            }
            let p = self.engine.vad.chunk(&mut self.activity.state, frame);
            self.activity.observe(p);
            if self.options.denoise {
                self.filter.attenuate(frame, p);
            }
            // Keep a 320 ms lead-in and up to 640 ms after speech. The clock
            // and auto-stop still observe every frame, including long pauses.
            if p >= 0.1 {
                self.tail = 20;
            }
            if self.tail == 0 {
                if self.quiet.len() == 10 {
                    self.quiet.pop_front();
                }
                self.quiet.push_back(frame.try_into().unwrap());
            } else {
                self.tail -= 1;
                let start = self.pcm.len();
                for buffered in self.quiet.drain(..) {
                    self.pcm.extend_from_slice(&buffered);
                }
                self.pcm.extend_from_slice(frame);
                if self.options.second_pass {
                    self.audio.extend_from_slice(&self.pcm[start..]);
                }
            }
            // TinyLID re-evaluates the next phrase after 17 quiet frames.
            if self.mixed && self.activity.quiet == 17 {
                self.close_segment()?;
                self.completed.clone_from(&self.final_text);
                self.pcm.clear();
                self.pcm.resize(5600, 0.);
                self.tail = 0;
                self.next_detection = 37600;
            } else if self.session.is_none() && self.pcm.len() >= self.next_detection {
                self.decode(false)?;
            }
        }
        self.pending.drain(..n);
        if flush {
            self.close_segment()
        } else {
            self.decode(false)
        }
    }

    pub fn should_stop(&self, seconds: u8) -> bool {
        self.activity.should_stop(seconds)
    }

    pub fn push(&mut self, samples: &[f32]) -> Result<&str, String> {
        self.feed(samples, false)?;
        Ok(if self.draft.is_empty() {
            &self.final_text
        } else {
            &self.draft
        })
    }

    pub fn finish(self) -> Result<(String, String), String> {
        let result = self.finish_with(false, false)?;
        Ok((result.text, result.language))
    }

    pub fn finish_with(self, clean: bool, commands: bool) -> Result<Transcript, String> {
        self.finish_using(clean, commands, |_, _| None)
    }
    pub fn finish_using(
        mut self,
        clean: bool,
        commands: bool,
        refine: impl FnOnce(&[f32], &str) -> Option<String>,
    ) -> Result<Transcript, String> {
        self.feed(&[], true)?;
        if self.options.second_pass
            && !self.audio.is_empty()
            && !self.mixed
            && !self.language.is_empty()
            && let Some(text) = refine(&self.audio, &self.language).filter(|s| !s.trim().is_empty())
        {
            self.segments = vec![(self.language.clone(), text)];
        }
        let mut edited = vec![];
        let mut raw = vec![];
        for (code, part) in &self.segments {
            let supported = matches!(code.as_str(), "ru" | "en" | "uk");
            let (words, original) = render(
                part,
                &self.terms_for(code),
                clean && supported,
                commands && supported,
                self.options.smart_numbers && code == "ru",
                self.options.tech_terms && code == "ru",
            )?;
            raw.push(original.unwrap_or_else(|| words.clone()));
            edited.push(words);
        }
        let text = edited.join(" ");
        let original = (edited != raw).then(|| raw.join(" "));
        Ok(Transcript {
            text,
            language: self.language,
            original,
        })
    }
}

#[derive(Serialize, Deserialize)]
pub struct Transcript {
    pub text: String,
    pub language: String,
    pub original: Option<String>,
}

fn render(
    input: &str,
    terms: &[Term],
    clean: bool,
    commands: bool,
    numbers: bool,
    tech: bool,
) -> Result<(String, Option<String>), String> {
    // Hide matched dictionary terms from all editing rules. Restore in the
    // original order, including any punctuation specified by the user.
    let mut literals = Vec::new();
    let marker = '\u{e000}';
    if input.contains(marker) {
        return Ok((replace_terms(input, terms)?, None));
    }
    let masked = map_terms(input, terms, |term| {
        literals.push(term.written.as_str());
        marker.to_string()
    })?;
    let restore = |s: &str| {
        let mut parts = s.split(marker);
        let mut text = parts.next().unwrap_or_default().to_owned();
        for (literal, part) in literals.iter().zip(parts) {
            text.push_str(literal);
            text.push_str(part);
        }
        text
    };
    let original = restore(&masked);
    if !clean && !commands && !numbers && !tech {
        return Ok((original, None));
    }
    let mut edited = quality::format(&masked, clean, commands);
    if numbers {
        edited = normalize::numbers(&edited);
    }
    if tech {
        edited = normalize::brands(&edited);
    }
    if edited.matches(marker).count() != literals.len() {
        return Ok((original, None));
    }
    let edited = restore(&edited);
    let changed = edited != original;
    Ok((edited, changed.then_some(original)))
}

// Longest literal match first. Replacements never become input to another rule.
fn replace_terms(input: &str, terms: &[Term]) -> Result<String, String> {
    map_terms(input, terms, |term| term.written.clone())
}
fn map_terms<'a>(
    input: &str,
    terms: &'a [Term],
    mut render: impl FnMut(&'a Term) -> String,
) -> Result<String, String> {
    if terms.is_empty() || input.is_empty() {
        return Ok(input.to_owned());
    }
    let mut keys: Vec<_> = terms.iter().map(|t| &t.spoken).collect();
    keys.sort_by_key(|s| std::cmp::Reverse(s.len()));
    let parts: Vec<_> = keys.iter().map(|k| regex::escape(k)).collect();
    let re = RegexBuilder::new(&parts.join("|"))
        .case_insensitive(true)
        .build()
        .map_err(|e| e.to_string())?;
    let word = |c: char| c.is_alphanumeric() || c == '_';
    Ok(re
        .replace_all(input, |cap: &regex::Captures| {
            let m = cap.get(0).unwrap();
            if input[..m.start()].chars().next_back().is_some_and(word)
                || input[m.end()..].chars().next().is_some_and(word)
            {
                return m.as_str().to_string();
            }
            let key = m.as_str().to_lowercase();
            terms
                .iter()
                .find(|t| t.spoken.to_lowercase() == key)
                .map(&mut render)
                .unwrap_or_else(|| m.as_str().to_owned())
        })
        .into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edits_are_reversible_and_respect_custom_terms() {
        let terms = [Term {
            language: String::new(),
            spoken: "эм".into(),
            written: "M".into(),
        }];
        assert_eq!(
            render("Эм, я, я здесь.", &terms, true, true, true, true).unwrap(),
            ("M, я здесь.".into(), Some("M, я, я здесь.".into()))
        );
        assert_eq!(
            render("Эм, я, я здесь.", &terms, false, false, false, false).unwrap(),
            ("M, я, я здесь.".into(), None)
        );
    }

    #[test]
    fn silence_timer_waits_for_speech_and_resets_on_resume() {
        let mut voice = Activity::default();
        for _ in 0..300 {
            voice.observe(0.01);
        }
        assert!(!voice.should_stop(2));
        for _ in 0..12 {
            voice.observe(0.8);
        }
        for _ in 0..62 {
            voice.observe(0.1);
        }
        assert!(!voice.should_stop(2));
        voice.observe(0.2);
        assert!(voice.should_stop(2));
        assert!(!voice.should_stop(0));
        voice.observe(0.91);
        assert!(!voice.should_stop(2));
    }
    #[test]
    fn replacements_are_literal_and_do_not_cascade() {
        let terms = [
            ("гит", "Git"),
            ("гит хаб", "GitHub"),
            ("github", "$test"),
            ("c++", "C++"),
        ]
        .map(|(a, b)| Term {
            language: String::new(),
            spoken: a.into(),
            written: b.into(),
        });
        assert_eq!(
            replace_terms("Гит хаб, гитара и ГИТ. c++ github!", &terms).unwrap(),
            "GitHub, гитара и Git. C++ $test!"
        );
    }

    #[test]
    fn resampling_does_not_depend_on_chunk_boundaries() {
        for rate in [16000, 44100, 48000] {
            let data: Vec<_> = (0..rate).map(|i| (i as f32 * 0.1).sin()).collect();
            let mut r = Converter::new(rate).unwrap();
            let mut samples = vec![];
            for part in data.chunks(137) {
                samples.extend(r.convert(part, false).unwrap());
            }
            samples.extend(r.convert(&[], true).unwrap());
            assert_eq!(
                samples,
                Converter::new(rate).unwrap().convert(&data, true).unwrap()
            );
            assert_eq!(samples.len(), 16320);
        }
    }

    #[test]
    fn languages_and_context_are_ready_without_a_microphone() {
        let engine = Engine::load(Path::new("models")).unwrap();
        for lang in ["ru", "en", "uk"] {
            let terms = vec![Term {
                language: String::new(),
                spoken: "гит хаб".into(),
                written: "GitHub".into(),
            }];
            let mut session = engine.begin(44100, lang, terms).unwrap();
            session.push(&[0.; 4410]).unwrap();
            let result = session.finish().unwrap();
            assert!(result.0.is_empty());
            assert_eq!(result.1, lang);
        }
        assert!(engine.begin(48000, "en,ru", vec![]).is_err());
    }

    #[test]
    fn supported_languages_and_dictionary_scopes() {
        let engine = Engine::load(Path::new("models")).unwrap();
        let languages = engine.detector.languages();
        let missing: Vec<_> = packs::CATALOG
            .packs
            .iter()
            .flat_map(|p| &p.codes)
            .filter(|c| {
                let base = c.split(['-', '_']).next().unwrap();
                !languages.iter().any(|s| s == *c || s == base)
            })
            .collect();
        assert!(missing.is_empty(), "{missing:?}");
        let terms = vec![
            Term {
                language: String::new(),
                spoken: "beta".into(),
                written: "Beta".into(),
            },
            Term {
                language: "en".into(),
                spoken: "beta".into(),
                written: "BETA".into(),
            },
        ];
        let d = engine.begin(16000, "mixed", terms).unwrap();
        assert_eq!(replace_terms("beta", &d.terms_for("en")).unwrap(), "BETA");
        assert_eq!(replace_terms("beta", &d.terms_for("ru")).unwrap(), "Beta");
    }
    #[test]
    fn second_pass_respects_terms_and_can_fall_back() {
        let engine = Engine::load(Path::new("models")).unwrap();
        for success in [true, false] {
            let terms = vec![Term {
                spoken: "телеграм".into(),
                written: "TG".into(),
                language: "ru".into(),
            }];
            let mut d = engine
                .begin_processed(
                    16000,
                    "ru",
                    terms,
                    vec![],
                    Processing {
                        second_pass: true,
                        tech_terms: true,
                        smart_numbers: true,
                        ..Default::default()
                    },
                )
                .unwrap();
            d.audio.push(0.);
            d.segments.push(("ru".into(), "Текст TinyASR".into()));
            let result = d
                .finish_using(false, false, |_, _| {
                    success.then(|| "Телеграм в пять вечера".to_owned())
                })
                .unwrap();
            assert_eq!(
                result.text,
                if success {
                    "TG в 17:00"
                } else {
                    "Текст TinyASR"
                }
            );
            assert_eq!(
                result.original.as_deref(),
                success.then_some("TG в пять вечера")
            );
        }
    }

    #[test]
    fn real_models_handle_silence() {
        let engine = Engine::load(Path::new("models")).unwrap();
        let mut d = engine.begin(48000, "auto", vec![]).unwrap();
        d.push(&[0.; 96000]).unwrap();
        assert_eq!(d.quiet.len(), 10);
        assert!(d.audio.is_empty());
        assert_eq!(d.finish().unwrap().0, "");
    }
}
