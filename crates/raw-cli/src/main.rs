//! `openraw`: bestek bekijken en controleren vanaf de opdrachtregel.
//!
//! Gebruik:
//!   openraw info <bestand>        samenvatting
//!   openraw posten <bestand>      posten als tabel (tab-gescheiden, te plakken in Excel)
//!   openraw tekst <bestand>       alle afdrukbare tekst, in de volgorde van het bestand
//!   openraw meldingen <bestand>   onderdelen die niet zijn uitgelegd
//!   openraw terug <bestand> <uit> inlezen en ongewijzigd wegschrijven, met controle
//!   openraw controle <bestand>    foutrapport
//!   openraw raming <bestand> <uit.xlsx>  raming naar Excel, met de prijzen uit <naam>.raming.json

use std::process::ExitCode;

use raw_formaat::RawBestand;
use raw_formaat::raw_kern::{Bestek, Post, Regel};


fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (opdracht, rest) = match args.split_first() {
        Some((o, r)) => (o.as_str(), r),
        None => return gebruik(),
    };
    let Some(pad) = rest.first() else { return gebruik() };
    let bestand = match RawBestand::lees(pad) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("{pad}: {e}");
            let verwacht = if opdracht == "terug" || opdracht == "raming" { 2 } else { 1 };
            if rest.len() > verwacht {
                eprintln!(
                    "Tip: staan er spaties in het pad? Zet het hele pad tussen aanhalingstekens, bijvoorbeeld:\n  openraw {opdracht} \"{}\"",
                    rest.join(" ")
                );
            }
            return ExitCode::FAILURE;
        }
    };
    let b = &bestand.bestek;
    match opdracht {
        "info" => info(b),
        "posten" => posten(b),
        "tekst" => print!("{}", raw_formaat::raw_kern::afdruk::afdruktekst(b)),
        "meldingen" => {
            for m in &b.meldingen {
                println!("{}\t{}", m.pad, m.tekst);
            }
        }
        "terug" => {
            let Some(uit) = rest.get(1) else { return gebruik() };
            return terug(&bestand, pad, uit);
        }
        "controle" => return controle(b),
        "raming" => {
            let Some(uit) = rest.get(1) else { return gebruik() };
            return raming(b, pad, uit);
        }
        _ => return gebruik(),
    }
    ExitCode::SUCCESS
}

fn gebruik() -> ExitCode {
    eprintln!(
        "gebruik: openraw <info|posten|tekst|meldingen|controle> <bestand.rsx>\n       openraw terug <bestand.rsx> <nieuw.rsx>\n       openraw raming <bestand.rsx> <raming.xlsx>"
    );
    ExitCode::from(2)
}

fn info(b: &Bestek) {
    println!("Soort:            {:?}", b.soort);
    for (k, v) in &b.contractinfo {
        println!("{k:<30} {v}");
    }
    let posten: Vec<&Post> = b.posten().collect();
    let staart = posten.iter().filter(|p| p.staartpost).count();
    println!("Posten:           {} ({} gewone, {} staartposten)", posten.len(), posten.len() - staart, staart);
    println!("Koppen in 2.2:    {}", b.regels.iter().filter(|r| matches!(r, Regel::Kop(_))).count());
    println!("Artikelen deel 3: {}", b.artikelen.len());
    println!("Vrije paragrafen: {}", b.paragrafen.len());
    let mut releases: Vec<String> = posten
        .iter()
        .filter_map(|p| p.versie.as_ref())
        .filter_map(|v| Some(format!("{} / {}", v.jaarversie.as_deref()?, v.release.as_deref().unwrap_or("-"))))
        .collect();
    releases.sort();
    releases.dedup();
    println!("RAW-versies posten (jaarversie / release): {}", releases.join(", "));
    println!("Meldingen:        {} (zie: openraw meldingen)", b.meldingen.len());
}

fn posten(b: &Bestek) {
    use raw_formaat::raw_kern::tabel::{posten_tabel, KOLOMMEN};
    println!("{}", KOLOMMEN.join("\t"));
    for rij in posten_tabel(b) {
        println!("{}", rij.join("\t"));
    }
}

fn terug(bestand: &RawBestand, bron: &str, uit: &str) -> ExitCode {
    let tekst = bestand.schrijf();
    let origineel = match std::fs::read(bron) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{bron}: {e}");
            return ExitCode::FAILURE;
        }
    };
    if tekst.as_bytes() != origineel.as_slice() {
        eprintln!("FOUT: teruggeschreven tekst wijkt af van het origineel; niets weggeschreven");
        return ExitCode::FAILURE;
    }
    if std::path::Path::new(uit).exists() {
        eprintln!("{uit} bestaat al; kies een andere naam");
        return ExitCode::FAILURE;
    }
    if let Err(e) = std::fs::write(uit, tekst.as_bytes()) {
        eprintln!("{uit}: {e}");
        return ExitCode::FAILURE;
    }
    println!("weggeschreven: {uit} ({} bytes, gelijk aan origineel)", tekst.len());
    ExitCode::SUCCESS
}

/// Raming naar Excel, met de prijzen uit het ramingbestand naast het RSX (als dat er is).
fn raming(b: &Bestek, pad: &str, uit: &str) -> ExitCode {
    use raw_formaat::raming::{Ramingbestand, pad_voor};
    use raw_formaat::raw_kern::raming::{euro, inschrijvingsstaat};
    let staat = inschrijvingsstaat(b);
    let rpad = pad_voor(std::path::Path::new(pad));
    let invoer = match Ramingbestand::lees(&rpad) {
        Ok(Some(r)) => {
            for m in r.controleer(&staat) {
                eprintln!("let op: {m}");
            }
            r.invoer()
        }
        Ok(None) => {
            eprintln!("geen prijzen gevonden ({}); lege raming", rpad.display());
            Default::default()
        }
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let nr = b.contract("raw.bestek.nr").unwrap_or("");
    let kop = raw_formaat::xlsx::Kopgegevens {
        titel: format!("Raming {nr}").trim().to_string(),
        regels: vec![b.contract("raw.bestek.omschrijving").unwrap_or("").to_string()],
    };
    match raw_formaat::xlsx::schrijf_raming(std::path::Path::new(uit), &kop, &staat, &invoer) {
        Ok(r) => {
            println!("weggeschreven: {uit} (totaal € {}, {} posten nog open)", euro(r.totaal), r.open);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{uit}: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Foutrapport: alle controles uit de kern.
fn controle(b: &Bestek) -> ExitCode {
    use raw_formaat::raw_kern::controle::{Ernst, Instellingen, controleer};
    let bevindingen = controleer(b, &Instellingen::default());
    for v in &bevindingen {
        println!("{:<13} {:<28} {}  [{}]", v.ernst.naam(), v.plek.tekst(), v.tekst, v.controle);
    }
    let tel = |e: Ernst| bevindingen.iter().filter(|v| v.ernst == e).count();
    println!(
        "\n{} fouten, {} waarschuwingen, {} ter controle",
        tel(Ernst::Fout),
        tel(Ernst::Waarschuwing),
        tel(Ernst::TerControle)
    );
    if tel(Ernst::Fout) > 0 { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}
