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
- Automatic checks start before project commands with stdin/stdout/stderr all attached to terminals and no `CI` environment variable. They use a detached worker with a 3-second total network timeout and never wait for the network in the parent. Only a successfully fetched and persisted stable result starts a rolling 24-hour cooldown, including successful checks that find no new version. Failed attempts preserve any prior successful result and can retry on the next eligible command; old cached attempt times are not treated as successful checks.
- At command end, a completed newer stable result is reported from cache immediately, once per release, on stderr. An unfinished detached check continues after the CLI exits, with its result available to a later command. Automatic checks never download or install anything; failures remain silent and do not change the project command's exit status.
- Use `stm32tool update --auto-check off` to persistently disable automatic checks, `on` to re-enable, and `status` to inspect the saved setting and environment override. These commands are local-only and cannot be combined with `--check` or `--yes`.
- Use global `--no-update-check` for one invocation, or set `STM32TOOL_NO_UPDATE_CHECK=1` for the environment. Presence of that variable, even with an empty value, disables automatic checks. Explicit `update --check` is unaffected by automatic-check settings.
- Configuration/cache live under the absolute XDG config/cache roots (falling back to `$HOME/.config` and `$HOME/.cache`) on Linux, and `%APPDATA%` / `%LOCALAPPDATA%` on Windows, in `stm32tool/`. No project-directory fallback is used; unavailable user state or malformed configuration suppresses automatic checks.

## Expected Side Effects

- `create`: creates the project directory, writes the `.ioc`, generates the selected STM32CubeMX project skeleton, and then runs the `init` side effects below unless `--skip-init` is given.
- `init`: initializes Git, writes `.gitignore` (keeps `.ld` scripts, ignores `cmake/stm32cubemx/`), optionally writes `.clang-format`, optionally writes `UserCode/app.cpp` and the STM32H723VET6-only `UserCode/memory.hpp`, patches `CMakeLists.txt` to C++20, rewrites debug flags in `cmake/gcc-arm-none-eabi.cmake`, and optionally bootstraps `cpkg` with the tool's initial dependency table (default `memory::StaticObject`). It emits the C++20 compatibility warning.
- `generate`: emits the C++20 compatibility warning and reruns STM32CubeMX code generation with the CMake toolchain; it does not apply `init` patches.
- `purge`: deletes ignored files and directories from the repository. Because `.ld` scripts and `cmake/gcc-arm-none-eabi.cmake` are tracked, they are not removed.
- `update`: replaces the running `stm32tool` executable with the newest published release for the current platform, after verifying its sha256 digest. It refuses to touch binaries under a Cargo `target/` directory.
- Automatic update checks: may start a short-lived metadata-only subprocess before interactive project commands, write user-level success/notification cache files, and report completed results at command end; no project files are changed by this feature.
