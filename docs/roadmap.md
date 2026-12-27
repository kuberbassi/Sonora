# SONORA
# Comprehensive Engineering, Architecture & Product Completion Roadmap

**Project:** Sonora
**Repository:** `kuberbassi/Sonora`
**Target:** Stable, maintainable, production-ready cross-platform music application
**Platforms:** Windows Desktop, Android, Web/Extension where applicable
**Primary backend:** Rust
**Document type:** Master Engineering and Product Completion Plan

> Related documents:
> - Actual status, timestamped history, blockers, and remaining work: [SONORA_IMPLEMENTATION_TRACKER.md](SONORA_IMPLEMENTATION_TRACKER.md)
> - Permanent AI agent engineering rules: [AGENTS.md](AGENTS.md)

---

# 1. PROJECT OBJECTIVE

Sonora has reached a substantial level of implementation, with an established desktop experience, a functional Android application, a Rust audio/application core, integrations, persistence, synchronization and numerous user-facing features.

However, several architectural and product-level problems remain:

- The codebase has accumulated oversized and difficult-to-maintain files.
- Reusable components are inconsistent or duplicated.
- Styling is distributed across multiple locations.
- Application logic is not fully centralized.
- Android and desktop do not consistently expose the same features.
- Different backend implementations sometimes produce different behaviour.
- Android still contains legacy Kotlin backend/business logic.
- RustCore migration is incomplete.
- UI design languages have diverged.
- Some features exist visually but have incomplete or unreliable functionality.
- Reliability, error handling, synchronization and data-integrity issues remain.
- AI-assisted development can introduce inconsistent architecture and undo previous cleanup.

The purpose of this initiative is to address these issues systematically.

## 1.1 Final product vision

Sonora should become:

1. A single coherent music application across supported platforms.
2. Powered by one authoritative Rust application/backend implementation.
3. Built with maintainable and clearly organized platform-specific frontends.
4. Consistent in functionality, state, data and user experience.
5. Visually recognizable as Sonora on every platform.
6. Reliable under normal use, failure conditions and edge cases.
7. Easy to maintain and extend without introducing unnecessary complexity.
8. Protected by automated quality checks and strict engineering conventions.

## 1.2 Definition of completion

The project should not be considered complete merely because:

- Both applications compile.
- The screens look similar.
- Buttons are present.
- A feature works in one ideal scenario.
- Tests pass for isolated components.

Completion requires verified functionality, correct state transitions, persistence, error handling, platform parity and regression coverage.

---

# 2. CORE ENGINEERING PRINCIPLES

All work must follow these principles.

## 2.1 Single source of truth

Every application domain must have an explicitly defined authoritative implementation.

Examples:

- Playback state.
- Queue management.
- Library data.
- Playlists.
- Listening history.
- Settings.
- Downloads.
- Synchronization.
- Backup and restore.
- Account and provider state.

Avoid independent implementations of the same business logic.

## 2.2 Rust-first architecture

Rust should own the shared application backend and domain logic.

Kotlin should no longer maintain an independent implementation of application business logic.

TypeScript should not independently recreate the application backend.

Both frontends should communicate with the authoritative Rust application layer through stable, typed interfaces.

## 2.3 Native platform integration remains native

A complete Rust backend migration does not mean removing all Kotlin or TypeScript.

Keep platform-native responsibilities where appropriate:

**Android:**
- Jetpack Compose UI.
- Android lifecycle.
- MediaSession integration.
- Audio output and platform audio routing.
- Notifications.
- Foreground services.
- Permissions.
- Platform storage access.
- Android-specific device integration.

**Windows:**
- React UI.
- Tauri integration.
- Window management.
- Keyboard and desktop interaction.
- Native audio output adapters.
- System media controls.
- Desktop notifications.
- OS-specific integrations.

These are platform adapters, not separate application backends.

## 2.4 Maintainability over unnecessary abstraction

- Avoid giant files with unrelated responsibilities.
- Avoid excessive wrapper layers.
- Avoid duplicate services.
- Avoid unnecessary dependencies.
- Prefer simple, explicit interfaces.
- Extract reusable components when their responsibilities are genuinely shared.
- Keep modules independently understandable and testable.

## 2.5 Reliability before feature expansion

A feature is not complete until its normal operation, persistence, recovery and failure handling have been verified.

---

# 3. PHASE 0: COMPLETE REPOSITORY AND ARCHITECTURE AUDIT

**Priority: Critical**

Before large-scale refactoring, establish an accurate understanding of the current repository.

## 3.1 Repository inventory

Inspect all relevant directories, modules, dependencies and source files.

Identify:

- Main application entry points.
- Backend modules.
- Frontend modules.
- Shared libraries.
- Native platform adapters.
- Persistence implementations.
- Audio processing modules.
- API and FFI interfaces.
- External integrations.
- Existing tests.
- Build and release workflows.
- Obsolete and abandoned implementations.

## 3.2 Oversized-file audit

Identify large files and determine why they are large.

Inspect:

- Components containing multiple unrelated screens.
- Large application entry points.
- Components combining UI and business logic.
- Files containing several independent services.
- Large state-management implementations.
- Repeated code blocks.
- Overloaded utility modules.

Decompose files according to responsibility.

Do not split files purely to satisfy an arbitrary line limit.

## 3.3 Duplication audit

Find duplicate implementations of:

- Playback operations.
- Queue operations.
- Library mutations.
- Playlist operations.
- Settings.
- Authentication.
- Database access.
- Synchronization.
- Backup and restore.
- Data transformations.
- UI components.
- Styling definitions.

For every duplication, classify it as:

1. Actual duplicated business logic.
2. Platform-specific adapter.
3. Necessary UI implementation difference.
4. Shared specification with separate implementations.
5. Obsolete implementation suitable for removal.

## 3.4 State ownership audit

Document where every major state originates, who modifies it and who consumes it.

Pay particular attention to:

- Playback state.
- Queue state.
- Current track.
- Current source.
- Repeat and shuffle modes.
- Downloads.
- Library state.
- Provider authentication.
- Settings.
- Listening history.
- Device synchronization.

Find competing sources of truth and define their replacement.

## 3.5 Deliverables

