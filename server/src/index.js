// The meeting place for Gyre. Somebody signs in with a mail address, and their devices hear of each other here.
// What this server cannot do, on purpose: read a file, see a file name, or link two devices. A new device only waits here
// until one that is already in says yes, and that yes is given from device to device.
// It keeps no mail address, only a keyed hash of it.

const LASTS = 10 * 60_000; // how long a code works
const TRIES = 5; // wrong codes before it stops working
const MOST = 40; // devices of one person
const WAITING = 4; // devices of one person that wait for a yes
const SKEW = 5 * 60_000; // how far the clock of a PC may be off
const FORGET = 730 * 86_400_000; // an account nobody used for two years goes away

class No extends Error {
  constructor(status, code, extra) {
    super(code);
    Object.assign(this, { status, code, extra });
  }
}

const enc = new TextEncoder();
const hex = (b) => [...new Uint8Array(b)].map((x) => x.toString(16).padStart(2, "0")).join("");
const bytes = (h) => Uint8Array.from(h.match(/../g) ?? [], (x) => parseInt(x, 16));
const unbase64 = (t) => Uint8Array.from(atob(t), (c) => c.charCodeAt(0));

async function keyed(env, what, text) {
  if (!env.SECRET || env.SECRET.length < 32) throw new No(500, "not set up");
  const k = await crypto.subtle.importKey("raw", enc.encode(env.SECRET), { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
  return hex(await crypto.subtle.sign("HMAC", k, enc.encode(`${what}\n${text}`)));
}

async function signed(id, text, sig) {
  if (!/^[0-9a-f]{64}$/.test(id ?? "")) return false;
  try {
    const k = await crypto.subtle.importKey("raw", bytes(id), "Ed25519", false, ["verify"]);
    return await crypto.subtle.verify("Ed25519", k, unbase64(sig), enc.encode(text));
  } catch {
    return false;
  }
}

/** The card of a device, signed by itself, with nothing else in it. */
async function card(c) {
  const ok = c && typeof c.name === "string" && c.name.length > 0 && c.name.length <= 80 && typeof c.kind === "string" && c.kind.length < 20 && Number.isSafeInteger(c.at) && typeof c.sig === "string" && c.sig.length < 120;
  if (!ok || !(await signed(c.id, JSON.stringify(["gyre card", c.id, c.name, c.kind, c.at]), c.sig))) throw new No(400, "bad card");
  return { id: c.id, name: c.name, kind: c.kind, at: c.at, sig: c.sig };
}

function address(t) {
  const m = String(t ?? "").trim().toLowerCase();
  if (m.length > 200 || !/^[^\s@"<>(),;:\\[\]]+@[^\s@"<>(),;:\\[\]]+\.[a-z0-9-]{2,}$/.test(m)) throw new No(400, "bad mail");
  return m;
}

/** Where somebody comes from. One connection has a whole street of IPv6 addresses, so only the street counts. */
export function place(ip) {
  if (!ip?.includes(":")) return ip || "here";
  const [a, b] = ip.split("::");
  const left = a ? a.split(":") : [];
  const right = b ? b.split(":") : [];
  const all = ip.includes("::") ? [...left, ...Array(Math.max(0, 8 - left.length - right.length)).fill("0"), ...right] : left;
  return all.slice(0, 4).map((x) => x.replace(/^0+(?=.)/, "").toLowerCase()).join(":");
}

/** Not more than `most` in this time, for this person or this place. */
async function brake(env, who, most, within) {
  const now = Date.now();
  const { n } = await env.DB.prepare("SELECT COUNT(*) AS n FROM sent WHERE who = ? AND at > ?").bind(who, now - within).first();
  if (n >= most) throw new No(429, "too many");
}

// ---------- the mail ----------

const WORDS = {
  en: { subject: (c) => `${c} is your Gyre code`, hi: "Your code for Gyre", how: "Type it in Gyre. It works once, for ten minutes.", not: "If you did not ask for it, you can ignore this mail. Nobody gets to your devices with this code alone." },
  fr: { subject: (c) => `${c} est votre code Gyre`, hi: "Votre code pour Gyre", how: "Tapez-le dans Gyre. Il marche une seule fois, pendant dix minutes.", not: "Si vous n'avez rien demandé, ignorez ce mail. Ce code seul ne donne accès à aucun de vos appareils." },
};

export function letter(code, lang) {
  const w = WORDS[lang] ?? WORDS.en;
  const c = `${code.slice(0, 3)} ${code.slice(3)}`;
  return {
    subject: w.subject(c),
    text: `${w.hi}: ${c}\n\n${w.how}\n\n${w.not}\n`,
    html: `<!doctype html><html lang="${lang in WORDS ? lang : "en"}"><body style="margin:0;background:#f4f4f6"><table role="presentation" width="100%" cellpadding="0" cellspacing="0"><tr><td align="center" style="padding:40px 16px"><table role="presentation" width="440" cellpadding="0" cellspacing="0" style="max-width:440px;width:100%;background:#0c0c10;border-radius:20px"><tr><td style="padding:36px 36px 32px;font-family:Segoe UI,Helvetica,Arial,sans-serif;color:#f3f1f2"><p style="margin:0 0 18px;font-size:17px;font-weight:600">${w.hi}</p><p style="margin:0 0 22px;font-size:38px;font-weight:700;letter-spacing:6px;color:#ffffff">${c}</p><p style="margin:0 0 14px;font-size:15px;line-height:22px">${w.how}</p><p style="margin:0;font-size:13px;line-height:20px;color:#b3b0b4">${w.not}</p></td></tr></table></td></tr></table></body></html>`,
  };
}

async function post(env, to, code, lang) {
  const m = letter(code, lang);
  if (env.DEV === "yes") return console.log(`mail to ${to}: ${code}`);
  const from = env.FROM ?? "Gyre <code@gyre.rip>";
  // pasted by hand in the dashboard, so another name and marks around it are fine
  const key = (env.RESEND_KEY ?? env.RESEND_API ?? "").replace(/^["'\s]+|["'\s]+$/g, "");
  if (key) {
    const r = await fetch("https://api.resend.com/emails", { method: "POST", headers: { authorization: `Bearer ${key}`, "content-type": "application/json" }, body: JSON.stringify({ from, to: [to], ...m }) });
    if (!r.ok) {
      console.error("resend", r.status, (await r.text()).slice(0, 300));
      throw new No(502, "mail failed");
    }
    return;
  }
  if (!env.EMAIL) throw new No(500, "not set up");
  const [, name, email] = from.match(/^(.*?)\s*<(.+)>$/) ?? [, "Gyre", from];
  try {
    await env.EMAIL.send({ to, from: { email, name }, ...m });
  } catch (e) {
    console.error("mail", e.code, e.message);
    throw new No(502, "mail failed");
  }
}

// ---------- what a device can ask ----------

const rows = async (env, mail) => (await env.DB.prepare("SELECT id, card, state FROM devices WHERE mail = ? ORDER BY at").bind(mail).all()).results;
const read = (r) => ({ ...JSON.parse(r.card), state: r.state });

/** What this device may know: one that waits hears who can say yes, one that is in hears of everybody. */
async function told(env, me) {
  const all = await rows(env, me.mail);
  return { state: me.state, devices: all.filter((r) => r.id !== me.id && (me.state === "in" || r.state === "in")).map(read) };
}

const put = (env, c, mail, state) =>
  env.DB.prepare("INSERT INTO devices (id, mail, card, state, at) VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (id) DO UPDATE SET mail = ?2, card = ?3, state = ?4, at = ?5").bind(c.id, mail, JSON.stringify(c), state, Date.now());

const ASK = {
  /** A mail with a code. The answer is the same whether somebody has this address here or not. */
  async code(env, b, { from: at }) {
    const to = address(b.mail);
    const mail = await keyed(env, "mail", to);
    const from = await keyed(env, "place", at);
    await brake(env, mail, 1, 40_000);
    await brake(env, mail, 6, 3_600_000);
    await brake(env, from, 12, 3_600_000);
    // the plan of the mail service has an end, and it should be ours to say so
    await brake(env, "all", Number(env.MAILS_A_DAY ?? 95), 86_400_000);
    const code = String(crypto.getRandomValues(new Uint32Array(1))[0] % 1_000_000).padStart(6, "0");
    const ticket = hex(crypto.getRandomValues(new Uint8Array(16)));
    const now = Date.now();
    await env.DB.batch([
      env.DB.prepare("DELETE FROM codes WHERE mail = ? OR at < ?").bind(mail, now - LASTS),
      env.DB.prepare("INSERT INTO codes (ticket, mail, code, tries, at) VALUES (?, ?, ?, 0, ?)").bind(ticket, mail, await keyed(env, "code", ticket + code), now),
      ...[mail, from, "all"].map((w) => env.DB.prepare("INSERT INTO sent (who, at) VALUES (?, ?)").bind(w, now)),
    ]);
    await post(env, to, code, b.lang);
    return { ticket };
  },

  /** The code from the mail. The first device is in at once, every other one waits for a yes. */
  async enter(env, b, { id }) {
    const c = await card(b.card);
    if (c.id !== id) throw new No(400, "bad card");
    const ticket = String(b.ticket ?? "");
    // counting comes first, so many guesses at the same time do not help
    const row = await env.DB.prepare("UPDATE codes SET tries = tries + 1 WHERE ticket = ? AND at > ? RETURNING mail, code, tries").bind(ticket, Date.now() - LASTS).first();
    if (!row || row.tries > TRIES) throw new No(410, "old code");
    if (row.code !== (await keyed(env, "code", ticket + String(b.code ?? "").replace(/\D/g, "")))) throw new No(403, "wrong code", { left: TRIES - row.tries });
    const all = await rows(env, row.mail);
    const inside = all.filter((r) => r.state === "in");
    const was = all.find((r) => r.id === id);
    const state = inside.length === 0 || was?.state === "in" ? "in" : "waits";
    if (all.length >= MOST && !was) throw new No(409, "too many devices");
    const old = all.filter((r) => r.state === "waits" && r.id !== id).slice(0, -(WAITING - 1) || undefined);
    const drop = all.filter((r) => r.state === "waits" && r.id !== id).length >= WAITING ? old : [];
    await env.DB.batch([
      env.DB.prepare("DELETE FROM codes WHERE ticket = ?").bind(ticket),
      ...drop.map((r) => env.DB.prepare("DELETE FROM devices WHERE id = ?").bind(r.id)),
      env.DB.prepare("INSERT INTO accounts (mail, made, seen) VALUES (?1, ?2, ?2) ON CONFLICT (mail) DO UPDATE SET seen = ?2").bind(row.mail, Date.now()),
      put(env, c, row.mail, state),
    ]);
    return told(env, { id, mail: row.mail, state });
  },

  async me(env, b, { me }) {
    if (b.card) {
      const c = await card(b.card);
      if (c.id === me.id) await env.DB.prepare("UPDATE devices SET card = ? WHERE id = ?").bind(JSON.stringify(c), me.id).run();
    }
    await env.DB.prepare("UPDATE accounts SET seen = ? WHERE mail = ?").bind(Date.now(), me.mail).run();
    return told(env, me);
  },

  /** A device that is in says yes to one that waits, or brings one it was linked with before. */
  async let(env, b, { me }) {
    if (me.state !== "in") throw new No(403, "not in");
    if (b.card) {
      const c = await card(b.card);
      const has = await env.DB.prepare("SELECT mail FROM devices WHERE id = ?").bind(c.id).first();
      if (has && has.mail !== me.mail) throw new No(409, "somebody else's");
      if ((await rows(env, me.mail)).length >= MOST) throw new No(409, "too many devices");
      await put(env, c, me.mail, "in").run();
    } else {
      await env.DB.prepare("UPDATE devices SET state = 'in' WHERE id = ? AND mail = ?").bind(String(b.id), me.mail).run();
    }
    return told(env, me);
  },

  /** Take a device out: itself, or another one when this one is in. */
  async out(env, b, { me }) {
    const id = String(b.id ?? me.id);
    if (id !== me.id && me.state !== "in") throw new No(403, "not in");
    await env.DB.prepare("DELETE FROM devices WHERE id = ? AND mail = ?").bind(id, me.mail).run();
    const left = await rows(env, me.mail);
    if (!left.length) await env.DB.prepare("DELETE FROM accounts WHERE mail = ?").bind(me.mail).run();
    return id === me.id ? { state: "out", devices: [] } : told(env, me);
  },

  /** The old devices are gone, so nobody can say yes. The mail was proven, so this one begins anew, without them. */
  async over(env, b, { me }) {
    await env.DB.batch([env.DB.prepare("DELETE FROM devices WHERE mail = ? AND id <> ?").bind(me.mail, me.id), env.DB.prepare("UPDATE devices SET state = 'in' WHERE id = ?").bind(me.id)]);
    return told(env, { ...me, state: "in" });
  },

  /** Everything about this person goes. */
  async end(env, b, { me }) {
    if (me.state !== "in") throw new No(403, "not in");
    await env.DB.batch([env.DB.prepare("DELETE FROM devices WHERE mail = ?").bind(me.mail), env.DB.prepare("DELETE FROM codes WHERE mail = ?").bind(me.mail), env.DB.prepare("DELETE FROM accounts WHERE mail = ?").bind(me.mail)]);
    return { state: "out", devices: [] };
  },
};

async function answer(req, env) {
  const url = new URL(req.url);
  if (req.method === "GET") return Response.redirect("https://github.com/1nf3rn0TV/gyre", 302);
  const what = url.pathname.match(/^\/v1\/([a-z]+)$/)?.[1];
  if (req.method !== "POST" || !what || !Object.hasOwn(ASK, what)) throw new No(404, "not here");
  const text = await req.text();
  if (text.length > 8000) throw new No(413, "too long");
  let b;
  try {
    b = JSON.parse(text || "{}");
  } catch {
    throw new No(400, "bad request");
  }
  if (!b || typeof b !== "object") throw new No(400, "bad request");
  const with_ = { from: place(req.headers.get("cf-connecting-ip")) };
  if (what !== "code") {
    const [id, at, sig] = ["gyre-id", "gyre-at", "gyre-sig"].map((h) => req.headers.get(h) ?? "");
    // a PC whose clock is wrong hears the time, and asks again with it
    if (!(Math.abs(Date.now() - Number(at)) < SKEW)) throw new No(409, "clock", { now: Date.now() });
    if (!(await signed(id, `gyre ask\n${what}\n${at}\n${text}`, sig))) throw new No(401, "bad signature");
    with_.id = id;
    if (what !== "enter") {
      with_.me = await env.DB.prepare("SELECT id, mail, state FROM devices WHERE id = ?").bind(id).first();
      if (!with_.me) throw new No(404, "signed out");
    }
  }
  return Response.json(await ASK[what](env, b, with_));
}

export default {
  async fetch(req, env) {
    try {
      return await answer(req, env);
    } catch (e) {
      if (e instanceof No) return Response.json({ why: e.code, ...e.extra }, { status: e.status });
      console.error(e.stack ?? e);
      return Response.json({ why: "broken" }, { status: 500 });
    }
  },
  /** Once a day: what is old goes. */
  async scheduled(_, env) {
    const now = Date.now();
    await env.DB.batch([
      env.DB.prepare("DELETE FROM sent WHERE at < ?").bind(now - 86_400_000),
      env.DB.prepare("DELETE FROM codes WHERE at < ?").bind(now - LASTS),
      env.DB.prepare("DELETE FROM devices WHERE state = 'waits' AND at < ?").bind(now - 7 * 86_400_000),
      env.DB.prepare("DELETE FROM devices WHERE mail IN (SELECT mail FROM accounts WHERE seen < ?)").bind(now - FORGET),
      env.DB.prepare("DELETE FROM accounts WHERE seen < ?").bind(now - FORGET),
    ]);
  },
};
