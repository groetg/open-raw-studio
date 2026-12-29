//! Raming op basis van de inschrijvingsstaat.
//!
//! Alle bedragen zijn hele centen; percentages zijn hele getallen in
//! miljoensten van een procent (`PROCENT` = 1 %). Er wordt nergens met
//! kommagetallen (floating point) gerekend.
//!
//! Rekenregels (keuzes van OpenRAW en de gebruiker, geen RAW-regels):
//! - Post met hoeveelheid: bedrag = hoeveelheid × eenheidsprijs, per post
//!   afgerond op centen (half van nul af).
//! - Post zonder hoeveelheid: de gebruiker kiest
//!   - een vast bedrag;
//!   - een percentage van de directe kosten (bijvoorbeeld uitvoeringskosten
//!     of korting; korting negatief invullen);
//!   - een bijdrage: een percentage van de aannemingssom, waarvan de bijdrage
//!     zelf deel uitmaakt (zie [`bijdragen`]).
//! - Directe kosten = alle posten vóór de staartposten.
//! - Subtotaal per hoofdstuk (de koppen met het kortste nummer).
//! - Aannemingssom = alle posten, inclusief bijdragen.
//!
//! Hoofdstuknummers staan nergens vast: staartposten worden herkend aan het
//! bestand (staart-elementen), hoofdstukken aan de lengte van het kopnummer.

use std::collections::BTreeMap;

use crate::{Bestek, Kenmerk, Regel};

/// 1 procent in de eenheid van percentages (miljoensten van een procent).
pub const PROCENT: i64 = 1_000_000;
/// 100 % (een breuk van 1) in dezelfde eenheid.
const HEEL: i128 = 100 * PROCENT as i128;

/// Een regel van de inschrijvingsstaat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Staatregel {
    Kop { nummer: String, titel: String, staart: bool },
    Post(Staatpost),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Staatpost {
    pub nummer: String,
    /// Romptekst (korte omschrijving).
    pub omschrijving: String,
    pub eenheid: String,
    /// Hoeveelheid in honderdsten; `None` als er geen getal is (bv. kenmerk N).
    pub hoeveelheid: Option<i64>,
    /// Kenmerk als letter (V, N, F, I, A) of leeg.
    pub kenmerk: String,
    /// Hoeveelheid zoals op de afdruk, bv. "5.000,00V" of "N".
    pub hoeveelheid_tekst: String,
    /// Staartpost (uit het staart-gedeelte van het bestand).
    pub staart: bool,
    /// Valt onder een kop waarvan de titel "bijdrage" bevat: dan stelt het
    /// scherm "bijdrage" voor als soort invoer. Alleen een voorstel.
    pub lijkt_bijdrage: bool,
    /// Eenheid is "%": de inschrijver vult hier een percentage in (gezien bij
    /// raamovereenkomsten, posten 91..94 met hoeveelheid 0). Een eventuele
    /// hoeveelheid telt dan niet als hoeveelheid.
    pub eenheid_procent: bool,
    /// Percentage dat in de omschrijving staat, bv. "0,25" uit "(0,25%)".
    /// Alleen als hulp bij het invullen; er wordt niets automatisch ingevuld.
    pub percentage_in_tekst: Option<String>,
}

impl Staatpost {
    /// Moet de gebruiker hier een eenheidsprijs invullen?
    pub fn met_eenheidsprijs(&self) -> bool {
        self.hoeveelheid.is_some()
    }
}

