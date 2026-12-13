# ADR-0003 — Languages and tooling

**Status:** Proposed  
**Date:** 2026-12-13

## Decision

- Backend: Rust, in apps/backend/.
- Desktop agent: Rust.
- Web frontend: TypeScript.
- Mobile, later: Expo React Native + TypeScript.
- JavaScript tooling and scripts: Bun.
- Rust dependencies and workspace: Cargo.
- Cross-language protocol contract: canonical specification and machine-readable schemas, with generated bindings where appropriate.

The root package.json may centralize Bun commands without defining a Bun workspace. No pnpm-workspace.yaml will be used. JavaScript application manifests live in their respective app/package directories. Root Cargo.toml manages Rust workspace members.

No project scaffolding or dependency installation occurs during the documentation phase.
