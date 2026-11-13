# Development notes

- Keep filesystem cleanup constrained to documented, known directories.
- Never follow symlinks during recursive cleanup.
- Never force-close a browser or remove a file from a running browser profile.
- Add a dry-run path and platform tests before expanding destructive cleanup targets.
- Prefer OS-native APIs or direct process invocation; do not interpolate shell commands.
- Preserve Firefox bookmarks when implementing history deletion. `places.sqlite` contains both.