/// De regels van de inschrijvingsstaat: alle koppen en de posten met een
/// hoeveelheid resultaatsverplichting (waargenomen in afdrukken van Ibis).
pub fn inschrijvingsstaat(b: &Bestek) -> Vec<Staatregel> {
    let mut uit = Vec::new();
    let mut kop_bijdrage = false;
    for r in &b.regels {
        match r {
            Regel::Kop(k) => {
                kop_bijdrage = k.titel.to_lowercase().contains("bijdrage");
                uit.push(Staatregel::Kop {
                    nummer: k.nummer.clone(),
                    titel: k.titel.clone(),
                    staart: k.element.starts_with("dl22.staart"),
                })
            }
            Regel::Post(p) => {
                let Some(h) = p.hoeveelheid.as_ref() else { continue };
                let kenmerk = h.kenmerk.as_ref().map(|k| k.letter()).unwrap_or("").to_string();
                let hoeveelheid_tekst = if h.kenmerk == Some(Kenmerk::N) {
                    "N".to_string()
                } else {
                    format!("{}{}", h.afdruk(), kenmerk)
                };
                let eenheid = p.eenheid.clone().unwrap_or_default();
                let eenheid_procent = eenheid.trim() == "%";
                let hoeveelheid = if eenheid_procent || h.kenmerk == Some(Kenmerk::N) || h.afdruk().is_empty() {
                    None
                } else {
                    h.honderdsten()
                };
                let omschrijving = p.romptekst.clone().unwrap_or_default();
                uit.push(Staatregel::Post(Staatpost {
                    nummer: p.nummer.clone(),
                    percentage_in_tekst: percentage_in(&omschrijving),
                    omschrijving,
                    eenheid,
                    eenheid_procent,
                    hoeveelheid,
                    kenmerk,
                    hoeveelheid_tekst: if eenheid_procent { String::new() } else { hoeveelheid_tekst },
                    staart: p.staartpost,
                    lijkt_bijdrage: kop_bijdrage,
                }));
            }
        }
    }
    uit
}

/// "Bijdrage X (0,25%)" -> "0,25".
pub fn percentage_in(t: &str) -> Option<String> {
    let eind = t.find('%')?;
    let voor = &t[..eind];
    let begin = voor.rfind(|c: char| !(c.is_ascii_digit() || c == ',' || c == '.')).map(|i| i + 1).unwrap_or(0);
    let getal = voor[begin..].trim();
    (!getal.is_empty() && getal.chars().any(|c| c.is_ascii_digit())).then(|| getal.to_string())
}

/// Wat de gebruiker bij een post invult.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Invoer {
    /// Eenheidsprijs in centen (post met hoeveelheid).
    Eenheidsprijs(i64),
    /// Vast bedrag in centen.
    Bedrag(i64),
    /// Percentage van de directe kosten (in miljoensten van een procent).
    Percentage(i64),
    /// Bijdrage: percentage van de aannemingssom, met eventueel een maximum in centen.
    Bijdrage { percentage: i64, maximum: Option<i64> },
}

/// Uitkomst van de berekening.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Raming {
    /// Per regel: bij een post het bedrag, bij een hoofdstukkop het subtotaal. `None` = niets.
    pub bedragen: Vec<Option<i64>>,
    /// Hoofdstukken: (index van de kop, index van de laatste regel eronder).
    pub hoofdstukken: Vec<(usize, usize)>,
    /// Index van de laatste regel vóór de staartposten (daar komt het subtotaal directe kosten).
    pub directe_na: Option<usize>,
    /// Som van alle posten vóór de staartposten.
    pub directe_kosten: i64,
    /// Grondslag voor de bijdragen: alle posten behalve de bijdragen.
    pub grondslag_bijdragen: i64,
    /// Aannemingssom, de omzetbelasting niet inbegrepen.
    pub totaal: i64,
    /// Posten waar nog niets is ingevuld.
    pub open: usize,
    pub fouten: Vec<String>,
}

/// hoeveelheid (honderdsten) × prijs (centen), afgerond op centen, half van nul af.
pub fn vermenigvuldig(hoeveelheid: i64, prijs: i64) -> Option<i64> {
    i64::try_from(deel_afgerond(hoeveelheid as i128 * prijs as i128, 100)).ok()
}

/// a / b afgerond op een geheel getal, half van nul af. `b` > 0.
fn deel_afgerond(a: i128, b: i128) -> i128 {
    let half = b / 2;
    if a >= 0 { (a + half) / b } else { (a - half) / b }
}

/// Een bijdrage voor [`bijdragen`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bijdrage {
    /// Percentage in miljoensten van een procent.
    pub percentage: i64,
    /// Maximum in centen.
    pub maximum: Option<i64>,
}

