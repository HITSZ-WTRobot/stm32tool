---
name: stm32tool
description: Use when an agent needs to operate the compiled `stm32tool` CLI to create, initialize, regenerate, clean STM32CubeMX CMake projects, or update the CLI itself. Covers command selection for `create`, `init`, `generate`, `purge`, and `update`; C++20 defaults and compatibility warnings; conditional STM32H723VET6 `UserCode/memory.hpp` generation; prerequisite checks such as `STM32CubeMX_PATH` or `stm32cubemx`; optional `cpkg` bootstrap behavior; and safe handling of `.ioc`, `UserCode/`, `.ld` scripts, and generated files. Do not use this skill for modifying the `stm32tool` source repository itself.
---

# Use stm32tool

## Start Here

- Confirm that the task is about using the `stm32tool` executable, not changing this repository's source code.
- Prefer the installed `stm32tool` binary. Use `cargo run -- ...` only when the user explicitly wants to validate a source checkout instead of the compiled artifact.
- Run `stm32tool --help` and the relevant subcommand `--help` before using unfamiliar flags.
- Use [references/prerequisites.md](references/prerequisites.md) before the first run in a new environment.
- Use [references/command-recipes.md](references/command-recipes.md) to pick the right command and flags.
- Treat generated CubeMX output as generated. Prefer changing the `.ioc` file and rerunning generation instead of hand-editing `Core/`, `Drivers/`, or `Middlewares/`.
- Expect C++20 defaults. `init` patches `CMakeLists.txt` to C++20 and both `init` and `generate` warn: `stm32tool defaults to C++20; ensure your compiler and dependencies support C++20.`
- Do not modify or ignore `.ld` linker scripts: the default `.gitignore` keeps them tracked.

## Choose A Workflow

### Create A New Project

- Use `stm32tool create <PROJECT_NAME>` when the project directory does not exist yet.
- Expect an interactive MCU selection prompt. Use a TTY when driving this command from an agent session.
- `create` runs `init` right after project creation by default.
- Add `--skip-init` when only the project skeleton is wanted and `init` must not run.
- `--run-init` is kept only for compatibility with older scripts; passing it logs a warning that the behavior is already the default, and behaves the same as omitting it.
- `--skip-generate-user-code`, `--skip-generate-clang-format`, and `--force` on `create` apply to the `init` step that runs by default; `--skip-init` makes all of them ineffective.
- `--skip-generate-user-code` skips both `UserCode/app.cpp` and the conditional `UserCode/memory.hpp`.

### Initialize An Existing Project

- Use `stm32tool init` from the project root after the `.ioc` file already exists.
- Use `--skip-generate-user-code` to leave `UserCode/app.cpp` and `UserCode/memory.hpp` untouched.
- Use `--skip-generate-clang-format` to skip `.clang-format` generation.
- Use `--force` only when the user wants existing templated files to be overwritten. Existing `.gitignore` and `UserCode/` files are only rewritten with `--force`.
- Expect `init` to run `git init`, generate `.gitignore`, scaffold `UserCode/`, patch `CMakeLists.txt`, rewrite debug flags in `cmake/gcc-arm-none-eabi.cmake`, attempt optional `cpkg` bootstrap, and try an initial Git commit.
- Expect `UserCode/memory.hpp` only when the single `.ioc` declares exactly `Mcu.CPN=STM32H723VET6`; H7 family or `Mcu.Name=STM32H723VETx` alone is not enough. It provides `MEM_DTCMRAM`, `MEM_RAM_AXI`, `MEM_RAM_D2`, `MEM_RAM_D3`, `MEM_ITCMRAM`, `MEM_BKUPRAM`, with `MEM_DMA` mapped to AXI RAM and `MEM_DEFAULT` to DTCMRAM.
- Expect the default `.gitignore` to keep `.ld` linking scripts and ignore CubeMX-generated `cmake/stm32cubemx/`; `cmake/gcc-arm-none-eabi.cmake` stays tracked.
- Expect `init` to raise old C++17 defaults to C++20 and rewrite `CMAKE_C_FLAGS_DEBUG` / `CMAKE_CXX_FLAGS_DEBUG` from `-O0 -g3` to `-O2 -g3` in `cmake/gcc-arm-none-eabi.cmake`.

