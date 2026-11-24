# UniSafe

A protected folder for Windows: one encrypted safe with two hidden sections (each with its own password), a wipe password, and a drive letter while the safe is open.

- [`Windows-App/`](Windows-App/): the Windows app (Rust). Build the installer with `powershell -ExecutionPolicy Bypass -File Windows-App\installeruild-installer.ps1`.
- [`docs/specification.md`](docs/specification.md): what it does and how.

Tests: `cargo test` in `Windows-App` (the drive test, which mounts a real drive, runs with `cargo test drive_works -- --ignored`).
