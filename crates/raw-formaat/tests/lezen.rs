//! Tests met het verzonnen testbestek (geen CROW-inhoud).

use raw_formaat::RawBestand;
use raw_formaat::raw_kern::{Documentsoort, Kenmerk, Regel, Tekstelement, Tekstsoort};

const BRON: &[u8] = include_bytes!("data/verzonnen.rsx");

fn lees() -> RawBestand {
    RawBestand::lees_bytes(BRON).expect("testbestand moet leesbaar zijn")
}

#[test]
fn ongewijzigd_terugschrijven_geeft_dezelfde_bytes() {
    let b = lees();
    assert_eq!(b.schrijf().as_bytes(), BRON);
}

#[test]
fn contractinfo() {
    let b = lees().bestek;
    assert_eq!(b.soort, Documentsoort::Bestek);
    assert_eq!(b.contract("raw.bestek.nr"), Some("TEST-001"));
    assert_eq!(b.contract("raw.bestek.omschrijving"), Some("Verzonnen testbestek & proef"));
    assert_eq!(b.contract("versie.jaarversie"), Some("2099-01"));
}

#[test]
fn posten_en_koppen() {
    let b = lees().bestek;
    let nummers: Vec<_> = b.posten().map(|p| p.nummer.as_str()).collect();
    assert_eq!(nummers, ["900010", "900020", "960010"]);
    let koppen: Vec<_> = b
        .regels
        .iter()
        .filter_map(|r| match r {
            Regel::Kop(k) => Some((k.nummer.as_str(), k.titel.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(koppen, [("9", "PROEFHOOFDSTUK"), ("9", "PROEFSTAART"), ("96", "PROEFBIJDRAGE")]);
}

#[test]
fn post_inhoud() {
    let b = lees().bestek;
    let p = b.posten().next().unwrap();
    assert_eq!(p.romptekst.as_deref(), Some("Verzonnen werkzaamheid A"));
    assert_eq!(p.eenheid.as_deref(), Some("m2"));
    assert_eq!(p.eenheid_wijzigbaar, Some(false));
    let h = p.hoeveelheid.as_ref().unwrap();
    assert_eq!(h.kenmerk, Some(Kenmerk::V));
    assert_eq!(h.honderdsten(), Some(123450));
    assert_eq!(h.afdruk(), "1.234,50");
    assert_eq!(p.hoofdcode.as_ref().unwrap().to_string(), "990102");
    let v = p.versie.as_ref().unwrap();
    assert_eq!(v.release.as_deref(), Some("2099-02"));
    assert_eq!(v.verwijzing.as_ref().unwrap().volgnummer.as_deref(), Some("02"));
    assert!(!v.eigen_tekst);

    assert_eq!(p.titel[0].soort, Tekstsoort::Vast);
    assert_eq!(p.titel[0].tekst, "Proeftitel. ");
    assert_eq!(p.tekstblokken[0].alineas[0].tekst(), "Betreft: iets verzonnens");
    assert_eq!(p.tekstblokken[0].aanwijzing.as_deref(), Some("Aanwijzing die niet wordt afgedrukt."));
}

#[test]
fn deficodes_gesorteerd_en_kolom() {
    let b = lees().bestek;
    let p = b.posten().next().unwrap();
    // In het bestand staat positie 3 voor positie 1.
    assert_eq!(p.deficodes[0].positie, "3");
    let pos: Vec<_> = p.deficodes_gesorteerd().iter().map(|d| d.eerste_positie()).collect();
    assert_eq!(pos, [1, 3, 4]);
    // Positie "45" met inhoud "17": 1 op positie 4 en 7 op positie 5.
    assert_eq!(p.deficode_kolom(), "2.917.");
    let dubbel = p.deficodes.iter().find(|d| d.positie == "45").unwrap();
    assert_eq!(dubbel.posities(), Some(vec![(4, '1'), (5, '7')]));
    assert_eq!(dubbel.kolom(), "...17.");
    // Twee tekstblokken in een deficode, elk met een eigen aanwijzing.
    assert_eq!(dubbel.blokken.len(), 2);
    assert_eq!(dubbel.blokken[1].aanwijzing.as_deref(), Some("Tweede aanwijzing."));
    let a = &p.deficodes_gesorteerd()[0].blokken[0].alineas[0];
    assert_eq!(a.tekst(), "Proefmaat 80 mm");
    assert_eq!(a.delen[1].soort, Tekstsoort::Invul);
}

#[test]
fn hoeveelheid_n_en_nil() {
    let b = lees().bestek;
    let posten: Vec<_> = b.posten().collect();
    let n = posten[1].hoeveelheid.as_ref().unwrap();
    assert_eq!(n.kenmerk, Some(Kenmerk::N));
    assert_eq!(n.afdruk(), "");
    assert!(posten[1].versie.as_ref().unwrap().eigen_tekst);
    let staart = posten[2];
    assert!(staart.staartpost);
    assert_eq!(staart.hoeveelheid.as_ref().unwrap().waarde, None);
}

#[test]
fn onbekend_element_wordt_gemeld_en_bewaard() {
    let b = lees();
    let m: Vec<_> = b.bestek.meldingen.iter().filter(|m| m.tekst.contains("toekomstig.element")).collect();
    assert!(!m.is_empty(), "onbekend element moet gemeld worden");
    assert!(b.schrijf().contains("<toekomstig.element>Iets uit een nieuwere versie</toekomstig.element>"));
}

#[test]
fn bepalingen_en_vrije_paragrafen() {
    let b = lees().bestek;
    let a = &b.artikelen[0];
    assert_eq!(a.nummer(), "01.05.01");
    assert_eq!(a.titel.as_deref(), Some("PROEFARTIKEL"));
    assert_eq!(a.leden[0].alineas[1], Tekstelement::Alinea("Tweede alinea met <tekens>.".into()));
    let Tekstelement::Tabel(t) = &a.leden[0].alineas[2] else { panic!("tabel verwacht") };
    assert_eq!(t.rijen.len(), 2);
    assert_eq!(t.rijen[1][1], ["tweede regel,", "over twee alinea's."]);
    assert_eq!(a.leden[0].alineas[2].regels()[0], "-  eerste verzonnen opsommingsregel;");
    let p = &b.paragrafen[0];
    assert_eq!(p.deel, "1. Proefdeel");
    assert_eq!(p.alineas, [Tekstelement::Alinea("Eerste zin.\tNa een tab.".into()), Tekstelement::Alinea(String::new())]);
}

#[test]
fn aanwijzing_in_vrije_paragraaf_apart() {
    let b = lees().bestek;
    let p = &b.paragrafen[0];
    assert_eq!(p.alineas, [Tekstelement::Alinea("Eerste zin.\tNa een tab.".into()), Tekstelement::Alinea(String::new())]);
    assert_eq!(p.aanwijzingen, ["Aanwijzing in een vrije paragraaf.\n"]);
}

#[test]
fn afdruktekst() {
    use raw_formaat::raw_kern::afdruk::afdruktekst;
    let t = afdruktekst(&lees().bestek);
    // Aanwijzingen en lege invulplekken komen niet op de afdruk.
    assert!(!t.contains("Aanwijzing"), "{t}");
    assert!(!t.contains("Kleur: ....."), "{t}");
    // Post, deficodes op volgorde, meerdere posities.
    assert!(t.contains("900010 990102 Proeftitel.  m2  1.234,50 V"), "{t}");
    let i1 = t.find("2..... Proefmaat 80 mm").unwrap();
    let i3 = t.find("..9... Derde positie").unwrap();
    let i45 = t.find("...17. Twee posities tegelijk").unwrap();
    assert!(i1 < i3 && i3 < i45);
    assert!(t.contains("...... Kleur:"));
    // Kenmerk N: letter wel, getal niet.
    assert!(t.contains("900020 999999 Eigen titel.  EUR  N"), "{t}");
    // Staartpost zonder hoofdcode: niet in de beschrijving, wel in de inschrijvingsstaat
    // (hier is geen inschrijvingsstaat, dus helemaal niet).
    assert!(!t.contains("960010"), "{t}");
    // Deel 3 met rubrieken.
    assert!(t.contains("01 05  Proefparagraaf"));
    assert!(t.contains("01 05 01  PROEFARTIKEL"));
}
