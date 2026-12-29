//! Raming naar Excel (.xlsx), met formules.
//!
//! Kolommen: Postnr, Omschrijving, Eenheid, Hoeveelheid, Kenmerk,
//! Eenheidsprijs / %, Bedrag (en een verborgen hulpkolom H voor de grondslag
//! van de bijdragen).
//! - Post met hoeveelheid: `=ROUND(hoeveelheid*prijs;2)`.
//! - Vast bedrag: invulcel.
//! - Percentage van de directe kosten: `=ROUND(directe_kosten*pct;2)`.
//! - Bijdrage: `=ROUND(T*p/(1-Σp);2)`, met T = alle posten behalve de
//!   bijdragen (hulpkolom H). Met een maximum wordt de door OpenRAW berekende
//!   waarde ingevuld, met een notitie.
//! - Subtotaal per hoofdstuk en voor de directe kosten met `SUBTOTAL(9;...)`,
//!   dat andere subtotalen niet dubbel telt. Aannemingssom onderaan.
//!   Invulcellen zijn lichtgeel. De uitkomsten van OpenRAW worden als resultaat
//!   bij de formules meegegeven.

use std::collections::BTreeMap;
use std::path::Path;

use raw_kern::raming::{Invoer, PROCENT, Raming, Staatregel, bereken};
use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Formula, Note, Workbook};

fn res(c: Option<i64>) -> String {
    match c {
        Some(c) => format!("{}{}.{:02}", if c < 0 { "-" } else { "" }, c.unsigned_abs() / 100, c.unsigned_abs() % 100),
        None => String::new(),
    }
}

/// Kopregels boven de tabel, bijvoorbeeld besteknummer en omschrijving.
pub struct Kopgegevens {
    pub titel: String,
    pub regels: Vec<String>,
}

/// Wat er op een rij van het werkblad staat.
enum Rij {
    Regel(usize),
    Hoofdstuk(usize, usize), // kop-index, laatste regel
    Direct,
}