/// Bijdragen berekenen die zelf deel uitmaken van de aannemingssom.
///
/// T = grondslag (alle posten behalve de bijdragen), p_i = percentages:
///   A = T / (1 − Σp),  B_i = A × p_i.
/// Komt een bijdrage boven haar maximum, dan wordt zij daarop vastgezet en
/// wordt herberekend met A = (T + Σ vastgezette) / (1 − Σ overige p), tot
/// geen bijdrage meer boven haar maximum komt. Pas aan het eind wordt elke
/// bijdrage op centen afgerond. Exact gerekend met breuken.
pub fn bijdragen(grondslag: i64, lijst: &[Bijdrage]) -> Result<Vec<i64>, String> {
    let t = grondslag as i128;
    let mut vast: Vec<Option<i64>> = vec![None; lijst.len()];
    loop {
        let som_vast: i128 = vast.iter().flatten().map(|&m| m as i128).sum();
        let som_p: i128 = lijst.iter().zip(&vast).filter(|(_, v)| v.is_none()).map(|(b, _)| b.percentage as i128).sum();
        let noemer = HEEL - som_p; // (1 − Σp) × HEEL
        if noemer <= 0 {
            return Err("de bijdragen zijn samen 100 % of meer".into());
        }
        let teller_a = t + som_vast; // A = teller_a × HEEL / noemer
        let mut nieuw_vast = false;
        for (i, b) in lijst.iter().enumerate() {
            if vast[i].is_some() {
                continue;
            }
            if let Some(max) = b.maximum {
                // B_i > max  <=>  teller_a × p_i > max × noemer
                if teller_a * b.percentage as i128 > max as i128 * noemer {
                    vast[i] = Some(max);
                    nieuw_vast = true;
                }
            }
        }
        if nieuw_vast {
            continue;
        }
        return lijst
            .iter()
            .zip(&vast)
            .map(|(b, v)| match v {
                Some(m) => Ok(*m),
                None => i64::try_from(deel_afgerond(teller_a * b.percentage as i128, noemer))
                    .map_err(|_| "bijdrage te groot".to_string()),
            })
            .collect();
    }
}

