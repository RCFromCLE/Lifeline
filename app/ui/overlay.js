// The overlay: the next passive to take for the followed build, and a Skills
// button for the skills and supports planned for where you are. Same plan as
// Builds → Current. The window hugs whatever is showing.
const el = id => document.getElementById(id);
const ATTR = { Strength: "str", Dexterity: "dex", Intelligence: "int" };
let flashUntil = 0;

// The window takes exactly the size of what's showing.
function fit() {
  const r = el("root").getBoundingClientRect();
  invoke("fit_overlay", { width: r.right + 3, height: r.bottom + 3 }).catch(() => {});
}
new ResizeObserver(fit).observe(el("root"));

// The passive's kind as a symbol: minor, major (notable) or keystone.
const SYMBOL = {
  minor: `<svg viewBox="0 0 16 16"><circle class="minor" cx="8" cy="8" r="3.6"/></svg>`,
  notable: `<svg viewBox="0 0 16 16"><circle class="major" cx="8" cy="8" r="6.2"/><circle class="major-core" cx="8" cy="8" r="2.4"/></svg>`,
  keystone: `<svg viewBox="0 0 16 16"><polygon class="keystone" points="8,1.2 14,4.6 14,11.4 8,14.8 2,11.4 2,4.6"/><circle class="keystone-core" cx="8" cy="8" r="2.4"/></svg>`,
};
const SYMBOL_NAME = { minor: "Minor passive", notable: "Major passive (notable)", keystone: "Keystone" };

// The passive's own icon from the tree when the art is loaded, else the symbol.
function symbolHtml(symbol, node, px) {
  return (node && passiveIcon(node.icon, symbol, { asc: !!node.ascendancy, state: "next", px })) || SYMBOL[symbol] || "";
}

function showPassive(kind, html, cls = "", symbol = null, attr = "", node = null) {
  el("k").textContent = locked ? kind : "Drag to move";
  el("name").innerHTML = html;
  el("name").className = `name ${cls}`;
  const art = symbol && node && !attr ? passiveIcon(node.icon, symbol, { asc: !!node.ascendancy, state: "next", px: symbol === "minor" ? 24 : 30 }) : "";
  el("sym").innerHTML = art || (symbol ? SYMBOL[symbol] || "" : "");
  el("sym").className = `sym ${attr}${art ? " art" : ""}`;
  el("sym").title = symbol ? SYMBOL_NAME[symbol] || "" : "";
  el("pill").className = "pill";
}

function renderSkills(a) {
  el("stage").textContent = `${a.stage} skills`;
  el("skills").innerHTML = (a.skills || []).map(s => `<li>
      <div class="sk-h">${gemIcon(s.skill, false, s.attr)}<span class="gem">${escapeHtml(s.skill)}</span></div>
      <div class="sups">${s.supports.length
        ? s.supports.map((x, i) => `<span>${gemIcon(x, true, s.support_attrs?.[i])}${escapeHtml(x)}</span>`).join("")
        : `<span class="none">No supports planned</span>`}</div>
    </li>`).join("") || `<li class="none">No skills planned for this stage.</li>`;
  // Optional early skills (Acts 1–2), names only: the overlay stays small.
  const opts = a.options || [];
  if (opts.length) {
    el("skills").innerHTML += `<li class="opt"><div><span class="k">Optional</span></div>
      <div class="sups">${opts.map(o => `<span>${gemIcon(o.skill, false, o.attr)}${escapeHtml(o.skill)}${o.from_level > (a.character?.level || 0) ? ` <span class="none">lvl ${o.from_level}</span>` : ""}</span>`).join("")}</div></li>`;
  }
}

async function refresh() {
  const a = await invoke("build_alignment").catch(() => null);
  const p = a?.passives;
  // Nothing to show without a followed build.
  el("root").classList.toggle("hidden", !p);
  if (!p) return;
  renderSkills(a);
  lastMissing = p.missing;
  if (Date.now() < flashUntil) return;
  const next = p.missing[0];
  renderThen(p.missing);
  if (!next) {
    showPassive("Whole plan", "✓ All passives taken");
    el("pill").classList.add("complete");
    return;
  }
  // "Attribute → Strength": the stat to pick on a +5 attribute node.
  const attr = next.name.match(/^Attribute → (\w+)$/);
  const kind = next.kind || (next.notable ? "notable" : "minor");
  // Done early with this stage: the next one's passives, labelled with it.
  const label = next.stage ? `Next · ${next.stage}` : "Next passive";
  if (attr) showPassive(label, `Attribute: <span class="${ATTR[attr[1]] || ""}">${escapeHtml(attr[1])}</span>`, "", "minor", ATTR[attr[1]] || "");
  else showPassive(label, escapeHtml(next.name), kind === "minor" ? "" : "notable", kind, "", next);
}

