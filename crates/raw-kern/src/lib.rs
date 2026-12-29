//! Datamodel van een RAW-bestek.
//!
//! Dit onderdeel weet niets van XML, schermen of netwerk. Het beschrijft
//! wat er in een bestek staat: posten, teksten, bepalingen en vrije
//! paragrafen. Lezen en schrijven gebeurt in `raw-formaat`.
//!
//! Alle RAW-inhoud (codes, eenheden, teksten) is hier gewone tekst uit het
//! bestand. Er staan geen RAW-regels of catalogusgegevens in de code.

pub mod afdruk;
pub mod controle;
pub mod raming;
pub mod tabel;
mod hoeveelheid;
mod tekst;

pub use hoeveelheid::{Hoeveelheid, Kenmerk, nl_getal};
pub use tekst::{Alinea, Deficode, Tabel, Tekstblok, Tekstdeel, Tekstelement, Tekstsoort};

/// Soort document, afgeleid van het hoofdelement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Documentsoort {
    Bestek,
    Raamovereenkomst,
    NotaVanInlichtingen,
    /// Een hoofdelement dat we (nog) niet kennen; de naam staat erbij.
    Onbekend(String),
}

/// Een ingelezen bestek, raamovereenkomst of nota van inlichtingen.
#[derive(Debug, Clone)]
pub struct Bestek {
    pub soort: Documentsoort,
    /// Alle velden uit `raw.contractinfo` (of `raw.contractinfo.orig`),
    /// in de volgorde van het bestand.
    pub contractinfo: Vec<(String, String)>,
    /// Vrije paragrafen (vrij gedeelte, deel 1, deel 2.1, ...).
    pub paragrafen: Vec<VrijeParagraaf>,
    /// Deel 2.2 in de volgorde van het bestand: koppen en posten door elkaar.
    pub regels: Vec<Regel>,
    /// Bepalingen uit deel 3.
    pub artikelen: Vec<Artikel>,
    /// Inschrijvingsbiljet en inschrijvingsstaat.
    pub documenten: Vec<Inschrijvingsdocument>,
    /// Volgorde van alle onderdelen zoals in het bestand (en op de afdruk).
    pub volgorde: Vec<Onderdeel>,
    /// Onderdelen die de lezer niet kent. Ze blijven in het bestand staan
    /// en worden bij wegschrijven ongewijzigd teruggezet.
    pub meldingen: Vec<Melding>,
}

impl Bestek {
    pub fn contract(&self, veld: &str) -> Option<&str> {
        self.contractinfo
            .iter()
            .find(|(k, _)| k == veld)
            .map(|(_, v)| v.as_str())
    }

    pub fn posten(&self) -> impl Iterator<Item = &Post> {
        self.regels.iter().filter_map(|r| match r {
            Regel::Post(p) => Some(p),
            _ => None,
        })
    }
}

/// Verwijzing naar een onderdeel, voor de volgorde in het bestand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Onderdeel {
    /// Begin van een deel; de naam zoals in `dlx.deel.naam`.
    Deel(String),
    /// Koptekst boven elke bladzijde van een deel (`dlx.koptekst`).
    Koptekst(String),
    Paragraaf(usize),
    Regel(usize),
    /// Kop in deel 3 (hoofdstuk, deelhoofdstuk of paragraaf), met de
    /// nummers zoals op de afdruk, bijvoorbeeld `["25", "12"]`.
    Rubriek { nummers: Vec<String>, naam: String },
    Artikel(usize),
    /// Inschrijvingsbiljet of inschrijvingsstaat.
    Document(usize),
}

/// Inschrijvingsbiljet of inschrijvingsstaat: vaste teksten met invulvelden.
#[derive(Debug, Clone, Default)]
pub struct Inschrijvingsdocument {
    /// Naam van het XML-element: `inschrijvingsbiljet` of `inschrijvingsstaat`.
    pub soort: String,
    pub alineas: Vec<Alinea>,
}

/// Een regel in deel 2.2.
#[derive(Debug, Clone)]
pub enum Regel {
    Kop(Kop),
    Post(Post),
}

/// Een kop (hoofdstuk, tussenhoofd) in deel 2.2, ook in de staart.
#[derive(Debug, Clone)]
pub struct Kop {
    pub nummer: String,
    pub titel: String,
    pub tekst: Option<String>,
    /// Naam van het XML-element, voor de herkomst.
    pub element: String,
}

/// Een bestekspost.
#[derive(Debug, Clone, Default)]
pub struct Post {
    /// Bestekspostnummer, 6 cijfers, als tekst zoals in het bestand.
    pub nummer: String,
    /// Naam van het XML-element, bijvoorbeeld `dl22.bpost.6cijfer.0`.
    pub element: String,
    pub staartpost: bool,
    /// Korte omschrijving (komt in de inschrijvingsstaat).
    pub romptekst: Option<String>,
    pub eenheid: Option<String>,
    pub eenheid_wijzigbaar: Option<bool>,
    /// Hoeveelheid resultaatsverplichting.
    pub hoeveelheid: Option<Hoeveelheid>,
    /// Hoeveelheid ter inlichting.
    pub hoeveelheid_ter_inlichting: Option<Hoeveelheid>,
    pub hoofdcode: Option<Hoofdcode>,
    pub versie: Option<Versie>,
    /// Titel van de hoofdcode (vaste en/of vrije tekst).
    pub titel: Vec<Tekstdeel>,
    /// Aanwijzingstekst bij de titel (niet op de afdruk).
    pub titel_aanwijzing: Option<String>,
    pub tekstblokken: Vec<Tekstblok>,
    /// Deficodes in de volgorde van het bestand. Gebruik
    /// [`Post::deficodes_gesorteerd`] om te tonen.
    pub deficodes: Vec<Deficode>,
    /// Attributen van het post-element, zoals `wijzigingspost`.
    pub attributen: Vec<(String, String)>,
}

