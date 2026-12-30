//! Foutrapport: controles op een bestek.
//!
//! Elke controle levert bevindingen met een ernst:
//! - **Fout**: het bestek spreekt zichzelf tegen of verwijst naar iets dat er niet is.
//! - **Waarschuwing**: waarschijnlijk niet de bedoeling, maar controleer het zelf.
//! - **Ter controle**: geen fout; even nakijken.
//!
//! Wat RAW-afhankelijk is (welke artikelen bij welke bijdrageposten horen,
//! welke percentages wanneer gelden) staat in [`Instellingen`], niet verspreid
//! door de code. De standaardwaarden komen uit de opdracht van de gebruiker
//! (bron: raw.nl) en horen later in een datapakket.
//!
//! De controles veranderen niets aan het bestek.

use std::collections::{BTreeMap, BTreeSet};

use crate::afdruk::is_invulplek;
use crate::{Bestek, Kenmerk, Post, Regel, Tekstelement, Tekstsoort};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ernst {
    Fout,
    Waarschuwing,
    TerControle,
}

impl Ernst {
    pub fn naam(self) -> &'static str {
        match self {
            Ernst::Fout => "fout",
            Ernst::Waarschuwing => "waarschuwing",
            Ernst::TerControle => "ter controle",
        }
    }
}

/// Waar een bevinding over gaat.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Plek {
    Bestek,
    Post(String),
    Artikel(String),
    Paragraaf(String),
}

