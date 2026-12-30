// The model owns large, fragmented allocations. Reuse a private worker between
// dictations and reap it on idle so the OS can reclaim the entire address space.
// Only anonymous pipes are used. The child has no window or microphone stream.
use super::{Preferences, engines};
use crossbeam_channel::{Receiver, bounded};
use serde::{Deserialize, Serialize};
use std::{
    io::{self, BufRead, BufReader, BufWriter, Read, Write},
    path::Path,
    process::{Child, ChildStdin, Command, Stdio},
    time::Duration,
};

const LOST: &str = "Распознавание прервано. Повтори запись.";
const MAX_BLOCK: usize = 4 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
pub struct ResultText {
    pub transcript: sona::Transcript,
    pub used_model: String,
    pub fallback: bool,
}

#[derive(Serialize, Deserialize)]
enum Reply {
    Loaded,
    Ready,
    Partial(Option<String>, bool),
    Done(ResultText),
    Failed(String),
}

fn send(out: &mut impl Write, reply: Reply) -> io::Result<()> {
    serde_json::to_writer(&mut *out, &reply)?;
    out.write_all(b"\n")?;
    out.flush()
}
fn block<'a>(input: &mut impl Read, buf: &'a mut Vec<u8>) -> io::Result<&'a [u8]> {
    let mut n = [0; 4];
    input.read_exact(&mut n)?;
    let len = u32::from_le_bytes(n) as usize;
    if len > MAX_BLOCK {
        return Err(io::ErrorKind::InvalidData.into());
    }
    buf.resize(len, 0);
    input.read_exact(buf)?;
    Ok(buf)
}

pub fn serve(models: &Path, extra: &Path) -> io::Result<()> {
    let mut input = BufReader::new(io::stdin().lock());
    let mut out = BufWriter::new(io::stdout().lock());
    let engine = match sona::Engine::with_packs(models, extra) {
        Ok(e) => e,
        Err(e) => {
            return send(
                &mut out,
                Reply::Failed(format!("Не удалось загрузить TinyASR. {e}")),
            );
        }
    };
    send(&mut out, Reply::Loaded)?;
    let mut bytes = Vec::new();
    let mut samples = Vec::new();
    loop {
        let (rate, prefs): (u32, Preferences) =
            serde_json::from_slice(block(&mut input, &mut bytes)?)?;
        if !(8000..=384000).contains(&rate) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut session = match super::begin(&engine, rate, &prefs) {
            Ok(s) => s,
            Err(e) => return send(&mut out, Reply::Failed(e)),
        };
        send(&mut out, Reply::Ready)?;
        let mut previous = String::new();
        loop {
            let data = block(&mut input, &mut bytes)?;
            if data.is_empty() {
                break;
            }
            if data.len() % 4 != 0 {
                return Err(io::ErrorKind::InvalidData.into());
            }
            samples.clear();
            samples.extend(
                data.as_chunks::<4>()
                    .0
                    .iter()
                    .map(|b| f32::from_le_bytes(*b)),
            );
            let draft = match session.push(&samples) {
                Ok(s) => s,
                Err(e) => return send(&mut out, Reply::Failed(e)),
            };
            let change = if !draft.is_empty() && draft != previous {
                previous.clear();
                previous.push_str(draft);
                Some(previous.clone())
            } else {
                None
            };
            send(
                &mut out,
                Reply::Partial(change, session.should_stop(prefs.auto_stop)),
            )?;
        }
        let mut used_model = "TinyASR".to_owned();
        let mut fallback = false;
        let result = session.finish_using(prefs.clean_text, prefs.voice_layout, |pcm, lang| {
            if !matches!(lang, "ru" | "en" | "uk") {
                return None;
            }
            let text = engines::recognize(&extra.join("engines"), &prefs.engine, lang, pcm);
            fallback = text.is_none();
            if !fallback {
                used_model = prefs.engine.clone()
            }
            text
        });
        let result = match result {
            Ok(transcript) => ResultText {
                transcript,
                used_model,
                fallback,
            },
            Err(e) => return send(&mut out, Reply::Failed(e)),
        };
        send(&mut out, Reply::Done(result))?;
    }
}

