# circle-search

Circle to Search for the Linux desktop. Press a shortcut, the screen freezes, circle whatever you're curious about and pick what to do with it:

- **Lens** - search the selection with Google Lens
- **Zapytaj AI** - ask Claude about it, the answer streams in and you can ask follow-up questions
- **Tekst** - OCR, the text goes straight to the clipboard
- **QR** - read a QR code (with a button to open it if it's a link)

I got used to Circle to Search on my phone and couldn't find anything that works like it on Linux, so I wrote one for my desktop (COSMIC on Pop!_OS).

## How it works

- `cosmic-screenshot` grabs all outputs at once, the PNG is loaded and deleted right away
- every monitor gets a full-screen layer-shell window (GTK 4 + gtk4-layer-shell) with the frozen, dimmed screenshot
- you draw a loop (or just drag a rectangle), the selection is cut out of the screenshot
- **Lens** has no public API. Uploading with curl doesn't work (the results page is tied to the session that uploaded the image), so the app writes a small HTML page that submits the image to `lens.google.com` from your browser
- **Zapytaj AI** runs [Claude Code](https://docs.anthropic.com/en/docs/claude-code) in print mode (`claude -p --output-format stream-json`) and shows the answer as it comes
- **Tekst** uses tesseract (Polish + English), **QR** is decoded in-process with [rqrr](https://crates.io/crates/rqrr)

## Requirements

- COSMIC desktop (only the screenshot part is COSMIC specific, the overlay works on any compositor with layer-shell)
- GTK 4.14+ and [gtk4-layer-shell](https://github.com/wmww/gtk4-layer-shell) 1.0+
- Rust 1.88+ (the repo pins 1.95 in `rust-toolchain.toml`)
- `tesseract-ocr`, `tesseract-ocr-pol`, `wl-clipboard`
- optional: Claude Code installed and logged in, for "Zapytaj AI"

On Pop!_OS / Ubuntu:

```bash
sudo apt install libgtk-4-dev tesseract-ocr tesseract-ocr-pol tesseract-ocr-eng wl-clipboard
```

gtk4-layer-shell isn't packaged on Ubuntu 24.04 / Pop!_OS, so build it from source (meson + ninja, takes a minute). Arch has it in the repos as `gtk4-layer-shell`.

## Build

```bash
cargo build --release
install -Dm755 target/release/circle-search ~/.local/bin/circle-search
```

If gtk4-layer-shell is installed somewhere non-standard (e.g. `~/.local`), point `PKG_CONFIG_PATH` at its `pkgconfig` dir for the build and `LD_LIBRARY_PATH` at the lib dir when running.

## Shortcut

COSMIC Settings → Keyboard → Keyboard shortcuts → Custom shortcuts, add a command `circle-search`. Or put it in `~/.config/cosmic/com.system76.CosmicSettings.Shortcuts/v1/custom`:

```ron
{
    (modifiers: [Super, Shift], key: "s"): Spawn("/home/<you>/.local/bin/circle-search"),
}
```

## Usage

- draw around something - the panel shows up under the selection
- draw again to start over
- type in the field and press Enter to ask about the selection, next questions continue the same conversation
- `Esc` (or the shortcut again) closes it

## Notes

- The UI is in Polish for now.
- The selection is kept in `~/.cache/circle-search/selection.png` until the next one, the Lens page in `/tmp/circle-search-$USER/`. Sandboxed browsers (Flatpak) can see `/tmp` but not `~/.cache`.
- Lens sends the selection to Google and Zapytaj AI to Anthropic. Tekst and QR work offline.
- Debug builds read `CIRCLE_SEARCH_SELECT="screen,x,y,w,h[,action]"` (e.g. `0,100,100,400,300,text`) and make a selection on start, handy for testing without a mouse.

## License

MIT
