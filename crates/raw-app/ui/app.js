// OpenRAW viewer: scherm. Alle RAW-regels zitten in de Rust-kern; deze
// pagina toont alleen wat de kern aanlevert.
"use strict";

const tauri = window.__TAURI__;
const invoke = tauri.core.invoke;
const $ = (id) => document.getElementById(id);

let huidig = null;        // weergave van het open bestek
let zoekindex = [];       // [{id, wat, tekst}]
let knoopPerId = {};      // id -> knoop
let raming = null;        // open raming: {regels, einde, ...}

// ---------- hulpjes ----------
const esc = (s) => String(s ?? "").replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));
const stukken = (lijst) => lijst.map((s) => `<span class="${s.s}">${esc(s.t)}</span>`).join("");
const platteTekst = (lijst) => lijst.map((s) => s.t).join("");

function melding(tekst, fout = false) {
  const m = $("melding");
  m.textContent = tekst;
  m.className = fout ? "fout" : "";
  m.hidden = false;
  clearTimeout(melding.t);
  melding.t = setTimeout(() => (m.hidden = true), fout ? 9000 : 4000);
}

// ---------- openen ----------
async function openPad(pad) {
  if (!pad) return;
  if (!(await magVerlaten())) return;
  try {
    $("status-links").textContent = "Bezig met openen…";
    const w = await invoke("open_pad", { pad });
    toon(w);
  } catch (e) {
    $("status-links").textContent = huidig ? statusTekst(huidig) : "Geen bestek open";
    melding("Openen mislukt:\n" + e, true);
  }
}

async function kiesEnOpen() {
  try {
    const pad = await invoke("kies_bestand");
    if (pad) await openPad(pad);
  } catch (e) {
    melding("Bestandskeuze mislukt:\n" + e, true);
  }
}

function statusTekst(w) {
  return `${w.soort} ${w.besteknummer} — ${w.omschrijving}`;
}

// ---------- tonen ----------
function toon(w) {
  huidig = w;
  document.title = `${w.besteknummer || w.bestandsnaam} — OpenRAW viewer`;
  $("welkom").hidden = true;
  $("inhoud").hidden = false;
  for (const id of ["knop-excel", "knop-print", "zoek", "knop-bestek", "knop-raming", "knop-controle"]) $(id).disabled = false;
  raming = null;
  knoopPerId = Object.fromEntries(w.knopen.map((k) => [k.id, k]));
  laadControle();
  modus("bestek");
  $("zoek").value = "";
  toonZoekresultaten(null);

  $("tekst").innerHTML = w.knopen.map(knoopHtml).join("");
  bouwBoom(w.knopen);
  bouwZoekindex(w.knopen);

  const info = Object.fromEntries(w.contractinfo);
  $("status-links").textContent = statusTekst(w);
  const reg = info["raw.reg.nr"] ? `registratienr. ${info["raw.reg.nr"]} (uit bestand)` : "geen registratienummer in bestand";
  $("status-midden").textContent =
    `${w.aantal_posten} posten · ${w.aantal_artikelen} artikelen · RAW ${w.versies.join(", ")} · formaat ${info["raw.xml.versie"] || "?"} · ${reg}`;
  $("status-rechts").textContent = w.meldingen.length
    ? `Alleen lezen · ${w.meldingen.length} onderdelen niet uitgelegd (wel bewaard)`
    : "Alleen lezen";
  $("document").scrollTop = 0;
}

