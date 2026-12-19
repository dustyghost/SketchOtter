# Install and open SketchOtter

[Documentation home](../README.md#documentation) · [Make your first sculpt](guide/getting-started.md)

For the quickest start, [open a packaged build](#open-a-packaged-build).
To run the current source code, [install the build tools](#before-you-start).

## Open a packaged build

1. On the [releases page](https://github.com/dustyghost/SketchOtter/releases), download the archive for your operating system and processor (x86-64 or ARM64). Choose a packaged app rather than the source code archive.
2. Extract the archive. On Windows, install the [Microsoft Visual C++ v14 runtime](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist/) for your processor if it is missing.
3. Open `sketchotter` on Linux, `sketchotter.exe` on Windows or `SketchOtter.app` on macOS.
4. If the development notice appears, choose **Continue to SketchOtter**. You can now [make your first sculpt](guide/getting-started.md).

Releases before Alpha 5 use the old Clay Form name. See [platform limits](open-source-readiness.md) for testing coverage.

## Before you start

To **build from source**, open a terminal. You need an internet connection for the first build and enough time for Rust and the app's dependencies to download and compile.

| Requirement | What to check |
| --- | --- |
| Rust | Install through [rustup](https://rustup.rs/). Follow its instructions for your operating system, including any compiler or build tools it requests. |
| Git | Install [Git](https://git-scm.com/downloads) to download the source with the command below. |
| Linux desktop | Use a working Wayland or X11 desktop. |
| Linux graphics | Use a Vulkan-capable GPU and driver. Mesa lavapipe can also render in software. |

On Debian or Ubuntu, the Linux build also needs the Wayland and keyboard development libraries used by CI:

```sh
sudo apt-get update
sudo apt-get install --yes libwayland-dev libxkbcommon-dev
```

Other Linux distributions use different package names. This is not a complete driver installation guide; if graphics setup fails, see the [GPU setup notes](gpu-rendering.md#validation).

## Get the source and start the app

1. Install Rust and Git using the links above. If an installer asks you to restart your terminal, do so before continuing.
2. Download the repository and open its folder:

   ```sh
   git clone https://github.com/dustyghost/SketchOtter.git sketchotter
   cd sketchotter
   ```

3. From that folder, build and run SketchOtter. On a memory-limited Linux machine, follow the [build lock and job limits](testing.md#before-compiling-on-linux) first.

   ```sh
   cargo run --release --locked -j 1
   ```

   Rustup selects the compiler version in `rust-toolchain.toml`. The first build downloads dependencies; later builds reuse them. The pinned compiler and committed `Cargo.lock` keep builds reproducible.

4. Wait for the build to finish. The SketchOtter window should open. Continue with [Make your first sculpt](guide/getting-started.md) to shape and save a small moon.

To open SketchOtter again, return to the same folder and run `cargo run --release --locked -j 1`.

## If the app does not open

| What happens | Next step |
| --- | --- |
| The terminal cannot find `cargo` | Finish the rustup installation, restart the terminal and try again. |
| Downloading the source fails | Check the repository URL and your internet connection. |
| The build reports missing tools or libraries | Follow the Rust installer guidance for your operating system; on Linux, check the build libraries above. |
| The app reports a graphics error | Check your graphics driver and, on Linux, Vulkan support. See the [GPU setup notes](gpu-rendering.md#validation). |

If you need help, keep the terminal error text and note your operating system and graphics hardware. These details make a setup problem easier to investigate.

For contributor checks and screenshot tools, see [Development](development.md).
