# Contributing to Swara Studio

Thank you for your interest in improving Swara Studio! Contributions via
**Pull Requests** and **Issues** are welcome.

## Important License Notice
Swara Studio is **source-available and proprietary** — see [LICENSE](./LICENSE).
You may fork and clone this repository **solely to submit Pull Requests back to
this official repository**. Copying, re-hosting, or redistributing Swara Studio
is not permitted.

By submitting a Pull Request, you agree to Section 4 of the [LICENSE](./LICENSE),
granting the Copyright Holder permission to include and distribute your changes.

## How to Submit a Pull Request
1. Fork the repository on GitHub and create a feature branch.
2. Make focused, accessible, well-tested changes.
3. Verify locally:
   - Frontend: `cd frontend && bun install && bun run check && BASE_PATH="" bun run build`
   - Backend: `cargo test --features server`
4. Open a Pull Request describing **what** changed and **why**.
5. Once reviewed and merged into `main`, GitHub Actions automatically creates a
   new **Release** and deploys the update to `https://studio.swarupbaral.in/`.
