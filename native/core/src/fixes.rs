//! What it keeps hearing wrong. When somebody corrects a sentence, the words that differ are kept, and put right the next time they are heard.
use crate::sentence::words;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Fix { pub heard: String, pub meant: String }
const MOST: usize = 200;

/// The part that differs. A short word alone is no good as a rule ("for" is not always "four"), so it takes its neighbours along.
pub fn learn(heard: &str, meant: &str) -> Option<Fix> {
    let (h, m) = (words(heard), words(meant));
    if h.is_empty() || m.is_empty() || h == m { return None }
    let mut a = h.iter().zip(&m).take_while(|(x, y)| x == y).count();
    let mut b = h[a..].iter().rev().zip(m[a..].iter().rev()).take_while(|(x, y)| x == y).count();
    let weak = |a: usize, b: usize| { let s = &h[a..h.len() - b]; s.is_empty() || (s.len() == 1 && s[0].chars().count() < 5) || a + b >= m.len() };
    while weak(a, b) && (a > 0 || b > 0) { if a > 0 { a -= 1 } if weak(a, b) && b > 0 { b -= 1 } }
    let (x, y) = (&h[a..h.len() - b], &m[a..m.len() - b]);
    // a wholly different sentence teaches nothing
    (!x.is_empty() && !y.is_empty() && x.len() <= 6 && y.len() <= 8).then(|| Fix { heard: x.join(" "), meant: y.join(" ") })
}
pub fn add(all: &mut Vec<Fix>, f: Fix) { all.retain(|o| o.heard != f.heard); all.push(f); if all.len() > MOST { all.remove(0); } }

/// Longer ones first. What was put in is not looked at again, so two rules cannot chase each other.
pub fn apply(all: &[Fix], text: &str) -> String {
    let w = words(text);
    let mut rules: Vec<(Vec<String>, &str)> = all.iter().map(|f| (words(&f.heard), f.meant.as_str())).filter(|r| !r.0.is_empty()).collect();
    rules.sort_by_key(|r| std::cmp::Reverse(r.0.len()));
    let (mut out, mut i, mut any) = (vec![], 0, false);
    while i < w.len() {
        if let Some((h, m)) = rules.iter().find(|(h, _)| w[i..].starts_with(h)) { out.push(m.to_string()); i += h.len(); any = true } else { out.push(w[i].clone()); i += 1 }
    }
    if any { out.join(" ") } else { text.into() }
}

/// Letters to change to get from one to the other.
fn apart(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut d: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() { let mut left = i; d[0] = i + 1; for (j, y) in b.iter().enumerate() { let up = d[j + 1]; d[j + 1] = (up + 1).min(d[j] + 1).min(left + usize::from(x != *y)); left = up } }
    d[b.len()]
}
/// Takes the wake word off the front, however it was understood ("hey tubo", "hayo turbo", "hey terrible"): it is known to have been said.
pub fn unwake(text: &str, phrase: &str) -> String {
    let (w, p) = (words(text), words(phrase));
    let (Some(last), first) = (p.last(), p.first()) else { return text.into() };
    let drop = (0..w.len().min(4)).find_map(|i| {
        let one = apart(&w[i], last);
        // in two pieces ("tur bo") goes before a poor match of the first piece alone
        if one > 1 && w.get(i + 1).is_some_and(|n| apart(&format!("{}{n}", w[i]), last) <= 1) { return Some(i + 2) }
        (one <= 2).then_some(i + 1)
    }).or_else(|| (p.len() > 1 && w.first() == first).then_some(2));
    let Some(mut n) = drop else { return text.into() };
    // the same number of words off the text as it was written, to keep its capitals and marks
    let mut rest = text;
    while n > 0 { let s = rest.trim_start_matches(|c: char| !c.is_alphanumeric()); if s.is_empty() { return String::new() } let e = s.find(|c: char| !c.is_alphanumeric() && !matches!(c, '\'' | '’')).unwrap_or(s.len()); rest = &s[e..]; n -= 1 }
    rest.trim_start_matches(|c: char| !c.is_alphanumeric()).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn l(a: &str, b: &str) -> Option<(String, String)> { learn(a, b).map(|f| (f.heard, f.meant)) }
    fn s(a: &str, b: &str) -> Option<(String, String)> { Some((a.into(), b.into())) }
    #[test] fn keeps_what_differs() {
        assert_eq!(l("play isaiah russia", "Play Isaiah Rashad."), s("russia", "rashad"));
        assert_eq!(l("navigate to tems", "navigate to Thames"), s("to tems", "to thames"));
        assert_eq!(l("play for you", "play four you"), s("play for", "play four"));
        assert_eq!(l("add milk my tasks", "add milk to my tasks").unwrap().1.contains(" to "), true);
        assert_eq!(l("same thing", "Same thing!"), None);
        assert_eq!(l("a b c d e f g h", "quite another sentence that has nothing at all in common"), None);
    }
    #[test] fn takes_the_wake_word_off() {
        for (a, b) in [("Hey Turbo, what time is it?", "what time is it?"), ("hey tubo open TurboKeep", "open TurboKeep"), ("Hey terrible pause", "pause"), ("Hay tur bo play Rope", "play Rope"), ("Turbo. Add milk", "Add milk"), ("what time is it", "what time is it"), ("Hey Turbo.", ""), ("Hey, Turbo, what's playing?", "what's playing?")] { assert_eq!(unwake(a, "hey turbo"), b, "{a}") }
    }
    #[test] fn puts_right() {
        let mut all = vec![]; for (a, b) in [("russia", "rashad"), ("to tems", "to thames"), ("rashad", "russia")] { add(&mut all, Fix { heard: a.into(), meant: b.into() }) }
        assert_eq!(apply(&all, "Play Isaiah Russia"), "play isaiah rashad");
        assert_eq!(apply(&all, "the River Tems"), "the River Tems");
        add(&mut all, Fix { heard: "russia".into(), meant: "russia".into() }); assert_eq!(all.len(), 3);
    }
}
