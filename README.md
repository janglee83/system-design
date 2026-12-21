# System Design Lab

Internal learning platform for system design. All commands run inside the dev container.

## Setup

    docker compose build dev
    ./dev pnpm install

## Everyday commands

| Command | What it does |
|---|---|
| `./dev pnpm test` | Full suite: rustfmt check, Rust tests, clippy, type freshness, wasm + TS tests, CLI perf budget, parity check against `fixtures/parity` |
| `./dev cargo test -p sim-core` | Engine tests only |
| `./dev cargo run -p sim-cli -- check fixtures/golden` | Check golden fixtures |
| `./dev cargo run -q -p sim-cli -- parity fixtures/parity` | Parity check: compare the engine with the committed reference results (offline) |
| `./dev cargo run -p sim-cli -- run fixtures/golden/web-tier-surge-single.json fixtures/golden/web-tier-surge-scaled.json` | Compare two designs side by side |
| `./dev pnpm build:sim` | Build the wasm packages into `packages/sim/wasm/` |
| `./dev cargo bench -p sim-core` | Native benchmark |
| `docker compose up web` | Run the app at http://localhost:3000 (Next dev server, hot reload). The server listens on 0.0.0.0 inside the container only; compose publishes it on 127.0.0.1 |
| `./dev pnpm test:web` | App lint, typecheck, production build and Playwright e2e + axe |
| `./dev pnpm --filter @sd/web test` | App unit tests only |

## App

The Lab, Learn and Challenges pages live in `apps/web` (Next.js). The simulation runs in a web
worker on the same engine as the CLI, compiled to WebAssembly.

- **Run it:** `docker compose up web`, then open http://localhost:3000 (Vietnamese by default;
  English at `/en`).
- **Test it:** `./dev pnpm test:web` runs lint, typecheck, the production build (with the e2e engine
  hook, `NEXT_PUBLIC_E2E=1`) and the Playwright suite: functional journeys, axe accessibility checks,
  visual baselines and performance budgets. Unit tests alone: `./dev pnpm --filter @sd/web test`.
- **When an e2e test fails:** the HTML report is in `apps/web/playwright-report/` (open
  `index.html`); traces of failed tests are in `apps/web/test-results/`.
- **Visual baselines** (`apps/web/e2e/visual.spec.ts`) run only inside the dev container and are kept
  per CPU architecture in `apps/web/e2e/__screenshots__/<arch>/` (`arm64` for a Mac's container, `x64`
  for CI). Update them only on purpose, and say why in the commit message:
  `./dev sh -c 'cd apps/web && NEXT_PUBLIC_E2E=1 pnpm build && pnpm exec playwright test e2e/visual.spec.ts --update-snapshots'`.
  For the other architecture, run the same command in an amd64 (or arm64) build of the dev image.
- **Performance:** budgets are asserted by `apps/web/e2e/perf.spec.ts`; the measured numbers are in
  `docs/perf/lab.md`.
- **What sub-project 3 delivers**, row by row, and what it defers: `docs/feature-parity.md`, section
  "Sub-project 3 delivery".

## Layout

- `crates/sim-core` — the engine (pure Rust)
- `crates/sim-cli` — native CLI
- `crates/sim-wasm` — wasm bindings
- `packages/sim` — `@sd/sim` TypeScript wrapper
- `apps/web` — the Next.js app (shell and Lab)
- `fixtures/golden` — engine contract scenarios
- `fixtures/parity` — reference results used to calibrate the engine (offline; the product never calls any external site)
- `docs/superpowers` — specs and plans
