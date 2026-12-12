// Playthrough dashboard (second screen): skills and their supports, the
// next passives to take and those taken, and the playthrough log from the
// game. Gems and passives show the game's own icons; hover one to see what
// it does.
const $ = id => document.getElementById(id);
const esc = s => escapeHtml(s ?? "");

let FOLLOWING = null;      // the followed build's name (null = none)
let TREE = null, TREE_POS = null;  // tree layout: node kinds and names
let TPLAN = null;                  // the followed build's plan for this stage
const NEXT_SHOWN = 8;              // the very next passives

// ---- header ----
function renderHeader(c) {
  if (!c) return;
  $("d-name").textContent = c.name || "Waiting for the game log…";
  const where = c.zone ? `${c.zone} · area ${c.area_level}${c.act ? ` · Act ${c.act}` : ""}` : "";
  $("d-meta").textContent = [c.class, where, FOLLOWING ? `Following ${FOLLOWING}` : ""].filter(Boolean).join(" · ");
  $("d-level").textContent = c.name ? c.level : "—";
}

// ---- skills and supports ----
function renderSkills(a, coach) {
  const plan = coach?.plan;
  const coachFor = name => plan?.skills?.find(s => s.name?.toLowerCase() === name.toLowerCase());
  const whyFor = (cs, sup) => cs?.supports?.find(x => x.name?.toLowerCase() === sup.toLowerCase())?.why;
  let skills = (a?.skills || []).map(s => ({
    name: s.skill, attr: s.attr,
    supports: s.supports.map((n, i) => ({ name: n, attr: s.support_attrs?.[i] })),
  }));
  // No followed build: show the skill coach's suggestions instead.
  if (!skills.length && plan?.skills?.length) {
    skills = plan.skills.map(s => ({ name: s.name, attr: "", supports: (s.supports || []).map(x => ({ name: x.name, attr: "" })) }));
  }
  $("d-stage").textContent = a?.stage ? `${a.stage} plan` : plan?.stage ? `${plan.stage} · skill coach` : "";
  if (!skills.length && !a?.options?.length) {
    $("d-skills").innerHTML = `<p class="hint">${esc(a?.note || "Follow a build in Lifeline, or press Suggest skills on the Skills tab.")}</p>`;
    $("d-skills-note").textContent = "";
    return;
  }
  $("d-skills").innerHTML = skills.map(s => {
    const cs = coachFor(s.name);
    // Each support: its gem, its name, and why it's there (the coach's
    // reason, else what the gem does).
    const sups = s.supports.length
      ? s.supports.map(x => {
        const why = whyFor(cs, x.name) || gemEntry(x.name, true)?.[1] || "";
        return `<li data-gem="${esc(x.name)}" data-sup="1">${gemIcon(x.name, true, x.attr, "2.1rem")}
          <div class="st"><span class="sn">${esc(x.name)}</span>${why ? `<span class="sw">${esc(why)}</span>` : ""}</div></li>`;
      }).join("")
      : `<li class="empty">No supports planned</li>`;
    return `<div class="sk">
      <div class="sk-top" data-gem="${esc(s.name)}">${gemIcon(s.name, false, s.attr, "3rem")}
        <div class="sk-title"><span class="sk-name">${esc(s.name)}</span>
          ${cs?.role ? `<span class="sk-role">${esc(cs.role)}</span>` : ""}</div>
        ${cs?.button ? `<span class="sk-key">${esc(cs.button)}</span>` : ""}
        <span class="sk-count">${s.supports.length} support${s.supports.length === 1 ? "" : "s"}</span></div>
      <ol class="sk-sups">${sups}</ol>
    </div>`;
  }).join("") + earlyOptions(a);
  $("d-skills-note").textContent = "The game doesn't log gems, so this is the plan to socket, not what's socketed.";
}

// Optional early skills (Acts 1–2) beside the plan's few.
function earlyOptions(a) {
  const opts = a?.options || [];
  if (!opts.length) return "";
  const lvl = a.character?.level || 0;
  return `<div class="sk opt">
      <div class="sk-top"><span class="sk-name">Optional early skills</span><span class="sk-count">not in the plan</span></div>
      <ol class="sk-sups">${opts.map(o => `<li class="${o.from_level > lvl ? "later" : ""}" data-gem="${esc(o.skill)}">${gemIcon(o.skill, false, o.attr, "2.1rem")}
        <div class="st"><span class="sn">${esc(o.skill)}${o.from_level > lvl ? ` <span class="lv">level ${o.from_level}</span>` : ""}</span>
          ${o.supports.length ? `<span class="os">${o.supports.map(x => `<span data-gem="${esc(x)}" data-sup="1">${gemIcon(x, true, "", "1.4rem")}${esc(x)}</span>`).join("")}</span>` : ""}
          ${o.note ? `<span class="sw">${esc(o.note)}</span>` : ""}</div></li>`).join("")}</ol>
    </div>`;
}

