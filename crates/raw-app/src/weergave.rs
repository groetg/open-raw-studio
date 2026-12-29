//! Weergave: het bestek omgezet naar wat het scherm toont.
//!
//! Alle regels (deficodekolom, hoeveelheden, wat afdrukbaar is) komen uit
//! `raw-kern`; hier wordt alleen omgezet naar een vorm die de webpagina kan
//! lezen (JSON).

use raw_formaat::raw_kern::afdruk::{alinea_ter_inlichting, alinea_tekst, hoev_kolom, is_invulplek};
use raw_formaat::raw_kern::{Alinea, Bestek, Documentsoort, Onderdeel, Post, Regel, Tekstdeel, Tekstelement, Tekstsoort};
use serde::Serialize;

#[derive(Serialize)]
pub struct Weergave {
    pub bestandsnaam: String,
    pub soort: String,
    pub besteknummer: String,
    pub omschrijving: String,
    pub contractinfo: Vec<(String, String)>,
    pub knopen: Vec<Knoop>,
    pub meldingen: Vec<String>,
    pub aantal_posten: usize,
    pub aantal_artikelen: usize,
    /// RAW-versies die in het bestek voorkomen (jaarversie / release).
    pub versies: Vec<String>,
}

/// Een onderdeel van het bestek, in de volgorde van het bestand.
#[derive(Serialize)]
#[serde(tag = "soort", rename_all = "lowercase")]
pub enum Knoop {
    Deel { id: String, naam: String },
    Paragraaf { id: String, nummer: String, naam: String, alineas: Vec<TekstWeergave>, aanwijzingen: Vec<String> },
    Kop { id: String, nummer: String, titel: String, tekst: Option<String>, staart: bool },
    Post(PostWeergave),
    Rubriek { id: String, nummers: Vec<String>, naam: String },
    Artikel { id: String, nummer: String, nummers: Vec<String>, titel: String, versie: String, leden: Vec<LidWeergave> },
    Document { id: String, naam: String, alineas: Vec<Vec<Stuk>> },
}

#[derive(Serialize)]
pub struct PostWeergave {
    pub id: String,
    pub nummer: String,
    pub hoofdcode: String,
    pub titel: Vec<Stuk>,
    pub romptekst: String,
    pub eenheid: String,
    /// Hoeveelheid resultaatsverplichting zoals op de afdruk, met kenmerk apart.
    pub hoeveelheid: String,
    pub kenmerk: String,
    pub ter_inlichting: String,
    pub kenmerk_ti: String,
    pub regels: Vec<Tekstregel>,
    pub versie: String,
    pub eigen_tekst: bool,
    pub staartpost: bool,
    pub wijzigingspost: bool,
}

/// Een regel tekst onder een post.
#[derive(Serialize)]
pub struct Tekstregel {
    /// Deficodekolom (bv. `.1.7..`), leeg bij gewone tekst.
    pub kolom: String,
    pub stukken: Vec<Stuk>,
    /// Hoeveelheid ter inlichting achter deze regel: (eenheid, getal, aard).
    pub ter_inlichting: Option<(String, String, String)>,
    /// Aanwijzingstekst: alleen tonen als de gebruiker dat wil; nooit afdrukken.
    pub aanwijzing: bool,
}

#[derive(Serialize)]
pub struct LidWeergave {
    pub nummer: String,
    pub alineas: Vec<TekstWeergave>,
    pub aanwijzingen: Vec<String>,
}

/// Een stuk tekst met zijn soort: `vast`, `vrij`, `invul` of `anders`.
#[derive(Serialize)]
pub struct Stuk {
    pub s: &'static str,
    pub t: String,
}

fn stuk(d: &Tekstdeel) -> Stuk {
    let s = match d.soort {
        Tekstsoort::Vast => "vast",
        Tekstsoort::Vrij => "vrij",
        Tekstsoort::Invul => "invul",
        Tekstsoort::Onbekend(_) => "anders",
    };
    Stuk { s, t: d.tekst.clone() }
}

fn stukken(a: &Alinea) -> Vec<Stuk> {
    a.delen.iter().filter(|d| !is_invulplek(&d.tekst)).map(stuk).collect()
}

fn aanwijzing(t: &str) -> Tekstregel {
    Tekstregel {
        kolom: String::new(),
        stukken: vec![Stuk { s: "aanwijzing", t: t.trim_end().to_string() }],
        ter_inlichting: None,
        aanwijzing: true,
    }
}

