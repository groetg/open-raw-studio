//! Verliesvrije XML-boom.
//!
//! Elk stukje van het bronbestand (tags, tekst, witruimte, commentaar,
//! de byte-order-mark) wordt letterlijk bewaard. Wegschrijven van een
//! ongewijzigde boom geeft daardoor precies dezelfde bytes terug.
//! Gewijzigde onderdelen krijgen later nieuwe ruwe tekst; de rest blijft
//! zoals hij was, zodat verschillen in Git klein en leesbaar blijven.

use quick_xml::events::Event;
use quick_xml::Reader;

use crate::FormaatFout;

const BOM: &str = "\u{FEFF}";

/// Een volledig XML-document.
#[derive(Debug, Clone)]
pub struct Document {
    /// Stond er een UTF-8 byte-order-mark vooraan?
    pub bom: bool,
    /// Alles voor het hoofdelement: XML-declaratie, witruimte, commentaar.
    pub voor: Vec<Node>,
    pub root: Element,
    /// Alles na het hoofdelement.
    pub na: Vec<Node>,
}

#[derive(Debug, Clone)]
pub enum Node {
    Element(Element),
    Tekst(Tekst),
    /// Commentaar, CDATA, verwerkingsinstructie, declaratie, doctype:
    /// letterlijk bewaard.
    Overig(String),
}

#[derive(Debug, Clone)]
pub struct Element {
    pub naam: String,
    /// Letterlijke starttag, bijvoorbeeld `<post kenmerk="V">` of `<br />`.
    pub ruwe_start: String,
    pub kinderen: Vec<Node>,
    /// Letterlijke eindtag; `None` bij een lege tag (`<br />`).
    pub ruwe_eind: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Tekst {
    /// Letterlijk, dus met entiteiten zoals `&amp;`.
    pub ruw: String,
}

impl Tekst {
    /// De tekst met entiteiten omgezet (`&amp;` wordt `&`).
    pub fn tekst(&self) -> String {
        ontsnap_terug(&self.ruw)
    }
}

impl Document {
    pub fn lees(bron: &str) -> Result<Document, FormaatFout> {
        let (bom, inhoud) = match bron.strip_prefix(BOM) {
            Some(rest) => (true, rest),
            None => (false, bron),
        };
        let mut reader = Reader::from_str(inhoud);
        let cfg = reader.config_mut();
        cfg.trim_text(false);
        cfg.check_end_names = true;
        cfg.expand_empty_elements = false;

        let mut voor = Vec::new();
        let mut na = Vec::new();
        let mut root: Option<Element> = None;
        let mut stapel: Vec<Element> = Vec::new();
        let mut pos = 0usize;

        loop {
            let ev = reader
                .read_event()
                .map_err(|e| FormaatFout::Xml { positie: pos, melding: e.to_string() })?;
            let eind = reader.buffer_position() as usize;
            let ruw = &inhoud[pos..eind];
            let begin = pos;
            pos = eind;

            let node = match ev {
                Event::Eof => break,
                Event::Start(_) => {
                    stapel.push(Element {
                        naam: tagnaam(ruw),
                        ruwe_start: ruw.to_string(),
                        kinderen: Vec::new(),
                        ruwe_eind: None,
                    });
                    continue;
                }
                Event::End(_) => {
                    let mut el = stapel.pop().ok_or(FormaatFout::Xml {
                        positie: begin,
                        melding: "eindtag zonder starttag".into(),
                    })?;
                    el.ruwe_eind = Some(ruw.to_string());
                    Node::Element(el)
                }
                Event::Empty(_) => Node::Element(Element {
                    naam: tagnaam(ruw),
                    ruwe_start: ruw.to_string(),
                    kinderen: Vec::new(),
                    ruwe_eind: None,
                }),
                Event::Text(_) | Event::GeneralRef(_) => Node::Tekst(Tekst { ruw: ruw.to_string() }),
                Event::CData(_)
                | Event::Comment(_)
                | Event::Decl(_)
                | Event::PI(_)
                | Event::DocType(_) => Node::Overig(ruw.to_string()),
            };

            if let Some(ouder) = stapel.last_mut() {
                voeg_toe(&mut ouder.kinderen, node);
            } else if let Node::Element(el) = node {
                if root.is_some() {
                    return Err(FormaatFout::Xml {
                        positie: begin,
                        melding: "meer dan een hoofdelement".into(),
                    });
                }
                root = Some(el);
            } else if root.is_none() {
                voeg_toe(&mut voor, node);
            } else {
                voeg_toe(&mut na, node);
            }
        }

        if let Some(open) = stapel.last() {
            return Err(FormaatFout::Xml {
                positie: pos,
                melding: format!("element <{}> is niet afgesloten", open.naam),
            });
        }
        let root = root.ok_or(FormaatFout::Xml { positie: 0, melding: "geen hoofdelement".into() })?;
        Ok(Document { bom, voor, root, na })
    }

