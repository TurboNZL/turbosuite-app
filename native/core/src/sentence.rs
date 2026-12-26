//! Sentences as data. `play the? .query.`, `(turn|switch) on the (light|torch)`: words, `(a|b)` for one of these, `?` after a word or a group for
//! "may be left out", and `.name.` for free text. The TurboSuite apps describe their voice commands in it (docs/HOOKS.md).
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
enum Part { Word(String), OneOf(Vec<Vec<Part>>), Maybe(Vec<Part>), Free(String) }

#[derive(Debug, Clone)]
pub struct Sentence { parts: Vec<Part> }

#[derive(Debug, Clone, PartialEq)]
pub struct Found { pub free: BTreeMap<String, String>, pub score: i32 }

/// Lower case, without punctuation. Apostrophes go too: "what's" and "whats" are the same word.
pub fn words(text: &str) -> Vec<String> {
    let clean: String = text.to_lowercase().chars().filter(|c| !matches!(c, '\'' | '’')).map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    clean.split_whitespace().map(str::to_string).collect()
}

/// A slip of the ear in a longer word: one letter changed, missing or too many.
fn near(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let (s, l) = if a.len() <= b.len() { (&a, &b) } else { (&b, &a) };
    if s.len() < 5 || l.len() - s.len() > 1 { return false }
    let head = s.iter().zip(l.iter()).take_while(|(x, y)| x == y).count();
    let rest = if s.len() == l.len() { head + 1 } else { head };
    s[rest.min(s.len())..] == l[head + 1..]
}

impl Sentence {
    /// `None` when it is not written properly, or has no word of its own (it would match everything).
    pub fn read(text: &str) -> Option<Sentence> {
        let mut c: Vec<char> = text.to_lowercase().chars().filter(|c| !matches!(c, '\'' | '’')).collect();
        c.push(' ');
        let mut at = 0;
        let parts = Self::sequence(&c, &mut at, 0)?;
        (at >= c.len() && Self::has_word(&parts)).then_some(Sentence { parts })
    }
    fn has_word(p: &[Part]) -> bool { p.iter().any(|p| match p { Part::Word(_) => true, Part::OneOf(a) => a.iter().all(|s| Self::has_word(s)), _ => false }) }

    fn sequence(c: &[char], at: &mut usize, depth: usize) -> Option<Vec<Part>> {
        if depth > 8 { return None }
        let mut out = vec![];
        while *at < c.len() {
            let part = match c[*at] {
                ' ' => { *at += 1; continue }
                '|' | ')' => return (depth > 0).then_some(out),
                '(' => {
                    let mut all = vec![];
                    loop {
                        *at += 1;
                        all.push(Self::sequence(c, at, depth + 1)?);
                        match c.get(*at) { Some('|') => continue, Some(')') => break, _ => return None }
                    }
                    *at += 1;
                    Part::OneOf(all)
                }
                '.' => {
                    let from = *at + 1;
                    let len = c[from..].iter().position(|c| *c == '.')?;
                    *at = from + len + 1;
                    if len == 0 { return None }
                    Part::Free(c[from..from + len].iter().collect())
                }
                x if x.is_alphanumeric() => {
                    let from = *at;
                    while c[*at].is_alphanumeric() { *at += 1 }
                    Part::Word(c[from..*at].iter().collect())
                }
                '-' | ',' | '!' => { *at += 1; continue }
                _ => return None,
            };
            if c.get(*at) == Some(&'?') { *at += 1; out.push(Part::Maybe(vec![part])) } else { out.push(part) }
        }
        (depth == 0).then_some(out)
    }

    /// The whole of `said` has to fit. More of its own words means surer; free text and slips count against.
    pub fn find(&self, said: &[String]) -> Option<Found> {
        let mut best = None;
        let plan: Vec<&Part> = self.parts.iter().collect();
        Self::go(&plan, said, 0, &mut BTreeMap::new(), 0, 0, &mut best);
        best
    }

    fn go(plan: &[&Part], said: &[String], at: usize, free: &mut BTreeMap<String, String>, score: i32, slips: i32, best: &mut Option<Found>) {
        let Some((part, rest)) = plan.split_first() else {
            if at == said.len() && best.as_ref().is_none_or(|b| b.score < score) { *best = Some(Found { free: free.clone(), score }) }
            return;
        };
        let with = |seq: &[Part], best: &mut Option<Found>, free: &mut BTreeMap<String, String>| {
            let next: Vec<&Part> = seq.iter().chain(rest.iter().copied()).collect();
            Self::go(&next, said, at, free, score, slips, best);
        };
        match part {
            Part::Word(w) => if let Some(s) = said.get(at) {
                if s == w { Self::go(rest, said, at + 1, free, score + 10, slips, best) }
                else if slips == 0 && near(s, w) { Self::go(rest, said, at + 1, free, score + 4, 1, best) }
            },
            Part::OneOf(all) => for seq in all { with(seq, best, free) },
            Part::Maybe(seq) => { with(seq, best, free); with(&[], best, free) }
            Part::Free(name) => for end in at + 1..=said.len() {
                let old = free.insert(name.clone(), said[at..end].join(" "));
                Self::go(rest, said, end, free, score - (end - at) as i32, slips, best);
                match old { Some(o) => { free.insert(name.clone(), o); } None => { free.remove(name); } }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn find(s: &str, said: &str) -> Option<Found> { Sentence::read(s).unwrap().find(&words(said)) }
    #[test] fn matches() {
        let s = "add .item. to (my|the)? (to do|todo|tasks|task list|list)";
        for t in ["add milk to my tasks", "Add milk to tasks.", "add milk to the to do", "add milk to my task list"] { assert_eq!(find(s, t).unwrap().free["item"], "milk", "{t}") }
        assert_eq!(find(s, "add salt to taste to my list").unwrap().free["item"], "salt to taste");
        assert!(find(s, "add milk").is_none() && find(s, "please add milk to my tasks").is_none());
        assert!(find("what's playing", "whats playing").is_some() && find("what's playing", "What’s playing?").is_some());
    }
    #[test] fn surer_wins() {
        let fixed = find("play (the)? music", "play music").unwrap().score;
        assert!(fixed > find("play .query.", "play music").unwrap().score);
        assert!(find("navigate home", "navigate home").unwrap().score > find("navigate .place.", "navigate home").unwrap().score);
    }
    #[test] fn slips() {
        assert!(find("(cancel|stop) the timer", "cancel the timers").is_some());
        assert!(find("play .query.", "plan it").is_none()); // short words have to be right
        assert!(find("cancel the timer", "cancer the timers").is_none()); // one slip, not two
    }
    #[test] fn bad_ones_are_refused() { for s in ["", "(a|b", "a)", ".x.", ".x", "a | b", "[x]", "x?", "(a|.b.)"] { assert!(Sentence::read(s).is_none(), "{s}") } }
}