impl Plek {
    pub fn tekst(&self) -> String {
        match self {
            Plek::Bestek => "bestek".into(),
            Plek::Post(n) => format!("post {n}"),
            Plek::Artikel(n) => format!("artikel {n}"),
            Plek::Paragraaf(n) => format!("paragraaf {n}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bevinding {
    pub ernst: Ernst,
    /// Korte code van de controle, bv. `bijdrage-naam`.
    pub controle: &'static str,
    pub plek: Plek,
    pub tekst: String,
}

/// Een bijdragepost met het artikel in deel 3 dat erbij hoort.
#[derive(Debug, Clone)]
pub struct Bijdragekoppeling {
    /// Artikelnummer in deel 3, bv. "01.08.01".
    pub artikel: String,
    /// Postnummer in de inschrijvingsstaat, bv. "960010".
    pub post: String,
    /// Verwacht percentage vanaf een datum (JJJJ-MM-DD), oplopend. Leeg = niet controleren.
    pub percentages: Vec<(String, String)>,
}

#[derive(Debug, Clone)]
pub struct Instellingen {
    pub bijdragen: Vec<Bijdragekoppeling>,
    /// Datum van vandaag (JJJJ-MM-DD): voor een bestek dat nog niet is
    /// geregistreerd geldt het percentage op de dag van registratie.
    pub vandaag: String,
}

/// Datum van vandaag (UTC) als JJJJ-MM-DD, zonder extra bibliotheek.
pub fn vandaag() -> String {
    let dagen = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() / 86_400)
        .unwrap_or(0) as i64;
    // Algoritme "civil_from_days" (Howard Hinnant).
    let z = dagen + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

impl Default for Instellingen {
    /// Posten 960010 en 960020 horen bij de artikelen 01.08.01 en 01.08.02.
    /// Bijdrage RAW-systematiek: 0,25 % voor bestekken die op of na 1-1-2026 in
    /// de CROW Registratiemodule worden geregistreerd, ongeacht de versie van de
    /// Standaard; daarvoor 0,15 %. Bron: Stad+Groen 6/2025 (artikel sg256_crow).
    fn default() -> Self {
        Instellingen {
            bijdragen: vec![
                Bijdragekoppeling {
                    artikel: "01.08.01".into(),
                    post: "960010".into(),
                    percentages: vec![("0000-01-01".into(), "0,15".into()), ("2026-01-01".into(), "0,25".into())],
                },
                Bijdragekoppeling { artikel: "01.08.02".into(), post: "960020".into(), percentages: vec![] },
            ],
            vandaag: vandaag(),
        }
    }
}

/// Alle controles uitvoeren. Bevindingen gesorteerd op ernst en plek.
pub fn controleer(b: &Bestek, inst: &Instellingen) -> Vec<Bevinding> {
    let mut uit = Vec::new();
    dubbele_postnummers(b, &mut uit);
    bijdragen(b, inst, &mut uit);
    hoeveelheden(b, &mut uit);
    invulplekken(b, &mut uit);
    verwijzingen_naar_posten(b, &mut uit);
    for m in &b.meldingen {
        uit.push(Bevinding {
            ernst: Ernst::TerControle,
            controle: "onbekend-onderdeel",
            plek: Plek::Bestek,
            tekst: format!("{} ({})", m.tekst, m.pad),
        });
    }
    uit.sort_by(|a, b| (a.ernst, &a.plek).cmp(&(b.ernst, &b.plek)));
    uit
}

fn dubbele_postnummers(b: &Bestek, uit: &mut Vec<Bevinding>) {
    let mut gezien = BTreeMap::new();
    for p in b.posten().filter(|p| !p.is_wijzigingspost()) {
        *gezien.entry(p.nummer.as_str()).or_insert(0) += 1;
    }
    for (nr, n) in gezien.into_iter().filter(|(_, n)| *n > 1) {
        uit.push(Bevinding {
            ernst: Ernst::Fout,
            controle: "dubbel-postnummer",
            plek: Plek::Post(nr.into()),
            tekst: format!("Postnummer {nr} komt {n} keer voor."),
        });
    }
}

/// "Bijdrage Fonds X (0,15%)" -> "fonds x": voor het vergelijken van namen.
fn naam_van_bijdrage(t: &str) -> String {
    let zonder_haakjes: String = {
        let mut s = String::new();
        let mut diepte = 0;
        for c in t.chars() {
            match c {
                '(' => diepte += 1,
                ')' => diepte -= 1,
                _ if diepte == 0 => s.push(c),
                _ => {}
            }
        }
        s
    };
    let woorden: Vec<String> = zonder_haakjes
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty() && *w != "bijdrage")
        .map(String::from)
        .collect();
    woorden.join(" ")
}

fn artikeltekst(a: &crate::Artikel) -> String {
    a.leden.iter().flat_map(|l| l.alineas.iter().map(|e| e.tekst())).collect::<Vec<_>>().join(" ").to_lowercase()
}

/// Registratiedatum, als het bestek is geregistreerd. (1900-01-01 = niet geregistreerd.)
fn registratiedatum(b: &Bestek) -> Option<&str> {
    b.contract("raw.reg.datum").filter(|d| !d.trim().is_empty() && !d.starts_with("1900"))
}

fn bijdragen(b: &Bestek, inst: &Instellingen, uit: &mut Vec<Bevinding>) {
    for k in &inst.bijdragen {
        let artikel = b.artikelen.iter().find(|a| a.nummer() == k.artikel);
        let post = b.posten().find(|p| p.nummer == k.post && !p.is_wijzigingspost());
        let verlangd = artikel.map(|a| {
            let t = artikeltekst(a);
            if t.contains("niet verlangd") {
                Some(false)
            } else if t.contains("verlangd") {
                Some(true)
            } else {
                None
            }
        });
        match (artikel, post) {
            (Some(_), Some(_)) if verlangd == Some(Some(false)) => uit.push(Bevinding {
                ernst: Ernst::Fout,
                controle: "bijdrage-niet-verlangd",
                plek: Plek::Post(k.post.clone()),
                tekst: format!(
                    "Artikel {} zegt dat de bijdrage niet wordt verlangd, maar post {} staat in het bestek.",
                    k.artikel, k.post
                ),
            }),
            (Some(_), None) if verlangd == Some(Some(true)) => uit.push(Bevinding {
                ernst: Ernst::Fout,
                controle: "bijdrage-post-ontbreekt",
                plek: Plek::Artikel(k.artikel.clone()),
                tekst: format!("Artikel {} verlangt een bijdrage, maar post {} ontbreekt.", k.artikel, k.post),
            }),
            (None, Some(_)) => uit.push(Bevinding {
                ernst: Ernst::Waarschuwing,
                controle: "bijdrage-artikel-ontbreekt",
                plek: Plek::Post(k.post.clone()),
                tekst: format!("Post {} staat in het bestek, maar artikel {} ontbreekt in deel 3.", k.post, k.artikel),
            }),
            (None, None) if k.post == inst.bijdragen.first().map(|f| f.post.as_str()).unwrap_or("") => {
                uit.push(Bevinding {
                    ernst: Ernst::Waarschuwing,
                    controle: "bijdrage-ontbreekt",
                    plek: Plek::Bestek,
                    tekst: format!("Post {} en artikel {} ontbreken allebei.", k.post, k.artikel),
                })
            }
            _ => {}
        }
        // Namen vergelijken.
        if let (Some(a), Some(p)) = (artikel, post) {
            let naam_a = naam_van_bijdrage(a.titel.as_deref().unwrap_or(""));
            let naam_p = naam_van_bijdrage(p.romptekst.as_deref().unwrap_or(""));
            if !naam_a.is_empty() && !naam_p.is_empty() && naam_a != naam_p {
                uit.push(Bevinding {
                    ernst: Ernst::Fout,
                    controle: "bijdrage-naam",
                    plek: Plek::Post(k.post.clone()),
                    tekst: format!(
                        "Artikel {} gaat over \"{}\", post {} over \"{}\".",
                        k.artikel,
                        a.titel.as_deref().unwrap_or("").trim(),
                        k.post,
                        p.romptekst.as_deref().unwrap_or("").trim()
                    ),
                });
            }
        }
        // Percentage in de omschrijving van de post: hangt af van de registratiedatum.
        if let Some(p) = post {
            let geregistreerd = registratiedatum(b);
            let datum = geregistreerd.unwrap_or(&inst.vandaag);
            let verwacht = k.percentages.iter().rev().find(|(vanaf, _)| datum >= vanaf.as_str()).map(|(_, p)| p);
            let gevonden = crate::raming::percentage_in(p.romptekst.as_deref().unwrap_or(""));
            if let (Some(v), Some(g)) = (verwacht, gevonden) {
                if v.replace('.', ",") != g.replace('.', ",") {
                    uit.push(match geregistreerd {
                        Some(d) => Bevinding {
                            ernst: Ernst::Waarschuwing,
                            controle: "bijdrage-percentage",
                            plek: Plek::Post(k.post.clone()),
                            tekst: format!("Post {} noemt {g}%, maar bij registratie op {d} geldt {v}%.", k.post),
                        },
                        None => Bevinding {
                            ernst: Ernst::TerControle,
                            controle: "bijdrage-percentage",
                            plek: Plek::Post(k.post.clone()),
                            tekst: format!(
                                "Post {} noemt {g}%. Het bestek is nog niet geregistreerd; bij registratie vanaf vandaag geldt {v}%.",
                                k.post
                            ),
                        },
                    });
                }
            }
        }
    }
}

fn hoeveelheden(b: &Bestek, uit: &mut Vec<Bevinding>) {
    for p in b.posten().filter(|p| !p.is_wijzigingspost()) {
        let Some(h) = p.hoeveelheid.as_ref() else { continue };
        if let Some(Kenmerk::Onbekend(k)) = &h.kenmerk.as_ref().filter(|k| !matches!(k, Kenmerk::Onbekend(s) if s.is_empty())) {
            uit.push(Bevinding {
                ernst: Ernst::Fout,
                controle: "kenmerk-onbekend",
                plek: Plek::Post(p.nummer.clone()),
                tekst: format!("Onbekend kenmerk \"{k}\" bij de hoeveelheid."),
            });
            continue;
        }
        if p.staartpost || h.kenmerk == Some(Kenmerk::N) || p.eenheid.as_deref().map(str::trim) == Some("%") {
            continue;
        }
        let leeg = matches!(h.honderdsten(), None | Some(0));
        if leeg && h.waarde.is_some() || leeg && h.kenmerk.is_some() {
            uit.push(Bevinding {
                ernst: Ernst::Waarschuwing,
                controle: "hoeveelheid-leeg",
                plek: Plek::Post(p.nummer.clone()),
                tekst: format!(
                    "Hoeveelheid resultaatsverplichting is {} (kenmerk {}).",
                    if h.honderdsten().is_some() { "0" } else { "leeg" },
                    h.kenmerk.as_ref().map(|k| k.letter()).unwrap_or("geen")
                ),
            });
        }
    }
}

/// (lege invulteksten, lege vrije-tekstplekken met puntjes)
fn tel_invulplekken_post(p: &Post) -> (usize, usize) {
    let alineas = p.tekstblokken.iter().chain(p.deficodes.iter().flat_map(|d| d.blokken.iter())).flat_map(|b| b.alineas.iter());
    let (mut invul, mut vrij) = (0, 0);
    for d in alineas.flat_map(|a| a.delen.iter()) {
        let leeg = is_invulplek(&d.tekst) || d.tekst.trim().is_empty();
        match d.soort {
            Tekstsoort::Invul if leeg => invul += 1,
            _ if is_invulplek(&d.tekst) => vrij += 1,
            _ => {}
        }
    }
    (invul, vrij)
}

/// Regels met puntjes tussen andere tekst (bv. "datum: ....."). Een regel van
/// alleen puntjes is een lege plek die niet wordt afgedrukt: die telt niet.
fn tel_in_tekst(e: &Tekstelement) -> usize {
    e.regels().iter().filter(|r| r.contains("...") && !is_invulplek(r)).count()
}

fn invulplekken(b: &Bestek, uit: &mut Vec<Bevinding>) {
    let mut met_vrije_plek = Vec::new();
    for p in b.posten() {
        let (invul, vrij) = tel_invulplekken_post(p);
        if invul > 0 {
            uit.push(Bevinding {
                ernst: Ernst::Waarschuwing,
                controle: "invultekst-leeg",
                plek: Plek::Post(p.nummer.clone()),
                tekst: if invul == 1 { "Een invultekst is niet ingevuld.".into() } else { format!("{invul} invulteksten zijn niet ingevuld.") },
            });
        }
        if vrij > 0 {
            met_vrije_plek.push(p.nummer.clone());
        }
    }
    if !met_vrije_plek.is_empty() {
        let n = met_vrije_plek.len();
        let lijst = if n > 12 { format!("{} …", met_vrije_plek[..12].join(", ")) } else { met_vrije_plek.join(", ") };
        uit.push(Bevinding {
            ernst: Ernst::TerControle,
            controle: "vrije-tekstplek",
            plek: Plek::Bestek,
            tekst: format!("In {n} posten staat nog een lege vrije-tekstplek (.....). Vaak bewust leeg gelaten; Ibis drukt die niet af. Posten: {lijst}"),
        });
    }
    for a in &b.artikelen {
        let n: usize = a.leden.iter().flat_map(|l| l.alineas.iter()).map(tel_in_tekst).sum();
        if n > 0 {
            uit.push(Bevinding {
                ernst: Ernst::TerControle,
                controle: "invulplek",
                plek: Plek::Artikel(a.nummer()),
                tekst: format!("Bevat puntjes (\"...\"): mogelijk nog niet ingevuld ({n}x)."),
            });
        }
    }
    for p in b.paragrafen.iter().filter(|p| !is_invulplek(&p.naam)) {
        let n: usize = p.alineas.iter().map(tel_in_tekst).sum();
        if n > 0 {
            uit.push(Bevinding {
                ernst: Ernst::TerControle,
                controle: "invulplek",
                plek: Plek::Paragraaf(format!("{} {}", p.nummer, p.naam).trim().to_string()),
                tekst: format!("Bevat puntjes (\"...\"): mogelijk nog niet ingevuld ({n}x)."),
            });
        }
    }
}

/// Postnummers (6 cijfers) die in een tekst worden genoemd na "post",
/// "posten" of "bestekspost(en)", ook in een opsomming ("posten 101010, 101020 en 101030").
pub fn genoemde_posten(tekst: &str) -> Vec<String> {
    let woorden: Vec<&str> = tekst.split(|c: char| c.is_whitespace() || c == ',' || c == ';' || c == ':' || c == '(' || c == ')').filter(|w| !w.is_empty()).collect();
    let mut uit = Vec::new();
    let is_nr = |w: &str| {
        let w = w.trim_end_matches(['.', ',']);
        w.len() == 6 && w.chars().all(|c| c.is_ascii_digit())
    };
    let mut i = 0;
    while i < woorden.len() {
        let w = woorden[i].to_lowercase();
        if matches!(w.as_str(), "post" | "posten" | "bestekspost" | "besteksposten" | "postnummer" | "postnummers") {
            let mut j = i + 1;
            while j < woorden.len() {
                let v = woorden[j];
                if is_nr(v) {
                    uit.push(v.trim_end_matches(['.', ',']).to_string());
                } else if !matches!(v.to_lowercase().as_str(), "en" | "t/m" | "tot" | "met" | "-" | "of" | "nr." | "nr") {
                    break;
                }
                j += 1;
            }
            i = j;
        } else {
            i += 1;
        }
    }
    uit
}

fn verwijzingen_naar_posten(b: &Bestek, uit: &mut Vec<Bevinding>) {
    let bestaand: BTreeSet<&str> = b.posten().map(|p| p.nummer.as_str()).collect();
    let meld = |plek: Plek, tekst: &str, uit: &mut Vec<Bevinding>| {
        let mut gemeld = BTreeSet::new();
        for nr in genoemde_posten(tekst) {
            if !bestaand.contains(nr.as_str()) && gemeld.insert(nr.clone()) {
                uit.push(Bevinding {
                    ernst: Ernst::Fout,
                    controle: "verwijzing-post",
                    plek: plek.clone(),
                    tekst: format!("Verwijst naar post {nr}, die niet in het bestek staat."),
                });
            }
        }
    };
    for r in &b.regels {
        if let Regel::Post(p) = r {
            let tekst: String = p
                .tekstblokken
                .iter()
                .chain(p.deficodes.iter().flat_map(|d| d.blokken.iter()))
                .flat_map(|bl| bl.alineas.iter())
                .map(|a| a.tekst())
                .collect::<Vec<_>>()
                .join("\n");
            meld(Plek::Post(p.nummer.clone()), &tekst, uit);
        }
    }
    for a in &b.artikelen {
        meld(Plek::Artikel(a.nummer()), &artikeltekst(a), uit);
    }
    for p in &b.paragrafen {
        let t: String = p.alineas.iter().map(|e| e.tekst()).collect::<Vec<_>>().join("\n");
        meld(Plek::Paragraaf(format!("{} {}", p.nummer, p.naam).trim().to_string()), &t, uit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn genoemde_posten_vinden() {
        assert_eq!(genoemde_posten("zie post 101010."), ["101010"]);
        assert_eq!(genoemde_posten("De posten 101010, 101020 en 101030 vervallen"), ["101010", "101020", "101030"]);
        assert_eq!(genoemde_posten("Bestekspost 222222 t/m 222240"), ["222222", "222240"]);
        assert!(genoemde_posten("artikel 01.08.02 en 123456 stuks").is_empty());
    }

    #[test]
    fn datum_van_vandaag() {
        let d = vandaag();
        assert_eq!(d.len(), 10);
        assert!(d.as_str() > "2026-01-01");
    }

    #[test]
    fn namen_van_bijdragen() {
        assert_eq!(naam_van_bijdrage("Bijdrage Fonds Verzonnen-X (0,15%)"), "fonds verzonnen x");
        assert_eq!(naam_van_bijdrage("BIJDRAGE FONDS VERZONNEN-X"), "fonds verzonnen x");
    }
}
