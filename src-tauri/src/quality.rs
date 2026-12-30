//! Conservative, reversible edits of a final transcript. No model or network calls.
use regex::{Captures, Regex};
use std::sync::LazyLock;

static HESITATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:э-?м+|э(?:-?э)+|м(?:-?м){2,}|uh+|um+|erm+|е(?:-е)+)[,.:…]*$").unwrap()
});

fn upper_first(s: &str) -> String {
    let mut chars = s.chars();
    let Some(c) = chars.next() else {
        return String::new();
    };
    c.to_uppercase().collect::<String>() + chars.as_str()
}

// Only collapse a false start. Do not deduplicate numbers, negatives, emphasis,
// names or arbitrary repeated words. Never look across a sentence boundary.
fn restart(words: &[&str], keys: &[String], i: usize) -> usize {
    if !matches!(
        keys[i].as_str(),
        "я" | "мы" | "ты" | "вы" | "він" | "ми" | "i" | "we" | "you" | "the"
    ) {
        return 0;
    }
    for n in (1..=4.min((keys.len() - i) / 2)).rev() {
        let j = i + n;
        if keys[i..j] != keys[j..j + n] || words[j - 1].ends_with(['.', '?', '!', ':']) {
            continue;
        }
        if n > 1 && !words[j - 1].ends_with([',', '…']) {
            continue;
        }
        if words[i..j].iter().any(|w| {
            !w.trim_end_matches([',', '…'])
                .chars()
                .all(char::is_alphabetic)
        }) {
            continue;
        }
        if n > 1
            && (words[i..j - 1].iter().any(|w| w.ends_with(','))
                || keys[i..j]
                    .iter()
                    .any(|s| matches!(s.as_str(), "не" | "нет" | "ні" | "no" | "not")))
        {
            continue;
        }
        return n;
    }
    0
}

fn disfluencies(line: &str) -> String {
    let words: Vec<_> = line.split_whitespace().collect();
    let keys: Vec<_> = words
        .iter()
        .map(|w| w.trim_end_matches([',', '…', '.', '?', '!']).to_lowercase())
        .collect();
    let mut i = 0;
    let mut changed = false;
    let mut capitalize = false;
    let mut text = String::new();
    while i < words.len() {
        let literal = (i > 0
            && matches!(
                keys[i - 1].as_str(),
                "слово" | "буква" | "букву" | "литера" | "letter" | "word"
            ))
            || words[i]
                .trim_end_matches([',', '.'])
                .chars()
                .all(char::is_uppercase);
        let skip = if !literal && HESITATION.is_match(words[i]) {
            1
        } else if keys[i] == "ну"
            && words[i].ends_with(',')
            && words.get(i + 1).is_some_and(|s| HESITATION.is_match(s))
        {
            1
        } else if keys[i] == "ну"
            && words.get(i + 1) == Some(&"вот,")
            && words.get(i + 2).is_some_and(|s| HESITATION.is_match(s))
        {
            2
        } else {
            restart(&words, &keys, i)
        };
        if skip > 0 {
            changed = true;
            capitalize |= text.is_empty() || text.ends_with(['.', '!', '?']);
            if text.ends_with(',')
                && HESITATION.is_match(words[i])
                && keys.get(i + 1).is_none_or(|next| {
                    !matches!(
                        next.as_str(),
                        "но" | "а"
                            | "чтобы"
                            | "что"
                            | "когда"
                            | "если"
                            | "где"
                            | "как"
                            | "почему"
                            | "but"
                    )
                })
            {
                text.pop();
            }
            if !text.is_empty() && words[i].ends_with('.') && !text.ends_with(['.', '!', '?']) {
                text.push('.');
                capitalize = true;
            }
            i += skip;
            continue;
        }
        let word = words[i];
        if !text.is_empty() {
            text.push(' ');
        }
        if capitalize {
            text.push_str(&upper_first(word));
        } else {
            text.push_str(word);
        }
        capitalize = false;
        i += 1;
    }
    if !changed || text.is_empty() {
        line.to_owned()
    } else {
        text
    }
}

// Restrict question repair to short, self-contained constructions. A clause
// like "Когда будет время, позвони." remains a statement.
static QUESTION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(^|[.!?]\s+)((?:когда (?:тебе|вам|нам) (?:будет )?удобно|как (?:у (?:тебя|вас) )?дела|как (?:ты|вы)|что нового|ты (?:здесь|дома|на связи)|во сколько (?:встреча|созвон|начинаем)|когда (?:встреча|начинаем)|где ты|what time is (?:the meeting|our call)|are you (?:there|free|ready)|(?:сколько|который) (?:сейчас )?(?:времени|час)|коли (?:тобі|вам) зручно|how are you|what time is it))\.($|\s)").unwrap()
});

pub(super) const HOURS: [&str; 13] = [
    "ноль",
    "час",
    "два",
    "три",
    "четыре",
    "пять",
    "шесть",
    "семь",
    "восемь",
    "девять",
    "десять",
    "одиннадцать",
    "двенадцать",
];
const CORRECTION: &str = r"[,.…]?\s+(?:ой,?\s+нет|нет,?\s+точнее|точнее|ой,?\s+то\s+есть)[,.:]?\s+";
static TIME: LazyLock<Regex> = LazyLock::new(|| {
    let hour = format!("(?:[01]?[0-9]|2[0-3]|{})", HOURS.join("|"));
    Regex::new(&format!(
        r"(?i)\b(в) {hour}\b{CORRECTION}(?:в )?({hour})\b( утра| вечера| дня| ночи)?"
    ))
    .unwrap()
});
static DAY: LazyLock<Regex> = LazyLock::new(|| {
    let day = "(?:сегодня|завтра|послезавтра|вчера|позавчера)";
    Regex::new(&format!(r"(?i)\b({day})\b{CORRECTION}({day})\b")).unwrap()
});

