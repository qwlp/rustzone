# RustZone on macOS

The desktop app uses Rune. WordCraft converts Word and rich-text documents,
DeckCraft renders slides, Calamine reads workbooks, and MuPDF renders PDF pages.
LibreOffice is unnecessary. Audio and video use Rune's platform player.

## Development and packaging

Use the stable Rust toolchain. Install librsvg for icon generation when packaging.

```sh
brew install librsvg
cargo check --locked
cargo test --locked
cargo run
```

Run `bin/bundle-macos --dmg` to package the app. The arm64 macOS job in
[CI](.github/workflows/ci.yml) runs the locked checks and tests, builds the
bundle, and uploads the DMG from `target/release`.

## Manual checks before release

- Open the bundle, sign in interactively, quit, and reopen the app.
- Exercise file selection, feedback downloads, and the native media player.
- Check PDF text selection and trackpad zoom on Retina and external displays.
- Check the course navigation bar at narrow window widths.
- Test the DMG on a clean Mac and verify Gatekeeper behavior separately.
