# Engineering guide

[Documentation home](../README.md#documentation) · [Contributing](../CONTRIBUTING.md)

For a first change, [set up the checkout](development.md), find the [owning module](architecture.md#ownership-and-responsibilities) and [choose a regression](testing.md#choose-a-regression). Start the [QA record](qa-workflow.md) before editing.

## Change a behaviour

| I need to… | Follow this path |
| --- | --- |
| Add a command | [Action identity and shortcuts](architecture/integration.md#register-an-action) · [UI design](ui-design.md) |
| Implement a mesh edit | [Worked example](architecture/mesh-operation.md) · [Attribute preservation](architecture/mesh-operation.md#decide-what-survives) |
| Fix a tool that commits on Escape | [Stroke lifecycle](architecture/editing.md#stroke-history-and-cancellation) · [Worker cancellation](architecture/integration.md#interaction-and-worker-ownership) |
| Change how a scene saves | [Format thresholds and migration](architecture/storage.md) · [File confirmation](architecture/integration.md#file-actions-and-confirmation) |
| Change appearance or performance | [Material evaluation](materials.md) · [GPU validation](gpu-rendering.md#validation) |
| Update help or prepare a release | [Documentation maintenance](maintaining-documentation.md) · [Release checklist](release-checklist.md) |

## Find the evidence behind a decision

Use [architecture](architecture.md) for current contracts. Check the implementation and focused tests when a historical result differs from the current code.

- **Research** records alternatives and constraints. See [adaptive sculpting](research/adaptive-sculpt-review.md) and [detail baking](research/detail-baking-studio-workflows.md).
- **Design decisions** include the [design review and planned extensions](design-renewal.md) and [renderer migration](wgpu-migration.md). Check the status of a proposal before depending on it.
- **Validation** records results for specific builds and inputs. Compare [mesh invariants](validation/mesh-invariants-2026-11-20/README.md) and [the focused harness measurements](validation/testing-batch-2026-11-22/README.md).
- **QA records** live in [qa/records](qa/records/). Look up the change in its PR diff. A record describes the reviewed revision. Recheck affected claims after changing it.
- **Planning** lives in [SketchOtter Development](https://github.com/users/dustyghost/projects/6). The [roadmap](roadmap.md) separates candidates from delivered milestones.