function knoopHtml(k) {
  switch (k.soort) {
    case "deel":
      return `<div class="deelkop" id="${k.id}">${esc(k.naam)}</div>`;
    case "paragraaf":
      return `<div class="blok" id="${k.id}">
        <div class="titel"><span class="nr">${esc(k.nummer)}</span>${esc(k.naam)}</div>
        ${k.alineas.map(tekstHtml).join("")}
        ${k.aanwijzingen.map((a) => `<p class="p-aanwijzing">${esc(a)}</p>`).join("")}
      </div>`;
    case "kop":
      return `<div class="rij kop n${k.nummer.length}" id="${k.id}">
          <div>${esc(k.nummer)}</div><div></div><div></div><div>${esc(k.titel)}</div>
        </div>` +
        (k.tekst ? `<div class="rij"><div></div><div></div><div></div><div class="koptekst">${esc(k.tekst)}</div></div>` : "");
    case "post":
      return postHtml(k);
    case "rubriek":
      return `<div class="blok" id="${k.id}"><div class="titel"><span class="nr">${esc(k.nummers.join(" "))}</span>${esc(k.naam)}</div></div>`;
    case "artikel":
      return `<div class="blok" id="${k.id}">
        <div class="titel"><span class="nr">${esc(k.nummers.join(" "))}</span>${esc(k.titel)}</div>
        ${k.leden.map((l) => `<div class="lid"><div class="lidnr">${esc(l.nummer)}</div><div>
            ${l.alineas.map(tekstHtml).join("")}
            ${l.aanwijzingen.map((a) => `<p class="p-aanwijzing">${esc(a)}</p>`).join("")}
          </div></div>`).join("")}
      </div>`;
    case "document":
      return `<div class="blok" id="${k.id}">
        <div class="titel">${esc(k.naam === "inschrijvingsstaat" ? "Inschrijvingsstaat" : "Inschrijvingsbiljet")}</div>
        ${k.alineas.map((a) => `<p>${stukken(a)}</p>`).join("")}
      </div>`;
    default:
      return "";
  }
}

function postHtml(p) {
  const labels =
    (p.eigen_tekst ? `<span class="label eigen">eigen tekst</span>` : "") +
    (p.wijzigingspost ? `<span class="label wijziging">toelichting wijziging</span>` : "");
  let h = `<div class="post" id="${p.id}">
    <div class="rij postkop" title="${esc(p.versie)}">
      <div class="nr">${esc(p.nummer)}</div><div class="hc">${esc(p.hoofdcode)}</div><div></div>
      <div>${stukken(p.titel)}${labels}</div>
      <div>${esc(p.eenheid)}</div><div class="r">${esc(p.hoeveelheid)}</div><div>${esc(p.kenmerk)}</div>
      <div class="r">${esc(p.ter_inlichting)}</div><div>${esc(p.kenmerk_ti)}</div>
    </div>`;
  for (const r of p.regels) {
    const ti = r.ter_inlichting;
    h += `<div class="rij${r.aanwijzing ? " aanwijzingsregel" : ""}">
      <div></div><div></div><div class="kolom">${esc(r.kolom)}</div>
      <div>${stukken(r.stukken)}</div>
      <div>${ti ? esc(ti[0]) : ""}</div><div></div><div></div>
      <div class="r">${ti ? esc(ti[1]) : ""}</div><div>${ti ? esc(ti[2]) : ""}</div>
    </div>`;
  }
  return h + "</div>";
}

