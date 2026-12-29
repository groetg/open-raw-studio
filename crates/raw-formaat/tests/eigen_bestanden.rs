//! Controle met echte bestekken op de eigen computer.
//!
//! Deze bestanden staan NIET in de repository. Zet ze in `lokaal/` (of geef
//! een map op met de omgevingsvariabele OPENRAW_VOORBEELDEN). Zijn er geen
//! bestanden, dan slaat deze test zichzelf over.

use std::path::PathBuf;

use raw_formaat::RawBestand;

fn bestanden() -> Vec<PathBuf> {
    let map = std::env::var_os("OPENRAW_VOORBEELDEN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../lokaal"));
    let mut uit = Vec::new();
    zoek(&map, &mut uit);
    uit.sort();
    uit
}

fn zoek(map: &std::path::Path, uit: &mut Vec<PathBuf>) {
    let Ok(lijst) = std::fs::read_dir(map) else { return };
    for e in lijst.flatten() {
        let p = e.path();
        if p.is_dir() {
            zoek(&p, uit);
        } else if matches!(
            p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(),
            Some("rsx" | "nsx")
        ) {
            uit.push(p);
        }
    }
}

#[test]
fn eigen_bestanden_byte_gelijk_terug() {
    let lijst = bestanden();
    if lijst.is_empty() {
        eprintln!("geen eigen bestanden gevonden; test overgeslagen");
        return;
    }
    for pad in lijst {
        let bron = std::fs::read(&pad).unwrap();
        let b = RawBestand::lees_bytes(&bron).unwrap_or_else(|e| panic!("{}: {e}", pad.display()));
        assert!(b.schrijf().as_bytes() == bron, "{}: teruggeschreven bestand wijkt af", pad.display());
        let n = b.bestek.posten().count();
        assert!(n > 0, "{}: geen posten gevonden", pad.display());
        eprintln!(
            "{}: {} posten, {} artikelen, {} vrije paragrafen, {} meldingen",
            pad.file_name().unwrap().to_string_lossy(),
            n,
            b.bestek.artikelen.len(),
            b.bestek.paragrafen.len(),
            b.bestek.meldingen.len()
        );
    }
}