/// Bereken bedragen, subtotalen en de aannemingssom.
pub fn bereken(staat: &[Staatregel], invoer: &BTreeMap<String, Invoer>) -> Raming {
    let n = staat.len();
    let mut r = Raming { bedragen: vec![None; n], ..Default::default() };

    // Hoofdstukken: koppen met het kortste nummer.
    let niveau = staat
        .iter()
        .filter_map(|s| match s {
            Staatregel::Kop { nummer, .. } => Some(nummer.chars().count()),
            _ => None,
        })
        .min();
    if let Some(niveau) = niveau {
        let koppen: Vec<usize> = (0..n)
            .filter(|&i| matches!(&staat[i], Staatregel::Kop { nummer, .. } if nummer.chars().count() == niveau))
            .collect();
        for (j, &k) in koppen.iter().enumerate() {
            let eind = koppen.get(j + 1).map(|&v| v - 1).unwrap_or(n - 1);
            r.hoofdstukken.push((k, eind));
        }
    }
    let eerste_staart = staat.iter().position(|s| match s {
        Staatregel::Kop { staart, .. } => *staart,
        Staatregel::Post(p) => p.staart,
    });
    r.directe_na = match eerste_staart {
        Some(0) | None => None,
        Some(i) => Some(i - 1),
    };

    // 1. Posten met eenheidsprijs of vast bedrag; directe kosten.
    let mut later = Vec::new();
    for (i, regel) in staat.iter().enumerate() {
        let Staatregel::Post(p) = regel else { continue };
        let inv = invoer.get(&p.nummer).copied();
        let bedrag = match (p.hoeveelheid, inv) {
            (Some(h), Some(Invoer::Eenheidsprijs(prijs))) => match vermenigvuldig(h, prijs) {
                Some(b) => Some(b),
                None => {
                    r.fouten.push(format!("post {}: bedrag te groot", p.nummer));
                    None
                }
            },
            (None, Some(Invoer::Bedrag(b))) => Some(b),
            (None, Some(Invoer::Percentage(_) | Invoer::Bijdrage { .. })) => {
                later.push(i);
                continue;
            }
            _ => None,
        };
        r.bedragen[i] = bedrag;
        if !p.staart {
            r.directe_kosten = r.directe_kosten.saturating_add(bedrag.unwrap_or(0));
        }
    }
    // 2. Percentages van de directe kosten.
    let mut bijdrage_posten = Vec::new();
    for &i in &later {
        let Staatregel::Post(p) = &staat[i] else { continue };
        match invoer.get(&p.nummer) {
            Some(Invoer::Percentage(pct)) => {
                let b = deel_afgerond(r.directe_kosten as i128 * *pct as i128, HEEL);
                r.bedragen[i] = i64::try_from(b).ok();
            }
            Some(Invoer::Bijdrage { percentage, maximum }) => {
                bijdrage_posten.push((i, Bijdrage { percentage: *percentage, maximum: *maximum }))
            }
            _ => {}
        }
    }
    // 3. Bijdragen over alle andere posten.
    r.grondslag_bijdragen = staat
        .iter()
        .zip(&r.bedragen)
        .filter(|(s, _)| matches!(s, Staatregel::Post(_)))
        .filter_map(|(_, b)| *b)
        .fold(0i64, |a, b| a.saturating_add(b));
    if !bijdrage_posten.is_empty() {
        let lijst: Vec<Bijdrage> = bijdrage_posten.iter().map(|(_, b)| *b).collect();
        match bijdragen(r.grondslag_bijdragen, &lijst) {
            Ok(uitkomst) => {
                for ((i, _), b) in bijdrage_posten.iter().zip(uitkomst) {
                    r.bedragen[*i] = Some(b);
                }
            }
            Err(e) => r.fouten.push(e),
        }
    }
    // 4. Totalen en subtotalen.
    for (i, regel) in staat.iter().enumerate() {
        if let Staatregel::Post(_) = regel {
            match r.bedragen[i] {
                Some(b) => r.totaal = r.totaal.saturating_add(b),
                None => r.open += 1,
            }
        }
    }
    for &(k, eind) in &r.hoofdstukken {
        r.bedragen[k] = staat[k + 1..=eind]
            .iter()
            .zip(&r.bedragen[k + 1..=eind])
            .filter(|(s, _)| matches!(s, Staatregel::Post(_)))
            .filter_map(|(_, b)| *b)
            .reduce(|a, b| a.saturating_add(b));
    }
    r
}

/// Een getal zoals de gebruiker het intypt, naar een geheel getal met
/// `decimalen` cijfers achter de komma. Nederlandse notatie: "1.234,56",
/// "1234,5", "12" en ook "12.50" (punt met maximaal `decimalen` cijfers
/// erachter als decimaalteken). Meer decimalen wordt geweigerd, niet afgerond.
fn lees_getal(invoer: &str, decimalen: usize, weg: &[char]) -> Result<Option<i64>, String> {
    let mut s: String = invoer.trim().to_string();
    for c in weg.iter().chain(&[' ', '\u{a0}']) {
        s = s.replace(*c, "");
    }
    if s.is_empty() {
        return Ok(None);
    }
    let (neg, s) = match s.strip_prefix('-').or_else(|| s.strip_prefix('−')) {
        Some(r) => (true, r.to_string()),
        None => (false, s.clone()),
    };
    let genormaliseerd = if s.contains(',') {
        s.replace('.', "").replacen(',', ".", 1)
    } else if let Some((voor, na)) = s.rsplit_once('.') {
        if s.matches('.').count() == 1 && (na.len() != 3 || decimalen > 3) && na.len() <= decimalen.max(2) {
            format!("{voor}.{na}")
        } else {
            s.replace('.', "")
        }
    } else {
        s
    };
    let fout = || format!("\"{}\" is geen getal", invoer.trim());
    let (heel, frac) = genormaliseerd.split_once('.').unwrap_or((&genormaliseerd, ""));
    if heel.is_empty() && frac.is_empty() {
        return Err(fout());
    }
    if !heel.chars().all(|c| c.is_ascii_digit()) || !frac.chars().all(|c| c.is_ascii_digit()) {
        return Err(fout());
    }
    if frac.len() > decimalen {
        return Err(format!("\"{}\": maximaal {decimalen} cijfers achter de komma", invoer.trim()));
    }
    let factor = 10i64.pow(decimalen as u32);
    let heel: i64 = if heel.is_empty() { 0 } else { heel.parse().map_err(|_| fout())? };
    let f: i64 = if decimalen == 0 { 0 } else { format!("{frac:0<decimalen$}").parse().map_err(|_| fout())? };
    let v = heel.checked_mul(factor).and_then(|h| h.checked_add(f)).ok_or_else(fout)?;
    Ok(Some(if neg { -v } else { v }))
}

