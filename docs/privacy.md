# Privacy

Ordinary conversions, editing, text recognition and built-in AI inference run on your PC. You can use them without an account once the tools are installed.

The browser vectorizer reads the image on your device. It downloads the tracer from the Gyre site and processes the pixels in a local browser worker. The preview, edited palette and exported SVG stay on your device.

## Connections to expect

- **[AI agents](agents.md).** Connecting an app lets it request local file contents, previews and conversions. Results go back to that app and may reach its AI provider. Gyre keeps a local activity list in **Settings > AI agents**. You can clear the list, remove an app or turn off agent access there.

- **Updates and news.** Gyre can check GitHub for versions and fetch news and pictures from the Gyre site automatically. In Settings turn Updates to Off and disable Messages from the maker to stop these checks.
- **Modules and workshop.** Gyre fetches lists, previews, skins, tools and models from the project and their providers. Sharing through a GitHub form makes what you submit public.
- **Downloads and floating links.** The source site and its media hosts receive requests for the link and media. Optional browser cookies may identify your account. SponsorBlock uses an external service when enabled.
- **Translation.** If you configure a translation server, it receives the text. A server outside your PC can retain it.
- **Devices.** Everywhere can contact discovery and relay servers. File transfers between PCs are encrypted, including when relayed. Near restricts discovery to the local network. See [Devices](devices.md).
- **Mail sign-in.** The sign-in service uses the address to send a code through a mail provider. It stores a keyed hash of the address, device names, kinds and public keys. It does not carry the files. Inactive accounts expire after two years.
- **Phone.** Same Wi-Fi serves a page from your PC. Anywhere routes traffic through Cloudflare. A file host receives the file you choose. A cloud folder syncs through your cloud provider. Anyone with a sharing link may be able to open it.

## On your PC

Settings, download history, device information, cached pictures, notes and logs can contain personal details. Review logs before attaching them to a report. A watched folder can move or replace files according to your rule. See [Settings and files](settings.md) and [Uninstall](uninstall.md).

## Website

The site serves static files through Cloudflare or GitHub Pages. Hosts receive normal web requests including your IP address. Skin drafts stay in the browser until you share them.
