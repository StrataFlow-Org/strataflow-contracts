# Contributing to StrataFlow Contracts

Thank you for your interest in contributing to the **StrataFlow Soroban Smart Contracts**! This project welcomes open-source community contributions.

---

## 🛠️ Prerequisites

1. **Rust & Cargo**:
   Install the stable Rust toolchain:
   ```bash
   rustup default stable
   rustup target add wasm32-unknown-unknown
   ```
2. **Soroban CLI** (recommended for local simulation and deployment):
   ```bash
   cargo install --locked soroban-cli
   ```

---

## 🧪 Local Testing & Verification

Before submitting any pull request, ensure that all tests and linter checks pass with zero warnings:

```bash
# Run full unit and invariant test suite (37 tests)
cargo test

# Run Clippy with strict zero-warning enforcement
cargo clippy --all-targets -- -D warnings

# Build the release Wasm target
stellar contract build
```

---

## 🛡️ Smart Contract Development Standards

- **Checks-Effects-Interactions (CEI)**: Always mutate storage and update internal balances before issuing token transfers.
- **Resource Consciousness**: Minimize memory footprints. Dynamic structures must be partitioned into `storage().persistent()` entries rather than instance storage.
- **Arithmetic Safety**: Always use checked arithmetic (`checked_add`, `checked_sub`, `checked_mul`, `checked_div`) to prevent overflows.
- **Explicit Invariant Tests**: Any new contract feature must include accompanying invariant and property tests in `src/test.rs`.

---

## 🌿 Contribution Workflow

1. Fork or branch from `main`:
   ```bash
   git checkout -b feat/your-contract-improvement
   ```
2. Follow Conventional Commits:
   - `feat(contract): ...`
   - `fix(security): ...`
   - `test(invariant): ...`
   - `docs(readme): ...`
3. Ensure no local snapshot files with line-ending churn are committed.
4. Open a pull request with an explanation of your modifications.

---

## 🌊 Contributing through the Stellar Wave

StrataFlow takes part in the [Drips Stellar Wave](https://www.drips.network/wave). Issues eligible for Wave points carry the [`Stellar Wave`](https://github.com/StrataFlow-Org/strataflow-contracts/issues?q=is%3Aissue+is%3Aopen+label%3A%22Stellar+Wave%22) label, plus a `complexity:` label (trivial / medium / high) that matches the points in the Wave app.

1. Pick an unassigned `Stellar Wave` issue and comment to request assignment. Please hold one Wave issue at a time.
2. Read the issue's acceptance criteria; ask questions on the issue before you start coding, not in the PR.
3. Open a PR that references the issue (`Closes #N`), and include test output. For UI work, include a screenshot or short recording.
4. AI-assisted code is fine, but you must have run it and be able to explain it. Untested or unreviewed generated PRs will be closed.

The cross-repo plan lives in [ROADMAP.md](https://github.com/StrataFlow-Org/strataflow-web/blob/main/ROADMAP.md).

---

## 📜 Code of Conduct

All contributors are expected to abide by our [Code of Conduct](CODE_OF_CONDUCT.md).
