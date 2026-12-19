# Sculpt and build baseline

Measured on Linux x86-64 with Rust 1.99.0, 7.6 GiB RAM, one Cargo job and one test thread. The baseline binary came from 3ee0382. The cleanup binary used the Rust files in this change. Both used the unoptimized test profile, debug symbols off and incremental compilation disabled.

| Workload | Wall time | Peak RSS (KiB) |
| --- | ---: | ---: |
| Cleanup library test build with cached dependencies | 157.70 s | 2,814,776 |
| [Focused cleanup tests](focused.txt), 81 passed and three Vulkan captures ignored | 51.25 s | 126,288 |
| Stroke profile on 3ee0382 | 42.01 s | 515,428 |
| Stroke profile after cleanup | 42.02 s | 499,972 |

[CPU timings in milliseconds](strokes.csv) cover three consecutive dabs per brush on two subdivided starting spheres. Each display measurement includes the live display update or rebuild. The initial display construction is outside the dab timers. The profile excludes window input, GPU presentation and release optimizations.

The fully visible stroke cache now uses existing display index buffers. Filtered displays retain a complete copy for validation. Peak RSS was about 15 MiB lower in this run. One run per build under varying host memory pressure cannot establish a repeatable speed or memory improvement. The first Paint dab on 301,058 vertices took about 2.9 seconds on both builds. Check an optimized build before drawing conclusions about artist-visible latency.

## Reproduce

From the worktree root, check host memory and competing builds first. Use an existing target directory with cached dependencies for a comparable rebuild. Time the build only when sources have changed. Each command reports elapsed seconds and Linux peak RSS for the largest child process, not aggregate system memory.

```sh
export CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_INCREMENTAL=false
measure_sketchotter() {
  flock -n /home/mark/.cache/codex-build.lock python3 -c 'import resource,subprocess,time,sys; t=time.monotonic(); r=subprocess.run(sys.argv[1:]); print(time.monotonic()-t,resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss); sys.exit(r.returncode)' "$@"
}
measure_sketchotter cargo test --locked -j 1 --lib --no-run
# Set test_binary to the executable path printed by Cargo.
measure_sketchotter "$test_binary" --ignored --nocapture --test-threads=1 gpu_load_profile_strokes
```

For the focused pass, supply the test names in [focused.txt](focused.txt) to the same executable with `--test-threads=1`. The three ignored controls run separately in GPU CI.