// ---------- structuurboom ----------
function bouwBoom(knopen) {
  const wortel = { kinderen: [] };
  let deel = wortel;
  let koppen = [];     // stapel koppen in 2.2: [{len, node}]
  let rubrieken = [];  // stapel rubrieken in deel 3: [{sleutel, node}]
  const nieuw = (k, label, nr, klasse) => ({ id: k.id, label, nr, klasse, kinderen: [] });

  for (const k of knopen) {
    switch (k.soort) {
      case "deel": {
        const n = nieuw(k, k.naam, "", "b-deel");
        wortel.kinderen.push(n);
        deel = n; koppen = []; rubrieken = [];
        break;
      }
      case "paragraaf":
        deel.kinderen.push(nieuw(k, k.naam, k.nummer));
        break;
      case "kop": {
        const n = nieuw(k, k.titel, k.nummer);
        while (koppen.length && koppen[koppen.length - 1].len >= k.nummer.length) koppen.pop();
        (koppen.length ? koppen[koppen.length - 1].node : deel).kinderen.push(n);
        koppen.push({ len: k.nummer.length, node: n });
        break;
      }
      case "post":
        (koppen.length ? koppen[koppen.length - 1].node : deel).kinderen.push(nieuw(k, platteTekst(k.titel) || k.romptekst, k.nummer));
        break;
      case "rubriek": {
        const sleutel = k.nummers.join("");
        const n = nieuw(k, k.naam, k.nummers.join(" "));
        while (rubrieken.length && !sleutel.startsWith(rubrieken[rubrieken.length - 1].sleutel)) rubrieken.pop();
        (rubrieken.length ? rubrieken[rubrieken.length - 1].node : deel).kinderen.push(n);
        rubrieken.push({ sleutel, node: n });
        break;
      }
      case "artikel":
        (rubrieken.length ? rubrieken[rubrieken.length - 1].node : deel).kinderen.push(nieuw(k, k.titel, k.nummers.join(" ")));
        break;
      case "document":
        deel.kinderen.push(nieuw(k, k.naam === "inschrijvingsstaat" ? "Inschrijvingsstaat" : "Inschrijvingsbiljet", ""));
        break;
    }
  }
  const html = (n, diepte) => {
    const heeftKinderen = n.kinderen.length > 0;
    const open = diepte < 1;
    return `<div class="${n.klasse || ""}">
      <div class="knoop" data-id="${n.id}" style="padding-left:${diepte * 14}px">
        <span class="pijl">${heeftKinderen ? (open ? "▾" : "▸") : ""}</span>
        ${n.nr ? `<span class="nr">${esc(n.nr)}</span>` : ""}<span>${esc(n.label)}</span>
      </div>
      ${heeftKinderen ? `<div class="kinderen${open ? "" : " dicht"}">${n.kinderen.map((c) => html(c, diepte + 1)).join("")}</div>` : ""}
    </div>`;
  };
  $("boom").innerHTML = wortel.kinderen.map((n) => html(n, 0)).join("");
}

$("boom").addEventListener("click", (e) => {
  const knoop = e.target.closest(".knoop");
  if (!knoop) return;
  const kinderen = knoop.nextElementSibling;
  if (e.target.classList.contains("pijl") && kinderen) {
    klap(knoop, kinderen);
    return;
  }
  if (kinderen && kinderen.classList.contains("dicht")) klap(knoop, kinderen);
  ga(knoop.dataset.id);
});

function klap(knoop, kinderen) {
  const dicht = kinderen.classList.toggle("dicht");
  knoop.querySelector(".pijl").textContent = dicht ? "▸" : "▾";
}

function ga(id) {
  if (document.body.classList.contains("controle-modus")) modus("bestek");
  if (document.body.classList.contains("raming-modus")) {
    const k = knoopPerId[id];
    const r = k && (k.soort === "kop" || k.soort === "post") ? document.getElementById("r-" + k.nummer) : null;
    if (r) {
      r.scrollIntoView({ block: "start" });
      $("document").scrollTop -= 90;
      r.classList.remove("doel"); void r.offsetWidth; r.classList.add("doel");
      return;
    }
    modus("bestek");
  }
  const doel = document.getElementById(id);
  if (!doel) return;
  doel.scrollIntoView({ block: "start" });
  $("document").scrollTop -= 30; // ruimte voor de kolomkop
  doel.classList.remove("doel");
  void doel.offsetWidth;
  doel.classList.add("doel");
  document.querySelectorAll(".knoop.actief").forEach((n) => n.classList.remove("actief"));
  const k = document.querySelector(`.knoop[data-id="${id}"]`);
  if (k) k.classList.add("actief");
}

// ---------- zoeken ----------
function bouwZoekindex(knopen) {
  zoekindex = [];
  for (const k of knopen) {
    let wat = "", tekst = "";
    switch (k.soort) {
      case "post":
        wat = `${k.nummer} ${k.hoofdcode}`;
        tekst = [k.nummer, k.hoofdcode, k.romptekst, platteTekst(k.titel), ...k.regels.filter((r) => !r.aanwijzing).map((r) => platteTekst(r.stukken))].join("\n");
        break;
      case "artikel":
        wat = `Artikel ${k.nummer}`;
        tekst = [k.nummer, k.nummers.join(" "), k.titel, ...k.leden.flatMap((l) => l.alineas.map(tekstPlat))].join("\n");
        break;
      case "paragraaf":
        wat = `Paragraaf ${k.nummer} ${k.naam}`;
        tekst = [k.naam, ...k.alineas.map(tekstPlat)].join("\n");
        break;
      case "kop":
        wat = `${k.nummer} ${k.titel}`;
        tekst = [k.nummer, k.titel, k.tekst || ""].join("\n");
        break;
      default:
        continue;
    }
    zoekindex.push({ id: k.id, wat, tekst, klein: tekst.toLowerCase() });
  }
}

