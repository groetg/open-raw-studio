//! RSX/NSX uitleggen: van XML-boom naar het datamodel van `raw-kern`.
//!
//! De lezer verandert niets aan de boom. Wat hij niet herkent, meldt hij;
//! het blijft in de boom staan en gaat ongewijzigd mee bij wegschrijven.

use raw_kern::{
    Inschrijvingsdocument, Onderdeel,
    Alinea, Artikel, BepalingVerwijzing, Bestek, Deficode, Documentsoort, Hoeveelheid, Hoofdcode, Kenmerk, Kop, Lid,
    Melding, Post, Regel, Tabel, Tekstblok, Tekstdeel, Tekstelement, Tekstsoort, Verwijzing, Versie, VrijeParagraaf,
};

use crate::bekend::is_bekend;
use crate::xml::{Element, Node};

pub fn leg_uit(root: &Element) -> Bestek {
    let soort = match root.naam.as_str() {
        "raw.bestek" => Documentsoort::Bestek,
        "raw.raamovereenkomst" => Documentsoort::Raamovereenkomst,
        "raw.nvi" => Documentsoort::NotaVanInlichtingen,
        o => Documentsoort::Onbekend(o.to_string()),
    };
    let mut u = Uitlegger {
        bestek: Bestek {
            soort,
            contractinfo: Vec::new(),
            paragrafen: Vec::new(),
            regels: Vec::new(),
            artikelen: Vec::new(),
            documenten: Vec::new(),
            volgorde: Vec::new(),
            meldingen: Vec::new(),
        },
    };
    if let Documentsoort::Onbekend(n) = u.bestek.soort.clone() {
        u.meld(&n, "onbekend hoofdelement; inhoud wordt toch zo goed mogelijk gelezen");
    }
    controleer_woorden(root, &root.naam, &mut u.bestek.meldingen);
    u.loop_door(root, &root.naam, &Context::default());
    u.bestek
}

/// Elk element dat niet in de lijst van bekende namen staat, wordt gemeld.
fn controleer_woorden(el: &Element, pad: &str, meldingen: &mut Vec<Melding>) {
    for k in el.elementen() {
        let p = format!("{pad}/{}", k.naam);
        if !is_bekend(&k.naam) {
            meldingen.push(Melding {
                pad: p.clone(),
                tekst: format!("onbekend element <{}>: bewaard, niet uitgelegd", k.naam),
            });
        }
        controleer_woorden(k, &p, meldingen);
    }
}

#[derive(Default, Clone)]
struct Context {
    deel: String,
    deel_element: String,
    /// Nummers in deel 3 zoals op de afdruk: hoofdstuk, (deelhoofdstuk of) paragraaf.
    nummers: Vec<String>,
    deelhoofdstuk: Option<String>,
    /// Namen van hoofdstuk, deelhoofdstuk en paragraaf.
    koppen: Vec<String>,
}

#[derive(Clone, Copy)]
enum Rubriek {
    Hoofdstuk,
    Deelhoofdstuk,
    Paragraaf,
}

struct Uitlegger {
    bestek: Bestek,
}

impl Uitlegger {
    fn meld(&mut self, pad: &str, tekst: &str) {
        self.bestek.meldingen.push(Melding { pad: pad.into(), tekst: tekst.into() });
    }

    fn regel(&mut self, r: Regel) {
        self.bestek.volgorde.push(Onderdeel::Regel(self.bestek.regels.len()));
        self.bestek.regels.push(r);
    }

