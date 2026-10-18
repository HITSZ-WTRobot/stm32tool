# Prerequisites

## Binary Availability

- Prefer the installed `stm32tool` executable.
- Confirm the binary is reachable with `stm32tool --help` before using it in automation.
- Use `cargo run -- --help` only when the user explicitly wants to run from a source checkout.

## Platform Requirements

- Windows: set `STM32CubeMX_PATH` to the STM32CubeMX installation directory before running `generate` or workflows that invoke CubeMX.
- Non-Windows: ensure the `stm32cubemx` command is available in `PATH`.
- All platforms: this tool only supports the STM32CubeMX CMake workflow. Do not expect Makefile, Keil, IAR, or STM32CubeIDE project generation.
- All platforms: the default toolchain must support C++20, because `init` sets `CMAKE_CXX_STANDARD 20` and both `init` and `generate` warn about C++20 compiler/dependency compatibility.

## Project Layout Expectations

- `init` and `generate` expect exactly one `.ioc` file in the current working directory.
- `create` creates a new project directory and then asks the user to choose a supported MCU interactively.
- Generated application code lives in `UserCode/`; `UserCode/memory.hpp` is generated only when the `.ioc` declares exactly `Mcu.CPN=STM32H723VET6`.
- Generated HAL and middleware output should be treated as regenerated assets, not primary edit targets.
- Keep `.ld` linker scripts tracked: the default `.gitignore` does not ignore them. `cmake/stm32cubemx/` is ignored, while `cmake/gcc-arm-none-eabi.cmake` stays tracked.
- An existing `.gitignore` is preserved unless `init --force` is used; new default ignore rules do not retrofit silently.
- `init` expects `cmake/gcc-arm-none-eabi.cmake` to exist when it rewrites the Debug flags from `-O0 -g3` to `-O2 -g3`; a missing file is skipped rather than fatal.

## Optional Tools

- `git` is expected for repository initialization and the initial commit attempt performed by `init`.
- `cpkg` is optional:
  - When present, `init` runs `cpkg init` and `cpkg add --offline` for the tool's initial dependency table (default `memory::StaticObject`), then asks whether to run `cpkg sync` (the prompt is skipped when stderr is not a terminal).
  - When absent, `init` still succeeds, but the initial dependencies (default `memory::StaticObject`) must be integrated manually.
