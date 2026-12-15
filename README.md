# OpenBud

A local-first **persistent AI companion** built in **Rust** on top of the **OpenCode** runtime (`opencode serve`), available both as a single-binary **local web app** and a **Tauri v2 desktop app**.

## Architecture

- **`crates/openbud-core`**: SQLite persistence (agents, goals, routines, tasks, approvals, connectors, audit logs), file-backed memory (`profile.md`, `goals.md`, `projects.md`, `learnings.md`) + background **dreaming** consolidation, `opencode serve` process supervisor & HTTP client, and the Tokio routine scheduler.
- **`crates/openbud-server`**: Axum HTTP + SSE server (`http://127.0.0.1:4098`) that embeds the compiled React frontend via `rust-embed`.
- **`web/`**: React + TypeScript + Tailwind CSS UI featuring a 3-pane companion workspace, inline approval cards, task/digest feed, memory editor, connectors, and audit trail.
- **`src-tauri/`**: Tauri v2 desktop wrapper with system tray support.

## Quick Start

### 1. Build the Frontend
```powershell
cd web
pnpm install
pnpm build
```

### 2. Run as a Single-Binary Local Web App
```powershell
cargo run -p openbud-server
```
Then open [http://127.0.0.1:4098](http://127.0.0.1:4098).

### 3. Run Tests
```powershell
cargo test
```

### 4. Run as a Desktop App (Tauri)
```powershell
cd src-tauri
cargo tauri dev
```
