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
  $("d-name").textContent = c.name || (c.zone ? NEW_CHAR : "Waiting for the game log…");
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
  const guided = name => playStage(PLAY?.current)?.skills?.find(x => x.name.toLowerCase() === name.toLowerCase());
  $("d-skills").innerHTML = skills.map(s => {
    const cs = coachFor(s.name);
    const gs = guided(s.name);
    const role = cs?.role || gs?.role;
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
          ${role ? `<span class="sk-role">${esc(role)}</span>` : ""}</div>
        ${cs?.button ? `<span class="sk-key">${esc(cs.button)}</span>` : ""}
        <span class="sk-count">${s.supports.length} support${s.supports.length === 1 ? "" : "s"}</span></div>
      ${gs?.note ? `<div class="sk-note">${esc(gs.note)}</div>` : ""}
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
  $("d-pcount").textContent = `${TPLAN.ahead ? "This stage is done: on to the next. " : ""}${TPLAN.allocated.length} taken · ${TPLAN.planned.length} planned for ${TPLAN.stage}${off.size ? ` · ${off.size} off-plan` : ""}`;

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

// ---- gear: what to wear in each act, and when the final setup starts ----
let GEAR = null;        // gear_plan result
let GEAR_PICK = null;   // stage index picked on the strip (null = the current one)
const STATS_SHOWN = 5;

function itemArt(icon, cls = "") {
  return icon && GEAR?.art_base
    ? `<img class="gi gi-item ${cls}" src="${esc(GEAR.art_base + icon)}" alt="" loading="lazy" decoding="async">`
    : "";
}
const setupText = f => [f.weapon, f.offhand].filter(Boolean).join(" + ");
/** What to put on gear, in order (life or energy shield first), with what
 *  the build scales and the bases to wear. */
function defenceHtml(d) {
  if (!d?.priorities?.length) return "";
  const list = (d.priorities || []).map((p, i) =>
    `<li class="k-${esc(p.key)}"><span class="g-pn">${i + 1}</span><div><b>${esc(p.label)}</b><span class="g-pw">${esc(p.why)}</span></div></li>`).join("");
  return `<div class="g-prio"><div class="g-ph"><span class="g-k">Scale on your gear, in this order</span>
      <span class="g-pool">${esc(d.pool)}${d.bases ? ` · wear ${esc(d.bases)}` : ""}</span></div>
    <ol>${list}</ol>
    ${d.extra?.length ? `<div class="g-dx">The build also uses ${d.extra.map(esc).join(", ")}</div>` : ""}</div>`;
}
/** A slot's stats, most important first (the order above), coloured by kind. */
function statChips(x) {
  const rank = Object.fromEntries((GEAR?.defence?.priorities || []).map((p, i) => [p.key, i]));
  const of = k => rank[k] ?? 50;
  const all = x.stats.map((t, i) => ({ t, k: x.keys?.[i] || "other", i }))
    .sort((a, b) => of(a.k) - of(b.k) || a.i - b.i);
  return all.slice(0, STATS_SHOWN).map(s => `<span class="g-st k-${esc(s.k)}">${esc(s.t)}</span>`).join("")
    + (all.length > STATS_SHOWN ? `<span class="g-more">+${all.length - STATS_SHOWN} more</span>` : "");
}

function renderGear() {
  const g = GEAR;
  const stages = g?.stages || [];
  if (!stages.length) {
    $("g-now").textContent = "";
    $("g-final").innerHTML = "";
    $("g-acts").innerHTML = "";
    $("g-body").innerHTML = `<p class="hint">${esc(g?.note || "Follow a build in Lifeline to see what to wear in each act.")}</p>`;
    return;
  }
  const cur = g.current ?? 0;
  const pick = GEAR_PICK ?? cur;
  const lv = s => `${s.levels[0]}–${s.levels[1]}`;
  $("g-now").textContent = `${stages[cur].stage} · levels ${lv(stages[cur])}`;

  // When to change into the final build.
  const f = g.final || {};
  const setup = [f.main_skill, setupText(f) && `on ${setupText(f)}`].filter(Boolean).join(" ");
  let line;
  if (f.from == null) line = setup ? `Endgame setup: <b>${esc(setup)}</b>.` : "";
  else if (f.from === 0) line = `Same setup from the start: <b>${esc(setup)}</b>. The gear just gets better each act.`;
  else if (cur < f.from) line = `Switch to the final setup in <b>${esc(f.stage)}</b>, around level <b>${f.level}</b>: ${esc(setup)}. Until then, wear the leveling gear below.`;
  else line = `You're on the final setup (${esc(setup)}) since ${esc(f.stage)}. Upgrade toward the endgame gear.`;
  const uniques = (f.key_uniques || []).map(u => `<span class="g-uq">${itemArt(u.icon)}${esc(u.name)}</span>`).join("");
  const def = defenceHtml(g.defence);
  $("g-final").innerHTML = line || uniques || def
    ? `${line ? `<div>${line}</div>` : ""}${def}${uniques ? `<div class="g-uqs"><span class="g-k">Key uniques</span>${uniques}</div>` : ""}`
    : "";
  $("g-final").classList.toggle("soon", f.from != null && cur < f.from);

  // The act strip: levels, the current act, where the final setup starts,
  // and how many slots change.
  $("g-acts").innerHTML = stages.map((s, i) => {
    const cls = [i === cur && "cur", i === pick && "pick", i < cur && "past", f.from === i && f.from > 0 && "fin"].filter(Boolean).join(" ");
    const tag = f.from === i && f.from > 0 ? `<span class="g-fin">Final</span>` : s.changes.length ? `<span class="g-ch">${s.changes.length}</span>` : "";
    return `<button class="g-act ${cls}" data-act="${i}" role="tab" aria-selected="${i === pick}" title="${esc(`${s.stage}, levels ${lv(s)}${s.changes.length ? `: change ${s.changes.join(", ")}` : ""}`)}">
      <span class="g-an">${esc(s.stage.replace("Act ", "A"))}</span><span class="g-al">${lv(s)}</span>${tag}</button>`;
  }).join("");

  // The picked act: weapon, what changes, the guide's note, then each slot.
  const s = stages[pick];
  const head = [
    s.weapon || s.offhand ? `<span><span class="g-k">Weapon</span> ${esc(setupText(s))}</span>` : "",
    s.skills.length ? `<span><span class="g-k">Skills</span> ${s.skills.map(esc).join(", ")}</span>` : "",
  ].filter(Boolean).join("");
  const when = pick === cur ? "Now" : pick < cur ? "Earlier" : "Later";
  const change = pick === 0
    ? `<div class="g-change">${when}: ${esc(s.stage)}, levels ${lv(s)}. Starting gear.</div>`
    : s.changes.length
      ? `<div class="g-change on">${when}: ${esc(s.stage)}, levels ${lv(s)}. Change <b>${s.changes.map(esc).join(", ")}</b>.</div>`
      : `<div class="g-change">${when}: ${esc(s.stage)}, levels ${lv(s)}. Same gear as the act before. Keep upgrading what you find.</div>`;
  const slots = s.slots.map(x => {
    const title = x.unique ? `<span class="g-u">${esc(x.unique)}</span>`
      : x.name ? `${esc(x.name)}${x.base ? ` <span class="g-b">${esc(x.base)}</span>` : ""}`
      : x.base ? esc(x.base) : `<span class="g-any">Any ${esc((x.any || x.slot).toLowerCase())}</span>`;
    const stats = statChips(x);
    return `<li class="${x.new ? "new" : ""}" title="${esc([x.unique || x.name || x.base || x.slot, ...x.stats].join("\n"))}">
      <span class="g-art">${itemArt(x.icon) || `<span class="g-glyph">${esc(x.slot[0])}</span>`}</span>
      <div class="g-it"><span class="g-sl">${esc(x.slot)}${x.new ? ` <span class="g-new">change</span>` : ""}</span>
        <span class="g-t">${title}</span>${stats ? `<span class="g-sts">${stats}</span>` : ""}</div></li>`;
  }).join("");
  $("g-body").innerHTML = `${change}${head ? `<div class="g-head">${head}</div>` : ""}
    ${s.guide ? `<div class="g-guide"><span class="g-k">Guide</span> ${esc(s.guide)}</div>` : ""}
    ${slots ? `<ul class="g-slots">${slots}</ul>` : `<p class="hint">The plan has no gear for this act yet.</p>`}`;
}

$("g-acts").addEventListener("click", ev => {
  const b = ev.target.closest("[data-act]");
  if (!b) return;
  const i = Number(b.dataset.act);
  GEAR_PICK = i === (GEAR?.current ?? 0) ? null : i;
  renderGear();
});

// ---- how to play: the guide's words for each act, and short rotations ----
let PLAY = null;        // play_guide result
let PLAY_PICK = null;   // stage index picked on the strip (null = the current one)
const playStage = i => PLAY?.stages?.[i ?? -1];

/** Text with the act's skill names shown as their gems (hover for what they do). */
function withGems(text, names) {
  const safe = esc(text);
  const list = [...new Set(names)].filter(Boolean).sort((a, b) => b.length - a.length).map(esc);
  if (!list.length) return safe;
  const re = new RegExp(`(${list.map(n => n.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("|")})`, "g");
  const raw = new Map(names.map(n => [esc(n), n]));
  return safe.replace(re, m => `<span class="p-gem" data-gem="${esc(raw.get(m) || m)}">${gemIcon(raw.get(m) || m, false, "", "1.35rem")}${m}</span>`);
}

const SITUATION_CLASS = { "Packs": "packs", "Bosses": "boss", "Always on": "on", "In trouble": "trouble" };

function renderPlay() {
  const p = PLAY;
  const stages = p?.stages || [];
  if (!stages.length) {
    $("p-now").textContent = "";
    $("p-acts").innerHTML = "";
    $("p-body").innerHTML = `<p class="hint">${esc(p?.note || "Follow a build in Lifeline to see how to play it, act by act.")}</p>`;
    return;
  }
  const cur = p.current ?? 0;
  const pick = PLAY_PICK ?? cur;
  const lv = s => `${s.levels[0]}–${s.levels[1]}`;
  $("p-now").textContent = `${stages[pick].stage} · levels ${lv(stages[pick])}`;
  $("p-acts").innerHTML = stages.map((s, i) => {
    const cls = [i === cur && "cur", i === pick && "pick", i < cur && "past"].filter(Boolean).join(" ");
    return `<button class="g-act ${cls}" data-pact="${i}" role="tab" aria-selected="${i === pick}" title="${esc(`${s.stage}, levels ${lv(s)}`)}">
      <span class="g-an">${esc(s.stage.replace("Act ", "A"))}</span><span class="g-al">${lv(s)}</span></button>`;
  }).join("");

  const s = stages[pick];
  // Every skill the build uses by the end, so a later skill a step names still shows as a gem.
  const names = stages.flatMap(x => x.skills.map(k => k.name));
  const when = pick === cur ? "" : pick < cur ? "Earlier: " : "Later: ";
  const plan = s.plan
    ? `<div class="g-guide p-plan"><span class="g-k">${s.from_guide ? "Guide" : "Build notes"}</span> ${when ? `<b>${esc(when)}</b>` : ""}${withGems(s.plan, names)}</div>`
    : "";
  const step = x => typeof x === "string"
    ? `<li>${withGems(x, names)}</li>`
    : `<li class="${x.later ? "later" : ""}">${withGems(x.text, names)}${x.later ? ` <span class="p-later">from ${esc(x.later)}</span>` : ""}</li>`;
  const rots = s.rotations.map(r => `<div class="p-rot ${SITUATION_CLASS[r.situation] || ""}">
      <div class="p-sit">${esc(r.situation)}${r.guide ? ` <span class="p-src">the guide's</span>` : ""}</div>
      <ol>${(r.steps || []).map(step).join("")}</ol></div>`).join("");
  const src = s.source === "coach"
    ? `Rotations from the skill coach for ${esc(s.stage)}.`
    : "Packs and trouble are worked out from each skill's game data; the guide's own words are marked.";
  $("p-body").innerHTML = `${plan}<div class="p-rots">${rots}</div><div class="hint p-foot">${src}</div>`;
}

$("p-acts").addEventListener("click", ev => {
  const b = ev.target.closest("[data-pact]");
  if (!b) return;
  const i = Number(b.dataset.pact);
  PLAY_PICK = i === (PLAY?.current ?? 0) ? null : i;
  renderPlay();
});

// ---- refresh (debounced; game events arrive in bursts) ----
let refreshTimer = null, lastRefresh = 0;
function scheduleRefresh(minGap = 0) {
  clearTimeout(refreshTimer);
  const wait = Math.max(250, minGap - (Date.now() - lastRefresh));
  refreshTimer = setTimeout(refresh, wait);
}

async function refresh() {
  lastRefresh = Date.now();
  const [a, coach, gear, play] = await Promise.all([
    invoke("build_alignment").catch(() => null),
    invoke("skills_snapshot").catch(() => null),
    invoke("gear_plan").catch(() => null),
    invoke("play_guide").catch(() => null),
  ]);
  if (play?.current !== PLAY?.current || play?.build !== PLAY?.build) PLAY_PICK = null;
  PLAY = play;
  renderPlay();
  FOLLOWING = a?.build || null;
  // A new act (or build) shows its own gear again.
  if (gear?.current !== GEAR?.current || gear?.build !== GEAR?.build) GEAR_PICK = null;
  GEAR = gear;
  renderGear();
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
