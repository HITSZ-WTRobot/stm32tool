---
name: stm32tool
description: Use when an agent needs to operate the compiled `stm32tool` CLI to create, initialize, regenerate, clean STM32CubeMX CMake projects, or update the CLI itself. Covers command selection for `create`, `init`, `generate`, `purge`, and `update`; explicit WTR-CoreV2.1 Board metadata, Ethernet scaffolding, linker layout, and CMake stack patch; C++20 defaults and compatibility warnings; conditional STM32H723VET6 `UserCode/memory.hpp` generation; prerequisite checks such as `STM32CubeMX_PATH` or `stm32cubemx`; optional `cpkg` bootstrap behavior; and safe handling of `.ioc`, `UserCode/`, `.ld` scripts, and generated files. Do not use this skill for modifying the `stm32tool` source repository itself.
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
- Keep `.ld` linker scripts tracked; do not ignore them or hand-edit generated output as a workaround. The WTR-CoreV2.1 Board preset is the explicit exception that applies `STM32H723xx_FLASH.ld` Ethernet layout and a root CMake stack block during `create` / `init` and restores both after CubeMX in `generate`. Ordinary MCU presets do not apply these Board patches.

## Choose A Workflow

### Create A New Project

- Use `stm32tool create <PROJECT_NAME>` when the project directory does not exist yet.
- Expect an interactive peer selection prompt with MCU presets and a fourth option, `WTR-CoreV2.1 (Board)`. Use a TTY when driving this command from an agent session.
- `create` runs `init` right after project creation by default.
- Add `--skip-init` to skip initialization, UserCode, and dependencies. Board creation still copies the embedded `.ioc` (changing only `ProjectManager.ProjectName` and `ProjectManager.ProjectFileName`), writes root `stm32tool.toml`, and applies the Board linker layout and CMake stack block; generic C++20/CMake initialization remains skipped.
- `--run-init` is kept only for compatibility with older scripts; passing it logs a warning that the behavior is already the default, and behaves the same as omitting it.
- `--skip-generate-user-code`, `--skip-generate-clang-format`, and `--force` on `create` apply to the `init` step that runs by default; `--skip-init` makes all of them ineffective.
- `--skip-generate-user-code` skips `UserCode/app.cpp`, the conditional `UserCode/memory.hpp`, Board Ethernet files, and Board app patches. It does not skip Board linker changes, the CMake stack block, or dependency initialization when `init` runs.

### Initialize An Existing Project

- Use `stm32tool init` from the project root after the `.ioc` file already exists.
- Use `--skip-generate-user-code` to leave all UserCode untouched, including Board Ethernet files and app patches; Board linker changes, the CMake stack block, and dependencies still apply.
- Use `--skip-generate-clang-format` to skip `.clang-format` generation.
- Use `--force` only when the user wants existing templated files to be overwritten. Existing `.gitignore`, `memory.hpp`, and Board Ethernet files are preserved without it; Board app integration patches an existing `app.cpp` without requiring `--force`.
- Expect `init` to run `git init`, generate `.gitignore`, scaffold `UserCode/`, patch `CMakeLists.txt`, rewrite debug flags in `cmake/gcc-arm-none-eabi.cmake`, attempt optional `cpkg` bootstrap, and try an initial Git commit. With explicit Board metadata it also applies the Board linker layout and CMake stack block and, unless UserCode is skipped, integrates Ethernet code.
- Expect `UserCode/memory.hpp` only when the single `.ioc` declares exactly `Mcu.CPN=STM32H723VET6`; H7 family or `Mcu.Name=STM32H723VETx` alone is not enough. It provides `MEM_DTCMRAM`, `MEM_RAM_AXI`, `MEM_RAM_D2`, `MEM_RAM_D3`, `MEM_ITCMRAM`, `MEM_BKUPRAM`, with `MEM_DMA` mapped to AXI RAM and `MEM_DEFAULT` to DTCMRAM.
- Expect the default `.gitignore` to keep `.ld` linking scripts and ignore CubeMX-generated `cmake/stm32cubemx/`; `cmake/gcc-arm-none-eabi.cmake` stays tracked.
- Expect `init` to raise old C++17 defaults to C++20 and rewrite `CMAKE_C_FLAGS_DEBUG` / `CMAKE_CXX_FLAGS_DEBUG` from `-O0 -g3` to `-O2 -g3` in `cmake/gcc-arm-none-eabi.cmake`.
- Board identity comes only from versioned root `stm32tool.toml` containing `version = 1` and `board = "WTR-CoreV2.1"`; `init` and `generate` use it. STM32H723VET6 detection alone never selects Board behavior.
- For the Board, `init` writes `UserCode/eth/msp.cpp`, `eth.cpp`, and `eth.hpp` (preserved unless `--force`), adds `eth/eth.hpp` and `gpio_driver.hpp` to the existing app, calls `ETH_Init()` inside `extern "C"` `Init` before `osThreadExit()`, and adds a global C-linkage `HAL_GPIO_EXTI_Callback(uint16_t GPIO_Pin)` dispatching to `bsp::gpio::DispatchExtiInterrupt(GPIO_Pin)`. Repeated initialization avoids duplicates; conflicting callbacks or unsupported app layouts fail with context rather than creating another definition.
- Board linker sections go inside `SECTIONS`, outside CubeMX's auto-generated / `MEMORYMAP` markers: RX descriptors at `0x24000000`, TX descriptors at `0x24000100`, RX pool at `0x24000200`, and a `0x4000`-byte lwIP heap at `0x24005000`, in `RAM_AXI`, aligned to 32 bytes, with descriptor-size and pool/heap overlap assertions.
- The Board CMake block is inserted directly after the active `add_executable(${CMAKE_PROJECT_NAME})` in root `CMakeLists.txt`. At configure time it sets `INTERFACE_THREAD_STACK_SIZE` in `LWIP/Target/ethernetif.c` to 1024 bytes, requires exactly one definition or raises `FATAL_ERROR`, and writes only when content changes. `CMAKE_CONFIGURE_DEPENDS` tracks that source so the next build reconfigures and reapplies the patch after CubeMX regenerates it; do not hand-edit the generated source.