### Regenerate CubeMX Output

- Use `stm32tool generate` from the project root after the `.ioc` file changes.
- Expect exactly one `.ioc` file in the working directory.
- On Windows, ensure `STM32CubeMX_PATH` points to the STM32CubeMX installation directory.
- On non-Windows, ensure the `stm32cubemx` command is available in `PATH`.
- Expect a C++20 compatibility warning, but no CMake configuration changes: `generate` only invokes CubeMX. Run `init` afterward to apply the C++20 default and other patches.

### Clean Ignored Output

- Use `stm32tool purge` carefully. It runs `git clean -fdX`, which removes ignored files and directories such as build output.
- Confirm the user really wants cleanup before invoking `purge` in a repository with local build artifacts.

### Update The Tool

- Use `stm32tool update --check` to report whether a newer GitHub Release exists without downloading.
- Use `stm32tool update` to confirm interactively, or `stm32tool update --yes` in non-interactive sessions.
- Expect `update` to refuse when the running binary lives in a Cargo `target/` directory; tell the user to install a release build instead.
- Expect `update` to report "up to date" without downloading when the local build is newer than the newest published release.
- Automatic checks start before project commands with all standard streams attached to terminals and no `CI` variable. A detached worker uses a 3-second total network timeout; the project command never waits for the network. Only a successfully fetched and persisted stable result starts the rolling 24-hour interval, even if there is no newer version. Failed checks leave prior successful state unchanged and can retry on the next eligible command.
- At command end, a completed newer stable result is reported immediately from cache, once per version on stderr. If the check is unfinished, the detached worker continues after the CLI exits and its result can be reported at a later command end. Automatic checks never install or download releases, and failures remain silent without changing the project command's exit status.
- Use `stm32tool update --auto-check off` / `on` / `status` to manage the user-level setting without network access. Do not combine `--auto-check` with `--check` or `--yes`.
- Global `--no-update-check` skips automatic work for one invocation. The presence of `STM32TOOL_NO_UPDATE_CHECK` also disables it, even if empty. Explicit `update --check` is unaffected. Redirected streams also suppress automatic checks.
- Automatic-check state is stored in user config/cache directories, never in the project. Missing user directories or malformed configuration disable automatic checks silently; explicit configuration commands report errors.

### Troubleshoot

- Add `-v` to any command when you need external command stdout and stderr.
- If `cpkg` is missing, explain that initialization still succeeds but the initial dependencies (default `memory::StaticObject`) must be added manually.
- If cpkg is available, note that init asks whether to run cpkg sync; when the user declines or stderr is not a terminal, tell them to run cpkg sync manually.
- If `update` fails with a checksum or missing-digest error, tell the user the release asset could not be verified and to install manually rather than retrying blindly.
- If `generate` or `init` fails because `.ioc` discovery is ambiguous, report that zero or multiple `.ioc` files are present and resolve that first.
- If `UserCode/memory.hpp` is missing on an STM32H723VET6 project, confirm the `.ioc` contains `Mcu.CPN=STM32H723VET6`, that `--skip-generate-user-code` was not used, and that `--force` is needed to overwrite an outdated file.
- If the build fails because the compiler or a dependency lacks C++20 support, report the C++20 warning and either upgrade the toolchain/dependency or explicitly lower `CMAKE_CXX_STANDARD`; do not silently assume C++17.
- If an existing `.gitignore` still ignores `.ld` scripts or lacks `cmake/stm32cubemx/`, explain that `init` preserves existing `.gitignore` unless `--force` is used.

## Report Clearly

- State which command you ran and from which directory.
- Call out whether the run created or modified `.gitignore`, `.clang-format`, `UserCode/app.cpp`, `UserCode/memory.hpp`, `CMakeLists.txt`, `cmake/gcc-arm-none-eabi.cmake`, or `cmake/wtr_modules.cmake`.
- Mention the C++20 default/warning, whether `memory.hpp` was generated, and any `.gitignore` or debug-flag changes.
- Mention any follow-up step the user still needs to do, especially `cpkg sync`, fixing environment variables, or restarting a shell after installation.
