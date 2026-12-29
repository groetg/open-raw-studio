# Bevindingen over het RSX-formaat

Vastgesteld met eigen bestanden (4 RSX, 1 NSX, met pdf-afdrukken uit Ibis),
29-12-2026. Alleen over de **opbouw** van het formaat, niet over RAW-inhoud.
Wat hier "waargenomen" heet, is gedrag van Ibis in deze afdrukken; het is
geen regel van CROW en moet bevestigd worden.

## Bestand

- UTF-8 met byte-order-mark, Windows-regeleinden (CRLF).
- Ongewijzigd inlezen en terugschrijven geeft byte voor byte hetzelfde bestand.

## Deficodes

- Een `deficode` kan **meerdere posities tegelijk** beslaan:
  `<positie.nr>34</positie.nr><inhoud.nr>17</inhoud.nr>` betekent 1 op positie 3
  en 7 op positie 4 (afdruk `. .1.7. .`). Voorkomende combinaties: 12, 23, 34, 45, 56.
- Een `deficode` kan **meer dan één** `deficode.inhoud.tekst` bevatten, elk met
  een eigen aanwijzingstekst.
- Deficodes staan niet altijd op volgorde van positie; sorteren bij tonen.

## Aanwijzingsteksten

- `aanwijzings.tekst` komt voor in tekstblokken, deficodes, vrije paragrafen
  (`dlx.paragraaftekst`), leden van artikelen en bij de titel
  (`hoofdcode.hoofdtekst`). Ze komen nooit op de afdruk.

## Deel 3: nummering

- In hoofdstukken 10–99 met deelhoofdstukken wordt het paragraafnummer op de
  afdruk voorafgegaan door het deelhoofdstuknummer: deelhoofdstuk `1`,
  `paragraaf.nr1` `2` geeft paragraaf `12`, artikel `25.12.01`. Zonder
  deelhoofdstuk-indeling staat het deelhoofdstuk op `0` (`22.02.06`).

## Waargenomen afdrukgedrag van Ibis

- Hoeveelheid met kenmerk N: letter wel, getal niet.
- Hoeveelheid ter inlichting met kenmerk I en waarde 0: niets, ook geen eenheid.
- Een tekst van alleen puntjes (`.....`) is een lege invulplek: niet afgedrukt.
- Alinea zonder tekst met `hoev.bouwstof`: hoeveelheid niet afgedrukt.
- Staartposten zonder hoofdcode (alleen romptekst) staan niet in de
  beschrijving, alleen in de inschrijvingsstaat. Staartkoppen (2 cijfers)
  waaronder niets wordt afgedrukt, vervallen.
- De inschrijvingsstaat bevat alle koppen en alleen posten met een hoeveelheid
  resultaatsverplichting (volgposten met alleen ter inlichting niet), met de
  romptekst in plaats van de titel.
- De paginakop bevat `RAW<overeenkomst.nr>-<reg.nr>`, bijvoorbeeld `RAW0000-000000` (nummers weggelaten).

## Stand van de afdrukvergelijking

| Bestand | Woorden gelijk en op volgorde |
|---|---|
| Bestek A | 99,68% |
| Bestek B | 99,38% |
| Bestek C | 99,47% |
| Raamovereenkomst D | 99,75% |
| Nota van inlichtingen E | 91,72% (opmaak van een NvI nog niet nagebouwd) |

Resterende verschillen in de bestekken:
- Ibis drukt de namen van vrije delen ("Vrij gedeelte voor bestek") en het
  nummer van hun paragraaf niet af; Ibis zet "2.1"/"2.2" los bij de delen.
- Inhoudsopgave, "SUBTOTAAL/TRANSPORT" en de slotregels van de
  inschrijvingsstaat maakt Ibis zelf; die staan niet in het RSX.
- Kleine verschillen door het omzetten van pdf naar tekst (spaties rond
  komma's en verwijzingen naar postnummers).
- Open vragen: in bestek B eindigt een posttekst in het RSX op een punt die op
  de afdruk ontbreekt, en in bestek C staat in een artikel van deel 3 `a` waar
  de afdruk `a.` toont.

## Formaatversie 1.20 (RAW 2025)

Gezien in de voorbeeldbestanden van Ibis (`raw.xml.versie` = `1.20 21/08/2025`,
jaarversie 2025-09, release 2026-09). Nieuw ten opzichte van 1.10:

- `versie.informatie/versie.id`: een unieke code (UUID) per versie van een
  catalogusonderdeel, en `versie.informatie/versie.nummer`. Bruikbaar om bij
  het omzetten naar een nieuwe release onderdelen eenduidig te herkennen.
- `versie.kenmerk.vervang/verwijzing.bepaling` met attributen
  `documentsoortbepaling`, `hfd`, `par`, `art`: herkomst van een artikel in deel 3.

De lezer kent deze elementen; inlezen en terugschrijven blijft byte voor byte gelijk.
