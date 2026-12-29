//! Afdrukcontrole: vergelijk de tekst uit een RSX met de pdf-afdruk uit Ibis.
//!
//!   afdrukcontrole <bestek.rsx> <afdruk.pdf | afdruk.txt>
//!
//! Een pdf wordt eerst omgezet met `pdftotext -layout` (poppler-utils).
//! Beide teksten worden woord voor woord naast elkaar gelegd. Het programma
//! meldt per onderdeel (post, artikel, paragraaf) welke woorden alleen in
//! het RSX of alleen op de afdruk staan.
//!
//! Wat het NIET kan zien: opmaak, regelafbreking en of tekst op de juiste
//! plek in een kolom staat. Kopteksten van de bladzijden en de kolomkoppen
//! worden overgeslagen.

use std::collections::BTreeMap;
use std::process::{Command, ExitCode};

use raw_formaat::RawBestand;
use raw_formaat::raw_kern::afdruk::afdrukregels;
use similar::{Algorithm, DiffOp};

struct Woord {
    tekst: String,
    bron: usize,
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [rsx, afdruk] = args.as_slice() else {
        eprintln!("gebruik: afdrukcontrole <bestek.rsx> <afdruk.pdf|afdruk.txt>");
        return ExitCode::from(2);
    };
    let bestand = match RawBestand::lees(rsx) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("{rsx}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let pdftekst = match lees_afdruk(afdruk) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{afdruk}: {e}");
            return ExitCode::FAILURE;
        }
    };

    // Woorden uit het RSX, elk met zijn onderdeel.
    let mut bronnen: Vec<String> = Vec::new();
    let mut rsx_woorden: Vec<Woord> = Vec::new();
    for r in afdrukregels(&bestand.bestek) {
        if bronnen.last() != Some(&r.bron) {
            bronnen.push(r.bron.clone());
        }
        let bron = bronnen.len() - 1;
        for w in woorden(&r.tekst) {
            rsx_woorden.push(Woord { tekst: w, bron });
        }
    }
    let pdf_woorden: Vec<String> = woorden(&zonder_paginakoppen(&pdftekst));

    let a: Vec<&str> = rsx_woorden.iter().map(|w| w.tekst.as_str()).collect();
    let b: Vec<&str> = pdf_woorden.iter().map(|w| w.as_str()).collect();
    let ops = similar::capture_diff_slices(Algorithm::Patience, &a, &b);

    #[derive(Default)]
    struct Verschil {
        alleen_rsx: Vec<String>,
        alleen_afdruk: Vec<String>,
    }
    let mut per_bron: BTreeMap<usize, Verschil> = BTreeMap::new();
    let mut gelijk = 0usize;
    let mut losse_blokken: Vec<(usize, Vec<String>)> = Vec::new();
    const GROOT_BLOK: usize = 40;

    for op in &ops {
        match *op {
            DiffOp::Equal { len, .. } => gelijk += len,
            DiffOp::Delete { old_index, old_len, .. } => {
                for w in &rsx_woorden[old_index..old_index + old_len] {
                    per_bron.entry(w.bron).or_default().alleen_rsx.push(w.tekst.clone());
                }
            }
            DiffOp::Insert { old_index, new_index, new_len } => {
                voeg_extra(&rsx_woorden, &pdf_woorden, old_index, new_index, new_len, GROOT_BLOK, &mut per_bron, &mut losse_blokken, |v| &mut v.alleen_afdruk);
            }
            DiffOp::Replace { old_index, old_len, new_index, new_len } => {
                for w in &rsx_woorden[old_index..old_index + old_len] {
                    per_bron.entry(w.bron).or_default().alleen_rsx.push(w.tekst.clone());
                }
                voeg_extra(&rsx_woorden, &pdf_woorden, old_index, new_index, new_len, GROOT_BLOK, &mut per_bron, &mut losse_blokken, |v| &mut v.alleen_afdruk);
            }
        }
    }

    // Woorden die binnen hetzelfde onderdeel aan beide kanten voorkomen, staan
    // er wel, alleen op een andere plek (bijvoorbeeld een hoeveelheid in een
    // andere kolom). Die tellen we apart.
    let mut verplaatst = 0usize;
    for v in per_bron.values_mut() {
        let mut i = 0;
        while i < v.alleen_rsx.len() {
            if let Some(j) = v.alleen_afdruk.iter().position(|w| *w == v.alleen_rsx[i]) {
                v.alleen_afdruk.remove(j);
                v.alleen_rsx.remove(i);
                verplaatst += 1;
            } else {
                i += 1;
            }
        }
    }
    per_bron.retain(|_, v| !v.alleen_rsx.is_empty() || !v.alleen_afdruk.is_empty());

    let totaal = rsx_woorden.len();
    println!("Zelfde onderdeel, andere plek: {verplaatst} woorden");
    let ontbrekend: usize = per_bron.values().map(|v| v.alleen_rsx.len()).sum();
    let extra: usize = per_bron.values().map(|v| v.alleen_afdruk.len()).sum();
    println!("Woorden in RSX (afdrukbaar): {totaal}");
    println!("Woorden op de afdruk:        {}", pdf_woorden.len());
    println!("Gelijk en op volgorde:       {gelijk} ({:.2}% van het RSX)", 100.0 * gelijk as f64 / totaal.max(1) as f64);
    println!("Alleen in RSX:               {ontbrekend}");
    println!("Alleen op afdruk, bij een onderdeel: {extra}");
    println!(
        "Alleen op afdruk, losse blokken (> {GROOT_BLOK} woorden, bv. inhoudsopgave of inschrijvingsstaat): {} blokken, {} woorden",
        losse_blokken.len(),
        losse_blokken.iter().map(|b| b.1.len()).sum::<usize>()
    );

    let mut soorten: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for (i, bron) in bronnen.iter().enumerate() {
        let soort = bron.split(' ').next().unwrap_or("");
        let e = soorten.entry(soort).or_default();
        e.0 += 1;
        if per_bron.contains_key(&i) {
            e.1 += 1;
        }
    }
    println!("\nPer soort onderdeel (aantal / met verschil):");
    for (s, (n, v)) in &soorten {
        println!("  {s:<10} {n:>5} / {v}");
    }

    println!("\nVerschillen per onderdeel:");
    for (i, v) in &per_bron {
        println!("- {}", bronnen[*i]);
        if !v.alleen_rsx.is_empty() {
            println!("    alleen in RSX:     {}", kort(&v.alleen_rsx));
        }
        if !v.alleen_afdruk.is_empty() {
            println!("    alleen op afdruk:  {}", kort(&v.alleen_afdruk));
        }
    }
    println!("\nLosse blokken alleen op de afdruk (eerste woorden):");
    for (na, blok) in &losse_blokken {
        let waar = if *na == usize::MAX { "begin".to_string() } else { bronnen[*na].clone() };
        println!("- na {waar}: {} woorden: {}", blok.len(), kort(blok));
    }
    if ontbrekend == 0 { ExitCode::SUCCESS } else { ExitCode::from(1) }
}

