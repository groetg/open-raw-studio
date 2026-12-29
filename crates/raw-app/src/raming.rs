//! Raming in de viewer: inschrijvingsstaat met invulbare prijzen,
//! percentages en bijdragen. Alle berekeningen gebeuren in `raw-kern`; hier
//! alleen de koppeling met het scherm. De prijzen komen in
//! `<naam>.raming.json` naast het RSX; het RSX zelf wordt nooit gewijzigd.

use std::collections::BTreeMap;
use std::path::PathBuf;

use raw_formaat::raming::{Ramingbestand, pad_voor};
use raw_formaat::raw_kern::Bestek;
use raw_formaat::raw_kern::raming::{
    Invoer, Staatregel, bereken, euro, inschrijvingsstaat, lees_bedrag, lees_percentage, procent,
};
use serde::Serialize;

/// Wat de viewer van een open raming bijhoudt.
pub struct RamingStaat {
    pub rsx: PathBuf,
    pub staat: Vec<Staatregel>,
    pub invoer: BTreeMap<String, Invoer>,
    pub gewijzigd: bool,
    pub besteknummer: String,
    pub omschrijving: String,
}

#[derive(Serialize)]
#[serde(tag = "soort", rename_all = "lowercase")]
pub enum RamingRegel {
    Kop { nummer: String, titel: String, hoofdstuk: bool },
    Post {
        nummer: String,
        omschrijving: String,
        eenheid: String,
        hoeveelheid: String,
        /// `true`: eenheidsprijs; `false`: bedrag, percentage of bijdrage.
        met_prijs: bool,
        /// Huidige soort invoer: "prijs", "bedrag", "percentage" of "bijdrage".
        invoersoort: String,
        /// Wat er nu is ingevuld (prijs, bedrag of percentage), in Nederlandse notatie.
        waarde: String,
        /// Maximum bij een bijdrage.
        maximum: String,
        /// Percentage uit de omschrijving, als hulp ("0,25").
        hint: String,
    },
}

#[derive(Serialize)]
pub struct Uitkomst {
    /// Per regel: bedrag (post) of subtotaal (hoofdstukkop), als "1.234,56"; leeg als er niets is.
    pub bedragen: Vec<String>,
    pub directe_kosten: String,
    pub grondslag_bijdragen: String,
    pub totaal: String,
    pub open: usize,
    pub ingevuld: usize,
    pub fouten: Vec<String>,
    pub gewijzigd: bool,
}

#[derive(Serialize)]
pub struct RamingWeergave {
    pub bestand: String,
    pub bestaat: bool,
    pub meldingen: Vec<String>,
    pub regels: Vec<RamingRegel>,
    /// Hoofdstukken: (index kop, index laatste regel): daarna komt het subtotaal.
    pub hoofdstukken: Vec<(usize, usize)>,
    /// Na deze regel komt het subtotaal directe kosten.
    pub directe_na: Option<usize>,
    pub uitkomst: Uitkomst,
}

#[derive(Serialize)]
pub struct ZetUitkomst {
    pub fout: Option<String>,
    /// De invoer netjes geschreven, bv. "12,50".
    pub waarde: String,
    pub maximum: String,
    pub uitkomst: Uitkomst,
}

fn soort_en_waarde(inv: Option<&Invoer>, met_prijs: bool, lijkt_bijdrage: bool, eenheid_procent: bool) -> (String, String, String) {
    match inv {
        Some(Invoer::Eenheidsprijs(c)) => ("prijs".into(), euro(*c), String::new()),
        Some(Invoer::Bedrag(c)) => ("bedrag".into(), euro(*c), String::new()),
        Some(Invoer::Percentage(p)) => ("percentage".into(), procent(*p), String::new()),
        Some(Invoer::Bijdrage { percentage, maximum }) => {
            ("bijdrage".into(), procent(*percentage), maximum.map(euro).unwrap_or_default())
        }
        None if met_prijs => ("prijs".into(), String::new(), String::new()),
        None if lijkt_bijdrage => ("bijdrage".into(), String::new(), String::new()),
        None if eenheid_procent => ("percentage".into(), String::new(), String::new()),
        None => ("bedrag".into(), String::new(), String::new()),
    }
}

impl RamingStaat {
    /// Inschrijvingsstaat opbouwen en een bestaand ramingbestand inlezen.
    pub fn open(rsx: PathBuf, b: &Bestek) -> Result<(Self, RamingWeergave), String> {
        let staat = inschrijvingsstaat(b);
        let pad = pad_voor(&rsx);
        let bestaand = Ramingbestand::lees(&pad)?;
        let (invoer, meldingen, bestaat) = match &bestaand {
            Some(r) => (r.invoer(), r.controleer(&staat), true),
            None => (BTreeMap::new(), Vec::new(), false),
        };
        let s = RamingStaat {
            rsx,
            staat,
            invoer,
            gewijzigd: false,
            besteknummer: b.contract("raw.bestek.nr").unwrap_or("").to_string(),
            omschrijving: b.contract("raw.bestek.omschrijving").unwrap_or("").to_string(),
        };
        let r = bereken(&s.staat, &s.invoer);
        let w = RamingWeergave {
            bestand: pad.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            bestaat,
            meldingen,
            regels: s.regels(&r.hoofdstukken),
            hoofdstukken: r.hoofdstukken.clone(),
            directe_na: r.directe_na,
            uitkomst: s.uitkomst(),
        };
        Ok((s, w))
    }

