# Web (App, Extension & Companion): Agent Instructions

Follow all rules in [../AGENTS.md](../AGENTS.md) first.

## Ownership
- `web/app/`: Web client application.
- `web/extension/`: Browser extension.
- `web/desktop/`: Web desktop companion documentation and scaffolding.
- `web/shared/`: Shared web utilities and specs.
- `web/docs/`: Reference documentation for web parity, YouTube playback, lyrics, and Spotify/Discord integration.

## Rules
- Keep web modules aligned with Sonora's shared contracts and visual tokens.
- Do not duplicate backend domain logic that belongs in `crates/sonora-core`.
- Do not commit `node_modules/`, `dist/`, `.output/`, or generated download bundles.
- Do not add dependencies or rewrite build configuration without explicit justification.
- Check whether dependencies are installed before reporting a web build status; if absent, report it honestly as unverified.
