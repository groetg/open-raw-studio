//! Afdruktekst: alle tekst die op papier komt, in de volgorde van het bestek.
//!
//! Dit is een eenvoudige tekstweergave, geen opgemaakte afdruk. Hij dient
//! om te zoeken, te vergelijken met een afdruk uit ander pakket, en als
//! basis voor de viewer. Aanwijzingsteksten komen niet op de afdruk.

use crate::{Alinea, Bestek, Kop, Onderdeel, Post, Regel, hoeveelheid::nl_getal, Hoeveelheid};

/// Een regel afdruktekst, met het onderdeel waar hij bij hoort.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Afdrukregel {
    /// Bijvoorbeeld `post 100030`, `artikel 01.05.01` of `paragraaf 1. Algemeen / 01`.
    pub bron: String,
    pub tekst: String,
}

pub fn afdrukregels(b: &Bestek) -> Vec<Afdrukregel> {
    let mut uit = Vec::new();
    let mut zet = |bron: &str, tekst: String| {
        // Een tekst met regelovergangen (<br />) wordt meerdere regels.
        for r in tekst.split('\n') {
            uit.push(Afdrukregel { bron: bron.to_string(), tekst: r.trim_end().to_string() });
        }
    };
    let overslaan = staart_niet_in_beschrijving(b);
    for o in &b.volgorde {
        match o {
            Onderdeel::Deel(naam) => zet(&format!("deel {naam}"), naam.clone()),
            Onderdeel::Koptekst(_) => {}
            Onderdeel::Rubriek { nummers, naam } => {
                zet(&format!("rubriek {}", nummers.join(".")), format!("{}  {naam}", nummers.join(" ")));
            }
            Onderdeel::Document(i) => {
                let d = &b.documenten[*i];
                let bron = d.soort.clone();
                for a in &d.alineas {
                    zet(&bron, a.tekst());
                }
                if d.soort == "inschrijvingsstaat" {
                    inschrijvingsstaat(b, &mut zet);
                }
            }
            Onderdeel::Regel(i) if overslaan[*i] => {}
            Onderdeel::Paragraaf(i) => {
                let p = &b.paragrafen[*i];
                let bron = format!("paragraaf {} / {}", p.deel, p.nummer);
                zet(&bron, format!("{}  {}", p.nummer, p.naam));
                for a in p.alineas.iter().flat_map(|e| e.regels()) {
                    zet(&bron, a);
                }
            }
            Onderdeel::Regel(i) => match &b.regels[*i] {
                Regel::Kop(k) => kop(k, &mut zet),
                Regel::Post(p) => post(p, &mut zet),
            },
            Onderdeel::Artikel(i) => {
                let a = &b.artikelen[*i];
                let bron = format!("artikel {}", a.nummer());
                zet(&bron, format!("{}  {}", a.nummers.join(" "), a.titel.as_deref().unwrap_or("")));
                for l in &a.leden {
                    for (j, t) in l.alineas.iter().flat_map(|e| e.regels()).enumerate() {
                        let nr = if j == 0 { l.nummer.as_str() } else { "" };
                        zet(&bron, format!("{nr:>4} {t}"));
                    }
                }
            }
        }
    }
    uit
}

/// Alle afdruktekst als een tekst.
pub fn afdruktekst(b: &Bestek) -> String {
    let mut s = String::new();
    for r in afdrukregels(b) {
        s.push_str(&r.tekst);
        s.push('\n');
    }
    s
}

/// Welke regels in deel 2.2 niet in de beschrijving komen.
///
/// Waargenomen in de afdrukken uit Ibis: staartposten zonder hoofdcode
/// (alleen een romptekst, zoals "Korting") staan alleen in de
/// inschrijvingsstaat, en een staartkop waaronder niets wordt afgedrukt,
/// vervalt ook.
fn staart_niet_in_beschrijving(b: &Bestek) -> Vec<bool> {
    let n = b.regels.len();
    let mut uit = vec![false; n];
    for (i, r) in b.regels.iter().enumerate() {
        if let Regel::Post(p) = r {
            uit[i] = p.staartpost && p.hoofdcode.is_none();
        }
    }
    for i in 0..n {
        let Regel::Kop(k) = &b.regels[i] else { continue };
        // Een staartkop van 1 cijfer ("9 Staartposten") staat er altijd.
        if !k.element.starts_with("dl22.staart") || k.nummer.len() < 2 {
            continue;
        }
        let mut iets = false;
        for j in i + 1..n {
            match &b.regels[j] {
                Regel::Kop(k2) if k2.nummer.len() <= k.nummer.len() => break,
                Regel::Post(_) if !uit[j] => {
                    iets = true;
                    break;
                }
                _ => {}
            }
        }
        uit[i] = !iets;
    }
    uit
}

