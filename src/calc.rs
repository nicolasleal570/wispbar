//! Inline calculator: arithmetic, percentages, functions and unit conversions.

pub struct CalcResult {
    pub input: String,
    pub output: String,
    pub in_label: String,
    pub out_label: String,
    /// The plain value to copy.
    pub copy: String,
}

/// rem -> px rate (mechanics sheet).
pub const REM_PX: f64 = 16.0;
/// Work hours per day (mechanics sheet).
pub const WORK_HOURS: f64 = 8.0;

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Ident(String),
    Op(char),
    LP,
    RP,
}

fn lex(s: &str) -> Option<Vec<Tok>> {
    let c: Vec<char> = s.chars().collect();
    let mut i = 0;
    let mut out = vec![];
    while i < c.len() {
        let ch = c[i];
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        if ch.is_ascii_digit() || (ch == '.' && c.get(i + 1).map(|d| d.is_ascii_digit()).unwrap_or(false)) {
            let mut t = String::new();
            while i < c.len() {
                let d = c[i];
                if d.is_ascii_digit() || d == '.' {
                    t.push(d);
                    i += 1;
                } else if d == ','
                    && c.len() >= i + 4
                    && c[i + 1..i + 4].iter().all(|x| x.is_ascii_digit())
                    && c.get(i + 4).map(|x| !x.is_ascii_digit()).unwrap_or(true)
                {
                    i += 1; // thousands separator
                } else if (d == 'e' || d == 'E') && c.get(i + 1).map(|x| x.is_ascii_digit()).unwrap_or(false) {
                    t.push('e');
                    i += 1;
                } else if (d == 'e' || d == 'E')
                    && c.get(i + 1).map(|x| *x == '-' || *x == '+').unwrap_or(false)
                    && c.get(i + 2).map(|x| x.is_ascii_digit()).unwrap_or(false)
                {
                    // 1e-3: the sign is part of the exponent. The digit-only branch above cannot
                    // take it, so it is kept here and both characters are consumed.
                    t.push('e');
                    t.push(c[i + 1]);
                    i += 2;
                } else {
                    break;
                }
            }
            out.push(Tok::Num(t.parse().ok()?));
            continue;
        }
        if ch.is_alphabetic() || ch == '°' {
            let mut t = String::new();
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '°') {
                t.push(c[i]);
                i += 1;
            }
            out.push(Tok::Ident(t.to_lowercase()));
            continue;
        }
        let op = match ch {
            '+' | '-' | '*' | '/' | '^' | '%' | '!' => ch,
            '×' => '*',
            '÷' => '/',
            '−' => '-',
            '(' => {
                out.push(Tok::LP);
                i += 1;
                continue;
            }
            ')' => {
                out.push(Tok::RP);
                i += 1;
                continue;
            }
            _ => return None,
        };
        out.push(Tok::Op(op));
        i += 1;
    }
    Some(out)
}

#[derive(Clone, Copy)]
struct Val {
    v: f64,
    pct: bool,
}

struct P {
    t: Vec<Tok>,
    i: usize,
    ops: usize,
}

impl P {
    fn peek(&self) -> Option<&Tok> {
        self.t.get(self.i)
    }
    fn next(&mut self) -> Option<Tok> {
        let t = self.t.get(self.i).cloned();
        self.i += 1;
        t
    }

    fn expr(&mut self) -> Option<Val> {
        let mut l = self.term()?;
        loop {
            match self.peek() {
                Some(Tok::Op(o @ ('+' | '-'))) => {
                    let o = *o;
                    self.next();
                    let r = self.term()?;
                    self.ops += 1;
                    let sign = if o == '+' { 1.0 } else { -1.0 };
                    // "100 + 10%" adds ten percent of 100
                    l = if r.pct && !l.pct {
                        Val { v: l.v * (1.0 + sign * r.v / 100.0), pct: false }
                    } else {
                        Val { v: l.v + sign * r.v, pct: l.pct && r.pct }
                    };
                }
                _ => return Some(l),
            }
        }
    }