- [ ] Repository architecture map.
- [ ] Dependency map.
- [ ] Oversized-file report.
- [ ] Duplication report.
- [ ] Kotlin legacy-backend inventory.
- [ ] RustCore capability inventory.
- [ ] Feature parity inventory.
- [ ] State ownership map.
- [ ] Test coverage inventory.
- [ ] Technical debt register.
- [ ] Dependency-ordered implementation plan.

No broad refactoring should begin until the relevant existing implementations have been inspected.

---

# 4. PHASE 1: CODEBASE ORGANIZATION AND ENGINEERING FOUNDATION

**Priority: Critical**

This is the first implementation milestone.

The goal is to establish a clean and predictable codebase before completing the remaining product work.

## 4.1 Repository organization

Organize the project around clear module responsibilities.

Avoid arbitrary folder creation and unnecessary nesting.

The final structure should make it obvious where to find:

- Application composition.
- Features.
- Shared components.
- Platform adapters.
- Services.
- State management.
- Models.
- Utilities.
- Styling.
- Tests.
- Documentation.

The organization should be adapted to the actual existing repository rather than imposed blindly.

## 4.2 Windows frontend organization

Establish clear boundaries between:

- Application initialization.
- Routing and navigation.
- Page-level composition.
- Feature modules.
- Reusable UI components.
- Player components.
- Hooks.
- State stores.
- API/service interfaces.
- Type definitions.
- Styling and design tokens.
- Utilities.

Example conceptual structure:

```text
launcher/src/
├── app/
│   ├── App.tsx
│   ├── providers/
│   └── routing/
├── components/
│   ├── ui/
│   ├── player/
│   ├── navigation/
│   └── media/
├── features/
│   ├── home/
│   ├── search/
│   ├── library/
│   ├── playlists/
│   ├── downloads/
│   ├── history/
│   └── settings/
├── hooks/
├── services/
├── stores/
├── types/
├── styles/
└── utils/
```

This is a target organizational pattern, not permission to move files without dependency analysis.

## 4.3 Android frontend organization

Establish corresponding responsibility boundaries using Kotlin and Jetpack Compose.

Separate:

- Application entry and initialization.
- Navigation.
- Screen composition.
- Reusable Compose components.
- Feature-specific UI.
- ViewModels and UI state.
- RustCore communication.
- Platform adapters.
- Theme and design tokens.
- Models and UI-specific types.
- Tests.

Remove unnecessary dependencies between unrelated screens.

## 4.4 Oversized-file decomposition

Review large files including, but not limited to:

- Android `AppRoot.kt`.
- Android `BottomChrome.kt`.
- Android `BrowseScreens.kt`.
- Desktop `App.tsx`.
- Desktop `AudioEngine.ts`.
- Other large state, service and bridge files.

For each file:

1. Identify its responsibilities.
2. Identify independent components and services.
3. Identify state ownership.
4. Identify consumers and dependencies.
5. Extract coherent modules.
6. Update imports and interfaces.
7. Remove redundant implementations.
8. Run relevant tests.

Avoid creating dozens of tiny files that make navigation worse.

## 4.5 Reusable component architecture

Create a well-defined component system.

Prioritize:

- Buttons.
- Icon buttons.
- Cards.
- Artwork components.
- Track rows.
- Album and artist cards.
- Navigation items.
- Search fields.
- Pills and badges.
- Sliders.
- Dialogs.
- Popovers.
- Bottom sheets.
- Player controls.
- Mini-player.
- Fullscreen player elements.
- Loading indicators.
- Empty states.
- Error states.
- Notifications and toasts.

Every reusable component must have:

- One clear responsibility.
- Explicit inputs.
- Predictable behaviour.
- Consistent styling.
- Appropriate interaction states.
- No unnecessary application-state dependencies.

Before creating a component, search for existing equivalents.

## 4.6 Centralized styling

Establish one authoritative design-token specification.

Centralize:

- Colours.
- Gradients.
- Backgrounds.
- Surface levels.
- Text colours.
- Typography.
- Font weights.
- Spacing.
- Corner radii.
- Borders.
- Shadows.
- Blur and translucency.
- Animation durations.
- Easing curves.
- Component dimensions.
- Interaction-state colours.

Remove duplicated and inconsistent hardcoded values where practical.

Avoid creating competing theme systems.

## 4.7 State-management organization

Establish a predictable state architecture.

Separate:

- Authoritative application state.
- Feature-level state.
- Temporary UI state.
- Derived state.
- Persisted preferences.
- Platform lifecycle state.

Avoid duplicate stores for the same domain.

Do not allow individual components to create independent playback or queue authorities.

## 4.8 Dependency and import discipline

- Define allowed module dependencies.
- Prevent circular imports.
- Avoid cross-feature implementation imports where public interfaces should be used.
- Keep UI modules independent of database internals.
- Keep platform-specific functionality in platform modules.
- Avoid unnecessary global singleton services.
- Remove obsolete dependencies after verifying they are unused.

## 4.9 Engineering baseline

Establish and configure:

**TypeScript:**
- Strict type checking.
- ESLint.
- Prettier.
- Appropriate import restrictions.
- Avoid unsafe `any` and unexplained casts.

**Kotlin:**
- Kotlin formatting.
- Detekt.
- Appropriate Compose conventions.
- Consistent package structure.
- Explicit UI-state contracts.

**Rust:**
- Rustfmt.
- Clippy.
- Explicit error handling.
- Clear module boundaries.
- Appropriate documentation.
- No unnecessary unsafe code.

## 4.10 Completion criteria

- [ ] Frontend directory structure is understandable.
- [ ] Oversized files have been decomposed where justified.
- [ ] Component ownership is clear.
- [ ] Shared UI primitives are reused.
- [ ] Styles and tokens have canonical ownership.
- [ ] State ownership is documented.
- [ ] Dependency boundaries are established.
- [ ] No unnecessary duplicate modules remain.
- [ ] Existing functionality is preserved.
- [ ] Builds and relevant regression tests pass.

---

# 5. PHASE 2: PERMANENT AI ENGINEERING GOVERNANCE

**Priority: Critical**

The codebase must remain clean after the initial cleanup.

All AI coding agents must follow the same engineering standards.

## 5.1 Root AI instructions