function zoek(term) {
  term = term.trim().toLowerCase();
  if (term.length < 2) return toonZoekresultaten(null);
  const treffers = [];
  for (const z of zoekindex) {
    const i = z.klein.indexOf(term);
    if (i >= 0) treffers.push({ z, i });
  }
  toonZoekresultaten(treffers, term);
}

function toonZoekresultaten(treffers, term) {
  const vak = $("zoekresultaten");
  if (!treffers) {
    vak.hidden = true;
    $("boom").hidden = false;
    $("links-kop").textContent = "Structuur";
    return;
  }
  $("boom").hidden = true;
  vak.hidden = false;
  $("links-kop").textContent = `Zoekresultaten (${treffers.length})`;
  const max = 500;
  vak.innerHTML =
    `<div class="zoekkop">${treffers.length ? "" : "Niets gevonden. "}Leeg het zoekveld om terug te gaan naar de structuur.</div>` +
    treffers.slice(0, max).map(({ z, i }) => {
      const begin = Math.max(0, i - 40);
      const stuk = z.tekst.slice(begin, i + term.length + 60).replace(/\n/g, " · ");
      const j = i - begin;
      return `<div class="resultaat" data-id="${z.id}">
        <div class="wat">${esc(z.wat)}</div>
        <div class="stuk">${begin ? "…" : ""}${esc(stuk.slice(0, j))}<mark>${esc(stuk.slice(j, j + term.length))}</mark>${esc(stuk.slice(j + term.length))}</div>
      </div>`;
    }).join("") +
    (treffers.length > max ? `<div class="zoekkop">Alleen de eerste ${max} getoond.</div>` : "");
}

$("zoekresultaten").addEventListener("click", (e) => {
  const r = e.target.closest(".resultaat");
  if (r) ga(r.dataset.id);
});
let zoekTimer;
$("zoek").addEventListener("input", (e) => {
  clearTimeout(zoekTimer);
  zoekTimer = setTimeout(() => zoek(e.target.value), 150);
});

// ---------- knoppen ----------
$("knop-open").addEventListener("click", kiesEnOpen);
$("knop-open-welkom").addEventListener("click", kiesEnOpen);
$("knop-print").addEventListener("click", () => window.print());
$("knop-excel").addEventListener("click", async () => {
  try {
    const pad = await invoke("exporteer_posten");
    if (pad) melding("Posten opgeslagen:\n" + pad);
  } catch (e) {
    melding("Opslaan mislukt:\n" + e, true);
  }
});
$("toon-aanwijzing").addEventListener("change", (e) => document.body.classList.toggle("met-aanwijzing", e.target.checked));

document.addEventListener("keydown", (e) => {
  if (e.ctrlKey && e.key.toLowerCase() === "o") { e.preventDefault(); kiesEnOpen(); }
  if (e.ctrlKey && e.key.toLowerCase() === "f" && huidig) { e.preventDefault(); $("zoek").focus(); $("zoek").select(); }
});

// Breedte van het linkerpaneel met de muis aanpassen.
$("sleep").addEventListener("mousedown", (e) => {
  e.preventDefault();
  const beweeg = (m) => ($("links").style.width = Math.max(200, Math.min(800, m.clientX)) + "px");
  const los = () => { document.removeEventListener("mousemove", beweeg); document.removeEventListener("mouseup", los); };
  document.addEventListener("mousemove", beweeg);
  document.addEventListener("mouseup", los);
});