    fn term(&mut self) -> Option<Val> {
        let mut l = self.power()?;
        loop {
            let op = match self.peek() {
                Some(Tok::Op(o @ ('*' | '/'))) => *o,
                Some(Tok::Ident(s)) if s == "x" || s == "times" => '*',
                Some(Tok::Ident(s)) if s == "of" && l.pct => 'o',
                Some(Tok::Ident(s)) if s == "mod" => 'm',
                _ => return Some(l),
            };
            self.next();
            let r = self.power()?;
            self.ops += 1;
            let rv = if r.pct { r.v / 100.0 } else { r.v };
            let lv = if l.pct { l.v / 100.0 } else { l.v };
            l = Val {
                v: match op {
                    '*' => lv * rv,
                    '/' => lv / rv,
                    'o' => lv * r.v,
                    _ => lv.rem_euclid(rv),
                },
                pct: false,
            };
        }
    }

    fn power(&mut self) -> Option<Val> {
        let b = self.unary()?;
        if let Some(Tok::Op('^')) = self.peek() {
            self.next();
            let e = self.power()?;
            self.ops += 1;
            return Some(Val { v: b.v.powf(e.v), pct: false });
        }
        Some(b)
    }

    fn unary(&mut self) -> Option<Val> {
        match self.peek() {
            Some(Tok::Op('-')) => {
                self.next();
                let v = self.unary()?;
                Some(Val { v: -v.v, pct: v.pct })
            }
            Some(Tok::Op('+')) => {
                self.next();
                self.unary()
            }
            _ => self.postfix(),
        }
    }

    fn postfix(&mut self) -> Option<Val> {
        let mut v = self.primary()?;
        loop {
            match self.peek() {
                Some(Tok::Op('%')) => {
                    self.next();
                    v.pct = true;
                    self.ops += 1;
                }
                Some(Tok::Op('!')) => {
                    self.next();
                    if v.v < 0.0 || v.v.fract() != 0.0 || v.v > 170.0 {
                        return None;
                    }
                    v.v = (1..=v.v as u64).map(|x| x as f64).product();
                    self.ops += 1;
                }
                _ => return Some(v),
            }
        }
    }

    fn primary(&mut self) -> Option<Val> {
        match self.next()? {
            Tok::Num(n) => Some(Val { v: n, pct: false }),
            Tok::LP => {
                let v = self.expr()?;
                match self.next() {
                    Some(Tok::RP) => Some(v),
                    _ => None,
                }
            }
            Tok::Ident(name) => match name.as_str() {
                "pi" | "π" => Some(Val { v: std::f64::consts::PI, pct: false }),
                "e" => Some(Val { v: std::f64::consts::E, pct: false }),
                f => {
                    let arg = self.postfix()?;
                    self.ops += 1;
                    let a = arg.v;
                    let v = match f {
                        "sqrt" => a.sqrt(),
                        "cbrt" => a.cbrt(),
                        "sin" => a.sin(),
                        "cos" => a.cos(),
                        "tan" => a.tan(),
                        "asin" => a.asin(),
                        "acos" => a.acos(),
                        "atan" => a.atan(),
                        "ln" => a.ln(),
                        "log" => a.log10(),
                        "log2" => a.log2(),
                        "abs" => a.abs(),
                        "round" => a.round(),
                        "floor" => a.floor(),
                        "ceil" => a.ceil(),
                        "exp" => a.exp(),
                        _ => return None,
                    };
                    Some(Val { v, pct: false })
                }
            },
            _ => None,
        }
    }
}

fn eval_math(s: &str) -> Option<(f64, usize)> {
    let t = lex(s)?;
    if t.is_empty() {
        return None;
    }
    let mut p = P { t, i: 0, ops: 0 };
    let v = p.expr()?;
    if p.i != p.t.len() {
        return None;
    }
    let v = if v.pct { v.v / 100.0 } else { v.v };
    if !v.is_finite() {
        return None;
    }
    Some((v, p.ops))
}