pub struct Worker {
    child: Child,
    input: BufWriter<ChildStdin>,
    replies: Receiver<Reply>,
    // A canceled or broken exchange cannot be reused.
    clean: bool,
    buffer: Vec<u8>,
}
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Worker {
    pub fn spawn(models: &Path, extra: &Path) -> Result<Self, String> {
        let mut cmd = Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let mut child = cmd
            .arg("--asr-worker")
            .arg(models)
            .arg(extra)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let input = BufWriter::new(child.stdin.take().unwrap());
        let output = child.stdout.take().unwrap();
        let (tx, replies) = bounded(1);
        let worker = Self {
            child,
            input,
            replies,
            clean: true,
            buffer: Vec::new(),
        };
        std::thread::Builder::new()
            .name("sona-results".into())
            .spawn(move || {
                for line in BufReader::new(output).lines() {
                    let Ok(line) = line else { break };
                    let Ok(reply) = serde_json::from_str(&line) else {
                        break;
                    };
                    if tx.send(reply).is_err() {
                        break;
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        match worker.receive(15)? {
            Reply::Loaded => Ok(worker),
            _ => Err(LOST.into()),
        }
    }
    pub fn running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
    pub fn reusable(&self) -> bool {
        self.clean
    }
    pub fn id(&self) -> u32 {
        self.child.id()
    }
    fn exchange(&mut self, timeout: u64) -> Result<Reply, String> {
        let size = self.buffer.len();
        if size > MAX_BLOCK {
            return Err(LOST.into());
        }
        self.input
            .write_all(&(size as u32).to_le_bytes())
            .and_then(|_| self.input.write_all(&self.buffer))
            .and_then(|_| self.input.flush())
            .map_err(|_| LOST)?;
        self.receive(timeout)
    }
    fn receive(&self, timeout: u64) -> Result<Reply, String> {
        match self.replies.recv_timeout(Duration::from_secs(timeout)) {
            Ok(Reply::Failed(e)) => Err(e),
            Ok(reply) => Ok(reply),
            Err(_) => Err(LOST.into()),
        }
    }
    pub fn start(&mut self, rate: u32, prefs: &Preferences) -> Result<Session<'_>, String> {
        self.clean = false;
        self.buffer.clear();
        serde_json::to_writer(&mut self.buffer, &(rate, prefs)).map_err(|e| e.to_string())?;
        match self.exchange(15)? {
            Reply::Ready => Ok(Session {
                worker: self,
                stop: false,
                second_pass: prefs.engine != "tinyasr",
            }),
            _ => Err(LOST.into()),
        }
    }
}
pub struct Session<'a> {
    worker: &'a mut Worker,
    pub stop: bool,
    second_pass: bool,
}
impl Session<'_> {
    pub fn push(&mut self, samples: &[f32], draft: &mut String) -> Result<(), String> {
        if samples.is_empty() {
            return Ok(());
        }
        self.worker.buffer.clear();
        self.worker
            .buffer
            .extend(samples.iter().flat_map(|x| x.to_le_bytes()));
        match self.worker.exchange(15)? {
            Reply::Partial(change, stop) => {
                self.stop = stop;
                if let Some(text) = change {
                    *draft = text
                }
                Ok(())
            }
            _ => Err(LOST.into()),
        }
    }
    pub fn finish(self) -> Result<ResultText, String> {
        self.worker.buffer.clear();
        match self
            .worker
            .exchange(if self.second_pass { 1260 } else { 30 })?
        {
            Reply::Done(result) => {
                self.worker.clean = true;
                Ok(result)
            }
            _ => Err(LOST.into()),
        }
    }
}

#[test]
fn rejects_partial_or_oversized_blocks() {
    let mut buf = vec![];
    assert!(block(&mut &[5, 0, 0, 0, 1][..], &mut buf).is_err());
    assert!(block(&mut &u32::MAX.to_le_bytes()[..], &mut buf).is_err());
    assert_eq!(
        block(&mut &[2, 0, 0, 0, 7, 9][..], &mut buf).unwrap(),
        [7, 9]
    );
}