Maintain a root [AGENTS.md](AGENTS.md).

It must define:

- Mandatory architecture inspection before modification.
- Existing-component reuse requirements.
- Module ownership.
- Styling and design-token rules.
- State-management rules.
- Type-safety requirements.
- Error-handling requirements.
- Testing expectations.
- Refactoring discipline.
- Documentation requirements.
- Prohibited practices.
- Completion-report requirements.

## 5.2 Nested instructions

Maintain platform-specific instructions where appropriate:

```text
AGENTS.md

launcher/
└── AGENTS.md

app/
└── AGENTS.md

crates/
└── AGENTS.md

web/
└── AGENTS.md
```

The root document establishes universal rules.

Nested documents establish platform and module-specific constraints.

## 5.3 Mandatory agent workflow

Every agent must:

1. Read applicable instructions.
2. Inspect the existing implementation.
3. Search for reusable functionality.
4. Identify affected files.
5. Explain the intended approach.
6. Implement the smallest coherent change.
7. Review the complete diff.
8. Run relevant checks.
9. Update documentation when necessary.
10. Report actual results.

## 5.4 Prohibited AI behaviour

Agents must not:

- Rewrite entire files unnecessarily.
- Duplicate existing components.
- Introduce parallel business logic.
- Bypass established service layers.
- Introduce arbitrary design values.
- Create unnecessary global state.
- Change database formats silently.
- Remove error handling.
- Disable tests to achieve a passing build.
- Introduce mock functionality into production paths.
- Modify unrelated files.
- Claim tests passed without executing them.
- Overwrite another agent's work.
- Introduce new dependencies without justification.

## 5.5 Automated enforcement

Documentation alone is insufficient.

Introduce:

- Linting.
- Formatting checks.
- Type checking.
- Rust Clippy checks.
- Kotlin static analysis.
- Dependency boundary checks.
- CI test execution.
- Pull-request templates.
- Branch protection.
- Code ownership for central modules.

## 5.6 Architecture decision records

Create a lightweight architecture decision record system.

Document major decisions such as:

- RustCore ownership.
- FFI protocol.
- Database ownership.
- Design-token architecture.
- State management.
- Provider architecture.
- Synchronization strategy.
- Platform-specific exceptions.

Future agents must consult existing decisions before proposing replacements.

## 5.7 Completion criteria

- [x] Root `AGENTS.md` exists.
- [x] Platform-specific instructions exist.
- [ ] Architecture documentation is current.
- [ ] Important decisions are documented.
- [ ] Formatting and linting are enforced.
- [ ] CI checks run automatically.
- [ ] Central files have clear ownership.
- [ ] Agent contribution process is consistent.

---

# 6. PHASE 3: COMPLETE KOTLIN BACKEND MIGRATION TO RUST

**Priority: Critical**

This is one of the largest architectural goals.

The legacy Kotlin backend must be fully migrated into the Rust application/backend architecture.

The goal is not to maintain two implementations indefinitely.

## 6.1 Migration objective

Rust becomes the authoritative implementation for all shared application and domain-level backend functionality.

Kotlin remains responsible for Android presentation and native integration.

TypeScript remains responsible for desktop presentation and native integration.

Neither frontend should independently implement application-domain behaviour that belongs in Rust.

## 6.2 Inventory the legacy Kotlin backend

Inspect the entire Kotlin codebase.

Classify every existing class and service.

Suggested categories:

1. Business logic.
2. Application orchestration.
3. Data repositories.
4. Database access.
5. Models and serialization.
6. Playback management.
7. Queue management.
8. Provider integrations.
9. Authentication.
10. Downloads.
11. Synchronization.
12. Backup and restore.
13. History and statistics.
14. Platform-native integration.
15. UI and presentation.

For every class, decide:

- Migrate to Rust.
- Keep as Android-native adapter.
- Replace with a RustCore bridge.
- Remove as obsolete.
- Retain temporarily with a documented migration dependency.

Do not classify all Kotlin code as backend code.

## 6.3 Rust application architecture

Establish Rust modules with clear ownership.

Target domains include:

### Application runtime
- Application initialization.
- Runtime lifecycle.
- Service coordination.
- Configuration loading.
- Application state.

### Playback
- Playback orchestration.
- Track resolution.
- Source selection.
- Queue.
- Playback state.
- Repeat.
- Shuffle.
- Crossfade.
- Gapless transitions.
- Recovery.

### Audio
- Audio engine.
- DSP.
- Equalizer.
- Mixing.
- Spatial processing.
- Normalization.
- Output configuration.
- Audio processing settings.

### Library
- Tracks.
- Albums.
- Artists.
- Genres.
- Liked songs.
- Library scanning.
- Metadata.
- Collections.

### Playlists
- Playlist creation.
- Playlist modification.
- Ordering.
- Duplicate handling.
- Playlist persistence.
- Playlist import/export.

### Search and discovery
- Search orchestration.
- Search results.
- Source aggregation.
- Discovery.
- Recommendations where supported.
- Radio logic.

### Downloads
- Download orchestration.
- Download queues.
- Progress.
- Cancellation.
- Retry.
- Storage metadata.
- Offline availability.

### Integrations
- Provider clients.
- Authentication.
- Token management.
- Provider configuration.
- API error handling.
- Source resolution.

### History and statistics
- Listening history.
- Playback events.
- Listening time.
- Artist statistics.
- Track statistics.
- Replay/Wrapped data.

### Synchronization
- Device identity.
- Device pairing.
- State exchange.
- History synchronization.
- Conflict resolution.
- Retry and recovery.

### Backup and restore
- Backup generation.
- Validation.
- Versioning.
- Serialization.
- Checksums.
- Restore.
- Rollback.
- Migration.

### Together and remote features
- Session state.
- Session membership.
- Remote commands.
- Shared queue behaviour.
- Reconnection.

## 6.4 Kotlin-to-Rust migration process

For every legacy Kotlin backend responsibility:

1. Identify the existing Kotlin implementation.
2. Identify its consumers.
3. Identify persistence and data dependencies.
4. Inspect equivalent RustCore functionality.
5. Determine whether Rust functionality is complete or partial.
6. Implement missing Rust functionality.
7. Establish typed FFI/API interfaces.
8. Integrate Android through the Rust bridge.
9. Integrate desktop through the existing Rust/Tauri boundary.
10. Verify behaviour on both platforms.
11. Migrate tests.
12. Remove the obsolete Kotlin backend implementation.