#[derive(Clone, Copy, PartialEq)]
enum Dim {
    Length,
    Mass,
    Time,
    Data,
    Css,
    Temp,
}

/// (names, dimension, factor to base unit, display name)
const UNITS: &[(&[&str], Dim, f64, &str)] = &[
    (&["mm", "millimeter", "millimeters"], Dim::Length, 0.001, "Millimeters"),
    (&["cm", "centimeter", "centimeters"], Dim::Length, 0.01, "Centimeters"),
    (&["m", "meter", "meters", "metre", "metres"], Dim::Length, 1.0, "Meters"),
    (&["km", "kilometer", "kilometers"], Dim::Length, 1000.0, "Kilometers"),
    (&["in", "inch", "inches"], Dim::Length, 0.0254, "Inches"),
    (&["ft", "foot", "feet"], Dim::Length, 0.3048, "Feet"),
    (&["yd", "yard", "yards"], Dim::Length, 0.9144, "Yards"),
    (&["mi", "mile", "miles"], Dim::Length, 1609.344, "Miles"),
    (&["mg", "milligram", "milligrams"], Dim::Mass, 1e-6, "Milligrams"),
    (&["g", "gram", "grams"], Dim::Mass, 0.001, "Grams"),
    (&["kg", "kilogram", "kilograms", "kilo", "kilos"], Dim::Mass, 1.0, "Kilograms"),
    (&["t", "tonne", "tonnes"], Dim::Mass, 1000.0, "Tonnes"),
    (&["lb", "lbs", "pound", "pounds"], Dim::Mass, 0.453_592_37, "Pounds"),
    (&["oz", "ounce", "ounces"], Dim::Mass, 0.028_349_523_125, "Ounces"),
    (&["ms", "millisecond", "milliseconds"], Dim::Time, 0.001, "Milliseconds"),
    (&["s", "sec", "secs", "second", "seconds"], Dim::Time, 1.0, "Seconds"),
    (&["min", "mins", "minute", "minutes"], Dim::Time, 60.0, "Minutes"),
    (&["h", "hr", "hrs", "hour", "hours"], Dim::Time, 3600.0, "Hours"),
    (&["day", "days", "d"], Dim::Time, 86_400.0, "Days"),
    (&["workday", "workdays"], Dim::Time, WORK_HOURS * 3600.0, "Work Days"),
    (&["week", "weeks", "wk"], Dim::Time, 604_800.0, "Weeks"),
    (&["month", "months"], Dim::Time, 2_629_746.0, "Months"),
    (&["year", "years", "yr"], Dim::Time, 31_556_952.0, "Years"),
    (&["b", "byte", "bytes"], Dim::Data, 1.0, "Bytes"),
    (&["kb", "kilobyte", "kilobytes"], Dim::Data, 1e3, "Kilobytes"),
    (&["mb", "megabyte", "megabytes"], Dim::Data, 1e6, "Megabytes"),
    (&["gb", "gigabyte", "gigabytes"], Dim::Data, 1e9, "Gigabytes"),
    (&["tb", "terabyte", "terabytes"], Dim::Data, 1e12, "Terabytes"),
    (&["kib"], Dim::Data, 1024.0, "Kibibytes"),
    (&["mib"], Dim::Data, 1_048_576.0, "Mebibytes"),
    (&["gib"], Dim::Data, 1_073_741_824.0, "Gibibytes"),
    (&["px", "pixel", "pixels"], Dim::Css, 1.0, "Pixels"),
    (&["rem", "em"], Dim::Css, REM_PX, "REM"),
    (&["pt"], Dim::Css, 4.0 / 3.0, "Points"),
    (&["c", "°c", "celsius"], Dim::Temp, 0.0, "Celsius"),
    (&["f", "°f", "fahrenheit"], Dim::Temp, 1.0, "Fahrenheit"),
    (&["k", "kelvin"], Dim::Temp, 2.0, "Kelvin"),
];

