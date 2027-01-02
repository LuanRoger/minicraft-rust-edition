# Minicraft Rust Edition — implementation guide

This independent Rust and Bevy project explores top-down, pixel-art game
development. Keep experiments small enough to run, inspect and measure.
See [the project plan](docs/plan.md) for scope and milestones. Keep roadmap
updates there and implementation conventions here.

## Caveman skills

- Use `caveman` for concise responses while preserving technical details,
  clarity and the user's language. Return to normal style if the user asks;
  use clear, uncompressed wording for safety warnings and confirmations.
- Use `caveman-explore` for broad repository discovery; skip it when the
  relevant file or symbol is already known. Use `caveman-review` for code
  reviews and `caveman-commit` when writing a commit message.
- When delegation is available and appropriate, consult `cavecrew` for its
  investigator, builder and reviewer workflows. Follow the host's delegation
  and permission rules.
- Use `caveman-help` when asked for skill guidance. Use `caveman-compress`,
  Caveman Cloud and its setup, discovery, optimization or management skills
  only when requested; follow their consent and approval requirements.
- Load the applicable skill before using it, and preserve all project
  conventions and verification requirements below.

## Engineering conventions

- Use English for identifiers, comments and documentation. Favor explicit
  ownership, small APIs, clear error handling and idiomatic Rust.
- Use Bevy's systems, plugins, task pools and renderer. Introduce a new
  dependency or abstraction for a concrete need; verify ecosystem compatibility.
  Enable only the features used by the relevant target.
- Keep `world` independent of Bevy, egui and assets. `--no-default-features`
  must build the generator and its benchmarks. Keep `game` enabled by default.