Do not remove the old implementation before its replacement is verified.

## 6.5 Rust bridge architecture

Establish a stable and typed bridge between Rust and each frontend.

Requirements:

- Explicit command interfaces.
- Typed request and response models.
- Predictable error representation.
- Consistent serialization.
- Clear asynchronous behaviour.
- Cancellation where necessary.
- Lifecycle safety.
- Versioned contracts where compatibility requires them.
- No silent conversion of errors into empty success responses.

## 6.6 Eliminate duplicate state ownership

Both platforms must receive and observe the same authoritative application state.

For example:

- A queue mutation must have one authoritative result.
- Playback events must produce consistent state.
- Settings must not be independently maintained in unrelated stores.
- Library mutations must persist through the same domain implementation.
- Downloads must have consistent status and error semantics.

## 6.7 Android-native functionality

Keep Kotlin implementations only when they are necessary platform adapters.

Examples:

- Android MediaSession.
- Foreground playback service.
- Notification controls.
- Android audio routing.
- Activity and lifecycle handling.
- Permissions.
- Native storage access.

These adapters should forward commands and state through the established Rust application interface.

They must not recreate business rules.

## 6.8 Desktop-native functionality

Keep desktop-specific functionality in the appropriate TypeScript/Tauri/Rust integration layer.

Examples:

- Window controls.
- Native desktop menus.
- Keyboard shortcuts.
- System media integration.
- Window lifecycle.
- Desktop notifications.
- OS-specific output handling.

Avoid moving native integration responsibilities into the shared domain layer.

## 6.9 Remove legacy backend

Once migration is verified:

- Remove obsolete Kotlin repositories.
- Remove duplicate business services.
- Remove unused Kotlin database access.
- Remove obsolete models and mappers.
- Remove unnecessary legacy interfaces.
- Remove temporary compatibility paths.
- Update dependency graphs.
- Update documentation.

No permanent duplicate backend should remain without an explicitly documented exception.

## 6.10 Migration completion criteria

- [ ] All Kotlin application business logic has been inventoried.
- [ ] Every responsibility has an explicit destination.
- [ ] Rust implements the required shared backend capabilities.
- [ ] Android uses RustCore for shared business logic.
- [ ] Desktop uses the same authoritative backend.
- [ ] Native Android adapters remain functional.
- [ ] Native desktop adapters remain functional.
- [ ] Duplicate backend state has been eliminated.
- [ ] Legacy Kotlin backend implementations are removed.
- [ ] Existing user data is preserved.
- [ ] Cross-platform contract tests pass.
- [ ] No unresolved migration dependency remains.

**100% migration means 100% of shared application/backend business logic, not 100% of platform code.**

---

# 7. PHASE 4: CROSS-PLATFORM APPLICATION CONTRACTS

**Priority: Critical**

After establishing backend ownership, define stable application contracts.

## 7.1 Shared models

Standardize:

- Track.
- Album.
- Artist.
- Playlist.
- Queue item.
- Playback state.
- Audio source.
- Download.
- Listening event.
- User settings.
- Provider account.
- Device.
- Sync record.
- Backup metadata.

## 7.2 Shared operations

Define consistent commands and results for:

- Play.
- Pause.
- Resume.
- Seek.
- Next.
- Previous.
- Shuffle.
- Repeat.
- Queue mutation.
- Library mutation.
- Playlist mutation.
- Download.
- Cancel download.
- Search.
- Authentication.
- Synchronization.
- Backup.
- Restore.

## 7.3 Error contracts

Every operation should have predictable outcomes.

Define:

- Validation errors.
- Authentication errors.
- Network errors.
- Provider errors.
- Storage errors.
- Permission errors.
- Conflict errors.
- Playback errors.
- Cancellation.
- Timeout.
- Recovery-required states.

Avoid inconsistent error handling between platforms.

## 7.4 Contract verification

Create tests that validate the same domain operation against both platform adapters.

Examples:

- Queue insertion produces the same queue ordering.
- Repeat-one behaves identically.
- Library mutations persist consistently.
- Download state is interpreted consistently.
- Settings produce equivalent behaviour.
- Backup contents are compatible.

## 7.5 Completion criteria

- [ ] Domain models are standardized.
- [ ] Commands and responses are typed.
- [ ] Error semantics are consistent.
- [ ] State transitions are documented.
- [ ] Contract tests exist.
- [ ] Both platforms pass relevant contract tests.

---

# 8. PHASE 5: COMPLETE FEATURE PARITY

**Priority: Critical**

Android and Windows must offer consistent supported functionality.

The objective is not identical screen layouts. It is equivalent feature capability and behaviour.

## 8.1 Feature inventory

Create a master feature matrix covering:

### Core playback
- Play and pause.
- Previous and next.
- Seek.
- Queue.
- Shuffle.
- Repeat.
- Crossfade.
- Gapless playback.
- Playback speed where supported.
- Source switching.
- Playback recovery.

### Audio
- Equalizer.
- Presets.
- Audio effects.
- Normalization.
- Spatial processing.
- Output selection.
- Audio quality settings.
- Device-specific audio behaviour.

### Library
- Tracks.
- Albums.
- Artists.
- Genres.
- Liked songs.
- Library search.
- Sorting.
- Filtering.
- Collections.
- Metadata handling.

### Playlists
- Create.
- Edit.
- Delete.
- Reorder.
- Add/remove tracks.
- Duplicate handling.
- Import/export.
- Playlist synchronization.

### Search and discovery
- Global search.
- Search suggestions.
- Track search.
- Album search.
- Artist search.
- Source aggregation.
- Explore.
- Recommendations.
- Radio.

### Media and content
- Lyrics.
- Translation.
- Podcasts.
- Audiobooks.
- Provider-specific content.
- Metadata and artwork.

### Downloads and offline
- Download.
- Cancel.
- Retry.
- Progress.
- Offline playback.
- Storage management.
- Download state.
- Error recovery.