// ---- passives ----
function renderPassives(a) {
  const p = a?.passives;
  $("d-pct").textContent = p ? `${p.percent}%` : "—";
  $("d-pct").className = `v ${p ? (p.percent >= 90 ? "good" : p.percent < 50 ? "warn" : "") : ""}`;
  if (!TPLAN) {
    $("d-pcount").textContent = "";
    $("d-next").innerHTML = "";
    $("d-taken").innerHTML = `<p class="hint">${esc(a?.note || "Follow a build to see its passives.")}</p>`;
    $("d-asc").innerHTML = "";
    return;
  }
  const off = new Set(TPLAN.off_plan);
  $("d-pcount").textContent = `${TPLAN.allocated.length} taken · ${TPLAN.planned.length} planned for ${TPLAN.stage}${off.size ? ` · ${off.size} off-plan` : ""}`;

  const next = TPLAN.next;
  $("d-next").innerHTML = next.length
    ? next.slice(0, NEXT_SHOWN).map((n, i) => `<li class="${n.notable ? "notable" : ""}" ${n.notable || n.keystone ? `data-tip="${n.skill}"` : ""}><span class="nn">${i + 1}</span>${nodeIcon(n, "next")}<span>${esc(n.name)}</span></li>`).join("")
    : `<li style="list-style:none" class="hint">Every planned passive for this stage is taken.</li>`;
  $("d-next-more").textContent = next.length > NEXT_SHOWN ? `Then ${next.length - NEXT_SHOWN} more for ${TPLAN.stage}.` : "";

  // Notables and keystones one by one; small passives grouped by name.
  const big = [], small = new Map();
  for (const s of TPLAN.allocated) {
    const pos = TREE_POS?.get(s);
    const kind = pos?.[2];
    const name = kind === 5 ? "Attribute" : TPLAN.details[s]?.name || pos?.[3] || "Passive";
    if (kind === 1 || kind === 2) big.push({ name, keystone: kind === 2, off: off.has(s), skill: s });
    else {
      const key = `${name}|${off.has(s)}`;
      const e = small.get(key) || { name, off: off.has(s), n: 0 };
      e.n++;
      small.set(key, e);
    }
  }
  big.sort((x, y) => (y.keystone - x.keystone) || x.name.localeCompare(y.name));
  const bigLines = big.map(b => `<div class="tk big ${b.keystone ? "ks" : ""} ${b.off ? "off" : ""}" data-tip="${b.skill}">${nodeIcon(TPLAN.details[b.skill] || { keystone: b.keystone, notable: true }, "taken")}<span>${esc(b.name)}${b.off ? ` <span class="tk-off">off-plan</span>` : ""}</span></div>`);
  const smallLine = [...small.values()].sort((x, y) => y.n - x.n)
    .map(e => `<span class="${e.off ? "tk-offtext" : ""}">${esc(e.name)}${e.n > 1 ? ` ×${e.n}` : ""}</span>`).join(" · ");
  $("d-taken").innerHTML = (bigLines.join("") + (smallLine ? `<div class="tk small">${smallLine}</div>` : ""))
    || `<p class="hint">${TPLAN.allocated_seen ? "None yet." : "Nothing seen in the game log yet. Allocate a point in game and it shows here."}</p>`;
  $("d-asc").innerHTML = TPLAN.ascendancy.map(x => `<li class="${x.taken ? "done" : ""}">${passiveIcon(x.icon, x.notable ? "notable" : "minor", { asc: true, state: x.taken ? "taken" : "open", px: remPx(2.8) })}<span>${x.taken ? "✓ " : ""}${esc(x.name)}</span></li>`).join("") || `<li>—</li>`;
}

// A planned passive's icon in its frame (detail from tree_plan).
function nodeIcon(n, state) {
  const kind = n.keystone ? "keystone" : n.notable ? "notable" : "minor";
  return passiveIcon(n.icon, kind, { asc: !!n.ascendancy, state, px: remPx(kind === "minor" ? 2.1 : kind === "notable" ? 2.7 : 3) });
}

// ---- refresh (debounced; game events arrive in bursts) ----
let refreshTimer = null, lastRefresh = 0;
function scheduleRefresh(minGap = 0) {
  clearTimeout(refreshTimer);
  const wait = Math.max(250, minGap - (Date.now() - lastRefresh));
  refreshTimer = setTimeout(refresh, wait);
}

