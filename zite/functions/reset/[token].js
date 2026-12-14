// Cloudflare Pages Function for /reset/:token on zwipe.net: the Reset password
// page's prerendered shell, with a 200.
import { serveShell } from "../_shell.js";

export const onRequest = serveShell("/reset/_shell/");
