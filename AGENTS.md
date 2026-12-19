# HexTactics — Agent Instructions

## Context Pointers

- Domain terminology: read `GLOSSARY.md` before naming types, events, or UI labels.
- Architecture & security spec: read `SPEC.md` when changing sensing, scoring, ROI geometry, or overlay windows.
- Authoritative state & click-through decision: read `docs/adr/0001-rust-authoritative-tactical-session.md` before touching IPC, window flags, or frontend state.

## Anti-Cheat Boundary (ACE & Riot Vanguard)

Run strictly in user mode with zero injection:
- Keep Medium Integrity (no `requireAdministrator`, no `uiAccess="true"`).
- Read match state exclusively via local `https://127.0.0.1:2999/liveclientdata/allgamedata` (self-signed cert accepted only for `127.0.0.1`) and window-level screen capture (`WGC` with `ApiInformation::IsPropertyPresent` guard, falling back to `BitBlt`).
- Register hotkeys exclusively via `tauri-plugin-global-shortcut` (`Ctrl+Alt+...` zero-conflict combinations only; never bind bare `F1`–`F5` or `F9`).
- Never introduce process/memory APIs (`OpenProcess`, `ReadProcessMemory`, `CreateToolhelp32Snapshot`, `sysinfo`), graphics hooks (`hudhook`, `retour`), or input hooks/simulation (`SetWindowsHookEx`, `SendInput`, `rdev`, `enigo`).
- Keep dataset pure `aram-mayhem`: reject any `mode=aram` data.

## Architecture & Deep Modules

Single source of truth lives in Rust (`src-tauri/`). Frontend windows (`src/`) are stateless renderers of `SessionProjection` snapshots received over IPC.

- **`TacticalSession`**: Owns authoritative match state (`Hero`, owned `Augment`s, `OfferStage`, `Reroll` guard, `RatingBand`, `OverlayInteractionMode`, `SensorHealth`) and broadcasts `SessionProjection`.
- **`TacticalEvaluator`**: Pure-function scoring engine combining `data/aramhex/` baselines (173 heroes) with `data/comp_tracks.json` (26 `CompTrack`s), Bayesian shrinkage, `AntiTrap` exclusions, reroll EV, `CounterAlert`s, and `ShoppingPlan`.
- **`GameSensor`**: Background telemetry (2999 HTTPS) + vision/OCR (`OfferTrackerPipeline`) emitting domain events over `mpsc`. Keep `OfferTrackerPipeline` pure and decoupled from Win32/WGC so it compiles and runs under `cargo test` on macOS, Linux, and Windows.
- **`OverlayPresenter`**: Manages compact `cards-hud` (`116px` normal / `148px` with reroll banner) and `tactics-drawer` (`360x640px`, clamped to `(client.height - 32).max(320)`) windows using multi-DPI `PhysicalPosition`/`PhysicalSize`, `WDA_EXCLUDEFROMCAPTURE`, `WS_EX_NOACTIVATE`, default `WS_EX_TRANSPARENT` (toggled via `Ctrl+Alt+C`), and `GetForegroundWindow()` auto-hide.

## Verification

Run the relevant checks and confirm exit code `0` before reporting completion:

- Rust unit & pipeline tests (all platforms): `cargo test --manifest-path src-tauri/Cargo.toml`
- Frontend unit tests: `npm test`
- Frontend typecheck & bundle: `npm run build`
- Full release gate (anti-cheat scan, data validation, clippy, cargo test, tsc, vitest, build):
  - macOS / Linux: `./scripts/verify-all.sh`
  - Windows: `powershell -ExecutionPolicy Bypass -File scripts/verify-all.ps1`