impl Post {
    pub fn attribuut(&self, naam: &str) -> Option<&str> {
        self.attributen
            .iter()
            .find(|(k, _)| k == naam)
            .map(|(_, v)| v.as_str())
    }

    /// Toelichtingspost in een nota van inlichtingen.
    pub fn is_wijzigingspost(&self) -> bool {
        self.attribuut("wijzigingspost") == Some("ja")
    }

    /// Deficodes op volgorde van positie (in het bestand staan ze niet altijd zo).
    pub fn deficodes_gesorteerd(&self) -> Vec<&Deficode> {
        let mut d: Vec<&Deficode> = self.deficodes.iter().collect();
        d.sort_by_key(|d| d.eerste_positie());
        d
    }

    /// De deficode-kolom zoals op de afdruk, bijvoorbeeld `4.1.2...`:
    /// zes posities, een punt waar niets gekozen is.
    pub fn deficode_kolom(&self) -> String {
        (1..=6u8)
            .map(|n| {
                self.deficodes
                    .iter()
                    .filter_map(|d| d.posities())
                    .flatten()
                    .find(|x| x.0 == n)
                    .map(|x| x.1)
                    .unwrap_or('.')
            })
            .collect()
    }
}

/// Hoofdcode: werkcategorie + subwerkcategorie + volgnummer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hoofdcode {
    pub werkcategorie: String,
    pub subwerkcategorie: String,
    pub volgnummer: String,
}

impl std::fmt::Display for Hoofdcode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}{}{}", self.werkcategorie, self.subwerkcategorie, self.volgnummer)
    }
}

/// Versie-informatie van een post of artikel: uit welke RAW-versie het komt.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Versie {
    /// `versie.id` (formaat 1.20, RAW 2025): unieke code van deze versie van
    /// het catalogusonderdeel.
    pub id: Option<String>,
    /// `versie.nummer` (formaat 1.20).
    pub nummer: Option<String>,
    pub datum: Option<String>,
    pub status: Option<String>,
    pub jaarversie: Option<String>,
    pub release: Option<String>,
    pub laatste_mutatie: Option<String>,
    /// Verwijzing naar het catalogusonderdeel waar dit uit komt.
    pub verwijzing: Option<Verwijzing>,
    /// `versie.eigen.tekst`: zelf geschreven onderdeel, niet uit de catalogus.
    pub eigen_tekst: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Verwijzing {
    pub werkcategorie: Option<String>,
    pub subwerkcategorie: Option<String>,
    pub volgnummer: Option<String>,
    pub datum: Option<String>,
    /// Verwijzing naar een catalogusbepaling (`verwijzing.bepaling`, formaat 1.20):
    /// soort, hoofdstuk, paragraaf, artikel.
    pub bepaling: Option<BepalingVerwijzing>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BepalingVerwijzing {
    pub documentsoort: Option<String>,
    pub hoofdstuk: Option<String>,
    pub paragraaf: Option<String>,
    pub artikel: Option<String>,
}

/// Een artikel uit deel 3 (bepalingen).
#[derive(Debug, Clone, Default)]
pub struct Artikel {
    /// Nummers van hoofdstuk, eventueel deelhoofdstuk, paragraaf en artikel.
    pub nummers: Vec<String>,
    /// Namen van hoofdstuk, eventueel deelhoofdstuk en paragraaf.
    pub koppen: Vec<String>,
    pub titel: Option<String>,
    pub versie: Option<Versie>,
    pub leden: Vec<Lid>,
}

impl Artikel {
    /// Bijvoorbeeld `01.05.01`.
    pub fn nummer(&self) -> String {
        self.nummers.join(".")
    }
}

#[derive(Debug, Clone, Default)]
pub struct Lid {
    pub nummer: String,
    pub alineas: Vec<Tekstelement>,
    /// Aanwijzingsteksten (niet op de afdruk).
    pub aanwijzingen: Vec<String>,
}

/// Een vrije paragraaf (`dlx.paragraaf`).
#[derive(Debug, Clone, Default)]
pub struct VrijeParagraaf {
    /// Naam van het deel waarin hij staat, bijvoorbeeld "1. Algemeen".
    pub deel: String,
    /// Naam van het XML-element van het deel, bijvoorbeeld `dl1.compleet`.
    pub deel_element: String,
    pub nummer: String,
    pub naam: String,
    pub alineas: Vec<Tekstelement>,
    /// Aanwijzingsteksten (niet op de afdruk).
    pub aanwijzingen: Vec<String>,
    pub attributen: Vec<(String, String)>,
}

/// Melding over iets dat de lezer niet herkent of niet verwacht.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Melding {
    /// Pad in het bestand, bijvoorbeeld `raw.bestek/dl2.compleet/xyz`.
    pub pad: String,
    pub tekst: String,
}
