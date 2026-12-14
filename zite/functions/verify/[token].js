// Cloudflare Pages Function for /verify/:token on zwipe.net: the Verify email
// page's prerendered shell, with a 200.
import { serveShell } from "../_shell.js";

export const onRequest = serveShell("/verify/_shell/");
