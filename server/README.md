# The sign-in server

Gyre's Devices page can sign in with a mail address. This small Cloudflare Worker is what it talks to, at `https://id.gyre.rip`.

It is a meeting place, not a storage place:

- It knows which devices belong together: their names, kinds and public keys.
- It keeps no mail address, only a keyed hash of it. The address is in memory for the moment the mail goes out, and the mail service sees it to deliver the mail.
- Files, file names and texts never go through it. They go from PC to PC, encrypted.
- It cannot link two devices. A new one waits until a device that is already in says yes, and that yes goes from device to device. Somebody who can read your mail, or who runs this server, still does not get in.
- An account nobody used for two years is deleted.

## Try it on this PC

```sh
npm install
npm test
npm run dev
```

`npm run dev` prints the mails instead of sending them. A debug build of Gyre uses it with `GYRE_ID=http://127.0.0.1:8787`.

## Put it online

You need a domain on Cloudflare and a free account at [Resend](https://resend.com), which sends 3,000 mails a month and 100 a day.

1. **Mail.** In Resend, open Domains, choose Add domain and enter `gyre.rip`. Press **Sign in to Cloudflare**: it adds the DNS records by itself. Wait until the domain says Verified. Then open API keys and create one with the permission Sending access.
2. **Sign in.** In this folder run `npx wrangler login` and allow it in the browser.
3. **Database.** Run `npx wrangler d1 create gyre-id`. It prints a `database_id`. Put it in `wrangler.toml`.
4. **Online.** Run `npm run deploy`. This makes the tables, the Worker and the address `id.gyre.rip`.
5. **Secrets.** Run `npx wrangler secret put RESEND_KEY` and paste the key from step 1. Then run `npx wrangler secret put SECRET` and paste a long random text, for example from `node -p "crypto.randomBytes(32).toString('hex')"`.

`SECRET` is what turns addresses into hashes. Keep a copy in your password manager. With another one, everybody has to sign in again.

To see that it works, open Gyre, go to Devices and sign in.

Without Resend: on the paid plan of Workers, Cloudflare sends mails itself. Turn on Email Sending for the domain, take the comment signs off `send_email` in `wrangler.toml`, and leave `RESEND_KEY` out.