- Treat [Minicraft+](https://github.com/MinicraftPlus/minicraft-plus-revived)
  as a concept reference. Initialize with
  `git submodule update --init references/minicraft-plus` when needed. Leave
  its files and pin alone. Keep builds and runtime independent of the checkout.
  Implement behavior independently; avoid mechanical translations and assumptions
  about upstream seeds, saves, maps or protocols. Use original or authorized
  assets and retain attribution and licensing information.

## Generation, streaming and rendering

- Derive results from immutable settings, seed, signed global coordinates and
  generation stage. Avoid shared mutable RNGs and per-chunk normalization.
  Test negative coordinates, reordered generation and overlapping margins.
- Preserve continuous elevation and semantic terrain independently of sprite
  selection. Use contiguous chunk data; avoid per-tile ECS entities. Sample
  sufficient neighbors for placement rules, corners and seamless transitions.
- Bound active tasks and resident chunks. Prioritize nearby work, keep expensive
  processing off the frame thread and discard invalidated results before use.
  Apply configuration changes together and make revisits deterministic.
- Keep pixel artwork crisp with nearest sampling and pixel-aligned presentation.
  Share meshes and textures where practical. Retain CPU data only when needed.
  Static tile textures are uploaded once; rebuild affected chunk images from
  world data if their content changes. Keep dynamic shared resources editable.
- Prefer existing Bevy concurrency. Require comparable measurements before
  adding new pools, SIMD, GPU compute or specialized rendering paths.

## Development tools

- Keep egui and development instrumentation behind `debug-tools`. Reserve
  egui for developer controls. Keep player-facing UI separate and prevent
  input consumed by egui from also controlling the camera.
- Use the real generator settings in the inspector. Prefer Bevy diagnostics,
  sensible sampling intervals and bounded histories. Label unavailable metrics
  and distinguish subsystem estimates, process usage and GPU measurements.

## Verification

```sh
cargo fmt --check
for features in '--no-default-features' '' '--features debug-tools'; do
    cargo clippy --locked --all-targets $features -- -D warnings
    cargo test --locked $features
done
```

Build and run both game modes for changes affecting rendering or input.
Inspect chunk crossings, regeneration and debug interaction as relevant.
Report any unverified behavior explicitly.

For performance work, record the baseline first, change one factor at a time
where possible, and compare optimized builds with equivalent inputs. Keep
allocation instrumentation separate from time measurements. Record hardware,
profile, seeds, data sizes, uncertainty and limitations in
[docs/benchmark/](docs/benchmark/README.md). Document meaningful design changes
in [docs/terrain.md](docs/terrain.md) or a focused design note.

## graphify

This project has a knowledge graph at graphify-out/ with god nodes, community structure, and cross-file relationships.

When the user types `/graphify`, use the installed graphify skill or instructions before doing anything else.

Rules:
- When graphify-out/graph.json exists, use the graph before your first grep, search or source-file read for a codebase question, and put this rule in every subagent prompt that explores code. For a precise structural lookup, run a terse `file:line` command — `graphify def NAME`, `graphify callers NAME` / `graphify callees NAME` (add `--depth 3` for callers of callers), `graphify chain FROM TO`, `graphify importers FILE`, `graphify tests NAME`, or `graphify outline FILE`; `callers` already cross-checks with rg, so do not grep again to confirm. Use `graphify query "<question>"` for a broad question about how a feature spans files. Read raw files only for the lines these commands point to. Use `graphify path "<A>" "<B>"` for relationships and `graphify explain "<concept>"` for focused concepts. When the answer is under a Markdown heading, `graphify section "<heading>"` prints that section's text, so the .md need not be opened. These return a scoped subgraph, usually much smaller than GRAPH_REPORT.md or raw grep output.
- Dirty graphify-out/ files are expected after hooks or incremental updates; dirty graph files are not a reason to skip graphify. Only skip graphify if the task is about stale or incorrect graph output, or the user explicitly says not to use it.
- If graphify-out/wiki/index.md exists, use it for broad navigation instead of raw source browsing.
- Read graphify-out/GRAPH_REPORT.md only for broad architecture review or when query/path/explain do not surface enough context.
- After modifying code, run `graphify update .` to keep the graph current (AST-only, no API cost).
- A committed graphify-out/graph.json is rewritten whole on every build, so a large diff to it in a pull request is expected. Do not flag it as churn or suggest skipping the graph rebuild or its hooks.

## Git Workflow and Commit Discipline

Agents are responsible for creating incremental, atomic Git commits throughout implementation.

Do not accumulate an entire implementation into a single final commit.

### Commit requirements

- Follow Conventional Commits.
- Write commit messages in English.
- Use meaningful scopes corresponding to the affected subsystem.
- Use concise, imperative descriptions that accurately represent the changes.
- Group related implementation, tests and documentation into coherent commits.
- Create commits when logical units of work are complete.
- Keep each commit independently buildable and internally consistent whenever practical.
- Avoid both oversized commits and unnecessary fragmentation.
- Use commit bodies when additional architectural context or motivation is useful.
- Declare breaking changes accurately when applicable.

### Validation

Before creating a commit:

1. Review the relevant working-tree changes.
2. Run appropriate focused validation.
3. Stage only the files or hunks belonging to that logical change.
4. Review the staged diff.
5. Create the commit.

Run the complete required regression matrix before declaring the overall task complete.

Do not repeatedly execute the full regression matrix for every incremental commit.

### Repository safety

- Inspect the initial working-tree state before making changes.
- Preserve existing user changes and staged content.
- Never commit unrelated changes.
- Never commit credentials, personal saves, local settings, temporary captures or generated debugging artifacts.
- Do not use indiscriminate staging commands such as `git add -A`.
- Do not amend existing commits, rewrite history, force-push or perform destructive Git operations without explicit authorization.
- Do not push commits, merge branches, create release tags or publish releases without explicit authorization.

### Task completion

The final implementation report must include:

- Commits created during the task.
- Their abbreviated hashes and descriptions.
- Validation results.
- Any remaining uncommitted changes and their reasons.

The working tree should contain no unintended changes introduced by the agent.

Commit creation is part of the implementation workflow, not a separate task requiring confirmation.

### Push Policy

Agents are authorized and expected to create local Git commits throughout implementation.

- Never push commits or branches to any remote repository.
- Never merge pull requests or publish releases.
- Leave all local commits ready for the repository owner's review.
- Include the created commits and their validation results in the final implementation report.

The repository owner is exclusively responsible for pushing local changes.

Automated release operations performed by explicitly authorized CI/CD workflows are separate from the agent's Git permissions.