// Bestand in het venster slepen.
try {
  tauri.webview.getCurrentWebview().onDragDropEvent((e) => {
    if (e.payload.type === "drop" && e.payload.paths && e.payload.paths.length) openPad(e.payload.paths[0]);
  });
} catch (_) { /* slepen niet beschikbaar */ }

// Bestand dat bij het starten is meegegeven.
invoke("startbestand").then((pad) => pad && openPad(pad));

// Alinea of tabel (opsommingen staan in RAW vaak als tabel zonder lijnen).
function tekstHtml(e) {
  if (e.soort === "tabel") {
    const rijen = e.rijen
      .map((r) => `<tr>${r.map((c) => `<td>${c.split("\n").map((a) => `<p>${esc(a)}</p>`).join("")}</td>`).join("")}</tr>`)
      .join("");
    return `<table class="opsomming">${rijen}</table>`;
  }
  return `<p>${esc(e.t)}</p>`;
}
function tekstPlat(e) {
  return e.soort === "tabel" ? e.rijen.map((r) => r.join(" ")).join("\n") : e.t;
}

// Thema: automatisch (volgt de computer), licht of donker. De keuze wordt onthouden.
const THEMAS = [
  ["auto", "◐ Automatisch"],
  ["licht", "☀ Licht"],
  ["donker", "☾ Donker"],
];
function zetThema(t) {
  if (t === "auto") document.documentElement.removeAttribute("data-thema");
  else document.documentElement.setAttribute("data-thema", t);
  $("knop-thema").textContent = (THEMAS.find((x) => x[0] === t) || THEMAS[0])[1];
  try { localStorage.setItem("openraw-thema", t); } catch (_) {}
}
$("knop-thema").addEventListener("click", () => {
  const nu = document.documentElement.getAttribute("data-thema") || "auto";
  const i = THEMAS.findIndex((x) => x[0] === nu);
  zetThema(THEMAS[(i + 1) % THEMAS.length][0]);
});
zetThema((() => { try { return localStorage.getItem("openraw-thema") || "auto"; } catch (_) { return "auto"; } })());

// ---------- raming ----------
// Het scherm toont alleen; elke berekening doet de Rust-kern (raming_zet).

async function magVerlaten() {
  if (!raming) return true;
  let gewijzigd = false;
  try { gewijzigd = await invoke("raming_gewijzigd"); } catch (_) {}
  if (!gewijzigd) return true;
  return invoke("vraag", {
    tekst: "Er zijn prijzen die nog niet zijn opgeslagen. Doorgaan zonder opslaan?",
    ja: "Doorgaan zonder opslaan",
    nee: "Annuleren",
  });
}

function modus(m) {
  document.body.classList.toggle("raming-modus", m === "raming");
  document.body.classList.toggle("controle-modus", m === "controle");
  $("knop-bestek").classList.toggle("aan", m === "bestek");
  $("knop-raming").classList.toggle("aan", m === "raming");
  $("knop-controle").classList.toggle("aan", m === "controle");
  $("inhoud").hidden = m !== "bestek" || !huidig;
  $("raming").hidden = m !== "raming";
  $("controle").hidden = m !== "controle";
  $("document").scrollTop = 0;
}

async function toonRaming() {
  if (!huidig) return;
  if (!raming) {
    try {
      raming = await invoke("raming_open");
    } catch (e) {
      melding("Raming openen mislukt:\n" + e, true);
      return;
    }
    bouwRaming();
  }
  modus("raming");
}

const SOORTEN = [
  ["bedrag", "€ bedrag"],
  ["percentage", "% van directe kosten"],
  ["bijdrage", "% bijdrage (aannemingssom)"],
];

