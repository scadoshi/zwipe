// Cloudflare Pages Function for /sets/:code on zwipe.net. The set list comes
// from the API, so the build can't prerender a page per set; it prerenders one
// set page with no set open at /sets/_shell/ (SET_SHELL_PATH in src/main.rs),
// and this answers each set with that page and a 200 instead of the 404.html
// fallback. The app hydrates onto it and draws the set in the browser.
//
// The shell's title reads "Magic sets | Zwipe". A code that looks like a set
// code (letters and digits only, so nothing needs escaping) names the page
// instead, "MDD | Zwipe", and its own address, so a shared link previews as
// that set. No network call: the set's full name stays the app's to draw.
// Any other code keeps the shell's title, but its address is the Sets page:
// the shell's own path is disallowed in robots.txt and is no page to link.
// /sets/ itself is prerendered, so it never reaches this function.
const SHELL = "/sets/_shell/";
const SET_CODE = /^[a-z0-9]{2,8}$/i;
// The site the address names, as the prerendered head does, so a preview
// deployment never names itself.
const SITE = "https://zwipe.net";

export async function onRequest({ request, env, params }) {
  const shell = await env.ASSETS.fetch(new URL(SHELL, request.url));
  const page = new Response(shell.body, { status: 200, headers: shell.headers });
  const code = String(params.code || "");
  const valid = SET_CODE.test(code);
  const address = valid ? `${SITE}/sets/${code.toLowerCase()}` : `${SITE}/sets/`;
  const setContent = (value) => ({
    element(el) {
      el.setAttribute("content", value);
    },
  });
  const rewriter = new HTMLRewriter()
    .on('meta[property="og:url"]', setContent(address))
    .on('link[rel="canonical"]', {
      element(el) {
        el.setAttribute("href", address);
      },
    });
  if (!valid) return rewriter.transform(page);

  const title = `${code.toUpperCase()} | Zwipe`;
  return rewriter
    .on("title", {
      element(el) {
        el.setInnerContent(title);
      },
    })
    .on('meta[property="og:title"]', setContent(title))
    .on('meta[name="twitter:title"]', setContent(title))
    .transform(page);
}
