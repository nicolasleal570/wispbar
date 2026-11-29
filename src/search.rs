//! Search helpers that don't belong to one module: "did you mean" suggestions.

/// Edit distance with adjacent swaps counted as one edit (optimal string alignment).
fn distance(a: &[char], b: &[char]) -> usize {
    let (n, m) = (a.len(), b.len());
    let mut d = vec![vec![0usize; m + 1]; n + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for j in 0..=m {
        d[0][j] = j;
    }
    for i in 1..=n {
        for j in 1..=m {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut v = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = v;
        }
    }
    d[n][m]
}

/// The closest known phrase or word to a query that found nothing: within one edit for short
/// queries, two for longer ones. Whole titles are tried before their single words.
pub fn did_you_mean(q: &str, titles: &[String]) -> Option<String> {
    let q: Vec<char> = q.trim().to_lowercase().chars().collect();
    if q.len() < 4 {
        return None;
    }
    let limit = if q.len() <= 5 { 1 } else { 2 };
    let mut best: Option<(usize, String)> = None;
    let mut consider = |cand: &str| {
        let c: Vec<char> = cand.chars().collect();
        if c.len() < 3 || c == q || c.len().abs_diff(q.len()) > limit {
            return;
        }
        let dist = distance(&q, &c);
        if dist <= limit && best.as_ref().map_or(true, |(d, _)| dist < *d) {
            best = Some((dist, cand.to_string()));
        }
    };
    for t in titles {
        consider(t);
    }
    for t in titles {
        for w in t.split(|ch: char| !ch.is_alphanumeric()).filter(|w| !w.is_empty()) {
            consider(w);
        }
    }
    best.map(|(_, s)| s)
}