// Invoercellen (prijs-kolom en bedrag-kolom) van een post.
function postCellen(g, i) {
  const veld = (rol, waarde, extra = "") =>
    `<input class="invoer ${rol}" data-rol="${rol}" value="${esc(waarde)}" inputmode="decimal" autocomplete="off" ${extra}>`;
  if (g.met_prijs) {
    return [veld("waarde", g.waarde, `title="Eenheidsprijs in euro"`), `<span id="b-${i}"></span>`];
  }
  const keuze = `<select class="soort" title="Hoe wordt het bedrag van deze post bepaald?">${SOORTEN.map(
    ([w, t]) => `<option value="${w}"${w === g.invoersoort ? " selected" : ""}>${t}</option>`,
  ).join("")}</select>`;
  if (g.invoersoort === "bedrag") {
    return [keuze, veld("waarde", g.waarde, `title="Bedrag in euro"`)];
  }
  const hint = g.hint ? `placeholder="${esc(g.hint)}"` : "";
  const pct = `<span class="met-teken">${veld("waarde", g.waarde, `${hint} title="Percentage"`)}<span>%</span></span>`;
  const max =
    g.invoersoort === "bijdrage"
      ? `<span class="met-teken max"><span>max €</span>${veld("maximum", g.maximum, `placeholder="geen" title="Optioneel maximum in euro"`)}</span>`
      : "";
  return [keuze + pct + max, `<span id="b-${i}"></span>`];
}

function postRij(g, i) {
  const [prijs, bedrag] = postCellen(g, i);
  return `<tr class="r-post" id="r-${esc(g.nummer)}" data-nr="${esc(g.nummer)}" data-i="${i}" data-soort="${g.met_prijs ? "prijs" : g.invoersoort}">
    <td>${esc(g.nummer)}</td><td>${esc(g.omschrijving)}</td><td>${esc(g.eenheid)}</td>
    <td class="r">${esc(g.hoeveelheid)}</td><td class="r prijscel">${prijs}</td><td class="r bedragcel">${bedrag}</td></tr>`;
}

function bouwRaming() {
  const r = raming;
  $("raming-naam").textContent = `Raming ${huidig.besteknummer}`.trim();
  $("raming-bestand").textContent = r.bestaat
    ? `prijzen uit ${r.bestand}`
    : `nog geen prijzen opgeslagen (komt in ${r.bestand})`;
  $("raming-printkop").innerHTML =
    `<b>Raming ${esc(huidig.besteknummer)}</b> ${esc(huidig.omschrijving)}<br><span class="klein">${esc(huidig.bestandsnaam)}</span>`;
  const m = $("raming-meldingen");
  m.hidden = r.meldingen.length === 0;
  m.innerHTML = r.meldingen.length
    ? `<b>Het bestek past niet meer helemaal bij de opgeslagen prijzen.</b> Er is niets aangepast; controleer deze posten:<ul>${r.meldingen.map((x) => `<li>${esc(x)}</li>`).join("")}</ul>`
    : "";

  const sluit = r.regels.map(() => []);
  for (const [k, eind] of r.hoofdstukken) sluit[eind].push(k);
  const html = [];
  r.regels.forEach((g, i) => {
    if (g.soort === "kop") {
      html.push(`<tr class="r-kop ${g.hoofdstuk ? "n1" : "n2"}" id="r-${esc(g.nummer)}"><td>${esc(g.nummer)}</td><td colspan="4">${esc(g.titel)}</td><td class="r kopbedrag" id="b-${i}"></td></tr>`);
    } else {
      html.push(postRij(g, i));
    }
    for (const k of sluit[i]) {
      const kop = r.regels[k];
      html.push(`<tr class="r-sub"><td></td><td colspan="4">Subtotaal ${esc(kop.nummer)} ${esc(kop.titel)}</td><td class="r" id="s-${k}"></td></tr>`);
    }
    if (r.directe_na === i) {
      html.push(`<tr class="r-direct"><td></td><td colspan="4">Subtotaal directe kosten <span class="klein">(basis voor de staartposten)</span></td><td class="r" id="s-direct"></td></tr>`);
    }
  });
  $("raming-regels").innerHTML = html.join("");
  werkBij(r.uitkomst);
}