pub fn schrijf_raming(
    pad: &Path,
    kop: &Kopgegevens,
    staat: &[Staatregel],
    invoer: &BTreeMap<String, Invoer>,
) -> Result<Raming, String> {
    let raming = bereken(staat, invoer);
    let fout = |e: rust_xlsxwriter::XlsxError| e.to_string();

    // Indeling bepalen: welke rij krijgt wat.
    let mut indeling: Vec<Rij> = Vec::new();
    for i in 0..staat.len() {
        indeling.push(Rij::Regel(i));
        for &(k, eind) in &raming.hoofdstukken {
            if eind == i {
                indeling.push(Rij::Hoofdstuk(k, eind));
            }
        }
        if raming.directe_na == Some(i) {
            indeling.push(Rij::Direct);
        }
    }

    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    ws.set_name("Raming").map_err(fout)?;

    let groen = Color::RGB(0x15393B);
    let vlak = Color::RGB(0xEEF4F1);
    let invul = Color::RGB(0xFFF4C2);
    let getal = "#,##0.00";
    let pct = "0.00##%";

    let f_titel = Format::new().set_bold().set_font_size(16).set_font_color(groen);
    let f_kopregel = Format::new().set_font_color(Color::RGB(0x4F626A));
    let f_kolomkop = Format::new()
        .set_bold()
        .set_font_color(Color::White)
        .set_background_color(groen)
        .set_text_wrap()
        .set_align(FormatAlign::VerticalCenter);
    let f_kolomkop_r = f_kolomkop.clone().set_align(FormatAlign::Right);
    let f_hoofdstuk = Format::new().set_bold().set_font_size(12).set_background_color(vlak);
    let f_kop = Format::new().set_bold();
    let f_tekst = Format::new().set_text_wrap().set_align(FormatAlign::Top);
    let f_nr = Format::new().set_align(FormatAlign::Top);
    let f_getal = Format::new().set_num_format(getal).set_align(FormatAlign::Top);
    let f_invul = Format::new().set_num_format(getal).set_background_color(invul).set_unlocked().set_align(FormatAlign::Top);
    let f_invul_pct = Format::new().set_num_format(pct).set_background_color(invul).set_unlocked().set_align(FormatAlign::Top);
    let f_sub_tekst = Format::new().set_bold().set_border_top(FormatBorder::Thin);
    let f_sub = Format::new().set_bold().set_num_format(getal).set_border_top(FormatBorder::Thin);
    let f_direct_tekst = Format::new().set_bold().set_font_size(12).set_border_top(FormatBorder::Medium).set_background_color(vlak);
    let f_direct = f_direct_tekst.clone().set_num_format(getal);
    let f_totaal_tekst = Format::new().set_bold().set_font_size(12).set_border_top(FormatBorder::Double);
    let f_totaal = Format::new().set_bold().set_font_size(12).set_num_format(getal).set_border_top(FormatBorder::Double);
    let f_klein = Format::new().set_italic().set_font_color(Color::RGB(0x4F626A));
    let f_klein_getal = f_klein.clone().set_num_format(getal);

    for (k, b) in [(0u16, 10.0), (1, 58.0), (2, 8.0), (3, 14.0), (4, 6.0), (5, 14.0), (6, 16.0), (7, 14.0)] {
        ws.set_column_width(k, b).map_err(fout)?;
    }
    ws.set_column_hidden(7).map_err(fout)?;

    let mut rij: u32 = 0;
    ws.write_string_with_format(rij, 0, &kop.titel, &f_titel).map_err(fout)?;
    rij += 1;
    for r in &kop.regels {
        ws.write_string_with_format(rij, 0, r, &f_kopregel).map_err(fout)?;
        rij += 1;
    }
    rij += 1;
    let kopkolommen = ["Postnr", "Omschrijving", "Eenheid", "Hoeveelheid", "Kenm.", "Eenheidsprijs / %", "Bedrag", "Grondslag"];
    for (k, t) in kopkolommen.iter().enumerate() {
        let f = if k >= 3 && k != 4 { &f_kolomkop_r } else { &f_kolomkop };
        ws.write_string_with_format(rij, k as u16, *t, f).map_err(fout)?;
    }
    let kopregel = rij;
    ws.set_freeze_panes(kopregel + 1, 0).map_err(fout)?;
    ws.set_repeat_rows(kopregel, kopregel).map_err(fout)?;
    rij += 1;
    let eerste = rij;

    // Rijnummers (Excel, 1-based) vooraf bepalen.
    let mut rij_van_regel = vec![0u32; staat.len()];
    let mut rij_direct = None;
    for (j, r) in indeling.iter().enumerate() {
        let excel = eerste + j as u32 + 1;
        match r {
            Rij::Regel(i) => rij_van_regel[*i] = excel,
            Rij::Direct => rij_direct = Some(excel),
            Rij::Hoofdstuk(..) => {}
        }
    }
    let laatste = eerste + indeling.len() as u32; // 1-based laatste rij met inhoud
    let rij_totaal = laatste + 2; // 1-based
    let rij_grondslag = rij_totaal + 2;
    let bijdrage_cellen: Vec<String> = staat
        .iter()
        .enumerate()
        .filter(|(_, s)| matches!(s, Staatregel::Post(p) if matches!(invoer.get(&p.nummer), Some(Invoer::Bijdrage { .. })) && p.hoeveelheid.is_none()))
        .map(|(i, _)| format!("F{}", rij_van_regel[i]))
        .collect();
    let met_maximum = staat.iter().any(|s| {
        matches!(s, Staatregel::Post(p) if matches!(invoer.get(&p.nummer), Some(Invoer::Bijdrage { maximum: Some(_), .. })))
    });

    for r in &indeling {
        match r {
            Rij::Regel(i) => {
                let i = *i;
                match &staat[i] {
                    Staatregel::Kop { nummer, titel, .. } => {
                        let hoofd = raming.hoofdstukken.iter().any(|(k, _)| *k == i);
                        let f = if hoofd { &f_hoofdstuk } else { &f_kop };
                        ws.write_string_with_format(rij, 0, nummer, f).map_err(fout)?;
                        ws.write_string_with_format(rij, 1, titel, f).map_err(fout)?;
                        if hoofd {
                            for k in 2..7 {
                                ws.write_blank(rij, k, &f_hoofdstuk).map_err(fout)?;
                            }
                        }
                    }
                    Staatregel::Post(p) => {
                        let r1 = rij + 1;
                        ws.write_string_with_format(rij, 0, &p.nummer, &f_nr).map_err(fout)?;
                        ws.write_string_with_format(rij, 1, &p.omschrijving, &f_tekst).map_err(fout)?;
                        ws.write_string_with_format(rij, 2, &p.eenheid, &f_nr).map_err(fout)?;
                        if let Some(h) = p.hoeveelheid {
                            ws.write_number_with_format(rij, 3, h as f64 / 100.0, &f_getal).map_err(fout)?;
                        }
                        ws.write_string_with_format(rij, 4, &p.kenmerk, &f_nr).map_err(fout)?;
                        let uitkomst = res(raming.bedragen[i]);
                        let inv = invoer.get(&p.nummer).copied();
                        let mut is_bijdrage = false;
                        if p.met_eenheidsprijs() {
                            match inv {
                                Some(Invoer::Eenheidsprijs(c)) => {
                                    ws.write_number_with_format(rij, 5, c as f64 / 100.0, &f_invul).map_err(fout)?
                                }
                                _ => ws.write_blank(rij, 5, &f_invul).map_err(fout)?,
                            };
                            let formule = Formula::new(format!("=IF(F{r1}=\"\",\"\",ROUND(D{r1}*F{r1},2))")).set_result(uitkomst);
                            ws.write_formula_with_format(rij, 6, formule, &f_getal).map_err(fout)?;
                        } else {
                            match inv {
                                Some(Invoer::Percentage(pc)) => {
                                    ws.write_number_with_format(rij, 5, pc as f64 / (100.0 * PROCENT as f64), &f_invul_pct)
                                        .map_err(fout)?;
                                    let d = rij_direct.map(|d| format!("$G${d}")).unwrap_or_else(|| "0".into());
                                    let formule = Formula::new(format!("=ROUND({d}*F{r1},2)")).set_result(uitkomst);
                                    ws.write_formula_with_format(rij, 6, formule, &f_getal).map_err(fout)?;
                                }
                                Some(Invoer::Bijdrage { percentage, maximum }) => {
                                    is_bijdrage = true;
                                    ws.write_number_with_format(rij, 5, percentage as f64 / (100.0 * PROCENT as f64), &f_invul_pct)
                                        .map_err(fout)?;
                                    if met_maximum {
                                        let b = raming.bedragen[i].unwrap_or(0);
                                        ws.write_number_with_format(rij, 6, b as f64 / 100.0, &f_getal).map_err(fout)?;
                                        let tekst = match maximum {
                                            Some(m) => format!(
                                                "Berekend door OpenRAW (maximum {}): bijdragen met een maximum worden niet met een formule doorgerekend.",
                                                res(Some(m))
                                            ),
                                            None => "Berekend door OpenRAW: een andere bijdrage heeft een maximum, daarom geen formule.".into(),
                                        };
                                        ws.insert_note(rij, 6, &Note::new(tekst).set_author("OpenRAW")).map_err(fout)?;
                                    } else {
                                        let som = bijdrage_cellen.join("+");
                                        let formule = Formula::new(format!("=ROUND($H${rij_grondslag}*F{r1}/(1-({som})),2)"))
                                            .set_result(uitkomst);
                                        ws.write_formula_with_format(rij, 6, formule, &f_getal).map_err(fout)?;
                                    }
                                }
                                Some(Invoer::Bedrag(c)) => {
                                    ws.write_blank(rij, 5, &f_nr).map_err(fout)?;
                                    ws.write_number_with_format(rij, 6, c as f64 / 100.0, &f_invul).map_err(fout)?;
                                }
                                _ => {
                                    ws.write_blank(rij, 6, &f_invul).map_err(fout)?;
                                }
                            }
                        }
                        if !is_bijdrage {
                            ws.write_formula_with_format(rij, 7, Formula::new(format!("=G{r1}")), &f_getal).map_err(fout)?;
                        }
                    }
                }
            }
            Rij::Hoofdstuk(k, eind) => {
                let Staatregel::Kop { nummer, titel, .. } = &staat[*k] else { continue };
                let van = rij_van_regel[*k];
                let tot = rij_van_regel[*eind];
                ws.write_string_with_format(rij, 1, format!("Subtotaal {nummer} {titel}"), &f_sub_tekst).map_err(fout)?;
                for c in [0u16, 2, 3, 4, 5] {
                    ws.write_blank(rij, c, &f_sub_tekst).map_err(fout)?;
                }
                let formule = Formula::new(format!("=SUBTOTAL(9,G{van}:G{tot})")).set_result(res(raming.bedragen[*k]));
                ws.write_formula_with_format(rij, 6, formule, &f_sub).map_err(fout)?;
            }
            Rij::Direct => {
                ws.write_string_with_format(rij, 1, "Subtotaal directe kosten (basis voor de staartposten)", &f_direct_tekst)
                    .map_err(fout)?;
                for c in [0u16, 2, 3, 4, 5] {
                    ws.write_blank(rij, c, &f_direct_tekst).map_err(fout)?;
                }
                let tot = rij; // 0-based rij = 1-based vorige rij
                let formule =
                    Formula::new(format!("=SUBTOTAL(9,G{}:G{tot})", eerste + 1)).set_result(res(Some(raming.directe_kosten)));
                ws.write_formula_with_format(rij, 6, formule, &f_direct).map_err(fout)?;
            }
        }
        rij += 1;
    }

    // Aannemingssom.
    let r0 = rij_totaal - 1;
    ws.write_string_with_format(r0, 1, "Aannemingssom, de omzetbelasting niet inbegrepen", &f_totaal_tekst).map_err(fout)?;
    for c in [0u16, 2, 3, 4, 5] {
        ws.write_blank(r0, c, &f_totaal_tekst).map_err(fout)?;
    }
    let formule = Formula::new(format!("=SUBTOTAL(9,G{}:G{laatste})", eerste + 1)).set_result(res(Some(raming.totaal)));
    ws.write_formula_with_format(r0, 6, formule, &f_totaal).map_err(fout)?;

    // Grondslag bijdragen (T): alle posten behalve de bijdragen.
    let r0 = rij_grondslag - 1;
    ws.write_string_with_format(r0, 1, "Grondslag bijdragen: alle posten behalve de bijdragen", &f_klein).map_err(fout)?;
    let formule = Formula::new(format!("=SUM(H{}:H{laatste})", eerste + 1)).set_result(res(Some(raming.grondslag_bijdragen)));
    ws.write_formula_with_format(r0, 7, formule.clone(), &f_klein_getal).map_err(fout)?;
    ws.write_formula_with_format(r0, 6, Formula::new(format!("=H{rij_grondslag}")).set_result(res(Some(raming.grondslag_bijdragen))), &f_klein_getal)
        .map_err(fout)?;

    ws.set_paper_size(9); // A4
    ws.set_portrait();
    ws.set_print_fit_to_pages(1, 0);
    ws.set_margins(0.5, 0.5, 0.7, 0.7, 0.3, 0.3);
    ws.set_header(&format!("&L&\"-,Bold\"{}&R&D", kop.titel.replace('&', "&&")));
    ws.set_footer("&LRaming uit OpenRAW viewer, geen officiële inschrijvingsstaat&RBlad &P van &N");

    wb.save(pad).map_err(fout)?;
    Ok(raming)
}
