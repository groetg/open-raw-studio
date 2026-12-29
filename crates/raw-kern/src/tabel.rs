//! Postentabel: een rij per post, voor Excel of een andere spreadsheet.

use crate::Bestek;

pub const KOLOMMEN: [&str; 11] = [
    "Postnr",
    "Hoofdcode",
    "Deficode",
    "Omschrijving",
    "Eenheid",
    "Hoeveelheid",
    "Kenmerk",
    "Ter inlichting",
    "Kenmerk TI",
    "Release",
    "Eigen tekst",
];

/// Alle posten als rijen tekst, in de volgorde van het bestek.
pub fn posten_tabel(b: &Bestek) -> Vec<[String; 11]> {
    b.posten()
        .map(|p| {
            let h = p.hoeveelheid.as_ref();
            let ti = p.hoeveelheid_ter_inlichting.as_ref();
            let v = p.versie.as_ref();
            let letter = |h: Option<&crate::Hoeveelheid>| {
                h.and_then(|h| h.kenmerk.as_ref()).map(|k| k.letter().to_string()).unwrap_or_default()
            };
            [
                p.nummer.clone(),
                p.hoofdcode.as_ref().map(|h| h.to_string()).unwrap_or_default(),
                if p.deficodes.is_empty() { String::new() } else { p.deficode_kolom() },
                p.romptekst.as_deref().unwrap_or("").replace(['\t', '\n', '\r'], " "),
                p.eenheid.clone().unwrap_or_default(),
                h.map(|h| h.afdruk()).unwrap_or_default(),
                letter(h),
                ti.map(|h| h.afdruk()).unwrap_or_default(),
                letter(ti),
                v.and_then(|v| v.release.clone()).unwrap_or_default(),
                if v.is_some_and(|v| v.eigen_tekst) { "ja".into() } else { String::new() },
            ]
        })
        .collect()
}

/// De tabel als CSV voor Excel in het Nederlands: puntkomma als scheiding,
/// UTF-8 met byte-order-mark zodat Excel de tekens goed leest.
pub fn posten_csv(b: &Bestek) -> String {
    fn veld(s: &str) -> String {
        if s.contains([';', '"', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() }
    }
    let mut uit = String::from("\u{FEFF}");
    uit.push_str(&KOLOMMEN.join(";"));
    uit.push_str("\r\n");
    for rij in posten_tabel(b) {
        uit.push_str(&rij.iter().map(|v| veld(v)).collect::<Vec<_>>().join(";"));
        uit.push_str("\r\n");
    }
    uit
}
