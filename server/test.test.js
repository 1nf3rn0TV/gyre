// node --test: the whole server against a small stand-in for D1, made of the SQLite that comes with Node
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import { generateKeyPairSync, sign, webcrypto } from "node:crypto";
import server, { letter, place } from "./src/index.js";

globalThis.crypto ??= webcrypto;

function db() {
  const d = new DatabaseSync(":memory:");
  d.exec(readFileSync(new URL("migrations/0001_start.sql", import.meta.url), "utf8"));
  // the SQLite of Node does not count numbered places, D1 does
  const flat = (sql, a) => (/\?\d/.test(sql) ? [sql.replace(/\?\d+/g, "?"), [...sql.matchAll(/\?(\d+)/g)].map((m) => a[m[1] - 1])] : [sql, a]);
  const one = (sql, args = []) => ({
    bind: (...a) => one(...flat(sql, a)),
    first: async () => d.prepare(sql).get(...args) ?? null,
    all: async () => ({ results: d.prepare(sql).all(...args) }),
    run: async () => d.prepare(sql).run(...args),
    now: () => d.prepare(sql).run(...args),
  });
  return { prepare: (s) => one(s), batch: async (v) => v.map((s) => s.now()), raw: d };
}

const mails = [];
console.log = (t) => mails.push(String(t));
const world = () => ({ DB: db(), DEV: "yes", SECRET: "x".repeat(40) });

function device(name, kind = "pc") {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const id = publicKey.export({ format: "der", type: "spki" }).subarray(-32).toString("hex");
  const s = (t) => sign(null, Buffer.from(t), privateKey).toString("base64");
  const at = 1_800_000_000;
  const card = { id, name, kind, at, sig: s(JSON.stringify(["gyre card", id, name, kind, at])) };
  return {
    id, card,
    async ask(env, what, body = {}, { late = 0, by = s } = {}) {
      const text = JSON.stringify(body), now = String(Date.now() + late);
      const r = await server.fetch(new Request(`https://id.gyre.rip/v1/${what}`, { method: "POST", body: text, headers: { "gyre-id": id, "gyre-at": now, "gyre-sig": by(`gyre ask\n${what}\n${now}\n${text}`), "cf-connecting-ip": "10.0.0.1" } }), env);
      return { status: r.status, ...(await r.json()) };
    },
  };
}
async function enter(env, d, mail, change = (c) => c) {
  env.DB.raw.exec("DELETE FROM sent");
  const { ticket } = await d.ask(env, "code", { mail });
  return d.ask(env, "enter", { ticket, code: change(mails.at(-1).match(/(\d{6})$/)[1]), card: d.card });
}
const names = (r) => r.devices.map((d) => `${d.name} ${d.state}`);

test("the first is in, the second waits for a yes", async () => {
  const env = world(), [desk, laptop, thief] = [device("Desk"), device("Laptop", "laptop"), device("Thief")];
  let r = await enter(env, desk, "Yume@Example.org ");
  assert.deepEqual([r.state, names(r)], ["in", []]);
  r = await enter(env, laptop, "yume@example.org");
  assert.deepEqual([r.state, names(r)], ["waits", ["Desk in"]]);
  // one that waits can neither say yes nor see others that wait
  assert.equal((await laptop.ask(env, "let", { id: laptop.id })).status, 403);
  assert.equal((await laptop.ask(env, "out", { id: desk.id })).status, 403);
  assert.equal((await laptop.ask(env, "end")).status, 403);
  await enter(env, thief, "yume@example.org");
  assert.deepEqual(names(await thief.ask(env, "me")), ["Desk in"]);
  assert.deepEqual(names(await desk.ask(env, "me")), ["Laptop waits", "Thief waits"]);
  await desk.ask(env, "out", { id: thief.id });
  assert.equal((await thief.ask(env, "me")).why, "signed out");
  assert.deepEqual(names(await desk.ask(env, "let", { id: laptop.id })), ["Laptop in"]);
  assert.equal((await laptop.ask(env, "me")).state, "in");
  // no address anywhere
  const all = ["accounts", "devices", "codes", "sent"].map((t) => JSON.stringify(env.DB.raw.prepare(`SELECT * FROM ${t}`).all())).join();
  assert.ok(!/yume|example/i.test(all));
});

test("the key of the mail service is found under both names", async () => {
  const real = globalThis.fetch, seen = [];
  globalThis.fetch = async (url, o) => (seen.push([url, o.headers.authorization, JSON.parse(o.body).to]), Response.json({ id: "1" }));
  try {
    for (const k of [{ RESEND_KEY: "re_one" }, { RESEND_API: ' "re_one"\n' }]) {
      const env = { ...world(), DEV: undefined, ...k };
      assert.equal((await device("Desk").ask(env, "code", { mail: "yume@example.org" })).status, 200);
    }
    assert.deepEqual(seen, Array(2).fill(["https://api.resend.com/emails", "Bearer re_one", ["yume@example.org"]]));
    assert.equal((await device("Desk").ask({ ...world(), DEV: undefined }, "code", { mail: "yume@example.org" })).why, "not set up");
  } finally {
    globalThis.fetch = real;
  }
});

