# Languages

Gyre follows Windows when it has a matching translation. Open **Settings > General** and choose English or Français to override it. File names and the words you enter stay as written.

## Translate a file

Choose **Translate** on a supported file. Choose the target language and install the model when asked. For a scan, check the text recognition. For a recording, check the transcript. A mistake there also changes the translation.

The built-in model runs locally. If you choose a server such as Ollama, the text goes to that address. See [Privacy](privacy.md).

## Add a language

Use `crates/gyre-app/words/fr.txt` as a guide. Keep the English keys and the same number and order of `{}` placeholders. Register the list in `src/words.rs` in the same crate. Run `cargo test -p gyre-app words` and check long labels in the windows and with a screen reader.