function werkBij(u) {
  raming.uitkomst = u;
  raming.regels.forEach((g, i) => {
    const b = u.bedragen[i];
    if (g.soort === "kop") {
      const s = $("s-" + i);
      if (s) s.textContent = b;
      const kb = $("b-" + i);
      if (kb) kb.textContent = g.hoofdstuk ? b : "";
    } else {
      const c = $("b-" + i);
      if (c) c.textContent = b;
    }
  });
  if ($("s-direct")) $("s-direct").textContent = u.directe_kosten;
  $("raming-totaal").textContent = "€ " + u.totaal;
  $("raming-totaal-voet").textContent = u.totaal;
  const totaalPosten = u.open + u.ingevuld;
  $("raming-open").textContent = u.open ? `${u.ingevuld} van ${totaalPosten} posten ingevuld` : `alle ${totaalPosten} posten ingevuld`;
  $("knop-raming-opslaan").classList.toggle("wijziging", u.gewijzigd);
  $("knop-raming-opslaan").textContent = u.gewijzigd ? "Opslaan •" : "Opslaan";
  if (u.fouten.length) melding(u.fouten.join("\n"), true);
}

// Stuur de invoer van een rij naar de kern; `netjes`: velden daarna opnieuw schrijven.
async function zetRij(rij, netjes) {
  const waarde = rij.querySelector('input[data-rol="waarde"]');
  const maximum = rij.querySelector('input[data-rol="maximum"]');
  try {
    const z = await invoke("raming_zet", {
      nummer: rij.dataset.nr,
      soort: rij.dataset.soort,
      waarde: waarde ? waarde.value : "",
      maximum: maximum ? maximum.value : "",
    });
    for (const v of [waarde, maximum]) if (v) { v.classList.toggle("fout", !!z.fout); v.title = z.fout || ""; }
    if (!z.fout && netjes) {
      if (waarde) waarde.value = z.waarde;
      if (maximum) maximum.value = z.maximum;
    }
    const g = raming.regels[+rij.dataset.i];
    g.invoersoort = rij.dataset.soort === "prijs" ? g.invoersoort : rij.dataset.soort;
    if (!z.fout) { g.waarde = z.waarde; g.maximum = z.maximum; }
    werkBij(z.uitkomst);
  } catch (e) {
    melding("Rekenen mislukt:\n" + e, true);
  }
}

const rijVan = (el) => el.closest("tr.r-post");

$("raming-regels").addEventListener("input", (e) => {
  if (!e.target.matches("input.invoer")) return;
  const rij = rijVan(e.target);
  clearTimeout(rij._t);
  rij._t = setTimeout(() => zetRij(rij, false), 150);
});
$("raming-regels").addEventListener("change", (e) => {
  const rij = rijVan(e.target);
  if (!rij) return;
  clearTimeout(rij._t);
  if (e.target.matches("select.soort")) {
    // Andere soort invoer: rij opnieuw opbouwen, met de waarde die er stond.
    const i = +rij.dataset.i;
    const g = raming.regels[i];
    g.invoersoort = e.target.value;
    g.waarde = ""; // een bedrag is geen percentage: opnieuw invullen
    if (g.invoersoort !== "bijdrage") g.maximum = "";
    rij.outerHTML = postRij(g, i);
    const nieuw = document.querySelector(`tr.r-post[data-i="${i}"]`);
    zetRij(nieuw, true);
    nieuw.querySelector('input[data-rol="waarde"]')?.focus();
    return;
  }
  if (e.target.matches("input.invoer")) zetRij(rij, true);
});
$("raming-regels").addEventListener("keydown", (e) => {
  const v = e.target.closest("input.invoer");
  if (!v) return;
  const naar = e.key === "Enter" || e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
  if (!naar) return;
  e.preventDefault();
  const alle = [...document.querySelectorAll('#raming-regels input.invoer[data-rol="waarde"]')];
  const plek = alle.indexOf(v) >= 0 ? alle.indexOf(v) : alle.indexOf(rijVan(v).querySelector('input[data-rol="waarde"]'));
  const volgende = alle[plek + naar];
  if (volgende) { volgende.focus(); volgende.select(); }
});
$("raming-regels").addEventListener("focusin", (e) => {
  if (e.target.matches("input.invoer")) e.target.select();
});

