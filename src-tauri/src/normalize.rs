// Final-pass rules run after masking dictionary entries. Never infer a year,
// a currency or AM/PM from context alone.
use regex::{Captures, Regex};
use std::sync::LazyLock;

static CLOCK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"(?i)\b(в|к|до|после|на) ([0-9]{1,2}|час|один|два|три|четыре|пять|шесть|семь|восемь|девять|десять|одиннадцать|двенадцать)(?:[: ]([0-5][0-9]))? (утра|вечера|дня|ночи)\b"
).unwrap()
});
static DATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"(?i)\b([0-9]{1,2}) (января|февраля|марта|апреля|мая|июня|июля|августа|сентября|октября|ноября|декабря) ((?:19|20)[0-9]{2})(?: года)?\b"
).unwrap()
});
// Handle simple spoken quantities from engines that leave numbers as words.
// Keep unrecognized compounds intact rather than formatting the last word.
const SMALL: [&str; 20] = [
    "ноль",
    "один",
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
    "тринадцать",
    "четырнадцать",
    "пятнадцать",
    "шестнадцать",
    "семнадцать",
    "восемнадцать",
    "девятнадцать",
];
const TENS: [&str; 8] = [
    "двадцать",
    "тридцать",
    "сорок",
    "пятьдесят",
    "шестьдесят",
    "семьдесят",
    "восемьдесят",
    "девяносто",
];
static SPOKEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
    r"(?i)\b((?:{})(?: (?:{}|одна|две))?|{}|одна|две|сто) ((?:тысяч[аи]? |миллион(?:а|ов)? )?(?:руб(?:ль|ля|лей)|доллар(?:а|ов)? США|евро|процент(?:а|ов)?))\b",
    TENS.join("|"), SMALL[1..10].join("|"), SMALL.join("|")
)).unwrap()
});
fn spoken_amounts(s: &str) -> String {
    SPOKEN
        .replace_all(s, |c: &Captures| {
            let before = &s[..c.get(0).unwrap().start()];
            let prev = before
                .split_whitespace()
                .next_back()
                .unwrap_or("")
                .to_lowercase();
            if prev.ends_with("сот")
                || matches!(
                    prev.as_str(),
                    "сто"
                        | "двести"
                        | "триста"
                        | "четыреста"
                        | "тысяч"
                        | "тысяча"
                        | "тысячи"
                        | "миллион"
                        | "миллиона"
                        | "миллионов"
                        | "целых"
                        | "запятая"
                )
            {
                return c[0].to_owned();
            }
            let mut number = 0;
            for word in c[1].to_lowercase().split_whitespace() {
                number += match word {
                    "одна" => 1,
                    "две" => 2,
                    "сто" => 100,
                    w if TENS.contains(&w) => 10 * (TENS.iter().position(|v| *v == w).unwrap() + 2),
                    w => match SMALL.iter().position(|v| *v == w) {
                        Some(n) => n,
                        None => return c[0].to_owned(),
                    },
                }
            }
            format!("{number} {}", &c[2])
        })
        .into_owned()
}

static AMOUNT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"(?i)\b([0-9]{1,12})([.,][0-9]{1,2})?(?: (тысяч[аи]?|миллион(?:а|ов)?))? (руб(?:ль|ля|лей)|доллар(?:а|ов)? США|евро|процент(?:а|ов)?)\b"
).unwrap()
});
static GROUP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b[0-9]{5,12}\b").unwrap());
static TECH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"(?i)\b(?:гит[ -]?хаб|github|чат[ -]?джи[ -]?пи[ -]?ти|chatgpt|телеграм|telegram|вай[ -]?фай|wi-fi|джава[ -]?скрипт|javascript|тайп[ -]?скрипт|typescript|пайтон|python|докер|docker|ютуб|youtube)\b"
).unwrap()
});

pub fn brands(text: &str) -> String {
    TECH.replace_all(text, |c: &Captures| {
        let w = c.get(0).unwrap();
        let before = &text[..w.start()];
        let after = &text[w.end()..];
        if before.ends_with(['@', '/', '.', '#', '-'])
            || after.starts_with(['/', '@', '-'])
            || after
                .strip_prefix('.')
                .is_some_and(|s| s.starts_with(char::is_alphanumeric))
        {
            return w.as_str().to_owned();
        }
        match w.as_str().to_lowercase().replace([' ', '-'], "").as_str() {
            "гитхаб" | "github" => "GitHub",
            "чатджипити" | "chatgpt" => "ChatGPT",
            "телеграм" | "telegram" => "Telegram",
            "вайфай" | "wifi" => "Wi-Fi",
            "джаваскрипт" | "javascript" => "JavaScript",
            "тайпскрипт" | "typescript" => "TypeScript",
            "пайтон" | "python" => "Python",
            "докер" | "docker" => "Docker",
            "ютуб" | "youtube" => "YouTube",
            _ => w.as_str(),
        }
        .to_owned()
    })
    .into_owned()
}

