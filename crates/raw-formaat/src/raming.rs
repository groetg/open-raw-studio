//! Ramingbestand: de ingevulde prijzen, in een los, leesbaar JSON-bestand
//! naast het RSX (`<naam>.raming.json`). Het RSX zelf wordt nooit gewijzigd.
//!
//! Indeling (versie 1). Getallen als tekst met een punt als decimaalteken;
//! percentages in procenten ("4.00" = 4 %). Per post staat precies een van
//! `eenheidsprijs`, `bedrag`, `percentage` (van de directe kosten) of
//! `bijdrage` (percentage van de aannemingssom, met eventueel `maximum`):
//!
//! ```json
//! {
//!   "formaat": "openraw-raming",
//!   "versie": 1,
//!   "rsx": "bestek.rsx",
//!   "bestek": "2025-00",
//!   "posten": {
//!     "111010": { "eenheidsprijs": "12.50", "hoeveelheid": "3000.00", "eenheid": "m2" },
//!     "910010": { "bedrag": "5000.00", "eenheid": "EUR" },
//!     "929990": { "percentage": "4.00", "eenheid": "EUR" },
//!     "960010": { "bijdrage": "0.25", "maximum": "25000.00", "eenheid": "EUR" }
//!   }
//! }
//! ```
//!
//! `hoeveelheid` en `eenheid` worden meegeschreven zodat het programma kan
//! melden dat het bestek intussen is gewijzigd (opslagregel 5).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use raw_kern::raming::{Invoer, PROCENT, Staatregel, lees_bedrag, lees_percentage};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Ramingbestand {
    pub formaat: String,
    pub versie: u32,
    #[serde(default)]
    pub rsx: String,
    #[serde(default)]
    pub bestek: String,
    #[serde(default)]
    pub posten: BTreeMap<String, Ramingpost>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Ramingpost {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eenheidsprijs: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bedrag: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub percentage: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bijdrage: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maximum: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hoeveelheid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eenheid: Option<String>,
}

pub const FORMAAT: &str = "openraw-raming";

/// `map/bestek.rsx` -> `map/bestek.raming.json`.
pub fn pad_voor(rsx: &Path) -> PathBuf {
    let stam = rsx.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    rsx.with_file_name(format!("{stam}.raming.json"))
}

fn centen_naar_tekst(c: i64) -> String {
    format!("{}{}.{:02}", if c < 0 { "-" } else { "" }, c.unsigned_abs() / 100, c.unsigned_abs() % 100)
}

fn procent_naar_tekst(p: i64) -> String {
    let a = p.unsigned_abs();
    let mut frac = format!("{:06}", a % PROCENT as u64);
    while frac.len() > 2 && frac.ends_with('0') {
        frac.pop();
    }
    format!("{}{}.{}", if p < 0 { "-" } else { "" }, a / PROCENT as u64, frac)
}

fn centen(t: &Option<String>) -> Option<i64> {
    t.as_deref().and_then(|t| lees_bedrag(t).ok().flatten())
}

fn procenten(t: &Option<String>) -> Option<i64> {
    t.as_deref().and_then(|t| lees_percentage(t).ok().flatten())
}

impl Ramingpost {
    fn invoer(&self) -> Option<Invoer> {
        if let Some(p) = procenten(&self.bijdrage) {
            return Some(Invoer::Bijdrage { percentage: p, maximum: centen(&self.maximum) });
        }
        if let Some(p) = procenten(&self.percentage) {
            return Some(Invoer::Percentage(p));
        }
        if let Some(c) = centen(&self.eenheidsprijs) {
            return Some(Invoer::Eenheidsprijs(c));
        }
        centen(&self.bedrag).map(Invoer::Bedrag)
    }
}