    fn loop_door(&mut self, el: &Element, pad: &str, ctx: &Context) {
        let mut ctx = ctx.clone();
        if let Some(n) = el.kindtekst("dlx.deel.naam") {
            self.bestek.volgorde.push(Onderdeel::Deel(n.clone()));
            ctx.deel = n;
            ctx.deel_element = el.naam.clone();
        }
        // Rubrieken in deel 3. Nummering zoals op de afdruk: in een
        // deelhoofdstuk wordt het paragraafnummer voorafgegaan door het
        // nummer van het deelhoofdstuk (deelhoofdstuk 1, paragraaf 2 → 12).
        let rubriek = if el.naam.starts_with("bpl.hoofdstuk") {
            Some(Rubriek::Hoofdstuk)
        } else if el.naam == "bpl.deelhoofdstuk" {
            Some(Rubriek::Deelhoofdstuk)
        } else if el.naam.starts_with("bpl.paragraaf") {
            Some(Rubriek::Paragraaf)
        } else {
            None
        };
        if let Some(soort) = rubriek {
            let nr = el
                .elementen()
                .find(|k| k.naam.starts_with("hoofdstuk.nr") || k.naam == "deelhoofdstuk.nr" || k.naam.starts_with("paragraaf.nr"))
                .map(|k| k.tekst().trim().to_string())
                .unwrap_or_default();
            let naam = el
                .elementen()
                .find(|k| k.naam.ends_with(".naam"))
                .map(|k| k.tekst().trim().to_string())
                .unwrap_or_default();
            match soort {
                Rubriek::Hoofdstuk => {
                    ctx.nummers = vec![nr];
                    ctx.deelhoofdstuk = None;
                    ctx.koppen = vec![naam.clone()];
                }
                Rubriek::Deelhoofdstuk => {
                    ctx.nummers.truncate(1);
                    ctx.nummers.push(nr.clone());
                    ctx.deelhoofdstuk = Some(nr);
                    ctx.koppen.truncate(1);
                    ctx.koppen.push(naam.clone());
                }
                Rubriek::Paragraaf => {
                    let volledig = match &ctx.deelhoofdstuk {
                        Some(d) => format!("{d}{nr}"),
                        None => nr,
                    };
                    ctx.nummers.truncate(1);
                    ctx.nummers.push(volledig);
                    ctx.koppen.push(naam.clone());
                }
            }
            self.bestek.volgorde.push(Onderdeel::Rubriek { nummers: ctx.nummers.clone(), naam });
        }

        for k in el.elementen() {
            let p = format!("{pad}/{}", k.naam);
            match k.naam.as_str() {
                "raw.contractinfo" | "raw.contractinfo.orig" => {
                    for v in k.elementen() {
                        self.bestek.contractinfo.push((v.naam.clone(), v.tekst().trim().to_string()));
                    }
                }
                "dlx.koptekst" => {
                    self.bestek.volgorde.push(Onderdeel::Koptekst(k.tekst().trim().to_string()));
                }
                "dlx.paragraaf" => {
                    let par = vrije_paragraaf(k, &ctx);
                    self.bestek.volgorde.push(Onderdeel::Paragraaf(self.bestek.paragrafen.len()));
                    self.bestek.paragrafen.push(par);
                }
                "inschrijvingsbiljet" | "inschrijvingsstaat" => {
                    let doc = Inschrijvingsdocument {
                        soort: k.naam.clone(),
                        alineas: k
                            .elementen()
                            .flat_map(|a| {
                                if a.naam.starts_with("alinea.") {
                                    vec![alinea(a, &p, &mut self.bestek.meldingen)]
                                } else if a.naam.starts_with("tabel.") {
                                    tabel_als_alineas(a, &p, &mut self.bestek.meldingen)
                                } else {
                                    Vec::new()
                                }
                            })
                            .collect(),
                    };
                    self.bestek.volgorde.push(Onderdeel::Document(self.bestek.documenten.len()));
                    self.bestek.documenten.push(doc);
                }
                "bpl.artikel" => {
                    let art = artikel(k, &ctx, &p, &mut self.bestek.meldingen);
                    self.bestek.volgorde.push(Onderdeel::Artikel(self.bestek.artikelen.len()));
                    self.bestek.artikelen.push(art);
                }
                n if n.starts_with("dl22.bpost.tussenhoofd") && n != "dl22.bpost.tussenhoofdnr" => {
                    self.regel(Regel::Kop(Kop {
                        nummer: k.kindtekst("dl22.bpost.tussenhoofdnr").unwrap_or_default(),
                        titel: k.kindtekst("romptekst").unwrap_or_default(),
                        tekst: k.kindtekst("dl22.tussenhfd.tekst"),
                        element: k.naam.clone(),
                    }));
                }
                _ if is_post(k) => {
                    let post = post(k, &p, &mut self.bestek.meldingen);
                    self.regel(Regel::Post(post));
                }
                _ => {
                    // Kop in de staart (1 of 2 cijfers), daarna verder naar binnen.
                    if let Some(nr) = k
                        .elementen()
                        .find(|c| c.naam.starts_with("dl22.staart.nr1") || c.naam.starts_with("dl22.staart.nr2"))
                    {
                        self.regel(Regel::Kop(Kop {
                            nummer: nr.tekst().trim().to_string(),
                            titel: k.kindtekst("romptekst").unwrap_or_default(),
                            tekst: None,
                            element: k.naam.clone(),
                        }));
                    }
                    self.loop_door(k, &p, &ctx);
                }
            }
        }
    }
}

