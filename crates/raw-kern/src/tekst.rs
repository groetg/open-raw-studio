//! Teksten van een post: titel, tekstblokken en deficodes.

/// Soort tekst binnen een alinea.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tekstsoort {
    /// Vaste tekst uit de catalogus; mag niet gewijzigd worden.
    Vast,
    /// Vrije tekst van de bestekschrijver.
    Vrij,
    /// Invultekst: een open plek in een vaste tekst.
    Invul,
    /// Onbekende soort; de elementnaam staat erbij.
    Onbekend(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tekstdeel {
    pub soort: Tekstsoort,
    pub tekst: String,
}

/// Een alinea: een regel tekst die bestaat uit vaste, vrije en invuldelen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Alinea {
    pub delen: Vec<Tekstdeel>,
    /// Attributen zoals `eenheid.bouwstof`, `hoev.bouwstof` en `aard`.
    pub attributen: Vec<(String, String)>,
}

impl Alinea {
    /// De hele alinea als een tekst.
    pub fn tekst(&self) -> String {
        self.delen.iter().map(|d| d.tekst.as_str()).collect()
    }
}

/// Een tekstblok: alinea's met een eventuele aanwijzing voor de bestekschrijver.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tekstblok {
    pub alineas: Vec<Alinea>,
    /// Aanwijzingstekst. Die is voor de bestekschrijver en komt niet op de afdruk.
    pub aanwijzing: Option<String>,
}

/// Een gekozen deficode.
///
/// Meestal een positie (1 t/m 6) met een cijfer. Een deficode kan ook
/// meerdere posities tegelijk beslaan: positie `34` met inhoud `17`
/// betekent 1 op positie 3 en 7 op positie 4 (op de afdruk `. .1.7. .`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deficode {
    /// Positie(s) zoals in het bestand, bijvoorbeeld `3` of `34`.
    pub positie: String,
    /// Inhoudnummer(s) zoals in het bestand, bijvoorbeeld `2` of `17`.
    pub inhoud: String,
    /// Tekstblokken (`deficode.inhoud.tekst`); meestal een, soms meer.
    pub blokken: Vec<Tekstblok>,
}

impl Deficode {
    /// Paren (positie, cijfer). `None` als positie en inhoud niet kloppen:
    /// niet even lang, geen cijfers, of een positie buiten 1 t/m 6.
    pub fn posities(&self) -> Option<Vec<(u8, char)>> {
        let p: Vec<char> = self.positie.chars().collect();
        let i: Vec<char> = self.inhoud.chars().collect();
        if p.is_empty() || p.len() != i.len() {
            return None;
        }
        p.iter()
            .zip(i)
            .map(|(p, i)| {
                let p = p.to_digit(10)? as u8;
                ((1..=6).contains(&p) && i.is_ascii_digit()).then_some((p, i))
            })
            .collect()
    }

    /// Eerste positie, om op te sorteren (onleesbare posities achteraan).
    pub fn eerste_positie(&self) -> u8 {
        self.posities().and_then(|v| v.first().map(|x| x.0)).unwrap_or(u8::MAX)
    }

    /// Kolom zoals op de afdruk voor alleen deze deficode, bv. `..17..`.
    pub fn kolom(&self) -> String {
        let paren = self.posities().unwrap_or_default();
        (1..=6u8)
            .map(|n| paren.iter().find(|x| x.0 == n).map(|x| x.1).unwrap_or('.'))
            .collect()
    }
}

/// Een onderdeel van een vrije paragraaf of een lid van een artikel:
/// een gewone alinea of een tabel (vaak gebruikt voor opsommingen).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tekstelement {
    Alinea(String),
    Tabel(Tabel),
}

/// Een tabel (`tabel.uitgebreid` of `tabel.eenvoudig`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tabel {
    /// Naam van het XML-element, bijvoorbeeld `tabel.uitgebreid`.
    pub soort: String,
    /// Kolombreedtes uit `<col width="..."/>`, zoals in het bestand.
    pub kolombreedtes: Vec<String>,
    /// Rijen; elke rij bestaat uit cellen; elke cel uit alinea's.
    pub rijen: Vec<Vec<Vec<String>>>,
}

impl Tekstelement {
    /// Regels zoals op een eenvoudige afdruk: een alinea is een regel, een
    /// tabelrij is een regel met de cellen achter elkaar.
    pub fn regels(&self) -> Vec<String> {
        match self {
            Tekstelement::Alinea(t) => vec![t.clone()],
            Tekstelement::Tabel(t) => t
                .rijen
                .iter()
                .map(|rij| {
                    rij.iter()
                        .map(|cel| cel.iter().map(|a| a.trim()).filter(|a| !a.is_empty()).collect::<Vec<_>>().join(" "))
                        .filter(|c| !c.is_empty())
                        .collect::<Vec<_>>()
                        .join("  ")
                })
                .collect(),
        }
    }

    /// Alle tekst als een tekst (regels gescheiden door een regelovergang).
    pub fn tekst(&self) -> String {
        self.regels().join("\n")
    }
}