### Regenerate CubeMX Output

- Use `stm32tool generate` from the project root after the `.ioc` file changes.
- Expect exactly one `.ioc` file in the working directory.
- On Windows, ensure `STM32CubeMX_PATH` points to the STM32CubeMX installation directory.
- On non-Windows, ensure the `stm32cubemx` command is available in `PATH`.
- Expect a C++20 compatibility warning and CubeMX generation; explicit Board metadata additionally restores the Board linker layout and root CMake stack block afterward. `generate` does not initialize UserCode or dependencies, or apply generic C++20/CMake initialization. Run `init` afterward for those initialization changes; ordinary MCU behavior is unchanged.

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
- If `cpkg` is missing, explain that initialization still succeeds but the initial dependencies must be added manually: `memory::StaticObject` for every preset, plus `EthernetPHY::DP83822` and `EthernetPHY::LwipPlatform` only for WTR-CoreV2.1 Board.
- If cpkg is available, note that init asks whether to run cpkg sync; when the user declines or stderr is not a terminal, tell them to run cpkg sync manually.
- If `update` fails with a checksum or missing-digest error, tell the user the release asset could not be verified and to install manually rather than retrying blindly.
- If `generate` or `init` fails because `.ioc` discovery is ambiguous, report that zero or multiple `.ioc` files are present and resolve that first.
- If `UserCode/memory.hpp` is missing on an STM32H723VET6 project, confirm the `.ioc` contains `Mcu.CPN=STM32H723VET6`, that `--skip-generate-user-code` was not used, and that `--force` is needed to overwrite an outdated file.
- If the build fails because the compiler or a dependency lacks C++20 support, report the C++20 warning and either upgrade the toolchain/dependency or explicitly lower `CMAKE_CXX_STANDARD`; do not silently assume C++17.
- If an existing `.gitignore` still ignores `.ld` scripts or lacks `cmake/stm32cubemx/`, explain that `init` preserves existing `.gitignore` unless `--force` is used.
- If Board behavior is missing on H723, inspect `stm32tool.toml`; do not infer Board identity from the MCU. For an app-patch conflict, use the error context to reconcile the existing callback or `Init` layout rather than adding a duplicate callback.

## Report Clearly

- State which command you ran and from which directory.
- Call out whether the run created or modified `.gitignore`, `.clang-format`, `UserCode/app.cpp`, `UserCode/memory.hpp`, `UserCode/eth/`, `stm32tool.toml`, `STM32H723xx_FLASH.ld`, `CMakeLists.txt`, `cmake/gcc-arm-none-eabi.cmake`, or `cmake/wtr_modules.cmake`.
- Mention the selected MCU or explicit Board identity, C++20 default/warning, whether `memory.hpp` was generated, Board Ethernet/linker/CMake stack changes, and any `.gitignore` or debug-flag changes. Do not equate successful generation with hardware validation.
- Mention any follow-up step the user still needs to do, especially `cpkg sync`, fixing environment variables, or restarting a shell after installation.