fn is_post(el: &Element) -> bool {
    el.elementen()
        .any(|c| c.naam.starts_with("dl22.bpost.nr6") || c.naam.starts_with("dl22.staart.nr6"))
}

/// Witruimte die alleen van de opmaak van het XML-bestand komt (een regelovergang
/// met inspringing) telt niet als tekst.
fn schoon(s: String) -> String {
    if s.trim().is_empty() && s.contains('\n') { String::new() } else { s }
}

fn post(el: &Element, pad: &str, meldingen: &mut Vec<Melding>) -> Post {
    let mut p = Post {
        element: el.naam.clone(),
        staartpost: el.naam.starts_with("dl22.staart"),
        attributen: el.attributen(),
        ..Default::default()
    };
    for k in el.elementen() {
        let n = k.naam.as_str();
        match n {
            _ if n.starts_with("dl22.bpost.nr6") || n.starts_with("dl22.staart.nr6") => {
                p.nummer = k.tekst().trim().to_string();
            }
            "romptekst" => p.romptekst = Some(k.tekst().trim().to_string()),
            _ if n.starts_with("dl22.eenheid") || n.starts_with("dl22.staart.eenheid") => {
                p.eenheid = Some(k.tekst().trim().to_string());
                p.eenheid_wijzigbaar = k.attribuut("eenheidwijzigbaar").map(|v| v == "ja");
            }
            _ if n.starts_with("dl22.hoev.ter.inl") => p.hoeveelheid_ter_inlichting = Some(hoeveelheid(k)),
            _ if n.starts_with("dl22.hoev") || n.starts_with("dl22.staart.hoev") => p.hoeveelheid = Some(hoeveelheid(k)),
            "dl22.hoofdcode" => {
                p.hoofdcode = Some(Hoofdcode {
                    werkcategorie: k.kindtekst("werkcategorie.nr").unwrap_or_default(),
                    subwerkcategorie: k.kindtekst("subwerkcategorie.nr").unwrap_or_default(),
                    volgnummer: k.kindtekst("hoofdcode.volgnr").unwrap_or_default(),
                })
            }
            "versie.informatie" => p.versie = Some(versie(k)),
            "hoofdcode.hoofdtekst" => {
                for t in k.elementen() {
                    if t.naam == "aanwijzings.tekst" {
                        p.titel_aanwijzing = Some(t.tekst());
                        continue;
                    }
                    let soort = match t.naam.as_str() {
                        "hoofdcode.titel.vastetekst" => Tekstsoort::Vast,
                        "hoofdcode.titel.vrijetekst" => Tekstsoort::Vrij,
                        o => Tekstsoort::Onbekend(o.to_string()),
                    };
                    p.titel.push(Tekstdeel { soort, tekst: schoon(t.tekst()) });
                }
            }
            "hoofdcode.tekstblok" => p.tekstblokken.push(tekstblok(k, &format!("{pad}/{n}"), meldingen)),
            "deficode" => {
                let positie = k.kindtekst("positie.nr").unwrap_or_default();
                let inhoud = k.kindtekst("inhoud.nr").unwrap_or_default();
                // Een deficode kan meerdere tekstblokken hebben, elk met een eigen aanwijzing.
                let blokken = k
                    .elementen()
                    .filter(|b| b.naam == "deficode.inhoud.tekst")
                    .map(|b| tekstblok(b, &format!("{pad}/deficode"), meldingen))
                    .collect();
                let d = Deficode { positie, inhoud, blokken };
                if d.posities().is_none() {
                    meldingen.push(Melding {
                        pad: format!("{pad}/deficode"),
                        tekst: format!("post {}: deficode positie {:?} / inhoud {:?} klopt niet", p.nummer, d.positie, d.inhoud),
                    });
                }
                p.deficodes.push(d);
            }
            "behoort.tot.raamovk" => {}
            _ => meldingen.push(Melding {
                pad: format!("{pad}/{n}"),
                tekst: format!("post {}: onderdeel <{n}> niet uitgelegd (wel bewaard)", p.nummer),
            }),
        }
    }
    p
}