### Listening history
- History.
- Recently played.
- Listening statistics.
- Artist statistics.
- Track statistics.
- Replay.
- Wrapped.
- Streaks.

### Integrations
- Provider authentication.
- Token refresh.
- Provider disconnection.
- Source resolution.
- Subsonic.
- Spotify.
- YouTube Music.
- Other supported integrations.
- Provider-specific limitations.

### Social and connected features
- Device pairing.
- QR pairing.
- Together sessions.
- Remote playback controls.
- Shared queue.
- History synchronization.
- Device synchronization.

### User and system
- Profile.
- Settings.
- Appearance.
- Audio preferences.
- Backup.
- Restore.
- Import/export.
- Notifications.
- Keyboard shortcuts.
- Permissions.

## 8.2 Feature verification status

Every feature must be assigned an explicit status.

- Missing.
- UI-only.
- Partially implemented.
- Implemented but untested.
- Functional.
- Persistent.
- Error-handled.
- Cross-platform verified.

A feature should only be marked complete after all relevant requirements are verified.

## 8.3 Platform differences

Document intentional differences.

Examples:

- Android background playback service.
- Windows window management.
- Touch gestures.
- Keyboard shortcuts.
- Desktop fullscreen mode.
- Native output routing.

Do not classify legitimate platform differences as parity defects.

## 8.4 Completion criteria

- [ ] Every feature is inventoried.
- [ ] Every feature has an Android status.
- [ ] Every feature has a Windows status.
- [ ] Missing capabilities are identified.
- [ ] Functional gaps are resolved.
- [ ] Shared backend operations are consistent.
- [ ] Intentional platform differences are documented.
- [ ] Feature parity is verified.

---

# 9. PHASE 6: SONORA DESIGN SYSTEM AND VISUAL CONSISTENCY

**Priority: High**

The objective is one recognizable Sonora identity across Android and Windows.

## 9.1 Design direction

Windows is the original Sonora visual direction.

Its graphite/Matt Brushed Metal identity should become the primary reference for the shared visual language.

Android should be redesigned to adopt that identity rather than remaining a direct Apple Music/Neptune-inspired implementation.

Do not force the desktop layout onto Android.

## 9.2 Canonical design tokens

Create one language-neutral design-token source.

Centralize:

- Primary and secondary colours.
- Background surfaces.
- Text colours.
- Accent colours.
- Gradients.
- Typography.
- Font weights.
- Spacing.
- Radii.
- Borders.
- Shadows.
- Blur.
- Translucency.
- Animation.
- Easing.
- Component dimensions.
- Interactive states.

Generate or consume appropriate TypeScript and Kotlin definitions.

Avoid maintaining independent, manually drifting token systems.

## 9.3 Reusable design components

Standardize the design specifications for:

- Primary buttons.
- Secondary buttons.
- Icon buttons.
- Cards.
- Artwork.
- Track rows.
- Search fields.
- Navigation items.
- Pills.
- Badges.
- Dialogs.
- Menus.
- Sliders.
- Player controls.
- Progress bars.
- Mini-player.
- Full-player controls.
- Empty and error states.

## 9.4 Cross-platform design rules

Share:

- Typography hierarchy.
- Colour semantics.
- Surface treatment.
- Spacing scale.
- Component dimensions where appropriate.
- Iconography.
- Motion principles.
- Interaction-state semantics.

Allow native implementation differences.

React and Compose components do not need identical source code.

## 9.5 Visual verification

Create reference screenshots and compare:

- Typography.
- Spacing.
- Colour.
- Component proportions.
- Alignment.
- Artwork sizing.
- Contrast.
- Interaction states.
- Loading states.

Avoid relying exclusively on subjective visual inspection.

## 9.6 Completion criteria

- [ ] Canonical token source exists.
- [ ] Desktop consumes the design tokens.
- [ ] Android consumes equivalent tokens.
- [ ] Component specifications are documented.
- [ ] Duplicate style definitions are reduced.
- [ ] Interaction states are consistent.
- [ ] Visual regression coverage exists.

---

# 10. PHASE 7: WINDOWS DESKTOP FINAL CLIENT

**Priority: High**

The existing Windows v0.5.0 design direction should be preserved and refined.

This is finalization, not another conceptual redesign.

## 10.1 Home screen

Review and finalize:

- Header.
- Search.
- Greeting.
- Profile.
- Continue listening.
- Listening statistics.
- Speed Dial.
- Playlists.
- Recommended content.
- Content shelves.
- Artwork cards.
- Scrolling.
- Loading and empty states.

## 10.2 Navigation

Finalize:

- Sidebar.
- Library navigation.
- Playlist navigation.
- Active states.
- Hover states.
- Collapsed navigation.
- Window resizing.
- Keyboard navigation.

## 10.3 Player dock

Finalize:

- Artwork.
- Track and artist information.
- Favourite control.
- Queue access.
- Shuffle.
- Previous.
- Play/pause.
- Next.
- Repeat.
- Progress.
- Volume.
- Output selection.
- Effects access.
- Additional player tools.

Ensure every control is functionally connected.

## 10.4 Fullscreen/cinema player

Preserve the desktop-exclusive experience.

Finalize:

- Album artwork.
- Lyrics.
- Blur treatment.
- Active lyric highlighting.
- Playback controls.
- Progress.
- Track metadata.
- Secondary actions.
- Fullscreen transitions.
- Keyboard controls.
- Responsive behaviour.

The cinema/fullscreen composition should remain a desktop-specific experience.

## 10.5 Other screens

Complete:

- Library.
- Albums.
- Artists.
- Playlists.
- Search.
- Explore.
- Radio.
- Downloads.
- History.
- Settings.
- Account management.
- Provider integrations.
- Dialogs.
- Menus.
- Empty and error states.

## 10.6 Interaction and polish

Verify:

- Hover.
- Focus.
- Pressed.
- Selected.
- Disabled.
- Loading.
- Tooltips.
- Keyboard shortcuts.
- Focus management.
- Window resizing.
- Scaling.
- Animation.
- Reduced-motion behaviour.

## 10.7 Completion criteria