fn corrections(s: &str) -> String {
    let time = TIME.replace_all(s, |c: &Captures| {
        let hour = c[2].to_lowercase();
        let n = hour
            .parse::<usize>()
            .ok()
            .or_else(|| HOURS.iter().position(|v| *v == hour));
        let suffix = c.get(3).map_or("", |v| v.as_str());
        let h = match (n, suffix.to_lowercase().as_str()) {
            (Some(h @ 1..=11), " вечера" | " дня") => Some(h + 12),
            (Some(h @ 1..=11), " утра" | " ночи") => Some(h),
            (Some(12), " дня") => Some(12),
            (Some(12), " ночи") => Some(0),
            _ => None,
        };
        if let Some(h) = h {
            format!("{} {h:02}:00", &c[1])
        } else {
            format!("{} {}{}", &c[1], &c[2], suffix)
        }
    });
    DAY.replace_all(&time, |c: &Captures| {
        if c[1].starts_with(char::is_uppercase) {
            upper_first(&c[2])
        } else {
            c[2].to_lowercase()
        }
    })
    .into_owned()
}

static BREAK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)([.!?…,])\s+(новый абзац|новий абзац|new paragraph|новая строка|новий рядок|new line)[,.:!?]\s+").unwrap()
});

// Only interpret an isolated command between two phrases, not "добавь новый абзац".
fn layout(line: &str) -> String {
    let mut result = String::new();
    let mut start = 0;
    for c in BREAK.captures_iter(line) {
        let m = c.get(0).unwrap();
        let before = &line[start..m.start()];
        if start > 0 {
            result.push_str(&upper_first(before));
        } else {
            result.push_str(before);
        }
        result.push_str(if &c[1] == "," { "." } else { &c[1] });
        result.push_str(
            if matches!(
                c[2].to_lowercase().as_str(),
                "новая строка" | "новий рядок" | "new line"
            ) {
                "\n"
            } else {
                "\n\n"
            },
        );
        start = m.end();
    }
    if start == 0 {
        return line.to_owned();
    }
    result.push_str(&upper_first(&line[start..]));
    result
}

pub(super) fn format(text: &str, clean: bool, commands: bool) -> String {
    text.split('\n')
        .map(|line| {
            let mut value = if clean {
                corrections(&disfluencies(line))
            } else {
                line.to_owned()
            };
            if commands {
                value = layout(&value);
            }
            if clean {
                // Adjacent questions share a boundary.
                for _ in 0..2 {
                    value = QUESTION.replace_all(&value, "$1$2?$3").into_owned();
                }
            }
            value
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adjacent_questions_and_compound_hesitations() {
        assert_eq!(
            format("Ну, эм, во сколько встреча. Ты дома.", true, false),
            "Во сколько встреча? Ты дома?"
        );
        assert_eq!(
            format("Когда начинаем ремонт, будет шумно.", true, false),
            "Когда начинаем ремонт, будет шумно."
        );
    }
    #[test]
    fn russian_meeting_and_explicit_revisions() {
        for phrase in [
            "в пять, ой, нет, в шесть вечера",
            "в 5. Ой, нет, в 6 вечера",
        ] {
            assert_eq!(
                format(
                    &format!("Эм, привет, давай встретимся завтра {phrase} и обсудим наш проект."),
                    true,
                    false
                ),
                "Привет, давай встретимся завтра в 18:00 и обсудим наш проект."
            );
        }
        assert_eq!(
            format("Сегодня, точнее, завтра в 12.", true, true),
            "Завтра в 12."
        );
    }

    #[test]
    fn false_starts_and_spoken_paragraphs() {
        assert_eq!(
            format(
                "Э-э-э, я, я хотел бы, я хотел бы дать ответ, новый абзац, это важно.",
                true,
                true
            ),
            "Я хотел бы дать ответ.\n\nЭто важно."
        );
        assert_eq!(
            format("Um, I, I think so. New line. Yes!", true, true),
            "I think so.\nYes!"
        );
        assert_eq!(
            format("Е-е-е, ми, ми вдома. Новий абзац. Дякую!", true, true),
            "Ми вдома.\n\nДякую!"
        );
        assert_eq!(format("Ну вот, эээ, начнём.", true, true), "Начнём.");
        assert_eq!(
            format(
                "Я хочу, эм, сказать. Новый абзац. Когда тебе будет удобно.",
                true,
                true
            ),
            "Я хочу сказать.\n\nКогда тебе будет удобно?"
        );
        assert_eq!(
            format("Когда будет время, позвони.", true, true),
            "Когда будет время, позвони."
        );
    }

    #[test]
    fn keep_emphasis_literals_negation_and_existing_layout() {
        for s in [
            "Очень, очень важно. Нет, нет! Да, да.",
            "Ну вот и всё.",
            "Три три ноль ноль.",
            "В 5, нет, в 6 не надо.",
            "Я. Я дома.",
            "Эм.",
            "Буква эм. Название МММ.",
            "Я не хочу, я не хочу.",
            "Напиши новый абзац, пожалуйста.",
            "Слово «эм» и команда «новый абзац».",
            "https://a.b/um 7.5.3\n\nЭмма Иванова.",
            "Я не думаю, я не знаю.",
        ] {
            assert_eq!(format(s, true, true), s);
        }
        let s = "Эм, тест. Новый абзац. Продолжаем.";
        assert_eq!(format(s, false, false), s);
        assert_eq!(format(s, true, false), "Тест. Новый абзац. Продолжаем.");
    }
}
