// Cloudflare Pages Function for /sets/:code on zwipe.net: the same shell as
// /verify/:token. The set list comes from the API, so the build can't
// prerender a page per set; this answers each with a 200 instead of the
// 404.html fallback, and the app draws the set in the browser. /sets/ itself
// is prerendered, so it never reaches this function.
export { onRequest } from "../verify/[token].js";