- [ ] All major screens are visually finalized.
- [ ] No temporary or inconsistent styling remains.
- [ ] Player dock is fully functional.
- [ ] Cinema player is fully functional.
- [ ] Keyboard interactions work.
- [ ] Window resizing is handled.
- [ ] Loading and error states are complete.
- [ ] Visual regression checks pass.

---

# 11. PHASE 8: ANDROID DESIGN CONVERGENCE

**Priority: High**

Android must become recognizably Sonora while retaining a mobile-native experience.

## 11.1 Home redesign

Review:

- Header.
- Profile.
- Greeting.
- Listening statistics.
- Speed Dial.
- Artwork cards.
- Playlists.
- Recommendations.
- Navigation.
- Mini-player.

Remove borrowed visual patterns where they conflict with Sonora's own design language.

## 11.2 Mini-player and navigation dock

Align their:

- Surfaces.
- Colours.
- Typography.
- Radius.
- Icons.
- Controls.
- Spacing.
- Interaction states.

Preserve mobile-specific floating and touch-friendly behaviour where appropriate.

## 11.3 Now Playing

Redesign around the Sonora visual language.

Review:

- Artwork.
- Metadata.
- Lyrics.
- Playback controls.
- Progress.
- Volume.
- Quality information.
- Output selection.
- Queue.
- Additional actions.

Maintain the immersive mobile experience.

## 11.4 Landscape mode

Create a deliberate landscape composition.

Possible arrangement:

- Artwork on the left.
- Track information and lyrics in the centre.
- Playback controls on the right.
- Compact dock or bottom control strip.
- Responsive queue access.

Do not merely rotate the portrait screen.

## 11.5 Desktop and mobile relationship

Define three experiences:

1. Android portrait: touch-first player.
2. Android landscape: desktop-inspired compact player.
3. Windows fullscreen: desktop cinema experience.

They should share visual semantics without being forced into identical layouts.

## 11.6 Other screens

Bring all remaining Android screens into the shared visual language.

## 11.7 Completion criteria

- [ ] Apple Music/Neptune-derived inconsistencies have been addressed.
- [ ] Sonora design tokens are used.
- [ ] Buttons and colours match the desktop identity.
- [ ] Player controls have consistent semantics.
- [ ] Landscape experience is finalized.
- [ ] Mobile-specific usability is preserved.
- [ ] All screens have consistent styling.
- [ ] Visual regression checks pass.

---

# 12. PHASE 9: BACKUP, RESTORE, DATABASE AND SYNCHRONIZATION

**Priority: Critical**

User data must be protected.

## 12.1 Database integrity

Audit:

- Schema definitions.
- Migrations.
- Transactions.
- Foreign keys.
- Constraints.
- Indexes.
- Duplicate records.
- Concurrent writes.
- Recovery.
- Version compatibility.

## 12.2 Backup

Verify:

- Complete data coverage.
- Correct serialization.
- Versioned formats.
- Metadata.
- Checksums.
- Validation.
- Cross-platform compatibility.
- Interrupted backup recovery.

## 12.3 Restore

Verify:

- Backup inspection.
- Format compatibility.
- Checksum validation.
- Atomic replacement.
- Rollback.
- Existing-data protection.
- Failed-restore recovery.
- Migration handling.

## 12.4 Synchronization

Audit:

- Device identity.
- Pairing.
- Authentication.
- Event delivery.
- Duplicate events.
- Conflicting updates.
- Offline operation.
- Reconnection.
- Retry.
- History reconciliation.
- State consistency.

## 12.5 Cross-platform compatibility

A backup produced by Windows must be correctly interpreted by Android, and vice versa, for all supported data.

Verify actual data rather than assuming compatibility from matching filenames or formats.

## 12.6 Completion criteria

- [ ] Backup coverage verified.
- [ ] Restore compatibility verified.
- [ ] Checksums verified.
- [ ] Atomic replacement tested.
- [ ] Rollback tested.
- [ ] Migration compatibility tested.
- [ ] History synchronization verified.
- [ ] Conflict handling verified.
- [ ] Interrupted operations recover safely.
- [ ] No known data-loss defect remains.

---

# 13. PHASE 10: PLAYBACK AND AUDIO RELIABILITY

**Priority: Critical**

Playback is the central product experience.

## 13.1 Playback state

Verify:

- Correct state transitions.
- Play/pause.
- Resume.
- Seek.
- Track changes.
- Queue changes.
- Repeat.
- Shuffle.
- Source switching.
- Playback completion.
- Error recovery.

## 13.2 Queue

Test:

- Rapid next/previous.
- Multiple insertions.
- Removal.
- Reordering.
- Clearing.
- Repeat-one.
- Repeat-all.
- Shuffle.
- Queue restoration.
- Duplicate operations.
- Concurrent changes.

## 13.3 Audio engine

Audit:

- Initialization.
- Shutdown.
- Stream lifecycle.
- Buffering.
- Audio output.
- Device changes.
- Crossfade.
- Gapless transitions.
- DSP handoff.
- Audio effects.
- Sample-rate handling.
- Channel handling.
- Recovery.

## 13.4 Source and provider resolution

Verify:

- Source selection.
- Fallback.
- Unavailable tracks.
- Expired URLs.
- Authentication expiry.
- Network interruption.
- Provider errors.
- Stream changes.
- Retry.

## 13.5 Platform-specific playback

Android:

- Background playback.
- Foreground service.
- MediaSession.
- Notification controls.
- Lifecycle changes.
- Audio focus.
- Device output changes.

Windows:

- Native audio lifecycle.
- System media controls.
- Device switching.
- Window/application lifecycle.
- Audio interruption.
- Output recovery.

## 13.6 Completion criteria

- [ ] Playback state is authoritative.
- [ ] Queue operations are reliable.
- [ ] Audio lifecycle is correct.
- [ ] Source transitions are verified.
- [ ] DSP functionality is verified.
- [ ] Background playback is stable.
- [ ] Recovery paths are tested.
- [ ] No unresolved critical playback issue remains.

---

# 14. PHASE 11: PROVIDER AND INTEGRATION RELIABILITY

**Priority: High**

Audit every supported external integration.

## 14.1 Authentication

Verify:

- Login.
- Logout.
- Token storage.
- Token refresh.
- Expiration.
- Revocation.
- Reconnection.
- Invalid credentials.
- Permission failures.

