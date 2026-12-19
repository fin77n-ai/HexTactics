# Rust-Authoritative TacticalSession & Default Click-Through Overlays

HexTactics previously split tactical evaluation and match state across Rust and TypeScript and synchronized three separate windows independently, causing state drift and inconsistent recommendations. We decided to make a single Rust `TacticalSession` module the sole source of truth—broadcasting stateless `SessionProjection` snapshots over IPC to all windows—and to default in-game overlays to click-through (`WS_EX_TRANSPARENT`) with a `Ctrl+Alt+C` interactive toggle.

## Considered Options

- **Keep dual Rust + TypeScript evaluators**: Rejected because duplicating scoring, Bayesian shrinkage, and `AntiTrap` logic across two languages guarantees divergence and doubles maintenance.
- **Always-clickable `cards-hud` without `WS_EX_TRANSPARENT`**: Rejected because any accidental pointer overlap on the overlay steals clicks during high-intensity ARAM fights; default click-through with an explicit `Ctrl+Alt+C` toggle protects combat input while still allowing direct clicks when desired.

## Consequences

- Frontend windows (`cards-hud`, `tactics-drawer`, and the sandbox) become thin stateless renderers of `SessionProjection`; no tactical scoring or match-state mutation lives in TypeScript.
- `OfferTrackerPipeline` and `TacticalEvaluator` run as pure Rust modules with zero Win32 dependencies, enabling full cross-platform unit and fixture testing on macOS, Linux, and Windows.
- Players interact primarily via `Ctrl+Alt+1..4` (lock augment), `Ctrl+Alt+H` (toggle overlays), `Ctrl+Alt+T` (toggle drawer), `Ctrl+Alt+X` (cycle track), `Ctrl+Alt+O` (rescan), and `Ctrl+Alt+C` (toggle `OverlayInteractionMode`).
