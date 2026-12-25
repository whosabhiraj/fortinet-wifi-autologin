// Wi-Fi auto-login for Scriptable (iOS)
// icon-color: green; icon-glyph: wifi;
//
// Run it from a widget tap, a Shortcuts automation, or the Scriptable app.

const USERNAME = "YOUR_ID_HERE";
const PASSWORD = "YOUR_PASSWORD_HERE";

const PROBE_URL = "http://detectportal.firefox.com/success.txt";
const FALLBACK_PORTAL_URL = "https://YOUR_PORTAL_HOST:PORT/fgtauth";
const PROBE_TIMEOUT = 5;
const PORTAL_TIMEOUT = 10;
const LOG_FILE = "wifi-login-log.json";

const USER_FIELD_NAMES = ["username", "user", "uname", "userid", "login", "email", "ft_un"];
const PASS_FIELD_NAMES = ["password", "pass", "passwd", "ft_pd"];

// Scriptable persists this file in its local Documents folder on the iPhone.
// Entries contain outcome and timestamp only; credentials and portal data are never logged.
function logOutcome(outcome, message) {
  const fm = FileManager.local();
  const path = fm.joinPath(fm.documentsDirectory(), LOG_FILE);
  let entries = [];
  try {
    if (fm.fileExists(path)) entries = JSON.parse(fm.readString(path));
  } catch (e) {
    entries = [];
  }
  entries.push({ time: new Date().toISOString(), outcome, message });
  // Keep a rolling history so repeated triggers do not grow storage indefinitely.
  if (entries.length > 1000) entries = entries.slice(-1000);
  fm.writeString(path, JSON.stringify(entries, null, 2));
}

// ---------- helpers ----------

const sleep = (ms) => new Promise((resolve) => Timer.schedule(ms, false, resolve));

function decodeEntities(s) {
  return s
    .replace(/&quot;/g, '"')
    .replace(/&#39;|&apos;/g, "'")
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">")
    .replace(/&amp;/g, "&");
}

function attr(tag, name) {
  const re = new RegExp("(?:^|\\s)" + name + "\\s*=\\s*(?:\"([^\"]*)\"|'([^']*)'|([^\\s>]+))", "i");
  const m = tag.match(re);
  return m ? m[1] ?? m[2] ?? m[3] : null;
}

