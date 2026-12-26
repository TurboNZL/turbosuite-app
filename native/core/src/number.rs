//! Numbers and lengths of time as they are spoken: "twenty five", "an hour and a half", "2 minutes 30".
use crate::pack::Pack;

/// `None` unless all of it is one number.
pub fn number(w: &[String], pack: &Pack) -> Option<u64> {
    let (mut total, mut now, mut any) = (0u64, 0u64, false);
    for x in w {
        if any && pack.join.contains(x) { continue }
        let n = x.parse::<u64>().ok().or_else(|| pack.numbers.get(x).copied())?;
        any = true;
        match n {
            100 => now = now.max(1).checked_mul(100)?,
            1000 => { total = total.checked_add(now.max(1).checked_mul(1000)?)?; now = 0 }
            _ => now = now.checked_add(n)?,
        }
    }
    any.then_some(total + now)
}

/// Seconds. "five minutes", "one hour and twenty minutes", "an hour and a half", "half an hour", "two and a half minutes", "a minute thirty".
pub fn duration(w: &[String], pack: &Pack) -> Option<u64> {
    let (mut sum, mut held, mut unit, mut half, mut any): (u64, Vec<String>, u64, bool, bool) = (0, vec![], 0, false, false);
    for x in w {
        if let Some(&u) = pack.units.get(x) {
            let n = if held.is_empty() { u64::from(!half) } else { number(&held, pack)? };
            sum = sum.checked_add(n.checked_mul(u)?)?;
            if half { sum += u / 2 }
            held.clear(); half = false; unit = u; any = true;
        } else if pack.half.contains(x) {
            // the "a" of "and a half" is no number of its own
            if held.last().is_some_and(|l| pack.ones.contains(l)) { held.pop(); }
            half = true
        } else if (held.is_empty() || half) && pack.join.contains(x) {
        } else if half && pack.ones.contains(x) { // half an hour
        } else { held.push(x.clone()) }
    }
    if !any { return None }
    // what comes after the last unit: "and a half", or "a minute thirty"
    if half { if !held.is_empty() { return None } sum += unit / 2 }
    else if !held.is_empty() { sum += number(&held, pack)?.checked_mul(match unit { 3600 => 60, 60 => 1, _ => return None })? }
    (sum > 0 && sum <= 7 * 86400).then_some(sum)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sentence::words;
    #[test] fn english() {
        let p = Pack::english();
        for (t, n) in [("five", 5), ("twenty five", 25), ("one hundred and twelve", 112), ("two thousand twenty six", 2026), ("90", 90)] { assert_eq!(number(&words(t), &p), Some(n), "{t}") }
        assert_eq!(number(&words("five apples"), &p), None);
        for (t, s) in [("five minutes", 300), ("one hour and twenty minutes", 4800), ("an hour and a half", 5400), ("half an hour", 1800), ("two and a half minutes", 150), ("a minute thirty", 90), ("two minutes thirty seconds", 150), ("10 seconds", 10), ("a minute and a half", 90), ("two hours", 7200), ("an hour", 3600)] { assert_eq!(duration(&words(t), &p), Some(s), "{t}") }
        for t in ["five", "minutes of fame", "a while", "zero minutes", "nine hundred hours"] { assert_eq!(duration(&words(t), &p), None, "{t}") }
    }
}
