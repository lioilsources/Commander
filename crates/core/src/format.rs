//! Sizes, counts and dates as the UI shows them (plan 11.3).

use crate::text::Lang;

/// Sizes in powers of 1000 with one decimal ("3,1 MB"; bytes and kB without decimals).
pub fn size(lang: Lang, bytes: u64) -> String {
    let units = ["B", "kB", "MB", "GB", "TB"];
    if bytes < 1000 {
        return format!("{bytes} B");
    }
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 999.95 && u < units.len() - 1 {
        v /= 1000.0;
        u += 1;
    }
    let s = if u == 1 { format!("{}", v.round() as u64) } else { format!("{v:.1}") };
    let s = if lang == Lang::Cs { s.replace('.', ",") } else { s };
    format!("{s} {}", units[u])
}

/// Thousands grouped with a space in Czech ("4 812"), comma in English.
pub fn count(lang: Lang, n: u64) -> String {
    let digits = n.to_string();
    let sep = if lang == Lang::Cs { '\u{a0}' } else { ',' };
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(sep);
        }
        out.push(ch);
    }
    out
}

/// Days since 1970-01-01 -> (year, month, day). Howard Hinnant's civil_from_days.
pub fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// (year, month, day) -> days since 1970-01-01.
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let m = m as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Wall clock of the model: unix seconds and the local offset, so dates are deterministic in tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Clock {
    pub now: i64,
    pub offset: i64,
}

impl Clock {
    pub fn fixed(y: i64, m: u32, d: u32, h: i64, min: i64) -> Clock {
        Clock { now: days_from_civil(y, m, d) * 86_400 + h * 3600 + min * 60, offset: 0 }
    }
    pub fn local_days(&self, t: i64) -> i64 {
        (t + self.offset).div_euclid(86_400)
    }
    pub fn ymd(&self, t: i64) -> (i64, u32, u32) {
        civil(self.local_days(t))
    }
    /// "14:32" today, "12. 11." this year, "12. 11. 2024" otherwise (en: "Nov 12", "Nov 12, 2024").
    pub fn date(&self, lang: Lang, t: i64) -> String {
        let (y, m, d) = self.ymd(t);
        let (ny, _, _) = self.ymd(self.now);
        if self.local_days(t) == self.local_days(self.now) {
            let secs = (t + self.offset).rem_euclid(86_400);
            return format!("{}:{:02}", secs / 3600, secs % 3600 / 60);
        }
        const MON: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        match (lang, y == ny) {
            (Lang::Cs, true) => format!("{d}. {m}."),
            (Lang::Cs, false) => format!("{d}. {m}. {y}"),
            (Lang::En, true) => format!("{} {d}", MON[m as usize - 1]),
            (Lang::En, false) => format!("{} {d}, {y}", MON[m as usize - 1]),
        }
    }
    /// "2026-12-01"
    pub fn iso_date(&self) -> String {
        let (y, m, d) = self.ymd(self.now);
        format!("{y:04}-{m:02}-{d:02}")
    }
    pub fn year_month(&self) -> String {
        let (y, m, _) = self.ymd(self.now);
        format!("{y:04}-{m:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes() {
        assert_eq!(size(Lang::Cs, 3_100_000), "3,1 MB");
        assert_eq!(size(Lang::Cs, 220_000), "220 kB");
        assert_eq!(size(Lang::Cs, 1_400_000_000), "1,4 GB");
        assert_eq!(size(Lang::En, 1_400_000_000), "1.4 GB");
        assert_eq!(size(Lang::Cs, 999), "999 B");
        assert_eq!(count(Lang::Cs, 4812), "4\u{a0}812");
        assert_eq!(count(Lang::En, 10000), "10,000");
    }

    #[test]
    fn dates() {
        let c = Clock::fixed(2026, 12, 1, 14, 32);
        assert_eq!(c.date(Lang::Cs, c.now), "14:32");
        assert_eq!(c.date(Lang::Cs, Clock::fixed(2026, 11, 12, 9, 0).now), "12. 11.");
        assert_eq!(c.date(Lang::Cs, Clock::fixed(2024, 11, 12, 9, 0).now), "12. 11. 2024");
        assert_eq!(c.iso_date(), "2026-12-01");
        for d in [-1000, 0, 19_000, 20_788] {
            let (y, m, dd) = civil(d);
            assert_eq!(days_from_civil(y, m, dd), d);
        }
    }
}