fn hoeveelheid(el: &Element) -> Hoeveelheid {
    let nil = el.attribuut("xsi:nil").as_deref() == Some("true");
    let w = el.tekst().trim().to_string();
    Hoeveelheid {
        waarde: if nil || w.is_empty() { None } else { Some(w) },
        kenmerk: el.attribuut("kenmerk").map(|k| Kenmerk::van(&k)),
    }
}

fn versie(el: &Element) -> Versie {
    let verwijzing = el.kind("versie.kenmerk.vervang").map(|v| {
        let c = v.kind("verwijzing.catalogus");
        Verwijzing {
            werkcategorie: c.and_then(|c| c.attribuut("wcat")),
            subwerkcategorie: c.and_then(|c| c.attribuut("subwcat")),
            volgnummer: c.and_then(|c| c.attribuut("vlgnr")),
            datum: v.kindtekst("versie.datum.verwijzing"),
            bepaling: v.kind("verwijzing.bepaling").map(|b| BepalingVerwijzing {
                documentsoort: b.attribuut("documentsoortbepaling"),
                hoofdstuk: b.attribuut("hfd"),
                paragraaf: b.attribuut("par"),
                artikel: b.attribuut("art"),
            }),
        }
    });
    Versie {
        id: el.kindtekst("versie.id"),
        nummer: el.kindtekst("versie.nummer"),
        datum: el.kindtekst("versie.datum"),
        status: el.kindtekst("versie.status"),
        jaarversie: el.kindtekst("versie.jaarversie"),
        release: el.kindtekst("versie.release"),
        laatste_mutatie: el.kindtekst("versie.laatste.mutatie"),
        verwijzing,
        eigen_tekst: el.kind("versie.eigen.tekst").is_some(),
    }
}

fn tekstblok(el: &Element, pad: &str, meldingen: &mut Vec<Melding>) -> Tekstblok {
    let mut blok = Tekstblok::default();
    for k in el.elementen() {
        match k.naam.as_str() {
            "alinea.hoofdcode" => blok.alineas.push(alinea(k, pad, meldingen)),
            "aanwijzings.tekst" => blok.aanwijzing = Some(k.tekst()),
            o => meldingen.push(Melding {
                pad: format!("{pad}/{o}"),
                tekst: format!("onderdeel <{o}> in tekstblok niet uitgelegd (wel bewaard)"),
            }),
        }
    }
    blok
}

fn alinea(el: &Element, pad: &str, meldingen: &mut Vec<Melding>) -> Alinea {
    let mut a = Alinea { delen: Vec::new(), attributen: el.attributen() };
    for k in &el.kinderen {
        match k {
            Node::Element(t) => {
                let soort = match t.naam.as_str() {
                    "hoofdcode.vastetekst" => Tekstsoort::Vast,
                    "hoofdcode.vrijetekst" => Tekstsoort::Vrij,
                    "hoofdcode.invultekst" => Tekstsoort::Invul,
                    o => {
                        meldingen.push(Melding {
                            pad: format!("{pad}/alinea.hoofdcode/{o}"),
                            tekst: format!("onbekende tekstsoort <{o}>"),
                        });
                        Tekstsoort::Onbekend(o.to_string())
                    }
                };
                a.delen.push(Tekstdeel { soort, tekst: schoon(t.tekst()) });
            }
            Node::Tekst(t) if !t.tekst().trim().is_empty() => {
                a.delen.push(Tekstdeel { soort: Tekstsoort::Onbekend("#tekst".into()), tekst: t.tekst() });
            }
            _ => {}
        }
    }
    a
}

