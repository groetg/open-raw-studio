//! Foutrapport: het verzonnen testbestek met bewust ingebouwde fouten.
//! Klaar-criterium fase 2: alle ingebouwde fouten worden gevonden.

use raw_formaat::RawBestand;
use raw_formaat::raw_kern::controle::{Ernst, Instellingen, Plek, controleer};

const ORIGINEEL: &[u8] = include_bytes!("data/verzonnen.rsx");

fn met_fouten() -> Vec<u8> {
    let mut t = String::from_utf8(ORIGINEEL.to_vec()).unwrap();
    let vervang = |t: &mut String, van: &str, naar: &str| {
        assert!(t.contains(van), "testbestek bevat {van:?} niet");
        *t = t.replacen(van, naar, 1);
    };
    // 1. Dubbel postnummer
    vervang(&mut t, "<dl22.bpost.nr6.0>900020<", "<dl22.bpost.nr6.0>900010<");
    // 2. Hoeveelheid 0 met kenmerk V
    vervang(&mut t, r#"kenmerk="V">1234.5<"#, r#"kenmerk="V">0<"#);
    // 3. Lege invultekst
    vervang(&mut t, r#"<hoofdcode.invultekst lengte="20">80<"#, r#"<hoofdcode.invultekst lengte="20">.....<"#);
    // 4. Artikel 01.08.01 zegt "niet verlangd", met een andere naam dan post 960010
    vervang(&mut t, "<paragraaf.nr2>05<", "<paragraaf.nr2>08<");
    vervang(&mut t, "<artikel.hoofd>PROEFARTIKEL<", "<artikel.hoofd>BIJDRAGE FONDS VERZONNEN-A<");
    vervang(&mut t, "Eerste alinea van het lid.", "Een bijdrage wordt niet verlangd. Zie ook post 999999.");
    vervang(&mut t, "<romptekst>Verzonnen staartpost<", "<romptekst>Bijdrage Fonds Verzonnen-B (0,10%)<");
    t.into_bytes()
}

#[test]
fn origineel_zonder_fouten() {
    let b = RawBestand::lees_bytes(ORIGINEEL).unwrap();
    let v = controleer(&b.bestek, &Instellingen::default());
    assert!(v.iter().all(|x| x.ernst != Ernst::Fout), "{v:#?}");
}

#[test]
fn alle_ingebouwde_fouten_gevonden() {
    let b = RawBestand::lees_bytes(&met_fouten()).unwrap();
    let v = controleer(&b.bestek, &Instellingen::default());
    let heeft = |controle: &str, plek: Plek| v.iter().any(|x| x.controle == controle && x.plek == plek);
    let post = |n: &str| Plek::Post(n.into());
    assert!(heeft("dubbel-postnummer", post("900010")), "{v:#?}");
    assert!(heeft("hoeveelheid-leeg", post("900010")), "{v:#?}");
    assert!(heeft("invultekst-leeg", post("900010")), "{v:#?}");
    assert!(heeft("bijdrage-niet-verlangd", post("960010")), "{v:#?}");
    assert!(heeft("bijdrage-naam", post("960010")), "{v:#?}");
    assert!(heeft("verwijzing-post", Plek::Artikel("01.08.01".into())), "{v:#?}");
    assert!(heeft("vrije-tekstplek", Plek::Bestek), "{v:#?}");
    // Fouten eerst.
    assert_eq!(v[0].ernst, Ernst::Fout);
}

/// Percentage van de bijdrage hangt af van de registratiedatum (1-1-2026).
#[test]
fn percentage_bijdrage_volgens_registratiedatum() {
    let met = |reg: &str, oms: &str| {
        let t = String::from_utf8(ORIGINEEL.to_vec()).unwrap()
            .replacen("<raw.contr.aangemaakt>", &format!("<raw.reg.datum>{reg}</raw.reg.datum><raw.contr.aangemaakt>"), 1)
            .replacen("<romptekst>Verzonnen staartpost<", &format!("<romptekst>{oms}<"), 1);
        let b = RawBestand::lees_bytes(t.as_bytes()).unwrap();
        controleer(&b.bestek, &Instellingen::default())
            .into_iter()
            .filter(|v| v.controle == "bijdrage-percentage")
            .map(|v| v.ernst)
            .collect::<Vec<_>>()
    };
    assert_eq!(met("2025-12-31", "Bijdrage X (0,15%)"), []);
    assert_eq!(met("2025-12-31", "Bijdrage X (0,25%)"), [Ernst::Waarschuwing]);
    assert_eq!(met("2026-01-01", "Bijdrage X (0,25%)"), []);
    assert_eq!(met("2026-01-01", "Bijdrage X (0,15%)"), [Ernst::Waarschuwing]);
    // Niet geregistreerd: vanaf vandaag geldt 0,25 %.
    assert_eq!(met("1900-01-01", "Bijdrage X (0,15%)"), [Ernst::TerControle]);
}