fn group(s: &str) -> String {
    let mut out = String::new();
    for (i, d) in s.char_indices() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(' ');
        }
        out.push(d);
    }
    out
}

pub fn numbers(text: &str) -> String {
    let timed = CLOCK.replace_all(text, |c: &Captures| {
        let word = c[2].to_lowercase();
        let n = word
            .parse::<usize>()
            .ok()
            .or_else(|| super::quality::HOURS.iter().position(|v| *v == word))
            .or_else(|| (word == "один").then_some(1));
        let h = match (n, c[4].to_lowercase().as_str()) {
            (Some(h @ 1..=11), "дня" | "вечера") => h + 12,
            (Some(h @ 1..=11), "утра" | "ночи") => h,
            (Some(12), "дня") => 12,
            (Some(12), "ночи") => 0,
            _ => return c[0].to_owned(),
        };
        format!("{} {h:02}:{}", &c[1], c.get(3).map_or("00", |m| m.as_str()))
    });
    let dated = DATE.replace_all(&timed, |c: &Captures| {
        let months = [
            "января",
            "февраля",
            "марта",
            "апреля",
            "мая",
            "июня",
            "июля",
            "августа",
            "сентября",
            "октября",
            "ноября",
            "декабря",
        ];
        let Some(m) = months.iter().position(|s| *s == c[2].to_lowercase()) else {
            return c[0].to_owned();
        };
        let year = c[3].parse::<usize>().unwrap();
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let days = [
            31,
            28 + usize::from(leap),
            31,
            30,
            31,
            30,
            31,
            31,
            30,
            31,
            30,
            31,
        ];
        let day = c[1].parse::<usize>().unwrap();
        if day == 0 || day > days[m] {
            return c[0].to_owned();
        }
        format!("{day:02}.{:02}.{year}", m + 1)
    });
    let expanded = spoken_amounts(&dated);
    let money = AMOUNT.replace_all(&expanded, |c: &Captures| {
        let unit = c[4].to_lowercase();
        let symbol = if unit.starts_with("руб") {
            " ₽"
        } else if unit.starts_with("дол") {
            " $"
        } else if unit == "евро" {
            " €"
        } else {
            "%"
        };
        let fraction = c.get(2).map_or("", |s| s.as_str());
        let mult = match c.get(3) {
            None => "",
            Some(_) if !fraction.is_empty() || symbol == "%" => return c[0].to_owned(),
            Some(v) if v.as_str().to_lowercase().starts_with("тыс") => " 000",
            _ => " 000 000",
        };
        format!(
            "{}{}{}{}",
            group(&c[1]),
            fraction.replace('.', ","),
            mult,
            symbol
        )
    });
    GROUP
        .replace_all(&money, |c: &Captures| {
            let m = c.get(0).unwrap();
            let before = &money[..m.start()];
            let after = &money[m.end()..];
            // Group standalone quantities only when a unit disambiguates IDs.
            if !m.as_str().starts_with('0')
                && !before.ends_with(['+', '-', '.', ',', '/'])
                && [" кг", " км", " штук", " слов", " человек", " записей"]
                    .iter()
                    .any(|unit| after.starts_with(unit))
            {
                group(m.as_str())
            } else {
                m.as_str().to_owned()
            }
        })
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn russian_quantities() {
        assert_eq!(
            numbers("5 мая 2027 года в 5 вечера. 5000 рублей и 20 процентов."),
            "05.05.2027 в 17:00. 5 000 ₽ и 20%."
        );
        assert_eq!(
            numbers("К 12 ночи, после 9:15 утра. 2 миллиона евро, 12500 человек."),
            "К 00:00, после 09:15. 2 000 000 €, 12 500 человек."
        );
        assert_eq!(
            numbers("Пять тысяч рублей и двадцать три процента."),
            "5 000 ₽ и 23%."
        );
        for s in [
            "Сто пять тысяч рублей",
            "29 февраля 2027 года",
            "В пять. Код 123456.",
            "https://github.com/x",
            "1.2.3",
        ] {
            assert_eq!(numbers(s), s)
        }
    }
    #[test]
    fn protect_urls() {
        assert_eq!(
            brands("Гит хаб и чат джи пи ти. github.com, @docker, https://github.com/telegram"),
            "GitHub и ChatGPT. github.com, @docker, https://github.com/telegram"
        );
    }
}
