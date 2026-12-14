// Shared helpers for the main window and the dashboard.
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

function escapeHtml(s) {
  return String(s).replace(/[&<>"']/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
}

// A gem's colour from its attribute: "str", "dex", "int" or a mix like "str/dex".
const GEM_COLORS = { str: "#d8574a", dex: "#86c46e", int: "#6fa3d6" };
function gemStyle(attr) {
  const colors = String(attr || "").split("/").map(a => GEM_COLORS[a]).filter(Boolean);
  if (!colors.length) return "";
  const bg = colors.length === 1 ? colors[0] : `linear-gradient(135deg, ${colors.join(", ")})`;
  return `--gem:${colors[0]};background:${bg}`;
}
const gemDot = attr => `<span class="gd" style="${gemStyle(attr)}"></span>`;

const NEW_CHAR = "New character (the game log names it at level 2)";
function describeCharacter(c) {
  // No name but somewhere in the game: a new character (named at level 2).
  const name = c.name ? `${c.name} — ${c.class} level ${c.level}` : c.zone ? NEW_CHAR : "No character seen in the log yet";
  const where = c.zone ? `${c.zone} · area ${c.area_level}${c.act ? ` · Act ${c.act}` : ""}` : "";
  return { name, where };
}

// ---- the game's own art: gem icons and passive icons ----
// Loaded once per page (game_icons); pages draw dots until it arrives, then
// redraw on the "icons" event. Offline, or for a name the data doesn't know,
// the dot stays.
let ICONS = null;
const iconsReady = invoke("game_icons")
  .then(v => { ICONS = v; window.dispatchEvent(new Event("icons")); return v; })
  .catch(() => null);
// An icon that fails to load (offline) disappears instead of showing a broken image.
document.addEventListener("error", ev => {
  if (ev.target?.classList?.contains("gi")) ev.target.classList.add("gi-broken");
}, true);

/** `[icon, description, effects]` for a gem by name, or null. */
function gemEntry(name, support) {
  const k = String(name || "").trim().toLowerCase();
  if (!ICONS || !k) return null;
  const [first, second] = support ? [ICONS.supports, ICONS.skills] : [ICONS.skills, ICONS.supports];
  return first?.[k] || second?.[k] || null;
}
/** A support gem's level (1–5): the Uncut Support Gem level it's cut from.
 *  0 when unknown or not cut (lineage supports). */
function supportLevel(name) {
  const k = String(name || "").trim().toLowerCase();
  return Number(ICONS?.supports?.[k]?.[3]) || 0;
}
const levelNote = lv => `Level ${lv} support: cut from a level ${lv}+ Uncut Support Gem`;
/** What a gem does, as plain text (for hover). */
function gemText(name, support) {
  const e = gemEntry(name, support);
  if (!e) return "";
  const lv = support ? supportLevel(name) : 0;
  return [lv ? levelNote(lv) : "", e[1], ...(e[2] || [])].filter(Boolean).join("\n");
}
/** A gem as the game shows it: an active's skill icon, a support's gem with
 *  its level on the corner. Falls back to the attribute-coloured dot. `size`
 *  is any CSS length. */
function gemIcon(name, support, attr, size) {
  const e = gemEntry(name, support);
  if (!e?.[0]) return gemDot(attr);
  const style = size ? ` style="width:${size};height:${size}"` : "";
  const img = `<img class="gi ${support ? "gi-sup" : "gi-sk"}" src="${escapeHtml(ICONS.gem_base + e[0])}" alt="" loading="lazy" decoding="async"${style}>`;
  const lv = support ? supportLevel(name) : 0;
  return lv ? `<span class="gi-lv" title="${escapeHtml(levelNote(lv))}">${img}<b>${lv}</b></span>` : img;
}

// Passive frames, by kind and state (taken, next to take, not yet).
const PASSIVE_SHEET = { minor: "normalActive", notable: "notableActive", keystone: "keystoneActive" };
const PASSIVE_FRAME = {
  minor: { taken: "PSSkillFrameActive", next: "PSSkillFrameHighlighted", open: "PSSkillFrame" },
  notable: { taken: "NotableFrameAllocated", next: "NotableFrameCanAllocate", open: "NotableFrameUnallocated" },
  keystone: { taken: "KeystoneFrameAllocated", next: "KeystoneFrameCanAllocate", open: "KeystoneFrameUnallocated" },
  ascMinor: { taken: "AscendancyFrameNormalAllocated", next: "AscendancyFrameNormalCanAllocate", open: "AscendancyFrameNormalUnallocated" },
  ascNotable: { taken: "AscendancyFrameNotableAllocated", next: "AscendancyFrameNotableCanAllocate", open: "AscendancyFrameNotableUnallocated" },
};
/** CSS drawing rectangle `r` ([x, y, w, h]) of `sheet` into a w×h px box. */
function spriteStyle(sheet, r, w, h) {
  const sx = w / r[2], sy = h / r[3];
  return `background-image:url('${String(sheet.url).replace(/['\\()]/g, "")}');background-size:${(sheet.w * sx).toFixed(1)}px ${(sheet.h * sy).toFixed(1)}px;background-position:${(-r[0] * sx).toFixed(1)}px ${(-r[1] * sy).toFixed(1)}px`;
}
/** A passive as the tree draws it: its icon inside its frame. `kind` is
 *  minor / notable / keystone; `state` taken / next / open; `px` the frame's
 *  size. Empty when the art isn't loaded. */
function passiveIcon(icon, kind, opts = {}) {
  const { asc = false, state = "taken", px = 24 } = opts;
  const k = PASSIVE_SHEET[kind] ? kind : "minor";
  const rect = icon && ICONS?.passives?.frames?.[`${PASSIVE_SHEET[k]}:${icon}`];
  const frames = ICONS?.frames?.frames;
  const frameKey = PASSIVE_FRAME[asc ? (k === "minor" ? "ascMinor" : "ascNotable") : k]?.[state];
  const fr = frames?.[`frame:${frameKey}`];
  if (!rect || !fr) return "";
  // The icon sits inside the ring the way the tree sizes them.
  const inner = Math.round(px * Math.min(0.72, rect[2] / fr[2]));
  return `<span class="pi pi-${k}${asc ? " pi-asc" : ""} pi-${state}" style="width:${px}px;height:${px}px">` +
    `<span class="pi-i" style="width:${inner}px;height:${inner}px;${spriteStyle(ICONS.passives, rect, inner, inner)}"></span>` +
    `<span class="pi-f" style="${spriteStyle(ICONS.frames, fr, px, px)}"></span></span>`;
}
/** Pixels for a size in rem on this page. */
const remPx = rem => Math.round(rem * parseFloat(getComputedStyle(document.documentElement).fontSize || "16"));

// ---- death counter and "New character" (main window and dashboard) ----
// Buttons by data attribute: data-death="1" / "-1" add or take one,
// data-death-reset sets 0, data-new-char starts the plan over. The last two
// ask for a second click. Every window shows the same count.
function showDeaths(n) {
  document.querySelectorAll("[data-deaths]").forEach(e => { e.textContent = String(n ?? 0); });
}
/** Runs `act` on the second click within 3 s; the first says "Sure?". */
function twoClicks(btn, act) {
  if (btn.dataset.armed) {
    clearTimeout(Number(btn.dataset.armed));
    delete btn.dataset.armed;
    btn.textContent = btn.dataset.label;
    btn.classList.remove("armed");
    act();
    return;
  }
  btn.dataset.label = btn.textContent;
  btn.textContent = btn.textContent.length > 2 ? "Sure? Click again" : "Sure?";
  btn.classList.add("armed");
  btn.dataset.armed = String(setTimeout(() => {
    delete btn.dataset.armed;
    btn.textContent = btn.dataset.label;
    btn.classList.remove("armed");
  }, 3000));
}
if (document.querySelector("[data-deaths], [data-new-char]")) {
  invoke("deaths").then(showDeaths).catch(() => {});
  listen("deaths", ({ payload }) => showDeaths(payload));
  document.addEventListener("click", ev => {
    const b = ev.target.closest?.("[data-death], [data-death-reset], [data-new-char]");
    if (!b) return;
    if (b.dataset.death) invoke("deaths", { delta: Number(b.dataset.death) }).then(showDeaths).catch(() => {});
    else if ("deathReset" in b.dataset) twoClicks(b, () => invoke("deaths", { set: 0 }).then(showDeaths).catch(() => {}));
    else twoClicks(b, () => invoke("reset_character").catch(() => {}));
  });
}