fn versie_tekst(v: Option<&raw_formaat::raw_kern::Versie>) -> String {
    match v {
        Some(v) if v.eigen_tekst => "eigen tekst".into(),
        Some(v) => [v.jaarversie.as_deref(), v.release.as_deref(), v.status.as_deref()]
            .iter()
            .flatten()
            .cloned()
            .collect::<Vec<_>>()
            .join(" / "),
        None => String::new(),
    }
}

fn post(p: &Post, id: String) -> PostWeergave {
    let mut regels = Vec::new();
    if let Some(a) = &p.titel_aanwijzing {
        regels.push(aanwijzing(a));
    }
    for blok in &p.tekstblokken {
        for a in &blok.alineas {
            regels.push(Tekstregel {
                kolom: String::new(),
                stukken: stukken(a),
                ter_inlichting: alinea_ter_inlichting(a),
                aanwijzing: false,
            });
        }
        if let Some(t) = &blok.aanwijzing {
            regels.push(aanwijzing(t));
        }
    }
    for d in p.deficodes_gesorteerd() {
        let mut eerste = true;
        for blok in &d.blokken {
            for a in &blok.alineas {
                regels.push(Tekstregel {
                    kolom: if eerste { d.kolom() } else { String::new() },
                    stukken: stukken(a),
                    ter_inlichting: alinea_ter_inlichting(a),
                    aanwijzing: false,
                });
                eerste = false;
            }
            if let Some(t) = &blok.aanwijzing {
                regels.push(aanwijzing(t));
            }
        }
    }
    let h = p.hoeveelheid.as_ref();
    let ti = p.hoeveelheid_ter_inlichting.as_ref();
    let splits = |h: Option<&raw_formaat::raw_kern::Hoeveelheid>| {
        let k = h.and_then(|h| h.kenmerk.as_ref()).map(|k| k.letter().to_string()).unwrap_or_default();
        let kolom = hoev_kolom(h);
        if kolom.is_empty() { (String::new(), String::new()) } else { (h.map(|h| h.afdruk()).unwrap_or_default(), k) }
    };
    let (hoeveelheid, kenmerk) = splits(h);
    let (ter_inlichting, kenmerk_ti) = splits(ti);
    let titel = if p.titel.is_empty() {
        vec![Stuk { s: "vrij", t: p.romptekst.clone().unwrap_or_default() }]
    } else {
        p.titel.iter().map(stuk).collect()
    };
    PostWeergave {
        id,
        nummer: p.nummer.clone(),
        hoofdcode: p.hoofdcode.as_ref().map(|h| h.to_string()).unwrap_or_default(),
        titel,
        romptekst: p.romptekst.clone().unwrap_or_default(),
        eenheid: p.eenheid.clone().unwrap_or_default(),
        hoeveelheid,
        kenmerk,
        ter_inlichting,
        kenmerk_ti,
        regels,
        versie: versie_tekst(p.versie.as_ref()),
        eigen_tekst: p.versie.as_ref().is_some_and(|v| v.eigen_tekst),
        staartpost: p.staartpost,
        wijzigingspost: p.is_wijzigingspost(),
    }
}

