#!/usr/bin/env bash
# Fails when the web app's top bar and zwipe.net's differ: the bar's height, the Z logo's box, and
# the gap between the bar's items, at 1440 and 390 wide. Both draw the kit's NavBar with
# components' top-bar rules (magic.css), so a site rule that changes one bar shows up here.
#
#   top_bar_check.sh [web-url] [zite-url]
#
# Defaults: the web app on :8200 and zwipe.net on :8210, both at /guides, a titled page on both.
# Drives headless Chrome through ../development/drive.mjs (Node 22+), so it runs wherever that does.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
web="${1:-http://127.0.0.1:8200/guides}"
zite="${2:-http://127.0.0.1:8210/guides}"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

# The bar's box, the logo's box while it shows, and the gaps between the visible buttons and links
# right of the bar's middle, rounded to a tenth of a pixel.
probe='(() => {
  const nav = document.querySelector(".nav-wrapper nav");
  if (!nav) return { error: "no bar" };
  const box = (e) => { const r = e.getBoundingClientRect(); return [r.left, r.top, r.width, r.height].map((v) => Math.round(v * 10) / 10); };
  const shows = (e) => e.getClientRects().length > 0 && getComputedStyle(e).visibility === "visible";
  const logo = nav.querySelector(".nav-logo");
  const bar = nav.getBoundingClientRect();
  const items = [...nav.querySelectorAll(".nav-panel a, .nav-panel button, .nav-persistent a, .nav-persistent button, .theme-controls button")]
    .filter((e) => shows(e) && e.getBoundingClientRect().top < bar.bottom - 4 && e.getBoundingClientRect().left > innerWidth / 2)
    .map((e) => e.getBoundingClientRect())
    .sort((a, b) => a.left - b.left);
  const gaps = items.slice(1).map((r, i) => Math.round((r.left - items[i].right) * 10) / 10);
  return { bar: box(nav), logo: logo && shows(logo) ? box(logo) : null, gaps };
})()'
node -e 'require("fs").writeFileSync(process.argv[1], JSON.stringify([{ wait: 7000 }, { eval: process.argv[2], label: "bar" }]))' "$tmp/steps.json" "$probe"

fail=0
for width in 1440 390; do
  for site in web zite; do
    url="$web"; [ "$site" = zite ] && url="$zite"
    node "$here/../development/drive.mjs" "$url" "$width" "$tmp/steps.json" | sed -n 's/^bar => //p' > "$tmp/$site-$width.json"
  done
  node -e '
    const fs = require("fs");
    const [web, zite, width] = [JSON.parse(fs.readFileSync(process.argv[1])), JSON.parse(fs.readFileSync(process.argv[2])), process.argv[3]];
    const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
    const bad = [];
    if (web.error || zite.error) {
      console.log(`${width}: FAIL (no bar: web ${web.error ?? "ok"}, zite ${zite.error ?? "ok"})`);
      process.exit(1);
    }
    if (!same(web.bar[3], zite.bar[3])) bad.push(`bar height: web ${web.bar[3]}, zite ${zite.bar[3]}`);
    if (!same(web.logo, zite.logo)) bad.push(`logo box: web ${JSON.stringify(web.logo)}, zite ${JSON.stringify(zite.logo)}`);
    const one = [...web.gaps, ...zite.gaps];
    if (one.some((g) => g !== one[0])) bad.push(`item gaps: web ${JSON.stringify(web.gaps)}, zite ${JSON.stringify(zite.gaps)}`);
    console.log(`${width}: ${bad.length ? "FAIL" : "ok"} (bar ${web.bar[3]}, logo ${JSON.stringify(web.logo)}, gaps ${one[0] ?? "-"})`);
    for (const b of bad) console.log(`  ${b}`);
    process.exit(bad.length ? 1 : 0);
  ' "$tmp/web-$width.json" "$tmp/zite-$width.json" "$width" || fail=1
done
exit "$fail"