/// De inschrijvingsstaat: alle koppen en de posten met een hoeveelheid
/// resultaatsverplichting (posten met alleen een hoeveelheid ter inlichting
/// staan er niet in), met romptekst, eenheid en hoeveelheid.
fn inschrijvingsstaat(b: &Bestek, zet: &mut impl FnMut(&str, String)) {
    for r in crate::raming::inschrijvingsstaat(b) {
        match r {
            crate::raming::Staatregel::Kop { nummer, titel, .. } => {
                zet(&format!("inschrijvingsstaat kop {nummer}"), format!("{nummer}  {titel}"))
            }
            crate::raming::Staatregel::Post(p) => zet(
                &format!("inschrijvingsstaat post {}", p.nummer),
                format!("{} {}  {}  {}", p.nummer, p.omschrijving, p.eenheid, p.hoeveelheid_tekst).trim_end().to_string(),
            ),
        }
    }
}

fn kop(k: &Kop, zet: &mut impl FnMut(&str, String)) {
    let bron = format!("kop {}", k.nummer);
    zet(&bron, format!("{}  {}", k.nummer, k.titel));
    if let Some(t) = k.tekst.as_ref().filter(|t| !is_invulplek(t)) {
        zet(&bron, t.clone());
    }
}

/// Hoeveelheidskolom zoals op de afdruk: "1.234,50 V", "N" of leeg.
pub fn hoev_kolom(h: Option<&Hoeveelheid>) -> String {
    match h {
        // Kenmerk N: letter wel, getal niet. Andere lege hoeveelheden: niets.
        Some(h) if h.kenmerk == Some(crate::Kenmerk::N) => "N".into(),
        Some(h) if h.afdruk().is_empty() => String::new(),
        Some(h) => format!("{} {}", h.afdruk(), h.kenmerk.as_ref().map(|k| k.letter()).unwrap_or("")),
        None => String::new(),
    }
}

fn post(p: &Post, zet: &mut impl FnMut(&str, String)) {
    let bron = format!("post {}", p.nummer);
    let titel: String = if p.titel.is_empty() {
        p.romptekst.clone().unwrap_or_default()
    } else {
        p.titel.iter().map(|t| t.tekst.as_str()).collect()
    };
    let hoev = hoev_kolom(p.hoeveelheid.as_ref());
    let ti = hoev_kolom(p.hoeveelheid_ter_inlichting.as_ref());
    // Waargenomen: zonder afgedrukte hoeveelheid ook geen eenheid.
    let eenheid = if hoev.is_empty() && ti.is_empty() { "" } else { p.eenheid.as_deref().unwrap_or("") };
    let kop = format!(
        "{} {} {}  {}  {}  {}",
        p.nummer,
        p.hoofdcode.as_ref().map(|h| h.to_string()).unwrap_or_default(),
        titel.trim_end(),
        eenheid,
        hoev,
        ti,
    );
    zet(&bron, kop.trim_end().to_string());
    for blok in &p.tekstblokken {
        for a in &blok.alineas {
            zet(&bron, alinea("      ", a));
        }
    }
    for d in p.deficodes_gesorteerd() {
        let alineas = d.blokken.iter().flat_map(|b| b.alineas.iter());
        for (j, a) in alineas.enumerate() {
            let kolom = if j == 0 { d.kolom() } else { "......".into() };
            zet(&bron, alinea(&kolom, a));
        }
    }
}

/// Een tekst van alleen puntjes (`.....`) is een lege invulplek en komt
/// niet op de afdruk (waargenomen in de afdrukken uit Ibis).
pub fn is_invulplek(t: &str) -> bool {
    let t = t.trim();
    t.len() >= 3 && t.chars().all(|c| c == '.')
}

/// Afdrukbare tekst van een alinea (zonder lege invulplekken).
pub fn alinea_tekst(a: &Alinea) -> String {
    a.delen.iter().filter(|d| !is_invulplek(&d.tekst)).map(|d| d.tekst.as_str()).collect()
}

/// Hoeveelheid ter inlichting bij een alinea, zoals op de afdruk:
/// (eenheid, getal, aard), bijvoorbeeld ("st", "1.149,00", "L").
/// Uit de attributen `eenheid.bouwstof`, `hoev.bouwstof` en `aard`.
/// Waargenomen: bij een alinea zonder tekst drukt Ibis de hoeveelheid niet af.
pub fn alinea_ter_inlichting(a: &Alinea) -> Option<(String, String, String)> {
    let attr = |n: &str| a.attributen.iter().find(|(k, _)| k == n).map(|(_, v)| v.clone());
    let h = attr("hoev.bouwstof")?;
    if alinea_tekst(a).trim().is_empty() {
        return None;
    }
    let getal = Hoeveelheid { waarde: Some(h.clone()), kenmerk: None }.honderdsten().map(nl_getal).unwrap_or(h);
    Some((attr("eenheid.bouwstof").unwrap_or_default(), getal, attr("aard").unwrap_or_default()))
}

/// Een alinea met een eventuele hoeveelheid ter inlichting erachter.
fn alinea(voor: &str, a: &Alinea) -> String {
    let mut s = format!("{voor} {}", alinea_tekst(a));
    if let Some((e, g, aard)) = alinea_ter_inlichting(a) {
        s.push_str(&format!("  {e} {g} {aard}"));
    }
    s
}