    fn regels(&self, hoofdstukken: &[(usize, usize)]) -> Vec<RamingRegel> {
        self.staat
            .iter()
            .enumerate()
            .map(|(i, r)| match r {
                Staatregel::Kop { nummer, titel, .. } => RamingRegel::Kop {
                    nummer: nummer.clone(),
                    titel: titel.clone(),
                    hoofdstuk: hoofdstukken.iter().any(|(k, _)| *k == i),
                },
                Staatregel::Post(p) => {
                    let (invoersoort, waarde, maximum) =
                        soort_en_waarde(self.invoer.get(&p.nummer), p.met_eenheidsprijs(), p.lijkt_bijdrage, p.eenheid_procent);
                    RamingRegel::Post {
                        nummer: p.nummer.clone(),
                        omschrijving: p.omschrijving.clone(),
                        eenheid: p.eenheid.clone(),
                        hoeveelheid: p.hoeveelheid_tekst.clone(),
                        met_prijs: p.met_eenheidsprijs(),
                        invoersoort,
                        waarde,
                        maximum,
                        hint: p.percentage_in_tekst.clone().unwrap_or_default(),
                    }
                }
            })
            .collect()
    }

    pub fn uitkomst(&self) -> Uitkomst {
        let r = bereken(&self.staat, &self.invoer);
        let posten = self.staat.iter().filter(|s| matches!(s, Staatregel::Post(_))).count();
        Uitkomst {
            bedragen: r.bedragen.iter().map(|b| b.map(euro).unwrap_or_default()).collect(),
            directe_kosten: euro(r.directe_kosten),
            grondslag_bijdragen: euro(r.grondslag_bijdragen),
            totaal: euro(r.totaal),
            open: r.open,
            ingevuld: posten - r.open,
            fouten: r.fouten,
            gewijzigd: self.gewijzigd,
        }
    }

    /// Invoer bij een post zetten. `soort`: "prijs", "bedrag", "percentage" of
    /// "bijdrage". Ongeldige invoer wordt niet overgenomen en als fout gemeld.
    pub fn zet(&mut self, nummer: &str, soort: &str, waarde: &str, maximum: &str) -> Result<ZetUitkomst, String> {
        let post = self
            .staat
            .iter()
            .find_map(|r| match r {
                Staatregel::Post(p) if p.nummer == nummer => Some(p),
                _ => None,
            })
            .ok_or_else(|| format!("post {nummer} staat niet in de inschrijvingsstaat"))?;
        if post.met_eenheidsprijs() != (soort == "prijs") {
            return Err(format!("post {nummer}: soort invoer \"{soort}\" past niet bij deze post"));
        }
        let fout = |f: String| ZetUitkomst { fout: Some(f), waarde: waarde.into(), maximum: maximum.into(), uitkomst: self.uitkomst() };
        let nieuw: Option<Invoer> = match soort {
            "prijs" => match lees_bedrag(waarde) {
                Ok(v) => v.map(Invoer::Eenheidsprijs),
                Err(f) => return Ok(fout(f)),
            },
            "bedrag" => match lees_bedrag(waarde) {
                Ok(v) => v.map(Invoer::Bedrag),
                Err(f) => return Ok(fout(f)),
            },
            "percentage" => match lees_percentage(waarde) {
                Ok(v) => v.map(Invoer::Percentage),
                Err(f) => return Ok(fout(f)),
            },
            "bijdrage" => {
                let p = match lees_percentage(waarde) {
                    Ok(v) => v,
                    Err(f) => return Ok(fout(f)),
                };
                let m = match lees_bedrag(maximum) {
                    Ok(v) => v,
                    Err(f) => return Ok(fout(format!("maximum: {f}"))),
                };
                p.map(|percentage| Invoer::Bijdrage { percentage, maximum: m })
            }
            o => return Err(format!("onbekende soort invoer \"{o}\"")),
        };
        let oud = self.invoer.get(nummer).copied();
        match nieuw {
            Some(i) => self.invoer.insert(nummer.to_string(), i),
            None => self.invoer.remove(nummer),
        };
        if oud != nieuw {
            self.gewijzigd = true;
        }
        let (_, w, m) = soort_en_waarde(nieuw.as_ref(), post.met_eenheidsprijs(), false, false);
        Ok(ZetUitkomst { fout: None, waarde: w, maximum: if nieuw.is_some() { m } else { maximum.trim().into() }, uitkomst: self.uitkomst() })
    }

    pub fn ramingbestand(&self) -> Ramingbestand {
        let naam = self.rsx.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        Ramingbestand::maak(&self.staat, &self.invoer, &naam, &self.besteknummer)
    }

    pub fn opslaan(&mut self) -> Result<String, String> {
        let pad = pad_voor(&self.rsx);
        self.ramingbestand().schrijf(&pad)?;
        self.gewijzigd = false;
        Ok(pad.display().to_string())
    }
}
