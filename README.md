# snapture

`snapture` is a native Rust Linux screenshot + annotation MVP built around `egui/eframe` for the editor and `ashpd` for Wayland-friendly screenshot capture through `xdg-desktop-portal`.

## Download and run

The portable executable targets up-to-date x86-64 Arch Linux running GNOME on Wayland.
Version `v0.1.0` requires glibc 2.43 or newer and was tested in a GNOME 51.1
Wayland session with glibc 2.44 and Mesa software rendering.
Download `snapture-vX.Y.Z-arch-x86_64` from **Assets** on the
[latest release](https://github.com/mostafa-fallaha/snapture/releases/latest).
Use the downloaded filename in these commands and run them from the download folder.

```bash
asset=snapture-vX.Y.Z-arch-x86_64
chmod +x "$asset"
"./$asset"
"./$asset" /path/to/image.png
```

Run it with no arguments to capture a region or pass a PNG to open the editor.
The executable includes the OCR models. Snapture uses the session’s GNOME portal
and graphics stack. Choose **Allow** if GNOME asks for screenshot access.
Run the executable with `--licenses` to view its license and third-party notices.

If the release includes a `.sha256` file, save it alongside the executable and
run `sha256sum --check "$asset.sha256"` to verify the download.

## Features

- Save captures in `Pictures/Screenshots/Snapture` and copy them to the clipboard
- Click a native desktop notification to open the corresponding capture in Snapture
- Open an existing local PNG directly in the editor
- Open the current image in an `egui` annotation editor
- Draw freehand pen strokes
- Draw translucent highlight strokes
- Draw rectangles
- Draw circles
- Draw arrows
- Place text annotations
- Select, move, and resize existing annotations
- Select and commit a crop
- Extract text from the whole image or the active crop selection
- Undo and redo annotation and crop actions
- Save the final flattened image to PNG
- Copy the final flattened image to the clipboard
- Use `Ctrl+S` to save and `Ctrl+C` to copy the image
- Keep the base image separate from overlays until export

## Project Layout

```text
.
├── Cargo.toml
├── README.md
├── models
│   ├── text-detection.rten
│   └── text-recognition.rten
└── src
    ├── app.rs
    ├── capture
    │   ├── access.rs
    │   ├── displays.rs
    │   ├── mod.rs
    │   ├── picker.rs
    │   └── portal.rs
    ├── config.rs
    ├── editor
    │   ├── canvas.rs
    │   ├── document.rs
    │   ├── history.rs
    │   └── mod.rs
    ├── error.rs
    ├── main.rs
    ├── model
    │   ├── mod.rs
    │   ├── overlay.rs
    │   └── types.rs
    ├── services
    │   ├── clipboard.rs
    │   ├── ocr.rs
    │   ├── mod.rs
    │   └── save.rs
    ├── tools
    │   ├── arrow.rs
    │   ├── circle.rs
    │   ├── crop.rs
    │   ├── highlighter.rs
    │   ├── mod.rs
    │   ├── pen.rs
    │   ├── rect.rs
    │   └── text.rs
    └── ui
        ├── mod.rs
        ├── toolbar.rs
        └── topbar.rs
```

## Build

```bash
cargo build
```

## Run

```bash
cargo run
```

When the desktop portal returns an image spanning multiple displays and Snapture can match it to the monitor layout, Snapture opens the display under the cursor on X11 or asks you to choose a display on Wayland. If the portal saved the initial desktop screenshot directly in your configured Pictures folder, Snapture moves it into `Screenshots`. Click **Full screen** to capture the whole monitor when Snapture can identify it, or drag over the frozen image and release to capture a region. Press Esc to cancel. Snapture saves the capture under `Screenshots/Snapture` in your configured Pictures folder and copies it to the clipboard. Click the **Screenshot captured** notification to edit that capture in Snapture. You can also dismiss it and paste the screenshot into another app.

Open a local PNG directly:

```bash
cargo run -- /path/to/image.png
```

## Linux desktop integration

- Capture uses the XDG Screenshot portal. Install a portal backend that implements Screenshot for your desktop or compositor. If your desktop asks whether Snapture may take screenshots, choose **Allow** to open the region picker. Desktops that remember this choice open the picker directly on later captures.
- Snapture sends notifications through the freedesktop notification service. The desktop controls banner appearance, notification history, and Do Not Disturb.
- A windowless helper starts on the first capture and serves the clipboard and notification clicks on the session bus. Each click opens the corresponding saved file directly in Snapture, regardless of your default PNG viewer.
- On desktops without notification actions, Snapture sends a passive confirmation. With notifications disabled or unavailable, the saved PNG and clipboard remain available.
- The portable release embeds both OCR models. For a source build, follow the [model setup instructions](models/README.md).
- Use **Choose folder…** in the left toolbar to pick a save directory. **Save PNG** opens the desktop file chooser in that folder with the current filename.
- Clipboard image support depends on the Wayland clipboard stack on the host session.
- Text export uses a system sans font when available and falls back to the bundled font.

## PNG File Association

The repo includes a desktop entry template at `packaging/snapture.desktop` and an installer at `scripts/install-desktop-entry.sh`.

Build Snapture first, then install the desktop entry for your user:

```bash
cargo build --release
./scripts/install-desktop-entry.sh --binary "$(pwd)/target/release/snapture"
```

The installer copies `snapture.desktop` into `~/.local/share/applications/` and registers it as the default handler for `image/png` with `xdg-mime`.

## Arch Linux Packages

Example packages for GNOME Wayland on Arch Linux (use the screenshot portal backend for your own desktop):

```bash
sudo pacman -S --needed base-devel xdg-desktop-portal xdg-desktop-portal-gnome pipewire \
  ttf-dejavu wayland libxkbcommon
```

## Build the portable release

On an up-to-date x86-64 Arch build machine, install the Rust toolchain and
`cargo-about`, then place the [OCR models](models/README.md) in `models/` and run
`./scripts/package-release.sh`. The script checks the model hashes and puts the
versioned executable in `target/dist/`.

## Publish a release

The first release uses the `0.1.0` version already set in `Cargo.toml`.
Once the release workflow and the changes you want to ship are committed on
`main`, run the following commands.

```bash
git tag -a v0.1.0 -m 'Snapture v0.1.0'
git push origin main
git push origin v0.1.0
```

For later releases, update the version in `Cargo.toml`, run
`cargo update -p snapture` to refresh `Cargo.lock`, and commit both files.
Use the new version prefixed by `v` when you create and push the tag.

The [release workflow](.github/workflows/release.yml) runs for `vX.Y.Z` tags.
It builds and tests the executable in an Arch Linux container and publishes
it with a SHA-256 checksum and generated release notes. Check the
[Actions tab](https://github.com/mostafa-fallaha/snapture/actions) for build
status and the [latest release](https://github.com/mostafa-fallaha/snapture/releases/latest)
for downloads.

## Known Limitations

- Portal capture behavior depends on the active desktop portal backend.
- The editor currently centers the image and offers zoom, but not panning.
- Text annotations are add-only in this MVP. Editing an already-placed text overlay is a later improvement.
- Crop keeps overlays as vector objects and filters them by overlay bounds; partial stroke clipping is basic but export-safe.
- There is no global hotkey yet.
