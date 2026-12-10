# journal

- 2026-12-09: oFono cell data checked by hand on a Jolla C2, see `docs/search.md` section 4b: the active SIM can be on `/ril_1`; `CellInfo.GetCells` only gives cells to a client that stays connected; neighbours are reported with `pci`, `earfcn`, `rsrp`, `rsrq` only; no timing advance.
- 2026-12-10: scaffold created from `../saillight`: CLAUDE.md, .gitignore, build.rs, SailfishApp shim, `.cargo/config.toml`, rpm spec and scripts (`target-cargo.sh`, `target-qmltest.sh`, `emulator-run.sh`) copied and renamed. source files other than `main.rs` and `sailfishapp.rs` only hold a line saying what they are for. nothing built yet.
- 2026-12-10: not done in the scaffold: launcher icons (the rpm spec installs `icons/<size>/mast.png`, so the rpm does not build without them); `Cargo.lock` (the spec builds with `--locked`); README.
- 2026-12-10: to decide: the D-Bus crate, against the SDK's rust 1.75. to check: wifi and bluetooth data on the C2 (not probed yet).
