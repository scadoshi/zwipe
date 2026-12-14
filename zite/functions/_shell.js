// The per-token pages' shared answer: each one's prerendered shell, with a 200.
//
// A link from an email carries its own token, so the build can't prerender a
// page per link. It prerenders each page once at a `_shell` path
// (TOKEN_SHELL_PATHS in src/main.rs), and with a 404.html in the site
// Cloudflare would answer a link with that page and a 404. The page's own
// shell gives a link its title and preview, and the app hydrates onto the
// markup it draws, reading the token from the address. Each page's first
// render draws nothing of the token, so one shell fits every link. It answers
// every method, so a HEAD gets the 200 too, and it logs nothing.
//
// No `onRequest` here, so this file is no route of its own.
export function serveShell(path) {
  return async function onRequest({ request, env }) {
    const shell = await env.ASSETS.fetch(new URL(path, request.url));
    return new Response(shell.body, { status: 200, headers: shell.headers });
  };
}