static REM_RATE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static HOURS_RATE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Settings › General: pixels per rem and hours in a work day.
pub fn set_rates(rem_px: f64, work_hours: f64) {
    use std::sync::atomic::Ordering::Relaxed;
    REM_RATE.store(rem_px.to_bits(), Relaxed);
    HOURS_RATE.store(work_hours.to_bits(), Relaxed);
}

fn rate(cell: &std::sync::atomic::AtomicU64, default: f64) -> f64 {
    let v = f64::from_bits(cell.load(std::sync::atomic::Ordering::Relaxed));
    if v > 0.0 {
        v
    } else {
        default
    }
}

fn unit(name: &str) -> Option<(Dim, f64, &'static str)> {
    let n = name.trim().to_lowercase();
    UNITS.iter().find(|u| u.0.contains(&n.as_str())).map(|u| {
        let factor = match u.3 {
            "REM" => rate(&REM_RATE, REM_PX),
            "Work Days" => rate(&HOURS_RATE, WORK_HOURS) * 3600.0,
            _ => u.2,
        };
        (u.1, factor, u.3)
    })
}

fn to_kelvin(v: f64, k: f64) -> f64 {
    match k as i32 {
        0 => v + 273.15,
        1 => (v - 32.0) * 5.0 / 9.0 + 273.15,
        _ => v,
    }
}
fn from_kelvin(v: f64, k: f64) -> f64 {
    match k as i32 {
        0 => v - 273.15,
        1 => (v - 273.15) * 9.0 / 5.0 + 32.0,
        _ => v,
    }
}

fn conversion(q: &str) -> Option<CalcResult> {
    let lower = q.to_lowercase();
    let (left, right) = [" to ", " in ", " as "]
        .iter()
        .filter_map(|sep| lower.rfind(sep).map(|i| (i, sep.len())))
        .max_by_key(|x| x.0)
        .map(|(i, l)| (lower[..i].trim().to_string(), lower[i + l..].trim().to_string()))?;
    let to = unit(&right)?;
    // split the trailing unit word off the left side ("5 km", "5km", "(2+3) km")
    let split = left
        .char_indices()
        .rev()
        .take_while(|(_, c)| c.is_alphabetic() || *c == '°')
        .last()
        .map(|(i, _)| i)?;
    let from = unit(&left[split..])?;
    if from.0 != to.0 {
        return None;
    }
    let (v, _) = eval_math(&left[..split])?;
    let out = if from.0 == Dim::Temp {
        from_kelvin(to_kelvin(v, from.1), to.1)
    } else {
        v * from.1 / to.1
    };
    let short_to = right.clone();
    Some(CalcResult {
        input: format!("{} {}", fmt_num(v), left[split..].trim()),
        output: format!("{} {}", fmt_num(round_to(out, 4)), short_to),
        in_label: from.2.to_string(),
        out_label: to.2.to_string(),
        copy: fmt_plain(round_to(out, 4)),
    })
}

/// Conversions show at most this many decimals.
fn round_to(v: f64, places: i32) -> f64 {
    let m = 10f64.powi(places);
    (v * m).round() / m
}

/// Evaluates a search query. Returns None when it isn't a calculation.
pub fn evaluate(q: &str) -> Option<CalcResult> {
    let q = q.trim();
    if q.is_empty() || !q.chars().any(|c| c.is_ascii_digit() || c == 'π') {
        return None;
    }
    if let Some(r) = conversion(q) {
        return Some(r);
    }
    let (v, ops) = eval_math(q)?;
    if ops == 0 {
        return None; // a bare number isn't a calculation
    }
    Some(CalcResult {
        input: q.to_string(),
        output: fmt_num(v),
        in_label: "Expression".into(),
        out_label: words(v).unwrap_or_else(|| "Result".into()),
        copy: fmt_plain(v),
    })
}

