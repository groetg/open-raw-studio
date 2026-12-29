# Open RAW Studio (werknaam)

Open source software om RAW-bestekken te bekijken, te ramen, te controleren en
later te schrijven. In ontwikkeling; **niet goedgekeurd of getest door CROW**
en zonder inhoud van CROW: er zitten geen catalogusteksten, Standaard of
sjablonen in. Het programma leest RSX-bestanden, het uitwisselingsformaat voor
RAW-bestekken.

Website en downloads: <https://groetg.github.io/open-raw-studio/> ·
<https://github.com/groetg/open-raw-studio/releases>

## Wat het nu kan (fase 0/1)

- Een RSX of NSX inlezen en ongewijzigd terugschrijven: byte voor byte gelijk.
- Posten, koppen, teksten (vast, vrij, invul), deficodes, hoeveelheden,
  versie-informatie, vrije paragrafen, bepalingen (deel 3),
  inschrijvingsbiljet en inschrijvingsstaat ontsluiten.
- Onbekende XML-onderdelen worden bewaard en gemeld, nooit weggegooid.
- Afdruktekst maken en die woord voor woord vergelijken met een pdf-afdruk.

## Onderdelen

| Map | Wat |
|---|---|
| `crates/raw-kern` | Datamodel en afdrukregels. Geen XML, scherm of netwerk. |
| `crates/raw-formaat` | RSX/NSX lezen en schrijven (verliesvrije XML-boom). |
| `crates/raw-cli` | Opdrachtregel `openraw` en het controleprogramma `afdrukcontrole`. |
| `crates/raw-app` | Viewer met venster (Tauri): bekijken, zoeken, afdrukken, posten naar Excel. |

Nog te bouwen: `raw-catalogus`, `raw-mcp`.

## Viewer starten

```sh
./start-viewer.sh                        # leeg venster; kies een bestand met Openen
./start-viewer.sh "pad/naar/bestek.rsx"  # direct openen
```

De viewer leest alleen; het bestand wordt nooit gewijzigd.

## Gebruik

Ontwikkelomgeving: op NixOS `nix-shell` in deze map; elders Rust via
<https://rustup.rs> en voor de afdrukcontrole `pdftotext` (poppler).

```sh
cargo test                          # alle tests
cargo build --release
./target/release/openraw info    bestek.rsx   # samenvatting
./target/release/openraw posten  bestek.rsx   # posten, tab-gescheiden (plakken in Excel)
./target/release/openraw tekst   bestek.rsx   # afdrukbare tekst
./target/release/openraw meldingen bestek.rsx # niet-uitgelegde onderdelen
./target/release/openraw controle bestek.rsx  # foutrapport
./target/release/openraw terug   bestek.rsx kopie.rsx  # ongewijzigd terugschrijven, met controle
./target/release/afdrukcontrole  bestek.rsx afdruk.pdf # vergelijken met de afdruk
```

## Spelregels

- Nooit CROW-inhoud in de repository (catalogusteksten, Standaard, sjablonen,
  handleidingen), ook niet in tests. Testbestanden bevatten verzonnen tekst.
- Echte bestekken staan in `lokaal/` en worden niet in Git opgenomen.
- `cargo test` controleert ook de eigen bestanden in `lokaal/` als die er zijn
  (test `eigen_bestanden`); zonder die map wordt die test overgeslagen.

Zie `docs/bevindingen-formaat.md` voor wat we over het RSX-formaat hebben vastgesteld.

## Licentie

European Union Public Licence, versie 1.2 (EUPL-1.2): zie `LICENSE`. De EUPL
is ook in het Nederlands officieel beschikbaar:
<https://joinup.ec.europa.eu/collection/eupl/eupl-text-eupl-12>.

RAW is een systematiek van CROW. Dit project is onafhankelijk en niet
verbonden aan CROW.

## Raming

In de viewer schakel je met **Bestek / Raming** naar de inschrijvingsstaat.
Vul per post een eenheidsprijs in. Bij posten zonder hoeveelheid (zoals
staartposten met kenmerk N) kies je: een vast bedrag, een percentage van de
directe kosten (bv. uitvoeringskosten; korting negatief), of een bijdrage.
Een bijdrage is een percentage van de aannemingssom en wordt teruggerekend:
A = T / (1 - som p), B = A x p, met T = alle posten behalve de bijdragen;
een optioneel maximum zet de bijdrage vast en rekent de rest opnieuw.
Subtotaal per hoofdstuk, daarna het subtotaal directe kosten (alles voor de
staartposten) en onderaan de aannemingssom. Alle berekeningen zitten in
`raw-kern` (`raming.rs`), in hele centen; per post wordt afgerond op centen.

- **Opslaan** zet de prijzen in `<bestek>.raming.json` naast het RSX. Het RSX
  zelf wordt nooit gewijzigd. Is het bestek intussen gewijzigd (andere
  hoeveelheid, eenheid, vervallen post), dan meldt de viewer dat; er wordt
  niets stil aangepast.
- **Naar Excel** maakt een .xlsx met formules (`ROUND(hoeveelheid*prijs;2)`,
  `SUBTOTAL` per kop), invulcellen in lichtgeel.
- **Afdrukken / PDF** drukt de raming af; kies in het afdrukvenster
  "Afdrukken naar bestand" voor een PDF.
- Opdrachtregel: `openraw raming bestek.rsx raming.xlsx`.

Indeling van het ramingbestand: zie de toelichting bovenaan
`crates/raw-formaat/src/raming.rs`.

## Installatiebestanden en website

- `.github/workflows/bouwen.yml`: tests op Windows, macOS en Linux bij elke
  push; installatiebestanden (Windows .exe/.msi, macOS .dmg, Linux
  .deb/.rpm/.AppImage) bij een handmatige run of een tag `v*`. Een tag maakt
  een concept-release; publiceren doet een mens.
- `website/`: statische website (nog niet gepubliceerd). Bekijken: open
  `website/index.html` in een browser.