function resolveUrl(base, rel) {
  if (/^https?:\/\//i.test(rel)) return rel;
  const m = base.match(/^(https?:\/\/[^\/?#]+)([^?#]*)/i);
  if (!m) throw new Error("Bad base URL: " + base);
  const origin = m[1];
  const path = m[2] || "/";
  if (rel.startsWith("//")) return base.split(":")[0] + ":" + rel;
  if (rel.startsWith("/")) return origin + rel;
  if (rel.startsWith("?")) return origin + path + rel;
  return origin + path.replace(/[^\/]*$/, "") + rel;
}

// ---------- network ----------

async function isOnline() {
  try {
    const req = new Request(PROBE_URL);
    req.timeoutInterval = PROBE_TIMEOUT;
    req.onRedirect = () => null; // a redirect means the portal is intercepting
    const body = await req.loadString();
    return req.response.statusCode === 200 && body.trim() === "success";
  } catch (e) {
    return false;
  }
}

async function discoverPortal() {
  let redirectUrl = null;
  const probe = new Request(PROBE_URL);
  probe.timeoutInterval = PORTAL_TIMEOUT;
  probe.onRedirect = (r) => {
    redirectUrl = r.url;
    return null;
  };
  let body = "";
  try {
    body = await probe.loadString();
  } catch (e) {}

  let portalUrl = redirectUrl;
  if (!portalUrl) {
    const m = body.match(/window\.location\s*=\s*["']([^"']+)["']/);
    if (m) portalUrl = resolveUrl(PROBE_URL, decodeEntities(m[1]));
  }
  if (!portalUrl) {
    if (/<form/i.test(body)) return { url: PROBE_URL, html: body };
    portalUrl = FALLBACK_PORTAL_URL;
  }

  const page = new Request(portalUrl);
  page.timeoutInterval = PORTAL_TIMEOUT;
  const html = await page.loadString();
  const finalUrl = (page.response && page.response.url) || portalUrl;
  if (!/<form/i.test(html)) throw new Error("Could not find captive portal login form");
  return { url: finalUrl, html };
}

function parseLoginForm(pageUrl, html) {
  const fm = html.match(/<form\b([^>]*)>([\s\S]*?)<\/form>/i);
  if (!fm) throw new Error("Portal page has no form");

  const action = decodeEntities(attr(fm[1], "action") || pageUrl);
  const actionUrl = resolveUrl(pageUrl, action);

  const hidden = [];
  let userField = null;
  let passField = null;

  for (const m of fm[2].matchAll(/<input\b([^>]*)>/gi)) {
    const name = (attr(m[1], "name") || "").trim();
    if (!name) continue;
    const type = (attr(m[1], "type") || "text").toLowerCase();
    const value = decodeEntities(attr(m[1], "value") || "");
    const lname = name.toLowerCase();

    if (type === "hidden") hidden.push([name, value]);

    if (!passField && (type === "password" || PASS_FIELD_NAMES.includes(lname))) {
      passField = name;
    } else if (!userField && (type === "text" || type === "email" || USER_FIELD_NAMES.includes(lname))) {
      userField = name;
    }
  }

  return {
    actionUrl,
    hidden,
    userField: userField || "username",
    passField: passField || "password",
  };
}

async function login() {
  const portal = await discoverPortal();
  const form = parseLoginForm(portal.url, portal.html);

  const fields = form.hidden
    .filter(([n]) => n !== form.userField && n !== form.passField)
    .concat([
      [form.userField, USERNAME],
      [form.passField, PASSWORD],
    ]);

  const req = new Request(form.actionUrl);
  req.method = "POST";
  req.timeoutInterval = PORTAL_TIMEOUT;
  req.headers = {
    "Content-Type": "application/x-www-form-urlencoded",
    Referer: portal.url,
  };
  req.body = fields.map(([k, v]) => encodeURIComponent(k) + "=" + encodeURIComponent(v)).join("&");
  req.onRedirect = () => null;
  await req.loadString();
}

// ---------- main ----------

async function run() {
  if (await isOnline()) return { ok: true, quiet: true, outcome: "already_connected", msg: "Connected" };

  let lastError = "Login sent, but still offline (wrong creds?)";
  for (let attempt = 1; attempt <= 2; attempt++) {
    try {
      await login();
    } catch (e) {
      lastError = "Login failed: " + (e.message || e);
      continue;
    }
    await sleep(2000); // let the gateway update its rules
    if (await isOnline()) return { ok: true, outcome: "helped", msg: "Logged in, connected" };
    lastError = "Login sent, but still offline (wrong creds?)";
  }
  return { ok: false, outcome: "failed", msg: lastError };
}

function buildWidget(result) {
  const w = new ListWidget();
  w.backgroundColor = new Color(result.ok ? "#A8C3A0" : "#E7A5A5");
  const title = w.addText("Wi-Fi");
  title.font = Font.boldSystemFont(14);
  title.textColor = Color.black();
  w.addSpacer(4);
  const status = w.addText(result.msg);
  status.font = Font.systemFont(12);
  status.textColor = Color.black();
  w.addSpacer();
  const time = w.addText(new Date().toLocaleTimeString());
  time.font = Font.systemFont(10);
  time.textColor = Color.black();
  time.textOpacity = 0.6;
  w.refreshAfterDate = new Date(Date.now() + 15 * 60 * 1000);
  return w;
}

(async () => {
  const result = await run();
  try {
    logOutcome(result.outcome, result.msg);
  } catch (e) {
    console.error("Could not write Wi-Fi log: " + (e.message || e));
  }

  if (config.runsInWidget) {
    Script.setWidget(buildWidget(result));
  } else {
    // Stay silent when nothing needed doing, so app-open triggers don't spam you.
    if (!result.quiet) {
      const n = new Notification();
      n.title = "Wi-Fi";
      n.body = result.msg;
      await n.schedule();
    }
    Script.setShortcutOutput(result.msg);
  }
  Script.complete();
})();
