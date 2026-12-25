# Sonora: AI Engineering and Contribution Rules

These rules apply to every AI agent, automated coding assistant, and human contributor working in `kuberbassi/Sonora`. They are mandatory.

> Companion documents:
> - Long-term plan: [SONORA_COMPLETION_ROADMAP.md](SONORA_COMPLETION_ROADMAP.md)
> - Live status, timestamped changelog, blockers, and next tasks: [SONORA_IMPLEMENTATION_TRACKER.md](SONORA_IMPLEMENTATION_TRACKER.md)
> - Module-specific instructions: [crates/AGENTS.md](crates/AGENTS.md), [launcher/AGENTS.md](launcher/AGENTS.md), [app/AGENTS.md](app/AGENTS.md), [web/AGENTS.md](web/AGENTS.md)

## 1. Understand before modifying

- Read this file, the applicable nested `AGENTS.md`, and the relevant sections of `SONORA_IMPLEMENTATION_TRACKER.md` before starting work.
- Inspect existing implementations before creating new ones.
- Search for existing components, hooks, services, utilities, FFI actions, and state stores before duplicating functionality.
- Understand module dependencies and consumers before changing public interfaces.
- Identify the authoritative source of truth before modifying shared behaviour.
- Never assume a file is unused simply because it is not referenced locally.

## 2. Repository architecture and ownership

- `crates/`: Authoritative shared Rust backend (`sonora-model`, `sonora-config`, `sonora-db`, `sonora-ytm`, `sonora-audio-core`, `sonora-dsp`, `sonora-spatial`, `sonora-mix`, `sonora-wasapi`, `sonora-core`).
- `launcher/`: Windows desktop client (`launcher/src` React/TypeScript UI, `launcher/src-tauri` Tauri adapter and native loopback proxy).
- `app/`: Android Jetpack Compose UI and platform-native adapters (MediaSession, notifications, foreground service, widgets, USB/audio routing).
- `core/`: Legacy Android Kotlin backend being migrated incrementally into `crates/sonora-core` via `RustCore.kt` (do not add new independent business logic here).
- `web/`: Web app, extension, and desktop web companion assets.
- `scripts/`: Build and verification helpers (including Android JNI builds).
- `.github/workflows/`: CI and versioned release pipelines.

Keep presentation, application logic, data access, and platform integration separate. Do not introduce circular dependencies or bypass established service boundaries.

## 3. Hard repository safety rules

- **Never modify `core/src/main/java/com/sonora/playback/dsp/AudioDsp.kt`** (no formatting, refactoring, tuning, or unrelated edits).
- **Zero em dashes** (`U+2014`) in code, comments, UI strings, docs, commits, or reports.
- **Cargo offline**: run Cargo commands with `--offline` unless explicitly approved to fetch dependencies. Do not modify `Cargo.lock` or add new crates/packages without clear justification.
- **Protected / untracked paths**: never commit `.env`, `.env.local`, `.env.secrets.local`, `.vscode/`, `kuberbassi/`, keystores, or generated build artifacts.
- **Device safety**: never run connected Gradle Android tests (`connectedDebugAndroidTest`, `connectedCheck`) against the user's primary phone. Always preserve user SQLite databases, libraries, playlists, Wrapped history, and settings.
- **Release safety**: never trigger GitHub Actions release/installer workflows without explicit user confirmation.
- **PowerShell 5.1**: on Windows shells, chain commands with `;` and check `$LASTEXITCODE`; do not use `&&` or `||`.

## 4. Reuse and design-system discipline

- Search existing components before adding new ones; extend existing primitives when they share the same responsibility.
- Use canonical Sonora design tokens (Matt Brushed Metal / graphite foundation with satin/aluminium hierarchy and restrained prism progress accents). Do not introduce competing theme systems or arbitrary duplicate styles.
- Every new interactive component must handle applicable states: default, hover, pressed, focused, selected, disabled, and loading.

## 5. State, data ownership, and cross-platform consistency

- Rust (`crates/sonora-core`) is the authoritative owner for shared business logic, playback/queue state rules, library mutations, playlists, history/Wrapped, downloads, backup v2, and sync.
- Do not duplicate business logic independently in TypeScript or Kotlin.
- Keep async operations protected against stale results (epoch/cancellation guards) and handle errors explicitly (never swallow failures into empty success states).
- Document intentional platform differences (e.g. Android foreground service vs Windows window management/fullscreen cinema mode).
- Preserve backward compatibility for SQLite schemas and `BackupDocument` formats.

## 6. Maintainability and change discipline

Before editing:
1. State the identified problem.
2. List affected files and modules.
3. State the smallest coherent approach.
4. Confirm reusable code checked.

After editing:
1. Review `git diff` and `git diff --check` (remove temporary code, unused imports, and em dashes).
2. Run relevant formatting, type checks, builds, and unit tests.
3. Update `SONORA_IMPLEMENTATION_TRACKER.md` with a **timestamped entry** (`YYYY-MM-DD HH:MM +0530`) recording changes, exact verification results, blockers, and follow-ups.
4. Never claim a test, build, or device check passed without executing it.

## 7. Prohibited practices

- Do not rewrite entire files unnecessarily.
- Do not duplicate components, services, or backend logic.
- Do not bypass type safety (no unjustified `any`, unsafe casts, or ignored errors).
- Do not disable failing tests to make a check pass.
- Do not introduce mock functionality into production paths.
- Do not silently change database schemas or persisted formats.
- Do not modify unrelated files or overwrite another agent's work.
- Do not commit secrets, keystores, or generated build outputs.

## 8. Required completion report

Every final task report must include:
1. Summary of changes.
2. Files modified.
3. Architectural decisions.
4. Tests and checks executed (exact outcomes; note anything skipped/unverified).
5. Known limitations.
6. Follow-up work.
