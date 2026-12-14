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
// /sets/ itself is prerendered, so it never reaches this function.
const SHELL = "/sets/_shell/";
const SET_CODE = /^[a-z0-9]{2,8}$/i;

export async function onRequest({ request, env, params }) {
  const shell = await env.ASSETS.fetch(new URL(SHELL, request.url));
  const page = new Response(shell.body, { status: 200, headers: shell.headers });
  const code = String(params.code || "");
  if (!SET_CODE.test(code)) return page;

  const title = `${code.toUpperCase()} | Zwipe`;
  const address = `${new URL(request.url).origin}/sets/${code.toLowerCase()}`;
  const setContent = (value) => ({
    element(el) {
      el.setAttribute("content", value);
    },
  });
  return new HTMLRewriter()
    .on("title", {
      element(el) {
        el.setInnerContent(title);
      },
    })
    .on('meta[property="og:title"]', setContent(title))
    .on('meta[name="twitter:title"]', setContent(title))
    .on('meta[property="og:url"]', setContent(address))
    .on('link[rel="canonical"]', {
      element(el) {
        el.setAttribute("href", address);
      },
    })
    .transform(page);
}
