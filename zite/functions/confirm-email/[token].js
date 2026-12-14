// Cloudflare Pages Function for /confirm-email/:token on zwipe.net: the Confirm
// email page's prerendered shell, with a 200.
import { serveShell } from "../_shell.js";

export const onRequest = serveShell("/confirm-email/_shell/");