impl Ramingbestand {
    /// Lees een ramingbestand. `Ok(None)` als het niet bestaat.
    pub fn lees(pad: &Path) -> Result<Option<Self>, String> {
        let tekst = match std::fs::read_to_string(pad) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("{}: {e}", pad.display())),
        };
        let r: Self = serde_json::from_str(&tekst).map_err(|e| format!("{}: geen geldig ramingbestand ({e})", pad.display()))?;
        if r.formaat != FORMAAT {
            return Err(format!("{}: onbekend formaat \"{}\"", pad.display(), r.formaat));
        }
        if r.versie > 1 {
            return Err(format!("{}: versie {} is nieuwer dan dit programma kent", pad.display(), r.versie));
        }
        Ok(Some(r))
    }

    /// Maak een ramingbestand van de invoer. Alleen posten met invoer.
    pub fn maak(staat: &[Staatregel], invoer: &BTreeMap<String, Invoer>, rsx: &str, bestek: &str) -> Self {
        let mut posten = BTreeMap::new();
        for r in staat {
            let Staatregel::Post(p) = r else { continue };
            let Some(inv) = invoer.get(&p.nummer) else { continue };
            let mut rp = Ramingpost {
                hoeveelheid: p.hoeveelheid.map(centen_naar_tekst),
                eenheid: Some(p.eenheid.clone()),
                ..Default::default()
            };
            match *inv {
                Invoer::Eenheidsprijs(c) => rp.eenheidsprijs = Some(centen_naar_tekst(c)),
                Invoer::Bedrag(c) => rp.bedrag = Some(centen_naar_tekst(c)),
                Invoer::Percentage(pct) => rp.percentage = Some(procent_naar_tekst(pct)),
                Invoer::Bijdrage { percentage, maximum } => {
                    rp.bijdrage = Some(procent_naar_tekst(percentage));
                    rp.maximum = maximum.map(centen_naar_tekst);
                }
            }
            posten.insert(p.nummer.clone(), rp);
        }
        Ramingbestand { formaat: FORMAAT.into(), versie: 1, rsx: rsx.into(), bestek: bestek.into(), posten }
    }

    /// De invoer per postnummer.
    pub fn invoer(&self) -> BTreeMap<String, Invoer> {
        self.posten.iter().filter_map(|(nr, p)| p.invoer().map(|i| (nr.clone(), i))).collect()
    }

    /// Meldingen als het bestek niet meer bij de raming past. Er wordt niets
    /// stil aangepast: de gebruiker beslist.
    pub fn controleer(&self, staat: &[Staatregel]) -> Vec<String> {
        let mut m = Vec::new();
        let posten: BTreeMap<&str, _> = staat
            .iter()
            .filter_map(|r| match r {
                Staatregel::Post(p) => Some((p.nummer.as_str(), p)),
                _ => None,
            })
            .collect();
        for (nr, rp) in &self.posten {
            let Some(p) = posten.get(nr.as_str()) else {
                m.push(format!("post {nr} staat in de raming maar niet (meer) in de inschrijvingsstaat"));
                continue;
            };
            // Alleen vergelijken als het bestand de hoeveelheid vastlegde (OpenRAW schrijft altijd de eenheid mee).
            let vastgelegd = rp.hoeveelheid.is_some() || rp.eenheid.is_some();
            if vastgelegd && centen(&rp.hoeveelheid) != p.hoeveelheid {
                m.push(format!(
                    "post {nr}: hoeveelheid gewijzigd van {} naar {}",
                    rp.hoeveelheid.as_deref().unwrap_or("leeg"),
                    p.hoeveelheid.map(centen_naar_tekst).as_deref().unwrap_or("leeg")
                ));
            }
            if let Some(e) = &rp.eenheid {
                if *e != p.eenheid {
                    m.push(format!("post {nr}: eenheid gewijzigd van {e} naar {}", p.eenheid));
                }
            }
            match (p.hoeveelheid.is_some(), rp.invoer()) {
                (true, Some(Invoer::Eenheidsprijs(_))) | (false, Some(Invoer::Bedrag(_) | Invoer::Percentage(_) | Invoer::Bijdrage { .. })) => {}
                (true, Some(_)) => m.push(format!("post {nr}: heeft nu een hoeveelheid; vul een eenheidsprijs in")),
                (false, Some(_)) => m.push(format!("post {nr}: heeft geen hoeveelheid meer; de eenheidsprijs telt niet mee")),
                (_, None) => {}
            }
        }
        m
    }

    /// Veilig opslaan: eerst een tijdelijk bestand schrijven en teruglezen,
    /// dan het oude bestand als `.bak` bewaren, en pas dan vervangen.
    pub fn schrijf(&self, pad: &Path) -> Result<(), String> {
        let mut tekst = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        tekst.push('\n');
        let tijdelijk = pad.with_extension("json.tmp");
        std::fs::write(&tijdelijk, &tekst).map_err(|e| format!("{}: {e}", tijdelijk.display()))?;
        let terug = std::fs::read_to_string(&tijdelijk).map_err(|e| e.to_string())?;
        let controle: Self = serde_json::from_str(&terug).map_err(|e| format!("controle mislukt: {e}"))?;
        if controle != *self {
            let _ = std::fs::remove_file(&tijdelijk);
            return Err("controle na schrijven mislukt; niets vervangen".into());
        }
        if pad.exists() {
            std::fs::copy(pad, pad.with_extension("json.bak")).map_err(|e| format!("reservekopie: {e}"))?;
        }
        std::fs::rename(&tijdelijk, pad).map_err(|e| format!("{}: {e}", pad.display()))?;
        Ok(())
    }
}