/// Bedrag zoals ingetypt, naar centen. Maximaal 2 decimalen.
pub fn lees_bedrag(invoer: &str) -> Result<Option<i64>, String> {
    lees_getal(invoer, 2, &['€'])
}

/// Percentage zoals ingetypt ("4", "0,25", "4 %"), naar miljoensten van een procent.
pub fn lees_percentage(invoer: &str) -> Result<Option<i64>, String> {
    lees_getal(invoer, 6, &['%'])
}

/// Centen als "1.234,56".
pub fn euro(centen: i64) -> String {
    let neg = centen < 0;
    let a = centen.unsigned_abs();
    let heel = (a / 100).to_string();
    let mut met_punten = String::new();
    for (i, c) in heel.chars().enumerate() {
        if i > 0 && (heel.len() - i) % 3 == 0 {
            met_punten.push('.');
        }
        met_punten.push(c);
    }
    format!("{}{},{:02}", if neg { "-" } else { "" }, met_punten, a % 100)
}

/// Percentage als "0,25" (zonder overbodige nullen, minimaal 2 decimalen).
pub fn procent(p: i64) -> String {
    let neg = p < 0;
    let a = p.unsigned_abs();
    let mut frac = format!("{:06}", a % PROCENT as u64);
    while frac.len() > 2 && frac.ends_with('0') {
        frac.pop();
    }
    format!("{}{},{}", if neg { "-" } else { "" }, a / PROCENT as u64, frac)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kop(n: &str, staart: bool) -> Staatregel {
        Staatregel::Kop { nummer: n.into(), titel: format!("Kop {n}"), staart }
    }
    fn post(n: &str, h: Option<i64>, staart: bool) -> Staatregel {
        Staatregel::Post(Staatpost {
            nummer: n.into(),
            omschrijving: "Verzonnen post".into(),
            eenheid: "m2".into(),
            hoeveelheid: h,
            kenmerk: if h.is_some() { "V".into() } else { "N".into() },
            hoeveelheid_tekst: String::new(),
            staart,
            eenheid_procent: false,
            lijkt_bijdrage: false,
            percentage_in_tekst: None,
        })
    }

    #[test]
    fn lezen_van_getallen() {
        assert_eq!(lees_bedrag("12,50"), Ok(Some(1250)));
        assert_eq!(lees_bedrag("1.234,5"), Ok(Some(123450)));
        assert_eq!(lees_bedrag("12.5"), Ok(Some(1250)));
        assert_eq!(lees_bedrag("1.234"), Ok(Some(123400)));
        assert_eq!(lees_bedrag("€ 7"), Ok(Some(700)));
        assert_eq!(lees_bedrag("-3,1"), Ok(Some(-310)));
        assert_eq!(lees_bedrag(""), Ok(None));
        assert!(lees_bedrag("1,234").is_err());
        assert!(lees_bedrag("abc").is_err());
        assert_eq!(lees_percentage("4"), Ok(Some(4 * PROCENT)));
        assert_eq!(lees_percentage("0,25%"), Ok(Some(250_000)));
        assert_eq!(lees_percentage("0.15"), Ok(Some(150_000)));
        assert_eq!(lees_percentage("-2 %"), Ok(Some(-2 * PROCENT)));
        assert_eq!(euro(123456789), "1.234.567,89");
        assert_eq!(euro(-5), "-0,05");
        assert_eq!(procent(250_000), "0,25");
        assert_eq!(procent(4 * PROCENT), "4,00");
        assert_eq!(procent(123_456), "0,123456");
        assert_eq!(percentage_in("Bijdrage RAW-systematiek (0,25%)"), Some("0,25".into()));
        assert_eq!(percentage_in("Geen percentage"), None);
    }

    #[test]
    fn afronden_per_post() {
        assert_eq!(vermenigvuldig(333, 15), Some(50)); // 0,4995 -> 0,50
        assert_eq!(vermenigvuldig(333, 14), Some(47)); // 0,4662 -> 0,47
        assert_eq!(vermenigvuldig(-333, 15), Some(-50));
    }

    #[test]
    fn bijdragen_volgens_opgave() {
        // T = 500.000, p = 0,15 % -> B = 751,13
        assert_eq!(bijdragen(50_000_000, &[Bijdrage { percentage: 150_000, maximum: None }]), Ok(vec![75_113]));
        // Twee keer 0,15 % -> elk 752,26
        let twee = [Bijdrage { percentage: 150_000, maximum: None }; 2];
        assert_eq!(bijdragen(50_000_000, &twee), Ok(vec![75_226, 75_226]));
        // Maximum: eerste op 500,00 vast, tweede herberekend:
        // A = (500.000 + 500) / (1 − 0,0015) = 501.251,877... -> B2 = 751,88
        let met_max = [
            Bijdrage { percentage: 150_000, maximum: Some(50_000) },
            Bijdrage { percentage: 150_000, maximum: None },
        ];
        assert_eq!(bijdragen(50_000_000, &met_max), Ok(vec![50_000, 75_188]));
        assert!(bijdragen(100, &[Bijdrage { percentage: 100 * PROCENT, maximum: None }]).is_err());
    }

    #[test]
    fn aannemingssom_volgens_opgave() {
        let staat = vec![
            kop("1", false),
            post("110010", Some(100), false), // 1,00 stuks
            kop("9", true),
            post("929990", None, true),
            post("960010", None, true),
        ];
        let mut inv = BTreeMap::new();
        inv.insert("110010".to_string(), Invoer::Eenheidsprijs(50_000_000)); // 500.000,00
        inv.insert("960010".to_string(), Invoer::Bijdrage { percentage: 150_000, maximum: None });
        let r = bereken(&staat, &inv);
        assert_eq!(r.bedragen[4], Some(75_113));
        assert_eq!(r.totaal, 50_075_113);
        assert_eq!(r.open, 1);
    }

    #[test]
    fn hoofdstukken_directe_kosten_en_percentages() {
        let staat = vec![
            kop("1", false),
            kop("11", false),
            post("110010", Some(300_000), false), // 3.000,00
            kop("12", false),
            post("120010", Some(1000), false), // 10,00
            kop("8", false),
            post("810010", None, false),
            kop("9", true),
            kop("92", true),
            post("929990", None, true),
            post("919990", None, true),
        ];
        let mut inv = BTreeMap::new();
        inv.insert("110010".to_string(), Invoer::Eenheidsprijs(1250)); // 37.500,00
        inv.insert("120010".to_string(), Invoer::Eenheidsprijs(199)); // 19,90
        inv.insert("810010".to_string(), Invoer::Bedrag(248_010)); // 2.480,10
        inv.insert("929990".to_string(), Invoer::Percentage(4 * PROCENT)); // 4 % van 40.000,00
        inv.insert("919990".to_string(), Invoer::Percentage(-PROCENT)); // korting −1 %
        let r = bereken(&staat, &inv);
        assert_eq!(r.hoofdstukken, vec![(0, 4), (5, 6), (7, 10)]);
        assert_eq!(r.directe_na, Some(6));
        assert_eq!(r.directe_kosten, 4_000_000);
        assert_eq!(r.bedragen[0], Some(3_751_990)); // hoofdstuk 1
        assert_eq!(r.bedragen[1], None); // kop 11 heeft geen subtotaal meer
        assert_eq!(r.bedragen[9], Some(160_000));
        assert_eq!(r.bedragen[10], Some(-40_000));
        assert_eq!(r.bedragen[7], Some(120_000)); // hoofdstuk 9
        assert_eq!(r.totaal, 4_120_000);
        assert_eq!(r.open, 0);
    }
}