#[allow(clippy::too_many_arguments)]
fn voeg_extra<V: Default>(
    rsx: &[Woord],
    pdf: &[String],
    old_index: usize,
    new_index: usize,
    new_len: usize,
    groot: usize,
    per_bron: &mut BTreeMap<usize, V>,
    blokken: &mut Vec<(usize, Vec<String>)>,
    veld: impl Fn(&mut V) -> &mut Vec<String>,
) {
    let woorden: Vec<String> = pdf[new_index..new_index + new_len].to_vec();
    // Toeschrijven aan het onderdeel van het RSX-woord ervoor (of erna, aan het begin).
    let bron = if old_index > 0 { Some(rsx[old_index - 1].bron) } else { rsx.first().map(|w| w.bron) };
    if new_len > groot || bron.is_none() {
        blokken.push((if old_index > 0 { bron.unwrap_or(usize::MAX) } else { usize::MAX }, woorden));
    } else if let Some(b) = bron {
        veld(per_bron.entry(b).or_default()).extend(woorden);
    }
}

fn kort(w: &[String]) -> String {
    const MAX: usize = 30;
    let mut s = w.iter().take(MAX).cloned().collect::<Vec<_>>().join(" ");
    if w.len() > MAX {
        s.push_str(&format!(" ... (+{})", w.len() - MAX));
    }
    s
}

fn lees_afdruk(pad: &str) -> Result<String, String> {
    if pad.to_ascii_lowercase().ends_with(".pdf") {
        let uit = Command::new("pdftotext")
            .args(["-layout", "-enc", "UTF-8", pad, "-"])
            .output()
            .map_err(|e| format!("pdftotext niet gevonden ({e}); installeer poppler-utils"))?;
        if !uit.status.success() {
            return Err(String::from_utf8_lossy(&uit.stderr).into_owned());
        }
        String::from_utf8(uit.stdout).map_err(|e| e.to_string())
    } else {
        std::fs::read_to_string(pad).map_err(|e| e.to_string())
    }
}

/// Paginakop (3 regels vanaf "Bladnr.") en kolomkoppen van deel 2.2 weghalen.
fn zonder_paginakoppen(t: &str) -> String {
    const KOLOMKOP: &[&str] = &[
        "BESTEKS-", "POST-", "NUMMER", "CATALOGUSNUMMER", "HOOFD-", "CODE", "DEFICODE", "OMSCHRIJVING",
        "EEN-", "HEID", "HOEVEELHEID", "RESULTAATS-", "VERPLICHTING", "TER", "INLICHTING", "1", ":", "2", "3", "4",
        "5", "6", "HFD", "PAR", "ART", "LID", "PRIJS", "TOTAAL", "BEDRAG", "PER", "EENHEID", "IN", "EURO",
    ];
    let mut uit = String::new();
    let mut overslaan = 0;
    for regel in t.split('\n') {
        let regel = regel.trim_start_matches('\u{c}');
        if regel.contains("Bladnr.") {
            overslaan = 3;
        }
        if overslaan > 0 {
            overslaan -= 1;
            continue;
        }
        let w: Vec<&str> = regel.split_whitespace().collect();
        if !w.is_empty() && w.iter().all(|x| KOLOMKOP.contains(x)) && w.iter().any(|x| x.len() > 2) {
            continue;
        }
        uit.push_str(regel);
        uit.push('\n');
    }
    uit
}

/// Woorden voor de vergelijking. Kolomtekens van de deficodes (`2.`, `.1.`,
/// `.....`) tellen niet mee.
fn woorden(t: &str) -> Vec<String> {
    let ruw: Vec<&str> = t
        .split_whitespace()
        .filter(|w| {
            let deficode = w.chars().all(|c| c == '.' || c.is_ascii_digit()) && (w.starts_with('.') || w.ends_with('.'));
            !deficode
        })
        .collect();
    // Gespatieerde koppen ("B e s c h r i j v i n g") samenvoegen tot een woord.
    let mut uit = Vec::new();
    let mut i = 0;
    while i < ruw.len() {
        let enkel = |w: &str| w.chars().count() == 1 && w.chars().all(char::is_alphabetic);
        let mut j = i;
        while j < ruw.len() && enkel(ruw[j]) {
            j += 1;
        }
        if j - i >= 3 {
            uit.push(ruw[i..j].concat());
            i = j;
        } else {
            uit.push(ruw[i].to_string());
            i += 1;
        }
    }
    uit
}
