//! Hoeveelheden met kenmerk.

/// Kenmerk bij een hoeveelheid. De betekenis staat in de RAW-systematiek;
/// hier alleen de letter zoals die in het bestand staat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kenmerk {
    V,
    N,
    F,
    I,
    A,
    Onbekend(String),
}

impl Kenmerk {
    pub fn van(s: &str) -> Kenmerk {
        match s {
            "V" => Kenmerk::V,
            "N" => Kenmerk::N,
            "F" => Kenmerk::F,
            "I" => Kenmerk::I,
            "A" => Kenmerk::A,
            o => Kenmerk::Onbekend(o.to_string()),
        }
    }

    pub fn letter(&self) -> &str {
        match self {
            Kenmerk::V => "V",
            Kenmerk::N => "N",
            Kenmerk::F => "F",
            Kenmerk::I => "I",
            Kenmerk::A => "A",
            Kenmerk::Onbekend(s) => s,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hoeveelheid {
    /// Waarde zoals in het bestand, bijvoorbeeld `237` of `4040.5`.
    /// `None` bij een lege of `xsi:nil` hoeveelheid.
    pub waarde: Option<String>,
    pub kenmerk: Option<Kenmerk>,
}

impl Hoeveelheid {
    /// Waarde in honderdsten (2 decimalen), zonder afrondingsfouten.
    /// `None` als er geen waarde is of als die niet te lezen is.
    pub fn honderdsten(&self) -> Option<i64> {
        let w = self.waarde.as_deref()?.trim();
        if w.is_empty() {
            return None;
        }
        let (neg, w) = match w.strip_prefix('-') {
            Some(r) => (true, r),
            None => (false, w),
        };
        let (heel, frac) = w.split_once('.').unwrap_or((w, ""));
        if heel.is_empty() && frac.is_empty() {
            return None;
        }
        if !heel.chars().all(|c| c.is_ascii_digit()) || !frac.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        if frac.len() > 2 && frac[2..].chars().any(|c| c != '0') {
            return None; // meer dan 2 decimalen: niet stil afronden
        }
        let heel: i64 = if heel.is_empty() { 0 } else { heel.parse().ok()? };
        let mut f: String = frac.chars().take(2).collect();
        while f.len() < 2 {
            f.push('0');
        }
        let v = heel.checked_mul(100)?.checked_add(f.parse::<i64>().ok()?)?;
        Some(if neg { -v } else { v })
    }

    /// Zoals op de afdruk: `4.040,00`.
    ///
    /// Leeg afgedrukt (zo doet Ibis het in de voorbeeldbestanden):
    /// kenmerk N, en kenmerk I met waarde 0.
    pub fn afdruk(&self) -> String {
        if self.kenmerk == Some(Kenmerk::N) {
            return String::new();
        }
        if self.kenmerk == Some(Kenmerk::I) && self.honderdsten() == Some(0) {
            return String::new();
        }
        match self.honderdsten() {
            Some(h) => nl_getal(h),
            None => String::new(),
        }
    }
}

/// Honderdsten als Nederlands getal met duizendtalpunten: `-1.234,50`.
pub fn nl_getal(honderdsten: i64) -> String {
    let neg = honderdsten < 0;
    let a = honderdsten.unsigned_abs();
    let heel = (a / 100).to_string();
    let mut groepen = String::new();
    for (i, c) in heel.chars().enumerate() {
        if i > 0 && (heel.len() - i) % 3 == 0 {
            groepen.push('.');
        }
        groepen.push(c);
    }
    format!("{}{},{:02}", if neg { "-" } else { "" }, groepen, a % 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(w: &str, k: &str) -> Hoeveelheid {
        Hoeveelheid { waarde: Some(w.into()), kenmerk: Some(Kenmerk::van(k)) }
    }

    #[test]
    fn honderdsten() {
        assert_eq!(h("237", "V").honderdsten(), Some(23700));
        assert_eq!(h("4040.5", "V").honderdsten(), Some(404050));
        assert_eq!(h("0.05", "V").honderdsten(), Some(5));
        assert_eq!(h("1.230", "V").honderdsten(), Some(123));
        assert_eq!(h("1.234", "V").honderdsten(), None);
        assert_eq!(h("-12", "V").honderdsten(), Some(-1200));
        assert_eq!(h("abc", "V").honderdsten(), None);
    }

    #[test]
    fn afdruk() {
        assert_eq!(h("4040", "V").afdruk(), "4.040,00");
        assert_eq!(h("1234567.8", "V").afdruk(), "1.234.567,80");
        assert_eq!(h("0", "N").afdruk(), "");
        assert_eq!(h("237", "V").afdruk(), "237,00");
    }
}
