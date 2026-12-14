// Cloudflare Pages Function for /unsubscribe/:user/:tag on zwipe.net: the
// Unsubscribe page's prerendered shell, with a 200.
import { serveShell } from "../_shell.js";

export const onRequest = serveShell("/unsubscribe/_shell/_shell/");