test("wrong codes, old codes and guessing", async () => {
  const env = world(), d = device("Desk");
  const wrong = await enter(env, d, "a@b.org", (c) => String((Number(c) + 1) % 1e6).padStart(6, "0"));
  assert.deepEqual([wrong.status, wrong.why, wrong.left], [403, "wrong code", 4]);
  env.DB.raw.exec("DELETE FROM sent");
  const { ticket } = await d.ask(env, "code", { mail: "a@b.org" });
  const code = mails.at(-1).match(/(\d{6})$/)[1];
  const bad = String((Number(code) + 1) % 1e6).padStart(6, "0");
  const many = await Promise.all(Array.from({ length: 5 }, () => d.ask(env, "enter", { ticket, code: bad, card: d.card })));
  assert.ok(many.every((r) => r.status === 403));
  assert.equal((await d.ask(env, "enter", { ticket, code, card: d.card })).why, "old code", "the right one is too late now");
  const r = await enter(env, d, "a@b.org");
  assert.equal(r.state, "in");
  env.DB.raw.exec("DELETE FROM sent");
  const t2 = (await d.ask(env, "code", { mail: "a@b.org" })).ticket;
  env.DB.raw.exec("UPDATE codes SET at = at - 700000");
  assert.equal((await d.ask(env, "enter", { ticket: t2, code: mails.at(-1).slice(-6), card: d.card })).status, 410);
});

test("nobody can speak for another device", async () => {
  const env = world(), [d, e] = [device("Desk"), device("Other")];
  await enter(env, d, "a@b.org");
  assert.equal((await d.ask(env, "me", {}, { by: () => Buffer.alloc(64).toString("base64") })).status, 401);
  const late = await d.ask(env, "me", {}, { late: 3_600_000 });
  assert.ok(late.why === "clock" && Math.abs(late.now - Date.now()) < 2000);
  env.DB.raw.exec("DELETE FROM sent");
  const { ticket } = await e.ask(env, "code", { mail: "c@d.org" });
  assert.equal((await e.ask(env, "enter", { ticket, code: mails.at(-1).slice(-6), card: d.card })).why, "bad card");
  assert.equal((await e.ask(env, "enter", { ticket, code: mails.at(-1).slice(-6), card: { ...e.card, name: "Desk" } })).why, "bad card");
  assert.equal((await e.ask(env, "me")).why, "signed out");
  // somebody else's device cannot be pulled in
  await enter(env, e, "c@d.org");
  assert.equal((await d.ask(env, "let", { card: e.card })).status, 409);
});

test("brakes, and addresses that are none", async () => {
  const env = world(), d = device("Desk");
  assert.ok((await d.ask(env, "code", { mail: "a@b.org" })).ticket);
  assert.equal((await d.ask(env, "code", { mail: "a@b.org" })).status, 429);
  for (let i = 0; i < 11; i++) assert.ok((await d.ask(env, "code", { mail: `a${i}@b.org` })).ticket, `mail ${i}`);
  assert.equal((await d.ask(env, "code", { mail: "z@b.org" })).status, 429);
  for (const mail of ["", "a", "a@b", "a b@c.org", "a@b.org,c@d.org", "<a@b.org>", null, "a@b.org\nBcc: x@y.org"]) assert.equal((await d.ask(env, "code", { mail })).status, 400, String(mail));
  assert.equal((await d.ask(env, "toString")).status, 404);
});

test("beginning anew, bringing a linked one, and the end", async () => {
  const env = world(), [a, b, c] = [device("A"), device("B"), device("C")];
  await enter(env, a, "a@b.org");
  assert.deepEqual(names(await a.ask(env, "let", { card: b.card })), ["B in"]);
  await enter(env, c, "a@b.org");
  assert.equal((await c.ask(env, "over")).state, "in");
  assert.deepEqual([(await a.ask(env, "me")).why, (await b.ask(env, "me")).why, names(await c.ask(env, "me"))], ["signed out", "signed out", []]);
  assert.equal((await c.ask(env, "end")).state, "out");
  assert.equal(env.DB.raw.prepare("SELECT (SELECT COUNT(*) FROM accounts) + (SELECT COUNT(*) FROM devices) AS n").get().n, 0);
  // at most four wait, the oldest go
  await enter(env, a, "a@b.org");
  for (let i = 0; i < 6; i++) await enter(env, device(`W${i}`), "a@b.org");
  assert.deepEqual(names(await a.ask(env, "me")), ["W2 waits", "W3 waits", "W4 waits", "W5 waits"]);
  env.DB.raw.exec("UPDATE accounts SET seen = 1");
  await server.scheduled({}, env);
  assert.equal(env.DB.raw.prepare("SELECT COUNT(*) AS n FROM devices").get().n, 0);
});

test("one connection is one place", () => {
  assert.equal(place("2001:db8:0:12::1"), place("2001:0db8:0000:0012:aaaa:bbbb:cccc:dddd"));
  assert.notEqual(place("2001:db8:0:12::1"), place("2001:db8:0:13::1"));
  assert.deepEqual([place("::1"), place("10.0.0.1"), place(null)], ["0:0:0:0", "10.0.0.1", "here"]);
});

test("the mail says what it has to in both languages", () => {
  for (const l of ["en", "fr", "xx", undefined]) {
    const m = letter("482917", l);
    assert.ok(m.subject.startsWith("482 917") && m.text.includes("482 917") && m.html.includes("482 917") && !/undefined/.test(m.html));
  }
  assert.ok(letter("1", "fr").text.includes("Tapez"));
});
