//! RSX- en NSX-bestanden lezen en ongewijzigd terugschrijven.
//!
//! Gebruik: [`RawBestand::lees`] geeft een bestand met daarin de
//! verliesvrije XML-boom ([`xml::Document`]) en de uitleg ([`raw_kern::Bestek`]).
//! [`RawBestand::schrijf`] zet de boom weer om naar tekst; zonder wijzigingen
//! is dat byte voor byte het origineel.

mod bekend;
mod rsx;
pub mod raming;
pub mod xml;
pub mod xlsx;

use std::path::Path;

pub use raw_kern;

#[derive(Debug, thiserror::Error)]
pub enum FormaatFout {
    #[error("bestand niet te lezen: {0}")]
    Io(#[from] std::io::Error),
    #[error("bestand is geen UTF-8-tekst (andere tekensets worden nog niet ondersteund)")]
    GeenUtf8,
    #[error("XML-fout bij byte {positie}: {melding}")]
    Xml { positie: usize, melding: String },
}

/// Een ingelezen RAW-bestand.
#[derive(Debug, Clone)]
pub struct RawBestand {
    pub document: xml::Document,
    pub bestek: raw_kern::Bestek,
}

impl RawBestand {
    pub fn lees_tekst(bron: &str) -> Result<RawBestand, FormaatFout> {
        let document = xml::Document::lees(bron)?;
        let bestek = rsx::leg_uit(&document.root);
        Ok(RawBestand { document, bestek })
    }

    pub fn lees_bytes(bron: &[u8]) -> Result<RawBestand, FormaatFout> {
        let tekst = std::str::from_utf8(bron).map_err(|_| FormaatFout::GeenUtf8)?;
        Self::lees_tekst(tekst)
    }

    pub fn lees(pad: impl AsRef<Path>) -> Result<RawBestand, FormaatFout> {
        Self::lees_bytes(&std::fs::read(pad)?)
    }

    /// Het bestand als tekst. Zonder wijzigingen gelijk aan het origineel.
    pub fn schrijf(&self) -> String {
        self.document.schrijf()
    }
}
