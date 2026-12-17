#!/usr/bin/env bash
# Fails when the web app's Guides pages and zwipe.net's differ, at 1440 and 390 wide. Both draw
# components' GuideIndex and GuideArticle, so a host rule that changes one shows up here.
#
# The index: no line under the title; the Search and Tag labels in one size, weight and color;
# the label, search box, Tag label, first chip and first two guide boxes in the same places,
# measured from the Search label. At 1440 the search row is one guide column wide with Tag on its
# line; at 390 the search runs the whole width and Tag sits under it.
# A guide (/guides/filtering): the same lines (hr, borders, drawn rules) under its title, and the
# same boxes for its last paragraph and its related guides, measured from the title. A line is an
# hr, a top or bottom border on a block (an outlined box is no line), or a drawn ::before/::after;
# the page footer's own rule is left out.
#
#   guides_check.sh [web-origin] [zite-origin]
#
# Defaults: the web app on :8200 and zwipe.net on :8210. Drives headless Chrome through
# ../development/drive.mjs (Node 22+), so it runs wherever that does.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
web="${1:-http://127.0.0.1:8200}"
zite="${2:-http://127.0.0.1:8210}"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

index='(() => {
  const q = (s) => document.querySelector(s);
  const origin = q("label[for=guide-search]");
  if (!origin) return { error: "no Search label" };
  const o = origin.getBoundingClientRect();
  const at = (e) => { if (!e) return null; const r = e.getBoundingClientRect(); return [r.left - o.left, r.top - o.top, r.width, r.height].map(Math.round); };
  const font = (e) => { if (!e) return null; const c = getComputedStyle(e); return [c.fontSize, c.fontWeight, c.color].join(" "); };
  const tag = q(".guide-filter-tags > .chip-row-label");
  const cards = document.querySelectorAll(".guide-list > .guide-card");
  const field = q("#guide-search")?.closest(".input-clear-wrap") ?? q("#guide-search");
  return {
    under_title: [...document.querySelectorAll(".guide-index-head > :not(h1)")].map((e) => e.textContent.trim()).filter(Boolean),
    labels: [font(origin), font(tag)],
    search: at(origin), field: at(field), tag: at(tag), chip: at(q(".guide-filter-tags > .chip")),
    card: at(cards[0]), card2: at(cards[1]),
  };
})()'

guide='(() => {
  const h1 = document.querySelector("h1.guide-title");
  if (!h1) return { error: "no guide title" };
  const o = h1.getBoundingClientRect();
  const root = h1.closest(".page") ?? h1.closest(".screen") ?? h1.closest("main") ?? document.body;
  const at = (e) => { if (!e) return null; const r = e.getBoundingClientRect(); return [r.left - o.left, r.top - o.top, r.width, r.height].map(Math.round); };
  const drawn = (c) => c.content !== "none" && c.content !== "normal" && (parseFloat(c.borderTopWidth) > 0 || (parseFloat(c.height) <= 2 && c.backgroundColor !== "rgba(0, 0, 0, 0)"));
  const lines = [];
  for (const e of root.querySelectorAll("*")) {
    const r = e.getBoundingClientRect();
    if (!r.width || r.top < o.top || e.closest("footer")) continue;
    const c = getComputedStyle(e);
    const side = (s) => parseFloat(c[`border-${s}-width`]) > 0 && c[`border-${s}-style`] !== "none" && c[`border-${s}-color`] !== "rgba(0, 0, 0, 0)";
    const bordered = (side("top") || side("bottom")) && !(side("left") && side("right"));
    const pseudo = ["::before", "::after"].filter((p) => drawn(getComputedStyle(e, p)));
    if (e.tagName === "HR" || (bordered && r.width > 200 && !["INPUT", "BUTTON", "A"].includes(e.tagName)) || pseudo.length)
      lines.push(`${e.tagName.toLowerCase()}.${[...e.classList].join(".")}${pseudo.join("")}`);
  }
  const paras = document.querySelectorAll(".guide-content p");
  return { lines, last: at(paras[paras.length - 1]), related: at(document.querySelector(".guide-related")) };
})()'

node -e '
  const fs = require("fs");
  const [dir, index, guide] = process.argv.slice(1);
  fs.writeFileSync(`${dir}/index.json`, JSON.stringify([{ wait: 10000 }, { eval: index, label: "probe" }]));
  fs.writeFileSync(`${dir}/guide.json`, JSON.stringify([{ wait: 10000 }, { eval: guide, label: "probe" }]));
' "$tmp" "$index" "$guide"

fail=0
for width in 1440 390; do
  for page in index guide; do
    path=/guides; [ "$page" = guide ] && path=/guides/filtering
    for site in web zite; do
      origin="$web"; [ "$site" = zite ] && origin="$zite"
      node "$here/../development/drive.mjs" "$origin$path" "$width" "$tmp/$page.json" | sed -n 's/^probe => //p' > "$tmp/$site-$page-$width.json"
    done
  done
  node -e '
    const fs = require("fs");
    const read = (f) => { try { return JSON.parse(fs.readFileSync(f)); } catch { return { error: `no probe result in ${f}` }; } };
    const [dir, width] = process.argv.slice(1);
    const bad = [];
    // Boxes match to 2px: the hosts round a fractional line box differently.
    const near = (a, b) => Array.isArray(a) && Array.isArray(b) && a.length === b.length && a.every((v, i) => typeof v === "number" && Math.abs(v - b[i]) <= 2);
    for (const page of ["index", "guide"]) {
      const web = read(`${dir}/web-${page}-${width}.json`), zite = read(`${dir}/zite-${page}-${width}.json`);
      if (web.error || zite.error) { bad.push(`${page}: web ${web.error ?? "ok"}, zite ${zite.error ?? "ok"}`); continue; }
      for (const key of Object.keys(web)) {
        const [a, b] = [JSON.stringify(web[key]), JSON.stringify(zite[key])];
        if (a !== b && !near(web[key], zite[key])) bad.push(`${page} ${key}: web ${a}, zite ${b}`);
      }
      if (page === "guide" && web.lines.length) bad.push(`guide lines under the title: ${JSON.stringify(web.lines)}`);
      if (page === "index") {
        if (web.under_title.length) bad.push(`index: a line under the title: ${JSON.stringify(web.under_title)}`);
        const [field, tag, card, card2] = [web.field, web.tag, web.card, web.card2];
        if (field && tag && card) {
          const fieldMid = field[1] + field[3] / 2;
          if (width === "1440") {
            if (tag[1] > fieldMid || tag[1] + tag[3] < fieldMid - field[3]) bad.push(`index: Tag is not on the search line (field ${field}, tag ${tag})`);
            if (Math.abs(field[0] + field[2] - (card[0] + card[2])) > 4) bad.push(`index: the search row is not one guide column wide (field ends ${field[0] + field[2]}, column ends ${card[0] + card[2]})`);
          } else {
            if (tag[1] < field[1] + field[3]) bad.push(`index: Tag is not under the search (field ${field}, tag ${tag})`);
            if (Math.abs(field[0] + field[2] - (card[0] + card[2])) > 4) bad.push(`index: the search does not run the whole width (field ends ${field[0] + field[2]}, page ends ${card[0] + card[2]})`);
          }
        }
      }
    }
    console.log(`${width}: ${bad.length ? "FAIL" : "ok"}`);
    for (const b of bad) console.log(`  ${b}`);
    process.exit(bad.length ? 1 : 0);
  ' "$tmp" "$width" || fail=1
done
exit "$fail"