## 14.2 Provider APIs

Verify:

- Request construction.
- Response parsing.
- Pagination.
- Rate limits.
- Timeouts.
- Retry.
- Network failure.
- Malformed responses.
- Unavailable resources.
- API changes.

## 14.3 Metadata and media

Verify:

- Track identity.
- Album identity.
- Artist identity.
- Artwork.
- Duration.
- Quality information.
- Source URLs.
- Provider metadata.
- Duplicate resolution.

## 14.4 Completion criteria

- [ ] All integrations have an inventory.
- [ ] Authentication flows are verified.
- [ ] Expiry and reconnection work.
- [ ] API errors are handled.
- [ ] Invalid data cannot corrupt application state.
- [ ] Platform behaviour is consistent.

---

# 15. PHASE 12: SYSTEM-WIDE TESTING AND REGRESSION

**Priority: Critical**

A comprehensive testing strategy must cover all application layers.

## 15.1 Rust tests

- Domain logic.
- Playback.
- Queue.
- Library.
- Playlists.
- Settings.
- Downloads.
- History.
- Database.
- Backup.
- Restore.
- Synchronization.
- Integrations.
- Error handling.

## 15.2 Android tests

- Rust bridge.
- Platform adapters.
- ViewModels.
- UI state.
- Navigation.
- Compose components.
- Playback service.
- MediaSession.
- Background behaviour.
- Lifecycle.
- Persistence integration.

## 15.3 Desktop tests

- Tauri commands.
- Bridge.
- TypeScript services.
- State integration.
- React components.
- Navigation.
- Player controls.
- Fullscreen mode.
- Window behaviour.
- Keyboard shortcuts.

## 15.4 Cross-platform contract tests

Run equivalent scenarios through both application adapters.

Verify:

- Same command semantics.
- Same domain results.
- Same persistence expectations.
- Same error interpretation.
- Same playback state.
- Same queue behaviour.
- Same backup compatibility.

## 15.5 Reliability scenarios

Test:

- Network disconnection.
- Network restoration.
- Application termination.
- Process restart.
- Rapid user input.
- Concurrent requests.
- Duplicate events.
- Stale asynchronous responses.
- Provider authentication expiry.
- Corrupt data.
- Invalid backup.
- Interrupted restore.
- Storage exhaustion.
- Device switching.

## 15.6 UI regression

Use screenshots and interaction tests for important screens.

Verify:

- Home.
- Library.
- Search.
- Now Playing.
- Fullscreen player.
- Settings.
- Dialogs.
- Navigation.
- Loading and empty states.

## 15.7 Completion criteria

- [ ] Relevant unit tests pass.
- [ ] Integration tests pass.
- [ ] Cross-platform contracts pass.
- [ ] Critical UI flows pass.
- [ ] Failure scenarios are tested.
- [ ] Regression coverage exists.
- [ ] No known release-blocking defect remains.

---

# 16. PHASE 13: PERFORMANCE AND RESOURCE OPTIMIZATION

**Priority: High**

Optimization should be evidence-based.

## 16.1 Startup

Measure:

- Application startup.
- Rust runtime initialization.
- Database initialization.
- UI rendering.
- First playback readiness.

## 16.2 Memory

Inspect:

- Memory leaks.
- Large artwork caches.
- Unreleased audio resources.
- Unnecessary state retention.
- Background tasks.
- Database connections.

## 16.3 CPU and audio

Inspect:

- Audio thread behaviour.
- DSP overhead.
- Excessive rendering.
- Unnecessary polling.
- Background synchronization.
- Large metadata operations.

## 16.4 Network

Inspect:

- Redundant requests.
- Caching.
- Pagination.
- Retry storms.
- Concurrent downloads.
- Provider API usage.

## 16.5 Completion criteria

- [ ] Performance baselines exist.
- [ ] Major bottlenecks are identified.
- [ ] Critical resource leaks are fixed.
- [ ] Playback remains stable under sustained use.
- [ ] No optimization compromises correctness.

---

# 17. PHASE 14: RELEASE AND DISTRIBUTION HARDENING

**Priority: Critical**

## 17.1 Windows

- Release build.
- Installer.
- Installation.
- Upgrade.
- Uninstallation.
- Data preservation.
- Application launch.
- Native integrations.
- Update process.
- Release artifacts.

## 17.2 Android

- Release build.
- APK/AAB validation.
- Fresh installation.
- Upgrade.
- Permissions.
- Background playback.
- Notifications.
- Data migration.
- Release signing.
- Distribution readiness.

## 17.3 Versioning

Establish:

- Application version.
- Backend version.
- Database schema version.
- Backup format version.
- Bridge/API compatibility version.

Avoid independent versioning that creates incompatible states.

## 17.4 Release checklist

- [ ] Release builds pass.
- [ ] Installers are verified.
- [ ] Fresh installations work.
- [ ] Upgrades work.
- [ ] Data survives upgrades.
- [ ] Provider integrations work.
- [ ] Playback works.
- [ ] Backup and restore work.
- [ ] Known limitations are documented.
- [ ] Release notes are accurate.

---

# 18. FEATURE COMPLETION TRACKER

Maintain one central feature matrix in [SONORA_IMPLEMENTATION_TRACKER.md](SONORA_IMPLEMENTATION_TRACKER.md).

Recommended columns:

| Field | Meaning |
|---|---|
| Feature | User-facing capability |
| Android UI | Screen/control availability |
| Windows UI | Screen/control availability |
| Rust backend | Authoritative implementation |
| Persistence | Data storage |
| Error handling | Failure behaviour |
| Tests | Relevant coverage |
| Parity | Cross-platform verification |
| Status | Current completion state |
| Notes | Known limitations |

Use these status definitions:

- NOT IMPLEMENTED
- UI ONLY
- BACKEND ONLY
- PARTIAL
- IMPLEMENTED
- FUNCTIONAL
- PERSISTENT
- TESTED
- PARITY VERIFIED
- COMPLETE

A feature must not be marked COMPLETE simply because the interface exists.

---

# 19. AI AGENT EXECUTION STRATEGY

The project should be developed through controlled workstreams.

## 19.1 Agent responsibilities