async function refresh() {
  lastRefresh = Date.now();
  const [a, coach] = await Promise.all([
    invoke("build_alignment").catch(() => null),
    invoke("skills_snapshot").catch(() => null),
  ]);
  FOLLOWING = a?.build || null;
  TPLAN = null;
  if (a?.passives) {
    try {
      if (!TREE) {
        TREE = await invoke("tree_layout");
        TREE_POS = new Map(TREE.nodes.map(n => [n[0], [n[1], n[2], n[3], n[4]]]));
      }
      TPLAN = await invoke("tree_plan", { stage: null });
    } catch (e) {
      a.note = String(e);
    }
  }
  renderSkills(a, coach);
  renderPassives(a);
  renderHeader(await invoke("snapshot").then(s => s.character).catch(() => null));
}

// ---- playthrough log: newest first ----
const FEED_SHOWN = 200;
function feedLine(item) {
  const li = document.createElement("li");
  // Log times are "YYYY/MM/DD HH:MM:SS"; show the date too when it isn't today.
  const d = new Date(), today = `${d.getFullYear()}/${String(d.getMonth() + 1).padStart(2, "0")}/${String(d.getDate()).padStart(2, "0")}`;
  const when = item.time.startsWith(today) ? item.time.slice(11, 16) : `${item.time.slice(5, 10).replace("/", "-")} ${item.time.slice(11, 16)}`;
  li.innerHTML = `<time>${esc(when)}</time><span class="k-${esc(item.kind)}">${esc(item.text)}</span>`;
  return li;
}
function renderFeed(items) {
  const ul = $("d-feed");
  ul.innerHTML = "";
  items.slice(-FEED_SHOWN).reverse().forEach(i => ul.appendChild(feedLine(i)));
  if (!items.length) ul.innerHTML = `<li class="empty">Nothing in the game log yet. Play a bit and it shows here.</li>`;
}

// ---- full screen ----
async function toggleFullscreen() {
  const w = window.__TAURI__.window.getCurrentWindow();
  await w.setFullscreen(!(await w.isFullscreen()));
}
$("d-full").addEventListener("click", () => toggleFullscreen().catch(() => {}));
document.addEventListener("keydown", ev => {
  if (ev.key === "F11") { ev.preventDefault(); toggleFullscreen().catch(() => {}); }
});

// ---- hover a notable or keystone: what it does ----
function nodeStats(skill) {
  const d = TPLAN?.details?.[skill];
  const pos = TREE_POS?.get(Number(skill));
  return { name: d?.name || pos?.[3] || "Passive", stats: d?.stats || [] };
}
document.addEventListener("mouseover", ev => {
  const host = ev.target.closest("[data-tip], [data-gem]");
  const tip = $("d-tip");
  if (!host) { tip.classList.add("hidden"); return; }
  if (host.dataset.gem) {
    // A gem: what it does, from the game data.
    const e = gemEntry(host.dataset.gem, !!host.dataset.sup);
    if (!e) { tip.classList.add("hidden"); return; }
    tip.innerHTML = `<div class="tip-gem">${gemIcon(host.dataset.gem, !!host.dataset.sup, "", "3.2rem")}<b>${esc(host.dataset.gem)}</b></div>` +
      [e[1], ...(e[2] || [])].filter(Boolean).map(s => `<div>${esc(s)}</div>`).join("");
  } else {
    const { name, stats } = nodeStats(host.dataset.tip);
    tip.innerHTML = `<b>${esc(name)}</b>${stats.length ? stats.map(s => `<div>${esc(s)}</div>`).join("") : `<div class="hint">No details</div>`}`;
  }
  const r = host.getBoundingClientRect();
  tip.style.left = `${Math.min(r.left, window.innerWidth - 340)}px`;
  tip.style.top = `${r.bottom + 6}px`;
  tip.classList.remove("hidden");
});

listen("character", ({ payload }) => { renderHeader(payload); scheduleRefresh(3000); });
listen("feed", ({ payload }) => {
  const ul = $("d-feed");
  ul.querySelector(".empty")?.remove();
  ul.prepend(feedLine(payload));
  while (ul.children.length > FEED_SHOWN) ul.lastChild.remove();
});
listen("feed-all", ({ payload }) => renderFeed(payload));
listen("imported", () => scheduleRefresh());
listen("skills", () => scheduleRefresh());
// The game's icons arrived: draw them.
window.addEventListener("icons", () => scheduleRefresh());

// Start once the page has loaded.
document.addEventListener("DOMContentLoaded", async () => {
  const snap = await invoke("snapshot");
  FOLLOWING = snap.imported?.name || null;
  renderHeader(snap.character);
  if (snap.feed?.length) renderFeed(snap.feed);
  refresh();
});