fn fmt_plain(v: f64) -> String {
    if v.abs() >= 1e15 || (v != 0.0 && v.abs() < 1e-9) {
        return format!("{v:e}");
    }
    let s = format!("{:.10}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    if s == "-0" {
        "0".into()
    } else {
        s
    }
}

/// Number with thousands separators and up to ten decimals.
pub fn fmt_num(v: f64) -> String {
    let s = fmt_plain(v);
    if s.contains('e') {
        return s;
    }
    let (neg, s) = match s.strip_prefix('-') {
        Some(r) => (true, r.to_string()),
        None => (false, s),
    };
    let (int, frac) = match s.find('.') {
        Some(i) => (s[..i].to_string(), s[i..].to_string()),
        None => (s.clone(), String::new()),
    };
    let mut grouped = String::new();
    for (i, ch) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    format!("{}{}{}", if neg { "-" } else { "" }, grouped, frac)
}

/// Whole numbers spelled out ("One Thousand Two Hundred").
fn words(v: f64) -> Option<String> {
    if v.fract() != 0.0 || v.abs() >= 1e15 {
        return None;
    }
    let mut n = v.abs() as u64;
    if n == 0 {
        return Some("Zero".into());
    }
    const ONES: [&str; 20] = [
        "", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten", "Eleven", "Twelve", "Thirteen",
        "Fourteen", "Fifteen", "Sixteen", "Seventeen", "Eighteen", "Nineteen",
    ];
    const TENS: [&str; 10] = ["", "", "Twenty", "Thirty", "Forty", "Fifty", "Sixty", "Seventy", "Eighty", "Ninety"];
    const SCALES: [&str; 5] = ["", "Thousand", "Million", "Billion", "Trillion"];
    let chunk = |x: u64| -> String {
        let mut parts = vec![];
        if x >= 100 {
            parts.push(format!("{} Hundred", ONES[(x / 100) as usize]));
        }
        let r = x % 100;
        if r >= 20 {
            let t = TENS[(r / 10) as usize];
            if r % 10 > 0 {
                parts.push(format!("{}-{}", t, ONES[(r % 10) as usize]));
            } else {
                parts.push(t.to_string());
            }
        } else if r > 0 {
            parts.push(ONES[r as usize].to_string());
        }
        parts.join(" ")
    };
    let mut out = vec![];
    let mut i = 0;
    while n > 0 {
        let c = n % 1000;
        if c > 0 {
            let s = chunk(c);
            out.push(if SCALES[i].is_empty() { s } else { format!("{} {}", s, SCALES[i]) });
        }
        n /= 1000;
        i += 1;
    }
    out.reverse();
    let s = out.join(" ");
    Some(if v < 0.0 { format!("Minus {s}") } else { s })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn out(q: &str) -> String {
        evaluate(q).map(|r| r.output).unwrap_or_default()
    }

    #[test]
    fn math() {
        assert_eq!(out("2+3*4"), "14");
        assert_eq!(out("100 + 10%"), "110");
        assert_eq!(out("20% of 50"), "10");
        assert_eq!(out("2^10"), "1,024");
        assert_eq!(out("2e3*1"), "2,000");
        assert_eq!(out("1e-3*2"), "0.002");
        assert_eq!(out("sqrt 16"), "4");
        assert_eq!(out("(1+2)*3"), "9");
        assert_eq!(out("1/3"), "0.3333333333");
        assert!(evaluate("42").is_none());
        assert!(evaluate("hello").is_none());
    }

    #[test]
    fn units() {
        assert_eq!(out("1 km to m"), "1,000 m");
        assert_eq!(out("100 c to f"), "212 f");
        assert_eq!(out("2rem in px"), "32 px");
    }
}