async function ramingOpslaan() {
  const actief = document.activeElement;
  if (actief && actief.matches("input.invoer")) { const rij = rijVan(actief); clearTimeout(rij._t); await zetRij(rij, true); }
  try {
    const pad = await invoke("raming_opslaan");
    raming.bestaat = true;
    $("raming-bestand").textContent = `prijzen opgeslagen in ${pad.split(/[\\/]/).pop()}`;
    $("knop-raming-opslaan").classList.remove("wijziging");
    $("knop-raming-opslaan").textContent = "Opslaan";
    melding("Prijzen opgeslagen:\n" + pad);
  } catch (e) {
    melding("Opslaan mislukt:\n" + e, true);
  }
}

$("knop-bestek").addEventListener("click", () => modus("bestek"));
$("knop-raming").addEventListener("click", toonRaming);
$("knop-raming-opslaan").addEventListener("click", ramingOpslaan);
$("knop-raming-print").addEventListener("click", () => window.print());
$("knop-raming-excel").addEventListener("click", async () => {
  try {
    const pad = await invoke("raming_excel");
    if (pad) melding("Raming opgeslagen als Excel:\n" + pad);
  } catch (e) {
    melding("Excel maken mislukt:\n" + e, true);
  }
});
document.addEventListener("keydown", (e) => {
  if (e.ctrlKey && e.key.toLowerCase() === "s" && document.body.classList.contains("raming-modus")) {
    e.preventDefault();
    ramingOpslaan();
  }
});

// ---------- foutrapport ----------
let bevindingen = [];

async function laadControle() {
  try {
    bevindingen = await invoke("controle");
  } catch (e) {
    bevindingen = [];
    melding("Controle mislukt:\n" + e, true);
  }
  const tel = (e) => bevindingen.filter((b) => b.ernst === e).length;
  const fouten = tel("fout");
  $("controle-teller").textContent = fouten ? ` ${fouten}` : "";
  $("controle-teller").className = fouten ? "badge" : "";
  $("tel-fout").textContent = `${fouten} ${fouten === 1 ? "fout" : "fouten"}`;
  const w = tel("waarschuwing");
  $("tel-waarschuwing").textContent = `${w} ${w === 1 ? "waarschuwing" : "waarschuwingen"}`;
  $("tel-ter-controle").textContent = `${tel("ter controle")} ter controle`;
  $("controle-printkop").innerHTML = `<b>Foutrapport ${esc(huidig.besteknummer)}</b> ${esc(huidig.omschrijving)}<br><span class="klein">${esc(huidig.bestandsnaam)}</span>`;
  $("controle-lijst").innerHTML = bevindingen.length
    ? bevindingen
        .map(
          (b, i) => `<div class="bevinding ${b.ernst.replace(" ", "-")}" data-i="${i}" ${b.plek_soort === "post" || b.plek_soort === "artikel" ? 'tabindex="0" role="button"' : ""}>
            <span class="ernst">${esc(b.ernst)}</span>
            <span class="plek">${esc(b.plek)}</span>
            <span class="wat">${esc(b.tekst)}</span>
          </div>`,
        )
        .join("")
    : `<p class="geen">Geen bevindingen.</p>`;
}

// Naar de plek in het bestek: zoek de knoop met dit post- of artikelnummer.
function gaNaarBevinding(b) {
  const k = Object.values(knoopPerId).find((k) => k.soort === b.plek_soort && k.nummer === b.plek_nummer);
  if (!k) return;
  modus("bestek");
  ga(k.id);
}

$("controle-lijst").addEventListener("click", (e) => {
  const r = e.target.closest(".bevinding");
  if (r) gaNaarBevinding(bevindingen[+r.dataset.i]);
});
$("controle-lijst").addEventListener("keydown", (e) => {
  const r = e.target.closest(".bevinding");
  if (r && (e.key === "Enter" || e.key === " ")) { e.preventDefault(); gaNaarBevinding(bevindingen[+r.dataset.i]); }
});
$("knop-controle").addEventListener("click", () => modus("controle"));
$("knop-controle-print").addEventListener("click", () => window.print());
