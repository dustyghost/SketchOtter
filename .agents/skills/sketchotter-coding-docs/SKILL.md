---
name: sketchotter-coding-docs
description: Review or update SketchOtter contributor, architecture, build, testing and Rust API documentation. Use for stale commands, examples, module ownership or code contracts.
---

# Check the contributor path

Follow [the shared workflow](../../../docs/maintaining-documentation.md).

1. Start with CONTRIBUTING.md, docs/development.md, docs/testing.md and
   docs/architecture.md. Follow relevant links into architecture notes,
   crate READMEs, Rust doc comments and examples. Identify the concrete
   task a new contributor needs to complete.
2. Compare setup and command examples with rust-toolchain.toml, Cargo
   manifests, Taskfile.yml, scripts and CI. Check working directory, tool
   versions, platform prerequisites, flags and expected output. Distinguish
   local checks from CI and release jobs.
3. Trace ownership and API claims to actual modules, signatures, callers
   and tests. Check invariants, error cases and compatibility promises.
   Explain why a design constraint exists, what depends on it and what a
   maintainer must recheck when changing it. Cite decisions or tests and
   flag unknown rationale instead of guessing.
   For example, verify an undo limit against history code and its tests
   before changing the architecture table.
4. Prefer one runnable minimal example with an observable result. Try the
   smallest safe relevant command or doctest when feasible. Never run a
   publishing or destructive command just to validate its spelling.
5. Check renamed paths and symbols across references. Keep rationale that
   explains a current constraint. Remove obsolete setup steps and duplicate
   explanations in update mode. Limit source edits to documentation and
   report implementation defects separately.
