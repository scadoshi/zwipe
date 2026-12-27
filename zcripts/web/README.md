# Web

`gate.sh` is zwiper-web's check before a commit: nightly fmt, clippy for the workspace and for wasm, and the shared-sheet copies, which it rewrites and then stops so you commit them. Run it from anywhere in the checkout; `gate.sh dx` adds a `dx build`.

`top_bar_check.sh` fails when the web app's top bar and zwipe.net's differ in height, logo box or the gap between their items, at 1440 and 390 wide. It drives headless Chrome through `../development/drive.mjs`, so it needs Node 22 and both sites running: `top_bar_check.sh [web-url] [zite-url]`, by default the web app on :8200 and zwipe.net on :8210, at /guides.

`guides_check.sh` fails when the Guides pages differ between the two sites at 1440 and 390 wide: on the index, a line under the title, the Search and Tag labels' type, or where the search row, Tag and the first guides sit (one guide column wide with Tag beside it on a wide screen, Tag under a full-width search on a phone); on /guides/filtering, any rule under the title or a different end. Same needs as above: `guides_check.sh [web-origin] [zite-origin]`, by default :8200 and :8210.

`links_check.mjs` fails when a link from an email doesn't work on a built zwipe.net; deploy-zite.yml runs it on every build. After a release build of zite, run it from the checkout's root: `node zcripts/web/links_check.mjs [public folder]`.