// Click the passive: the next 5 after it, and the notable the path heads for
// when none of them is one. Click again to hide.
const THEN_SHOWN = 5;
let lastMissing = [];
let showThen = localStorage.getItem("overlay-then") === "1";
const isBig = m => m && (m.kind ? m.kind !== "minor" : m.notable);
function passiveHtml(m) {
  const attr = m.name.match(/^Attribute → (\w+)$/);
  if (attr) return `<span class="sym ${ATTR[attr[1]] || ""}">${SYMBOL.minor}</span><span>Attribute: <span class="${ATTR[attr[1]] || ""}">${escapeHtml(attr[1])}</span></span>`;
  const kind = m.kind || (m.notable ? "notable" : "minor");
  return `<span class="sym">${symbolHtml(kind, m, kind === "minor" ? 20 : 26)}</span><span class="${kind === "minor" ? "" : "notable"}">${escapeHtml(m.name)}</span>`;
}
function renderThen(missing) {
  el("then").classList.toggle("hidden", !showThen || !missing.length);
  if (!showThen) return;
  const next = missing.slice(1, 1 + THEN_SHOWN);
  let html = next.map((m, i) => {
    // Where the path moves on to a later stage, say so once.
    const prev = missing[i];
    const into = m.stage && m.stage !== prev?.stage ? `<li class="toward">then ${escapeHtml(m.stage)}</li>` : "";
    return `${into}<li><span class="n">${i + 2}</span>${passiveHtml(m)}</li>`;
  }).join("")
    || `<li class="toward">Nothing after this one: that's the whole plan.</li>`;
  if (next.length && !missing.slice(0, 1 + THEN_SHOWN).some(isBig)) {
    // On the same tree: the ascendancy's notables come after every main passive.
    const last = next[next.length - 1];
    const goal = missing.slice(1 + THEN_SHOWN).find(m => isBig(m) && !!m.ascendancy === !!last.ascendancy);
    if (goal) html += `<li class="toward">heading for&nbsp;${passiveHtml(goal)}</li>`;
  }
  el("then-list").innerHTML = html;
}

// ---- move: unlock, drag the passive pill anywhere, lock ----
let locked = true;
el("lock-btn").addEventListener("click", async () => {
  locked = !locked;
  el("lock-btn").setAttribute("aria-pressed", String(locked));
  el("root").classList.toggle("unlocked", !locked);
  try { await invoke("overlay_lock", { locked }); } catch (_) { /* keeps working where it is */ }
  refresh();
});
el("pill").addEventListener("mousedown", ev => {
  if (locked || ev.button !== 0) return;
  ev.preventDefault();
  window.__TAURI__.window.getCurrentWindow().startDragging().catch(() => {});
});
el("pill").title = "Click to see the next 5 passives after this one";
el("pill").addEventListener("click", () => {
  if (!locked) return;
  showThen = !showThen;
  localStorage.setItem("overlay-then", showThen ? "1" : "0");
  renderThen(lastMissing);
});

el("skills-btn").addEventListener("click", () => {
  const open = el("panel").classList.toggle("hidden") === false;
  el("skills-btn").setAttribute("aria-expanded", String(open));
});

// Game events come in bursts; refresh once they settle.
let timer = null;
function schedule(ms = 400) { clearTimeout(timer); timer = setTimeout(refresh, ms); }

// A planned passive was taken: confirm it for a moment, then the next one.
listen("passive-taken", ({ payload }) => {
  flashUntil = Date.now() + 2200;
  showPassive("Taken", `✓ ${escapeHtml(payload)}`);
  el("pill").classList.add("done");
  schedule(2300);
});
listen("character", () => schedule());
listen("imported", () => schedule(100));
// The game's icons arrived: redraw with them.
window.addEventListener("icons", () => schedule(50));
setInterval(refresh, 30000);
refresh();
