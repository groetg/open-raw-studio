//! OpenRAW viewer: een RSX- of NSX-bestand bekijken, doorzoeken, de posten
//! naar Excel zetten en een raming maken. Het RSX wordt nooit gewijzigd; prijzen
//! komen in een los ramingbestand ernaast.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod raming;
mod weergave;

use std::path::PathBuf;
use std::sync::Mutex;

use raw_formaat::RawBestand;
use tauri::State;
use tauri_plugin_dialog::DialogExt;

#[derive(Default)]
struct Staat {
    open: Mutex<Option<(PathBuf, RawBestand)>>,
    raming: Mutex<Option<raming::RamingStaat>>,
}

/// Een bestand openen en de weergave teruggeven.
#[tauri::command]
fn open_pad(pad: String, staat: State<'_, Staat>) -> Result<weergave::Weergave, String> {
    let pad = PathBuf::from(pad);
    let bestand = RawBestand::lees(&pad).map_err(|e| format!("{}: {e}", pad.display()))?;
    let naam = pad.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let w = weergave::maak(&bestand.bestek, naam);
    *staat.raming.lock().map_err(|e| e.to_string())? = None;
    *staat.open.lock().map_err(|e| e.to_string())? = Some((pad, bestand));
    Ok(w)
}

/// Bestandskeuze tonen; geeft het gekozen pad of niets.
#[tauri::command]
async fn kies_bestand(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let keuze = app
        .dialog()
        .file()
        .set_title("Bestek openen")
        .add_filter("RAW-bestek (RSX, NSX)", &["rsx", "nsx", "RSX", "NSX"])
        .blocking_pick_file();
    Ok(keuze.and_then(|p| p.into_path().ok()).map(|p| p.display().to_string()))
}

/// Posten van het open bestek opslaan als CSV voor Excel.
#[tauri::command]
async fn exporteer_posten(app: tauri::AppHandle, staat: State<'_, Staat>) -> Result<Option<String>, String> {
    let (csv, voorstel) = {
        let open = staat.open.lock().map_err(|e| e.to_string())?;
        let Some((pad, bestand)) = open.as_ref() else { return Err("Er is geen bestek open.".into()) };
        let stam = pad.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "bestek".into());
        (raw_formaat::raw_kern::tabel::posten_csv(&bestand.bestek), format!("{stam} - posten.csv"))
    };
    let doel = app
        .dialog()
        .file()
        .set_title("Posten opslaan voor Excel")
        .set_file_name(&voorstel)
        .add_filter("CSV voor Excel", &["csv"])
        .blocking_save_file();
    let Some(doel) = doel.and_then(|p| p.into_path().ok()) else { return Ok(None) };
    std::fs::write(&doel, csv).map_err(|e| format!("{}: {e}", doel.display()))?;
    Ok(Some(doel.display().to_string()))
}

/// Bestand dat bij het starten is meegegeven (`openraw-viewer bestek.rsx`).
#[tauri::command]
fn startbestand() -> Option<String> {
    std::env::args().nth(1).filter(|a| !a.starts_with('-'))
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Staat::default())
        .on_window_event(|venster, gebeurtenis| {
            use tauri::Manager;
            let tauri::WindowEvent::CloseRequested { api, .. } = gebeurtenis else { return };
            let gewijzigd = venster
                .state::<Staat>()
                .raming
                .lock()
                .ok()
                .and_then(|r| r.as_ref().map(|r| r.gewijzigd))
                .unwrap_or(false);
            if !gewijzigd {
                return;
            }
            api.prevent_close();
            let venster = venster.clone();
            std::thread::spawn(move || {
                use tauri_plugin_dialog::{MessageDialogButtons, MessageDialogKind};
                let sluiten = venster
                    .dialog()
                    .message("Er zijn prijzen die nog niet zijn opgeslagen. Toch afsluiten?")
                    .title("OpenRAW viewer")
                    .kind(MessageDialogKind::Warning)
                    .buttons(MessageDialogButtons::OkCancelCustom("Afsluiten zonder opslaan".into(), "Annuleren".into()))
                    .blocking_show();
                if sluiten {
                    let _ = venster.destroy();
                }
            });
        })
        .invoke_handler(tauri::generate_handler![open_pad,
            kies_bestand,
            exporteer_posten,
            startbestand,
            raming_open,
            raming_zet,
            raming_opslaan,
            raming_excel,
            raming_gewijzigd,
            vraag,
            controle
        ])
        .run(tauri::generate_context!())
        .expect("de viewer kon niet starten");
}

