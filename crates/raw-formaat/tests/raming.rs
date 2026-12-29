//! Raming: inschrijvingsstaat, ramingbestand (JSON) en Excel, met het verzonnen testbestek.

use std::collections::BTreeMap;

use raw_formaat::RawBestand;
use raw_formaat::raming::Ramingbestand;
use raw_formaat::raw_kern::raming::{Invoer, Staatregel, bereken, inschrijvingsstaat};
use raw_formaat::xlsx::{Kopgegevens, schrijf_raming};

fn staat() -> Vec<Staatregel> {
    let b = RawBestand::lees_bytes(include_bytes!("data/verzonnen.rsx")).unwrap();
    inschrijvingsstaat(&b.bestek)
}

fn tijdelijke_map(naam: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("openraw-test-{naam}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn staat_van_testbestek() {
    let s = staat();
    let posten: Vec<_> = s
        .iter()
        .filter_map(|r| match r {
            Staatregel::Post(p) => Some((p.nummer.as_str(), p.hoeveelheid, p.hoeveelheid_tekst.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(posten[0], ("900010", Some(123450), "1.234,50V"));
    assert_eq!(posten[1], ("900020", None, "N"));
}

#[test]
fn ramingbestand_heen_en_terug_en_controle() {
    let s = staat();
    let mut inv = BTreeMap::new();
    inv.insert("900010".to_string(), Invoer::Eenheidsprijs(1250));
    inv.insert("900020".to_string(), Invoer::Bedrag(99999));
    let rb = Ramingbestand::maak(&s, &inv, "verzonnen.rsx", "TEST-001");
    assert_eq!(rb.posten["900010"].eenheidsprijs.as_deref(), Some("12.50"));
    assert_eq!(rb.posten["900010"].hoeveelheid.as_deref(), Some("1234.50"));

    let map = tijdelijke_map("raming");
    let pad = map.join("verzonnen.raming.json");
    rb.schrijf(&pad).unwrap();
    rb.schrijf(&pad).unwrap(); // tweede keer: reservekopie
    assert!(map.join("verzonnen.raming.json.bak").exists());
    let terug = Ramingbestand::lees(&pad).unwrap().unwrap();
    assert_eq!(terug, rb);
    assert_eq!(terug.invoer(), inv);
    assert!(terug.controleer(&s).is_empty());

    // Bestek intussen gewijzigd: melden, niet stil aanpassen.
    let mut anders = terug.clone();
    anders.posten.get_mut("900010").unwrap().hoeveelheid = Some("1000.00".into());
    anders.posten.insert("123456".into(), Default::default());
    let m = anders.controleer(&s);
    assert_eq!(m.len(), 2, "{m:?}");

    // 1.234,50 × 12,50 = 15.431,25 ; plus 999,99
    let r = bereken(&s, &terug.invoer());
    assert_eq!(r.totaal, 1543125 + 99999);
    let _ = std::fs::remove_dir_all(&map);
}

#[test]
fn excel_wordt_geschreven() {
    let s = staat();
    let mut inv = BTreeMap::new();
    inv.insert("900010".to_string(), Invoer::Eenheidsprijs(1250));
    let map = tijdelijke_map("xlsx");
    let pad = map.join("raming.xlsx");
    let kop = Kopgegevens { titel: "Raming TEST-001".into(), regels: vec!["Verzonnen bestek".into()] };
    let r = schrijf_raming(&pad, &kop, &s, &inv).unwrap();
    assert_eq!(r.totaal, 1543125);
    let bytes = std::fs::read(&pad).unwrap();
    assert_eq!(&bytes[..2], b"PK"); // xlsx is een zip
    let _ = std::fs::remove_dir_all(&map);
}

#[test]
fn percentage_en_bijdrage_heen_en_terug() {
    use raw_formaat::raw_kern::raming::PROCENT;
    let s = staat();
    let mut inv = BTreeMap::new();
    inv.insert("900010".to_string(), Invoer::Eenheidsprijs(1250));
    inv.insert("900020".to_string(), Invoer::Percentage(4 * PROCENT));
    inv.insert("960010".to_string(), Invoer::Bijdrage { percentage: 250_000, maximum: Some(10_000_00) });
    let rb = Ramingbestand::maak(&s, &inv, "verzonnen.rsx", "TEST-001");
    assert_eq!(rb.posten["900020"].percentage.as_deref(), Some("4.00"));
    let json = serde_json::to_string(&rb).unwrap();
    let terug: Ramingbestand = serde_json::from_str(&json).unwrap();
    // 960010 staat alleen in de staat als het een hoeveelheid-element heeft; vergelijk wat er is.
    for (nr, i) in terug.invoer() {
        assert_eq!(Some(&i), inv.get(&nr));
    }
    let map = tijdelijke_map("xlsx2");
    let kop = Kopgegevens { titel: "Raming TEST-001".into(), regels: vec![] };
    schrijf_raming(&map.join("r.xlsx"), &kop, &s, &inv).unwrap();
    let _ = std::fs::remove_dir_all(&map);
}
