# Command Recipes

## Inspect Available Commands

- `stm32tool --help`
- `stm32tool init --help`
- `stm32tool create --help`
- `stm32tool generate --help`
- `stm32tool purge --help`
- `stm32tool update --help`

## Create A New Project

- Use `stm32tool create <PROJECT_NAME>` for a brand-new project directory; it creates the directory and immediately performs initialization.
- Add `--skip-init` to create the project skeleton only, without initialization.
- `--run-init` still parses for backward compatibility but only logs a warning that initialization already runs by default.
- If you also pass `--skip-generate-user-code`, `--skip-generate-clang-format`, or `--force`, those flags apply to the `init` step that runs by default; they are ignored when `--skip-init` is present.
- `--skip-generate-user-code` skips both `UserCode/app.cpp` and the conditional `UserCode/memory.hpp`.

## Initialize An Existing Project

- Use `stm32tool init` from the project root after the `.ioc` file is already present.
- Add `--skip-generate-user-code` when the agent must not touch `UserCode/app.cpp` or `UserCode/memory.hpp`.
- Add `--skip-generate-clang-format` when the agent must not write `.clang-format`.
- Add `--force` only when overwriting templated files is intended; existing `.gitignore` and `UserCode/` files are otherwise preserved.
- Expect `init` to patch `CMakeLists.txt` to `CMAKE_CXX_STANDARD 20` (including upgrading an existing C++17 default) and to emit the C++20 compatibility warning.
- Expect `UserCode/memory.hpp` only when the `.ioc` declares `Mcu.CPN=STM32H723VET6`; the header defines the `MEM_*` section macros and is skipped by `--skip-generate-user-code`.
- Expect `init` to rewrite `CMAKE_C_FLAGS_DEBUG` and `CMAKE_CXX_FLAGS_DEBUG` from `-O0 -g3` to `-O2 -g3` in `cmake/gcc-arm-none-eabi.cmake` when that file exists.

## Regenerate After `.ioc` Changes

- Use `stm32tool generate` from the project root.
- Expect the C++20 compatibility warning; `generate` does not apply CMake patches, so run `init` afterward for the C++20 default and other configuration changes.
- Fix missing or ambiguous `.ioc` files before retrying.
- When generation fails on Windows, check `STM32CubeMX_PATH`.
- When generation fails on Linux or macOS, check whether `stm32cubemx` is available in `PATH`.

## Clean Ignored Build Output

- Use `stm32tool purge` only when the user wants to remove ignored files and directories.
- Remember that `purge` maps to `git clean -fdX`.

## Update The Tool

- Use `stm32tool update --check` when the user only wants to know whether a newer release exists.
- Use `stm32tool update --yes` in agent sessions, because the interactive prompt requires a TTY.
- Only Windows and Linux release assets exist; other platforms must update manually.

## Expected Side Effects

- `create`: creates the project directory, writes the `.ioc`, generates the selected STM32CubeMX project skeleton, and then runs the `init` side effects below unless `--skip-init` is given.
- `init`: initializes Git, writes `.gitignore` (keeps `.ld` scripts, ignores `cmake/stm32cubemx/`), optionally writes `.clang-format`, optionally writes `UserCode/app.cpp` and the STM32H723VET6-only `UserCode/memory.hpp`, patches `CMakeLists.txt` to C++20, rewrites debug flags in `cmake/gcc-arm-none-eabi.cmake`, and optionally bootstraps `cpkg` with the tool's initial dependency table (default `memory::StaticObject`). It emits the C++20 compatibility warning.
- `generate`: emits the C++20 compatibility warning and reruns STM32CubeMX code generation with the CMake toolchain; it does not apply `init` patches.
- `purge`: deletes ignored files and directories from the repository. Because `.ld` scripts and `cmake/gcc-arm-none-eabi.cmake` are tracked, they are not removed.
- `update`: replaces the running `stm32tool` executable with the newest published release for the current platform, after verifying its sha256 digest. It refuses to touch binaries under a Cargo `target/` directory.