pub fn maak(b: &Bestek, bestandsnaam: String) -> Weergave {
    let mut knopen = Vec::new();
    for (i, o) in b.volgorde.iter().enumerate() {
        let id = format!("k{i}");
        match o {
            Onderdeel::Deel(naam) => knopen.push(Knoop::Deel { id, naam: naam.clone() }),
            Onderdeel::Koptekst(_) => {}
            Onderdeel::Paragraaf(j) => {
                let p = &b.paragrafen[*j];
                knopen.push(Knoop::Paragraaf {
                    id,
                    nummer: p.nummer.clone(),
                    naam: p.naam.clone(),
                    alineas: p.alineas.iter().map(tekstweergave).collect(),
                    aanwijzingen: p.aanwijzingen.clone(),
                });
            }
            Onderdeel::Regel(j) => match &b.regels[*j] {
                Regel::Kop(k) => knopen.push(Knoop::Kop {
                    id,
                    nummer: k.nummer.clone(),
                    titel: k.titel.clone(),
                    tekst: k.tekst.clone().filter(|t| !is_invulplek(t)),
                    staart: k.element.starts_with("dl22.staart"),
                }),
                Regel::Post(p) => knopen.push(Knoop::Post(post(p, id))),
            },
            Onderdeel::Rubriek { nummers, naam } => {
                knopen.push(Knoop::Rubriek { id, nummers: nummers.clone(), naam: naam.clone() })
            }
            Onderdeel::Artikel(j) => {
                let a = &b.artikelen[*j];
                knopen.push(Knoop::Artikel {
                    id,
                    nummer: a.nummer(),
                    nummers: a.nummers.clone(),
                    titel: a.titel.clone().unwrap_or_default(),
                    versie: versie_tekst(a.versie.as_ref()),
                    leden: a
                        .leden
                        .iter()
                        .map(|l| LidWeergave { nummer: l.nummer.clone(), alineas: l.alineas.iter().map(tekstweergave).collect(), aanwijzingen: l.aanwijzingen.clone() })
                        .collect(),
                });
            }
            Onderdeel::Document(j) => {
                let d = &b.documenten[*j];
                knopen.push(Knoop::Document {
                    id,
                    naam: d.soort.clone(),
                    alineas: d.alineas.iter().filter(|a| !alinea_tekst(a).trim().is_empty()).map(stukken).collect(),
                });
            }
        }
    }
    let mut versies: Vec<String> = b
        .posten()
        .filter_map(|p| p.versie.as_ref())
        .filter_map(|v| Some(format!("{} / {}", v.jaarversie.as_deref()?, v.release.as_deref().unwrap_or("-"))))
        .collect();
    versies.sort();
    versies.dedup();
    Weergave {
        bestandsnaam,
        soort: match &b.soort {
            Documentsoort::Bestek => "Bestek".into(),
            Documentsoort::Raamovereenkomst => "Raamovereenkomst".into(),
            Documentsoort::NotaVanInlichtingen => "Nota van inlichtingen".into(),
            Documentsoort::Onbekend(n) => format!("Onbekend ({n})"),
        },
        besteknummer: b.contract("raw.bestek.nr").unwrap_or("").to_string(),
        omschrijving: b.contract("raw.bestek.omschrijving").unwrap_or("").to_string(),
        contractinfo: b.contractinfo.clone(),
        knopen,
        meldingen: b.meldingen.iter().map(|m| format!("{}: {}", m.pad, m.tekst)).collect(),
        aantal_posten: b.posten().count(),
        aantal_artikelen: b.artikelen.len(),
        versies,
    }
}

/// Alinea of tabel in een vrije paragraaf of een lid.
#[derive(Serialize)]
#[serde(tag = "soort", rename_all = "lowercase")]
pub enum TekstWeergave {
    Alinea { t: String },
    /// Rijen met cellen; een cel met meer alinea's heeft regelovergangen.
    Tabel { rijen: Vec<Vec<String>> },
}

fn tekstweergave(e: &Tekstelement) -> TekstWeergave {
    match e {
        Tekstelement::Alinea(t) => TekstWeergave::Alinea { t: t.clone() },
        Tekstelement::Tabel(t) => TekstWeergave::Tabel {
            rijen: t.rijen.iter().map(|r| r.iter().map(|c| c.join("\n")).collect()).collect(),
        },
    }
}

#[cfg(test)]
mod tests {
    use raw_formaat::RawBestand;

    #[test]
    fn weergave_van_testbestek() {
        let b = RawBestand::lees_bytes(include_bytes!("../../raw-formaat/tests/data/verzonnen.rsx")).unwrap();
        let w = super::maak(&b.bestek, "verzonnen.rsx".into());
        assert_eq!(w.besteknummer, "TEST-001");
        assert_eq!(w.aantal_posten, 3);
        let json = serde_json::to_value(&w).unwrap();
        let knopen = json["knopen"].as_array().unwrap();
        let post = knopen.iter().find(|k| k["soort"] == "post" && k["nummer"] == "900010").unwrap();
        assert_eq!(post["hoofdcode"], "990102");
        assert_eq!(post["hoeveelheid"], "1.234,50");
        assert_eq!(post["kenmerk"], "V");
        // Deficodes op volgorde; aanwijzingen als aparte, verborgen regels.
        let kolommen: Vec<&str> = post["regels"].as_array().unwrap().iter()
            .filter(|r| r["kolom"] != "").map(|r| r["kolom"].as_str().unwrap()).collect();
        assert_eq!(kolommen, ["2.....", "..9...", "...17."]);
        assert!(post["regels"].as_array().unwrap().iter().any(|r| r["aanwijzing"] == true));
        // Lege invulplek (.....) wordt niet getoond.
        assert!(!json.to_string().contains("\".....\""));
        // Deel 3.
        assert!(knopen.iter().any(|k| k["soort"] == "artikel" && k["nummer"] == "01.05.01"));
        let n = knopen.iter().find(|k| k["soort"] == "post" && k["nummer"] == "900020").unwrap();
        assert_eq!(n["kenmerk"], "N");
        assert_eq!(n["hoeveelheid"], "");
    }
}