fn artikel(el: &Element, ctx: &Context, pad: &str, meldingen: &mut Vec<Melding>) -> Artikel {
    let mut a = Artikel {
        nummers: ctx.nummers.clone(),
        koppen: ctx.koppen.clone(),
        ..Default::default()
    };
    for k in el.elementen() {
        match k.naam.as_str() {
            "artikel.nr" => a.nummers.push(k.tekst().trim().to_string()),
            "artikel.hoofd" => a.titel = Some(k.tekst().trim().to_string()),
            "versie.informatie" => a.versie = Some(versie(k)),
            "bpl.lid" => {
                let (alineas, aanwijzingen) = alineas_en_aanwijzingen(k.kind("bpl.lidtekst"));
                a.leden.push(Lid { nummer: k.kindtekst("lid.nr").unwrap_or_default(), alineas, aanwijzingen })
            }
            o => meldingen.push(Melding {
                pad: format!("{pad}/{o}"),
                tekst: format!("artikel: onderdeel <{o}> niet uitgelegd (wel bewaard)"),
            }),
        }
    }
    a
}

fn vrije_paragraaf(el: &Element, ctx: &Context) -> VrijeParagraaf {
    let (alineas, aanwijzingen) = alineas_en_aanwijzingen(el.kind("dlx.paragraaftekst"));
    VrijeParagraaf {
        deel: ctx.deel.clone(),
        deel_element: ctx.deel_element.clone(),
        nummer: el.kindtekst("dlx.paragraafnummer").unwrap_or_default(),
        naam: el.kindtekst("dlx.paragraafnaam").unwrap_or_default(),
        alineas,
        aanwijzingen,
        attributen: el.attributen(),
    }
}

/// Alinea's en aanwijzingsteksten uit een tekstelement, apart van elkaar.
fn alineas_en_aanwijzingen(el: Option<&Element>) -> (Vec<Tekstelement>, Vec<String>) {
    let mut alineas = Vec::new();
    let mut aanwijzingen = Vec::new();
    for x in el.into_iter().flat_map(|e| e.elementen()) {
        if x.naam == "aanwijzings.tekst" {
            aanwijzingen.push(x.tekst());
        } else if x.naam.starts_with("tabel.") {
            alineas.push(Tekstelement::Tabel(tabel(x)));
        } else {
            alineas.push(Tekstelement::Alinea(schoon(x.tekst())));
        }
    }
    (alineas, aanwijzingen)
}

/// Een tabel (`tabel.uitgebreid` / `tabel.eenvoudig`) met rijen (`tr.*`) en cellen (`td.*`).
/// Een cel bevat alinea's, of direct tekst.
fn tabel(el: &Element) -> Tabel {
    let mut t = Tabel { soort: el.naam.clone(), ..Default::default() };
    for k in el.elementen() {
        if k.naam == "col" {
            t.kolombreedtes.push(k.attribuut("width").unwrap_or_default());
        } else if k.naam.starts_with("tr.") {
            let rij = k
                .elementen()
                .filter(|c| c.naam.starts_with("td."))
                .map(|cel| {
                    let alineas: Vec<String> = cel.elementen().map(|a| schoon(a.tekst())).collect();
                    if alineas.is_empty() { vec![schoon(cel.tekst())] } else { alineas }
                })
                .collect();
            t.rijen.push(rij);
        }
    }
    t
}

/// Tabel in een inschrijvingsdocument: elke rij wordt een alinea, cellen
/// gescheiden door een tab.
fn tabel_als_alineas(el: &Element, pad: &str, meldingen: &mut Vec<Melding>) -> Vec<Alinea> {
    let vast = el.attribuut("muteren").as_deref() == Some("nee");
    el.elementen()
        .filter(|r| r.naam.starts_with("tr."))
        .map(|rij| {
            let mut a = Alinea::default();
            for (i, cel) in rij.elementen().filter(|c| c.naam.starts_with("td.")).enumerate() {
                if i > 0 {
                    a.delen.push(Tekstdeel { soort: Tekstsoort::Vast, tekst: "\t".into() });
                }
                let binnen: Vec<Tekstdeel> = if cel.elementen().any(|x| x.naam.starts_with("alinea.")) {
                    cel.elementen().flat_map(|x| alinea(x, pad, meldingen).delen).collect()
                } else {
                    alinea(cel, pad, meldingen).delen
                };
                for mut d in binnen {
                    if d.soort == Tekstsoort::Onbekend("#tekst".into()) {
                        d.soort = if vast { Tekstsoort::Vast } else { Tekstsoort::Vrij };
                    }
                    a.delen.push(d);
                }
            }
            a
        })
        .collect()
}
