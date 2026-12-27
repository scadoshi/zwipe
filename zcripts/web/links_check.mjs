#!/usr/bin/env node
// Fails when a link from an email doesn't work on a built zwipe.net: opens a verify, confirm
// email, reset and unsubscribe link, each with a fresh token, and checks that its page sends the
// API exactly the request it should, once per action. A reset link's page sends two: one on load
// and one with the password.
//
//   links_check.mjs [public folder]
//
// Default: target/dx/zite/release/web/public in this checkout. It has to be a release build, whose
// pages call https://api.zwipe.net. The folder is served through zite/functions by `wrangler pages
// dev`, at the version deploy-zite.yml deploys with, without a Cloudflare login. Every API request
// is answered here and none reaches the API. Nothing else leaves this machine either: the card art,
// fonts and styles a page takes from other hosts are refused, and any other request to one fails
// the check.
//
// Env: CHROME, the browser binary (found on its own otherwise). Needs Node 22 or later.
import { execFileSync, spawn } from "node:child_process";
import { randomBytes, randomUUID } from "node:crypto";
import { cpSync, existsSync, mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { createServer } from "node:net";
import { homedir, tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const API = "https://api.zwipe.net";
const LIMIT = 150_000; // the whole run; past it everything is killed and the check fails
const SERVER_LIMIT = 90_000; // wrangler's download and start
const SEND_LIMIT = 20_000; // a page's load up to its request
const SETTLE = 2_000; // after the last request a page owes, for one too many to show

// What a page may ask another host for. It is refused, and the page still has to work.
const DECORATION = ["Image", "Stylesheet", "Font", "Media"];

const root = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const folder = resolve(process.argv[2] ?? join(root, "target/dx/zite/release/web/public"));
const tmp = mkdtempSync(join(tmpdir(), "zwipe-links-"));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const started = Date.now();

// Every process started here leads its own group, so stopping the group stops its helpers too.
const children = [];
const start = (command, args, options) => {
  const child = spawn(command, args, { ...options, detached: true });
  child.on("error", (e) => finish(`${command} didn't start: ${e.message}`));
  children.push(child);
  return child;
};
const signalAll = (signal) => {
  for (const { pid } of children) {
    try {
      process.kill(-pid, signal);
    } catch {
      // Already gone, or it never started.
    }
  }
};
const anyAlive = () =>
  children.some(({ pid }) => {
    try {
      return process.kill(-pid, 0);
    } catch {
      return false;
    }
  });
// The one way out: stops everything, says why when there is a reason, and exits.
let finishing = false;
async function finish(problem) {
  if (finishing) return;
  finishing = true;
  signalAll("SIGTERM");
  for (let i = 0; i < 30 && anyAlive(); i++) await sleep(100);
  signalAll("SIGKILL");
  try {
    rmSync(tmp, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  } catch {
    // A helper still finishing a write can hold it a moment; a leftover temp folder is harmless.
  }
  if (problem) console.error(`links_check: ${problem}`);
  process.exit(problem ? 1 : 0);
}
setTimeout(() => finish(`stopped after ${LIMIT / 1000}s`), LIMIT);
for (const signal of ["SIGINT", "SIGTERM", "SIGHUP"]) process.on(signal, () => finish(`stopped by ${signal}`));
process.on("uncaughtException", (e) => finish(e.stack));
process.on("unhandledRejection", (e) => finish(e?.stack ?? String(e)));

const token = () => randomBytes(32).toString("hex");
const auth = (path, body) => `POST /api/auth/${path} ${JSON.stringify(body)}`;
const verify = token();
const confirm = token();
const reset = token();
const user = randomUUID();
const tag = token();
const password = `Links-${randomBytes(9).toString("hex")}!x`;
// `sends` is every API request the page may make, in order. `act` runs once the first
// `beforeAct` of them are in.
const links = [
  { name: "verify", path: `/verify/${verify}`, shell: "verify/_shell", sends: [auth("verify-email", { token: verify })] },
  {
    name: "confirm email",
    path: `/confirm-email/${confirm}`,
    shell: "confirm-email/_shell",
    sends: [auth("confirm-email-change", { token: confirm })],
  },
  {
    name: "reset",
    path: `/reset/${reset}`,
    shell: "reset/_shell",
    sends: [
      auth("reset-password/check", { token: reset }),
      auth("reset-password", { new_password: password, token: reset }),
    ],
    beforeAct: 1,
    act: submitPassword,
  },
  {
    name: "unsubscribe",
    path: `/unsubscribe/${user}/${tag}`,
    shell: "unsubscribe/_shell/_shell",
    sends: [`POST /api/email/unsubscribe?u=${user}&t=${tag}`],
    beforeAct: 0,
    act: pressUnsubscribe,
  },
];

// The browser: CHROME, else Chrome on a Mac; on Linux the first of Chrome or Chromium on the
// PATH, else the newest Chromium Playwright downloaded.
function findChrome() {
  if (process.env.CHROME) return process.env.CHROME;
  if (process.platform === "darwin") return "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
  for (const name of ["google-chrome", "google-chrome-stable", "chromium", "chromium-browser"]) {
    try {
      return execFileSync("which", [name], { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }).trim();
    } catch {
      // Not on the PATH; try the next.
    }
  }
  const cache = join(homedir(), ".cache", "ms-playwright");
  const builds = existsSync(cache) ? readdirSync(cache).filter((d) => /^chromium-\d+$/.test(d)).sort().reverse() : [];
  return builds.map((d) => join(cache, d, "chrome-linux64", "chrome")).find(existsSync) ?? "google-chrome";
}

const freePort = () =>
  new Promise((done, fail) => {
    const probe = createServer().once("error", fail);
    probe.listen(0, "127.0.0.1", () => {
      const { port } = probe.address();
      probe.close(() => done(port));
    });
  });

// Serves the folder as Cloudflare Pages does and returns its origin once it answers.
async function serve() {
  const workflow = readFileSync(join(root, ".github/workflows/deploy-zite.yml"), "utf8");
  const wrangler = workflow.match(/wrangler@\d+\.\d+\.\d+/)?.[0];
  if (!wrangler) return finish("deploy-zite.yml pins no wrangler version");
  // wrangler takes the functions from the folder it runs in and writes its state there, so it
  // gets a copy of them outside the checkout.
  cpSync(join(root, "zite/functions"), join(tmp, "functions"), { recursive: true });
  const env = { ...process.env, XDG_CONFIG_HOME: join(tmp, "config"), WRANGLER_SEND_METRICS: "false", CI: "true" };
  // Off: wrangler otherwise asks Cloudflare for a sample of a request's location data.
  env.CLOUDFLARE_CF_FETCH_ENABLED = "false";
  delete env.CLOUDFLARE_API_TOKEN;
  delete env.CLOUDFLARE_ACCOUNT_ID;
  const port = await freePort();
  const args = ["--yes", wrangler, "pages", "dev", folder, "--ip", "127.0.0.1", "--port", String(port)];
  const server = start("npx", [...args, "--compatibility-date", "2026-01-01"], {
    cwd: tmp,
    env,
    stdio: ["ignore", "pipe", "pipe"],
  });
  let said = "";
  for (const stream of [server.stdout, server.stderr]) stream.on("data", (d) => (said = (said + d).slice(-4000)));
  server.on("exit", (code) => finish(`${wrangler} stopped (exit ${code}):\n${said}`));
  const origin = `http://127.0.0.1:${port}`;
  for (const end = Date.now() + SERVER_LIMIT; Date.now() < end; await sleep(200)) {
    try {
      const answer = await fetch(`${origin}/robots.txt`, { signal: AbortSignal.timeout(5000) });
      if (answer.ok) return origin;
    } catch {
      // Not up yet.
    }
  }
  return finish(`${wrangler} didn't serve the site within ${SERVER_LIMIT / 1000}s:\n${said}`);
}

// Starts Chrome and returns `send(method, params, session)` and `listen(session, handler)`. It
// talks over a pipe, so there is no port to clash and Chrome quits if this script dies.
function openChrome() {
  const chrome = start(
    findChrome(),
    [
      "--headless=new",
      "--no-first-run",
      // Ubuntu 24.04 and later keep Chrome's sandbox from starting; it only opens the local site.
      ...(process.platform === "linux" ? ["--no-sandbox", "--disable-dev-shm-usage"] : []),
      // Nothing but this machine resolves, for whatever the page handler below doesn't see.
      "--host-resolver-rules=MAP * ~NOTFOUND , EXCLUDE 127.0.0.1",
      `--user-data-dir=${join(tmp, "profile")}`,
      "--remote-debugging-pipe",
      "about:blank",
    ],
    { stdio: ["ignore", "ignore", "ignore", "pipe", "pipe"] },
  );
  chrome.on("exit", (code) => finish(`Chrome stopped (exit ${code})`));
  const [, , , input, output] = chrome.stdio;
  input.on("error", () => {}); // a write after Chrome is gone; its exit says so
  const waiting = new Map();
  const handlers = new Map();
  let id = 0;
  let buffer = "";
  output.setEncoding("utf8");
  output.on("data", (data) => {
    const messages = (buffer + data).split("\0");
    buffer = messages.pop();
    for (const text of messages) {
      const message = JSON.parse(text);
      if (!message.id) {
        handlers.get(message.sessionId)?.(message.method, message.params);
        continue;
      }
      const { done, fail } = waiting.get(message.id);
      waiting.delete(message.id);
      if (message.error) fail(new Error(message.error.message));
      else done(message.result);
    }
  });
  const send = (method, params = {}, sessionId) =>
    new Promise((done, fail) => {
      waiting.set(++id, { done, fail });
      input.write(`${JSON.stringify({ id, method, params, sessionId })}\0`);
    });
  return { send, listen: (session, handler) => handlers.set(session, handler) };
}

// What a request sent, as `links` writes it: the query as it is, a body's fields by name. A body
// the API wouldn't read as JSON says so.
function describe(request) {
  const { pathname, search } = new URL(request.url);
  const start = `${request.method} ${pathname}${search}`;
  if (!request.postData) return start;
  const type = Object.entries(request.headers).find(([name]) => name.toLowerCase() === "content-type")?.[1];
  const as = /^application\/json\b/i.test(type ?? "") ? "" : ` sent as ${type ?? "no content type"}`;
  try {
    const body = JSON.parse(request.postData);
    return `${start} ${JSON.stringify(Object.fromEntries(Object.entries(body).sort()))}${as}`;
  } catch {
    return `${start} a body that isn't JSON${as}`;
  }
}

// Opens one link in a browser context of its own and returns what was wrong with it.
async function check(link, origin, chrome) {
  const { browserContextId } = await chrome.send("Target.createBrowserContext");
  const { targetId } = await chrome.send("Target.createTarget", { url: "about:blank", browserContextId });
  const { sessionId } = await chrome.send("Target.attachToTarget", { targetId, flatten: true });
  const send = (method, params) => chrome.send(method, params, sessionId);
  const sent = [];
  const problems = [];
  let status;
  const cors = Object.entries({
    "access-control-allow-origin": origin,
    "access-control-allow-headers": "content-type, authorization, x-client-version, x-client-platform",
    "access-control-allow-methods": "GET, POST",
    "content-type": "application/json",
  }).map(([name, value]) => ({ name, value }));
  const answer = ({ requestId, request, resourceType }) => {
    const from = new URL(request.url).origin;
    if (from === origin) return send("Fetch.continueRequest", { requestId });
    if (from !== API) {
      if (!DECORATION.includes(resourceType)) {
        problems.push(`asked for ${request.url}, which is neither the site nor the API`);
      }
      return send("Fetch.failRequest", { requestId, errorReason: "BlockedByClient" });
    }
    if (request.method === "OPTIONS") {
      return send("Fetch.fulfillRequest", { requestId, responseCode: 204, responseHeaders: cors });
    }
    sent.push(describe(request));
    const body = Buffer.from("null").toString("base64");
    return send("Fetch.fulfillRequest", { requestId, responseCode: 200, responseHeaders: cors, body });
  };
  chrome.listen(sessionId, (method, params) => {
    // A request its page dropped has no one left to answer, so a refused answer is no problem.
    if (method === "Fetch.requestPaused") answer(params).catch(() => {});
    if (method === "Network.responseReceived" && params.type === "Document") status ??= params.response.status;
    if (method === "Runtime.exceptionThrown") {
      const { text, exception } = params.exceptionDetails;
      problems.push(`threw: ${(exception?.description ?? text).split("\n")[0]}`);
    }
  });
  await send("Network.enable");
  await send("Runtime.enable");
  await send("Fetch.enable", { patterns: [{ urlPattern: "*" }] });
  await send("Page.navigate", { url: origin + link.path });

  const end = Date.now() + SEND_LIMIT;
  const until = async (count) => {
    while (sent.length < count && Date.now() < end) await sleep(50);
    return sent.length >= count;
  };
  if (link.act && (await until(link.beforeAct))) {
    // The request the action sends is the link's last one.
    const route = (request) => request.split(/[ ?]/, 2).join(" ");
    const page = { send, end, hasSent: () => sent.some((r) => route(r) === route(link.sends.at(-1))) };
    const problem = await link.act(page);
    if (problem) problems.push(problem);
  }
  await until(link.sends.length);
  await sleep(SETTLE);
  if (status !== 200) problems.push(`answered ${status ?? "nothing"}, not 200`);
  if (sent.join("\n") !== link.sends.join("\n")) {
    const list = (requests) => requests.map((r) => `\n      ${r}`).join("") || " nothing";
    problems.push(`should send:${list(link.sends)}\n    sent:${list(sent)}`);
  }
  await chrome.send("Target.disposeBrowserContext", { browserContextId });
  return problems;
}

const evaluate = async (page, expression) =>
  (await page.send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true })).result.value;
// Presses the first enabled button that matches, with a real mouse click, and says if it did.
async function press(page, selector) {
  const at = await evaluate(
    page,
    `(() => {
      const button = document.querySelector(${JSON.stringify(selector)});
      if (!button || button.disabled) return null;
      button.scrollIntoView({ block: "center", behavior: "instant" });
      const r = button.getBoundingClientRect();
      return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
    })()`,
  );
  if (!at) return false;
  for (const type of ["mousePressed", "mouseReleased"]) {
    await page.send("Input.dispatchMouseEvent", { type, ...at, button: "left", clickCount: 1 });
  }
  return true;
}
// Presses it until the page sends. Before the app is up a press does nothing, so it takes
// another; once one lands the button is disabled or gone, so a second can't send again.
async function pressUntilSent(page, selector) {
  let pressed = false;
  while (!page.hasSent() && Date.now() < page.end) {
    pressed = (await press(page, selector)) || pressed;
    // Timed by the page, so a busy one has caught up with the press first.
    await evaluate(page, "new Promise((r) => setTimeout(r, 500))");
  }
  return pressed ? undefined : `has no enabled button at ${selector}`;
}
async function submitPassword(page) {
  for (const id of ["reset-password", "reset-confirm"]) {
    const found = await evaluate(page, `(() => { const i = document.getElementById("${id}"); i?.focus(); return !!i; })()`);
    if (!found) return `has no #${id} field`;
    await page.send("Input.insertText", { text: password });
  }
  return pressUntilSent(page, "#reset-form button[type=submit]");
}
function pressUnsubscribe(page) {
  return pressUntilSent(page, "#content button.btn-primary");
}

const missing = links.filter((link) => !existsSync(join(folder, link.shell, "index.html")));
if (!existsSync(folder)) await finish(`no folder at ${folder}`);
if (missing.length > 0) await finish(`${folder} has no page at ${missing.map((l) => l.shell).join(", ")}`);
const origin = await serve();
const chrome = openChrome();
let failed = 0;
for (const link of links) {
  const problems = await check(link, origin, chrome);
  if (problems.length > 0) failed++;
  console.log(problems.length > 0 ? `FAIL ${link.name}` : `ok   ${link.name}`);
  for (const problem of problems) console.log(`    ${problem}`);
}
console.log(`${((Date.now() - started) / 1000).toFixed(1)}s`);
await finish(failed > 0 ? `${failed} of ${links.length} links are broken` : undefined);
