# NULLTRACE release procedure

The native Rust application is built from the repository root. GitHub Actions tests and builds a portable executable on Windows x64, Ubuntu x64, and macOS. A version tag runs those builds and prepares a **draft** GitHub Release with the three binaries and SHA-256 checksums.

## Prepare a release

1. Confirm the native build workflow passes on `rust-rewrite` and the changes have been merged into `main`.
2. Check the version in the root `Cargo.toml`. The current version is `2.1.0`.
3. Create and push a matching annotated tag from `main`:

   ```bash
   git switch main
   git pull origin main
   git tag -a v2.1.0 -m "NULLTRACE 2.1.0"
   git push origin v2.1.0
   ```

4. Wait for all three platform builds to pass. The workflow verifies the tag against the root Cargo version, creates `SHA256SUMS.txt`, and prepares the draft release.
5. Review the draft and publish it manually after platform smoke tests.

Do not reuse an existing tag. For the next release, update the root Cargo version and tag to the same new version.

## Distribution notes

The release binaries are portable executables, not installers. Windows and macOS builds are unsigned. Linux requires compatible system graphics libraries. CI compilation does not replace testing cleanup behavior on each operating system.