    /// Schrijf het document terug, stukje voor stukje.
    pub fn schrijf(&self) -> String {
        let mut uit = String::new();
        if self.bom {
            uit.push_str(BOM);
        }
        for n in &self.voor {
            schrijf_node(n, &mut uit);
        }
        schrijf_element(&self.root, &mut uit);
        for n in &self.na {
            schrijf_node(n, &mut uit);
        }
        uit
    }
}

/// Elementnaam uit een ruwe starttag: `<a.b x="1">` geeft `a.b`.
fn tagnaam(ruw: &str) -> String {
    ruw.trim_start_matches('<')
        .split(|c: char| c.is_whitespace() || c == '/' || c == '>')
        .next()
        .unwrap_or_default()
        .to_string()
}

/// Opeenvolgende tekststukken (tekst en entiteiten) samenvoegen tot een node.
fn voeg_toe(lijst: &mut Vec<Node>, node: Node) {
    if let (Node::Tekst(nieuw), Some(Node::Tekst(vorig))) = (&node, lijst.last_mut()) {
        vorig.ruw.push_str(&nieuw.ruw);
        return;
    }
    lijst.push(node);
}

fn schrijf_node(n: &Node, uit: &mut String) {
    match n {
        Node::Element(e) => schrijf_element(e, uit),
        Node::Tekst(t) => uit.push_str(&t.ruw),
        Node::Overig(s) => uit.push_str(s),
    }
}

fn schrijf_element(e: &Element, uit: &mut String) {
    uit.push_str(&e.ruwe_start);
    for k in &e.kinderen {
        schrijf_node(k, uit);
    }
    if let Some(eind) = &e.ruwe_eind {
        uit.push_str(eind);
    }
}

impl Element {
    /// Kindelementen (tekst en commentaar overgeslagen).
    pub fn elementen(&self) -> impl Iterator<Item = &Element> {
        self.kinderen.iter().filter_map(|n| match n {
            Node::Element(e) => Some(e),
            _ => None,
        })
    }

    /// Eerste kindelement met deze naam.
    pub fn kind(&self, naam: &str) -> Option<&Element> {
        self.elementen().find(|e| e.naam == naam)
    }

    /// Tekst van het eerste kindelement met deze naam, zonder omringende witruimte.
    pub fn kindtekst(&self, naam: &str) -> Option<String> {
        self.kind(naam).map(|e| e.tekst().trim().to_string())
    }

    /// Alle tekst binnen dit element. `<br />` wordt een regelovergang,
    /// `<tab />` een tab. Witruimte blijft zoals hij in het bestand staat.
    pub fn tekst(&self) -> String {
        let mut s = String::new();
        self.verzamel_tekst(&mut s);
        s
    }

    fn verzamel_tekst(&self, s: &mut String) {
        for k in &self.kinderen {
            match k {
                Node::Tekst(t) => s.push_str(&t.tekst()),
                Node::Element(e) if e.naam == "br" => s.push('\n'),
                Node::Element(e) if e.naam == "tab" => s.push('\t'),
                Node::Element(e) => e.verzamel_tekst(s),
                Node::Overig(o) => {
                    if let Some(cdata) = o.strip_prefix("<![CDATA[").and_then(|r| r.strip_suffix("]]>")) {
                        s.push_str(cdata);
                    }
                }
            }
        }
    }

    /// Waarde van een attribuut, met entiteiten omgezet.
    pub fn attribuut(&self, naam: &str) -> Option<String> {
        attributen(&self.ruwe_start)
            .into_iter()
            .find(|(k, _)| k == naam)
            .map(|(_, v)| v)
    }

    /// Alle attributen in de volgorde van het bestand.
    pub fn attributen(&self) -> Vec<(String, String)> {
        attributen(&self.ruwe_start)
    }
}

/// Attributen uit een ruwe starttag halen.
fn attributen(start: &str) -> Vec<(String, String)> {
    let binnen = start
        .trim_start_matches('<')
        .trim_end_matches('>')
        .trim_end_matches('/');
    // Sla de elementnaam over.
    let rest = match binnen.find(|c: char| c.is_whitespace()) {
        Some(i) => &binnen[i..],
        None => return Vec::new(),
    };
    let mut uit = Vec::new();
    let mut r = rest;
    loop {
        r = r.trim_start();
        let Some(is) = r.find('=') else { break };
        let naam = r[..is].trim().to_string();
        r = r[is + 1..].trim_start();
        let Some(quote) = r.chars().next().filter(|c| *c == '"' || *c == '\'') else { break };
        r = &r[1..];
        let Some(eind) = r.find(quote) else { break };
        uit.push((naam, ontsnap_terug(&r[..eind])));
        r = &r[eind + 1..];
    }
    uit
}

/// XML-entiteiten omzetten naar gewone tekens.
pub fn ontsnap_terug(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut uit = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        uit.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(j) = rest.find(';') else { break };
        let ent = &rest[1..j];
        let teken = match ent {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ if ent.starts_with("#x") || ent.starts_with("#X") => {
                u32::from_str_radix(&ent[2..], 16).ok().and_then(char::from_u32)
            }
            _ if ent.starts_with('#') => ent[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match teken {
            Some(c) => {
                uit.push(c);
                rest = &rest[j + 1..];
            }
            None => {
                uit.push('&');
                rest = &rest[1..];
            }
        }
    }
    uit.push_str(rest);
    uit
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terugschrijven_is_byte_gelijk() {
        let bron = "\u{FEFF}<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n<a x='1'  y=\"&amp;\">\r\n  <b>t&amp;t &#233;</b><br />\r\n  <!-- c --><![CDATA[<x>]]>\r\n</a>\r\n";
        let doc = Document::lees(bron).unwrap();
        assert!(doc.bom);
        assert_eq!(doc.schrijf(), bron);
        assert_eq!(doc.root.attribuut("y").as_deref(), Some("&"));
        assert_eq!(doc.root.attribuut("x").as_deref(), Some("1"));
        assert_eq!(doc.root.kindtekst("b").as_deref(), Some("t&t é"));
    }

    #[test]
    fn kapotte_xml_wordt_gemeld() {
        assert!(Document::lees("<a><b></a>").is_err());
        assert!(Document::lees("<a>").is_err());
        assert!(Document::lees("").is_err());
    }
}