**Architecture agent**
- Audits structure.
- Defines module boundaries.
- Reviews ownership.
- Documents decisions.

**Rust agent**
- Owns RustCore migration.
- Implements shared business logic.
- Maintains domain contracts.

**Desktop agent**
- Owns React/TypeScript frontend.
- Implements desktop UI.
- Integrates with the Rust backend.

**Android agent**
- Owns Kotlin/Compose frontend.
- Implements Android UI.
- Maintains native adapters.
- Integrates with RustCore.

**Design-system agent**
- Owns canonical design-token specification.
- Maintains component specifications.
- Reviews cross-platform visual consistency.

**Testing agent**
- Maintains test coverage.
- Runs regressions.
- Verifies cross-platform behaviour.

## 19.2 Parallel work rules

- Do not let agents modify the same central files independently.
- Assign clear file/module ownership.
- Use isolated branches or worktrees.
- Define interfaces before parallel implementation.
- Review integration changes.
- Do not merge unverified refactors.
- Keep architectural changes separate from unrelated UI work.

## 19.3 Model allocation

Use higher-reasoning models for:

- Architecture audits.
- RustCore migration design.
- Concurrency.
- Database correctness.
- Cross-platform state.
- Synchronization.
- Complex playback bugs.

Use efficient coding models for:

- Individual components.
- Bounded screen refactors.
- Routine styling.
- Test implementation.
- Repetitive integration tasks.
- Small, well-specified bug fixes.

Do not spend expensive reasoning capacity on repetitive work that already has a stable specification.

---

# 20. MASTER IMPLEMENTATION ORDER

The following is the recommended dependency order.

| Order | Workstream | Priority |
|---|---|---|
| 0 | Full architecture and repository audit | Critical |
| 1 | Project organization and file decomposition | Critical |
| 2 | Component ownership and reusable UI architecture | Critical |
| 3 | Centralized design tokens and styling | Critical |
| 4 | AI governance and automated quality gates | Critical |
| 5 | RustCore and legacy Kotlin migration audit | Critical |
| 6 | Shared backend contracts and ownership | Critical |
| 7 | Complete Kotlin backend migration to Rust | Critical |
| 8 | Remove obsolete backend duplication | Critical |
| 9 | Feature parity implementation | Critical |
| 10 | Windows final client polish | High |
| 11 | Android design convergence | High |
| 12 | Backup, restore and database correctness | Critical |
| 13 | Playback and audio reliability | Critical |
| 14 | Provider integration reliability | High |
| 15 | Cross-platform regression testing | Critical |
| 16 | Performance optimization | High |
| 17 | Release hardening | Critical |

Some workstreams can overlap after their interfaces are stable.

Do not postpone all testing until the end. Testing is required throughout every phase.

---

# 21. FINAL SONORA DEFINITION OF DONE

Sonora can be considered ready for its next stable major release when all the following conditions are satisfied.

## Architecture

- [ ] Clean and documented repository structure.
- [ ] Maintainable frontend modules.
- [ ] No major unexplained responsibility overload.
- [ ] Clear component ownership.
- [ ] Clear state ownership.
- [ ] Stable shared contracts.
- [ ] No unnecessary duplicate business logic.

## Rust migration

- [ ] Shared application backend fully implemented in Rust.
- [ ] Legacy Kotlin business logic migrated.
- [ ] Android uses RustCore.
- [ ] Windows uses the same authoritative backend.
- [ ] Platform-native adapters remain functional.
- [ ] No obsolete parallel backend remains.

## Engineering governance

- [ ] Root AI instructions.
- [ ] Nested platform instructions.
- [ ] Architecture documentation.
- [ ] Design-system documentation.
- [ ] Automated formatting.
- [ ] Linting.
- [ ] Type checking.
- [ ] Dependency checks.
- [ ] CI regression checks.

## Design

- [ ] One recognizable Sonora identity.
- [ ] Centralized design tokens.
- [ ] Consistent components.
- [ ] Windows visual polish completed.
- [ ] Android design convergence completed.
- [ ] Landscape mode refined.
- [ ] Desktop fullscreen experience completed.
- [ ] Responsive and accessible interactions.

## Functionality

- [ ] Feature inventory complete.
- [ ] Android feature coverage verified.
- [ ] Windows feature coverage verified.
- [ ] Shared backend behaviour verified.
- [ ] No UI-only feature falsely marked complete.
- [ ] Intentional platform differences documented.

## Reliability

- [ ] Playback state reliable.
- [ ] Queue operations reliable.
- [ ] Audio engine lifecycle reliable.
- [ ] Integrations handle failures.
- [ ] Authentication recovery works.
- [ ] Database migrations verified.
- [ ] Backup and restore verified.
- [ ] Synchronization verified.
- [ ] Interrupted operations recover safely.
- [ ] No known critical data-integrity defect.

## Testing

- [ ] Rust tests.
- [ ] Android tests.
- [ ] Desktop tests.
- [ ] Integration tests.
- [ ] Cross-platform contract tests.
- [ ] UI regression tests.
- [ ] Failure-recovery tests.
- [ ] Release builds verified.

## Product readiness

- [ ] Windows installer verified.
- [ ] Android release package verified.
- [ ] Fresh installation verified.
- [ ] Upgrade verified.
- [ ] Existing data preserved.
- [ ] Performance acceptable.
- [ ] Known limitations documented.
- [ ] Release documentation accurate.

---

# 22. EXECUTION PHILOSOPHY

The most important objective is not to maximize the number of refactored files or implemented features.

It is to establish a system in which:

- Every feature has a clear owner.
- Every domain has one authoritative implementation.
- Every component has a clear responsibility.
- Every style has a canonical definition.
- Every AI agent follows the same engineering rules.
- Every platform implements the same application contracts.
- Every feature has a verifiable completion status.
- Every important failure path is handled.
- Every significant change can be tested.

Sonora should not require another major architectural cleanup after this initiative.

The result should be a codebase where adding a feature is predictable, modifying a component does not unexpectedly break unrelated screens, and Android and Windows remain consistent as the application evolves.

**Final objective: One Sonora. One authoritative Rust application backend. Two native frontend implementations. One coherent design language. Complete functionality. Verified reliability. Maintainable engineering.**
