# NULLTRACE release procedure

The cross-platform workflow builds Windows x64 (NSIS + MSI), Ubuntu x64 (AppImage + DEB), and a macOS DMG whenever a version tag matching `v*` is pushed.

## Prepare a release

1. Confirm the release-ready changes are committed and pushed to `rust-rewrite`.
2. Keep the version in `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json` identical.
3. Create and push an annotated tag matching that version. For the current project version `2.0.0`:

   ```bash
   git checkout rust-rewrite
   git pull origin rust-rewrite
   git tag -a v2.0.0 -m "NULLTRACE 2.0.0"
   git push origin v2.0.0
   ```

4. Open the repository's Actions tab. The tag starts the three platform builds.
5. After all three builds succeed, the release job downloads their artifacts, checks that all expected installer types exist, creates `SHA256SUMS.txt`, and opens a **draft** GitHub Release.
6. Review the draft under Releases and publish it manually when ready.

Do not reuse an already-published tag. For a future patch release, update both project version fields (for example, to `2.0.1`) before tagging `v2.0.1`.

## What the release job does

- Requires Windows `.exe` and `.msi` packages.
- Requires Linux `.deb` and `.AppImage` packages.
- Requires a macOS `.dmg` package.
- Calculates SHA-256 hashes for each installer and attaches `SHA256SUMS.txt`.
- Creates a draft, not a published release. A maintainer must review and publish it.

## Distribution status

The CI packaging success does not replace runtime testing on each OS. macOS runtime testing still requires a Mac. Windows and macOS packages are currently unsigned; signing and notarization are not configured in this workflow.