/// Inschrijvingsstaat met raming openen (leest een bestaand ramingbestand).
#[tauri::command]
fn raming_open(staat: State<'_, Staat>) -> Result<raming::RamingWeergave, String> {
    let open = staat.open.lock().map_err(|e| e.to_string())?;
    let Some((pad, bestand)) = open.as_ref() else { return Err("Er is geen bestek open.".into()) };
    let (r, w) = raming::RamingStaat::open(pad.clone(), &bestand.bestek)?;
    *staat.raming.lock().map_err(|e| e.to_string())? = Some(r);
    Ok(w)
}

/// Prijs of bedrag invullen; geeft de nieuwe berekening terug.
#[tauri::command]
fn raming_zet(
    nummer: String,
    soort: String,
    waarde: String,
    maximum: String,
    staat: State<'_, Staat>,
) -> Result<raming::ZetUitkomst, String> {
    let mut r = staat.raming.lock().map_err(|e| e.to_string())?;
    let r = r.as_mut().ok_or("Er is geen raming open.")?;
    r.zet(&nummer, &soort, &waarde, &maximum)
}

/// Prijzen opslaan in het ramingbestand naast het RSX.
#[tauri::command]
fn raming_opslaan(staat: State<'_, Staat>) -> Result<String, String> {
    let mut r = staat.raming.lock().map_err(|e| e.to_string())?;
    r.as_mut().ok_or("Er is geen raming open.")?.opslaan()
}

/// Zijn er niet-opgeslagen prijzen?
#[tauri::command]
fn raming_gewijzigd(staat: State<'_, Staat>) -> bool {
    staat.raming.lock().ok().and_then(|r| r.as_ref().map(|r| r.gewijzigd)).unwrap_or(false)
}

/// Raming als Excel-bestand met formules.
#[tauri::command]
async fn raming_excel(app: tauri::AppHandle, staat: State<'_, Staat>) -> Result<Option<String>, String> {
    let (staatregels, invoer, kop, voorstel) = {
        let r = staat.raming.lock().map_err(|e| e.to_string())?;
        let r = r.as_ref().ok_or("Er is geen raming open.")?;
        let stam = r.rsx.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "bestek".into());
        let mut regels = Vec::new();
        if !r.omschrijving.is_empty() {
            regels.push(r.omschrijving.clone());
        }
        regels.push(format!("Bestand: {}", r.rsx.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
        let kop = raw_formaat::xlsx::Kopgegevens {
            titel: format!("Raming {}", r.besteknummer).trim().to_string(),
            regels,
        };
        (r.staat.clone(), r.invoer.clone(), kop, format!("{stam} - raming.xlsx"))
    };
    let doel = app
        .dialog()
        .file()
        .set_title("Raming opslaan als Excel")
        .set_file_name(&voorstel)
        .add_filter("Excel", &["xlsx"])
        .blocking_save_file();
    let Some(doel) = doel.and_then(|p| p.into_path().ok()) else { return Ok(None) };
    raw_formaat::xlsx::schrijf_raming(&doel, &kop, &staatregels, &invoer)?;
    Ok(Some(doel.display().to_string()))
}

/// Vraag de gebruiker om bevestiging (bijvoorbeeld bij niet-opgeslagen prijzen).
#[tauri::command]
async fn vraag(app: tauri::AppHandle, tekst: String, ja: String, nee: String) -> bool {
    use tauri_plugin_dialog::{MessageDialogButtons, MessageDialogKind};
    app.dialog()
        .message(tekst)
        .title("OpenRAW viewer")
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(ja, nee))
        .blocking_show()
}

/// Een bevinding van het foutrapport, voor het scherm.
#[derive(serde::Serialize)]
struct BevindingWeergave {
    ernst: &'static str,
    controle: &'static str,
    /// "post", "artikel", "paragraaf" of "bestek"
    plek_soort: &'static str,
    plek_nummer: String,
    plek: String,
    tekst: String,
}

/// Foutrapport van het open bestek (alle controles uit de kern).
#[tauri::command]
fn controle(staat: State<'_, Staat>) -> Result<Vec<BevindingWeergave>, String> {
    use raw_formaat::raw_kern::controle::{Instellingen, Plek, controleer};
    let open = staat.open.lock().map_err(|e| e.to_string())?;
    let Some((_, bestand)) = open.as_ref() else { return Err("Er is geen bestek open.".into()) };
    Ok(controleer(&bestand.bestek, &Instellingen::default())
        .into_iter()
        .map(|v| {
            let (plek_soort, plek_nummer) = match &v.plek {
                Plek::Bestek => ("bestek", String::new()),
                Plek::Post(n) => ("post", n.clone()),
                Plek::Artikel(n) => ("artikel", n.clone()),
                Plek::Paragraaf(n) => ("paragraaf", n.clone()),
            };
            BevindingWeergave {
                ernst: v.ernst.naam(),
                controle: v.controle,
                plek_soort,
                plek_nummer,
                plek: v.plek.tekst(),
                tekst: v.tekst,
            }
        })
        .collect())
}
