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
- `create` creates a new project directory and asks the user to choose an MCU preset or the fourth peer option `WTR-CoreV2.1 (Board)` interactively; use a TTY.
- Generated application code lives in `UserCode/`; `UserCode/memory.hpp` is generated only when the `.ioc` declares exactly `Mcu.CPN=STM32H723VET6`. Board initialization additionally writes `UserCode/eth/{msp.cpp,eth.cpp,eth.hpp}` and patches the existing app for Ethernet initialization and EXTI dispatch, unless `--skip-generate-user-code` is used.
- Generated HAL and middleware output should be treated as regenerated assets, not primary edit targets.
- Keep `.ld` linker scripts tracked: the default `.gitignore` does not ignore them. `cmake/stm32cubemx/` is ignored, while `cmake/gcc-arm-none-eabi.cmake` stays tracked.
- Board identity must be explicit in versioned root `stm32tool.toml`: `version = 1` and `board = "WTR-CoreV2.1"`. `create` writes it when the Board is selected; `init` and `generate` read it. An H723 MCU alone does not imply Board identity.
- Board creation uses the embedded `.ioc` with only `ProjectManager.ProjectName` and `ProjectManager.ProjectFileName` renamed. Board `create` / `init` patch exact `STM32H723xx_FLASH.ld` for Ethernet descriptors, RX pool, and lwIP heap, outside CubeMX auto-generated / `MEMORYMAP` markers; `generate` restores this layout after CubeMX. This Board-only exception does not change the policy of tracking `.ld` files.
- Board `create` / `init` and post-CubeMX `generate` insert a stack block directly after the active `add_executable(${CMAKE_PROJECT_NAME})` in root `CMakeLists.txt`. During CMake configuration it sets `LWIP/Target/ethernetif.c`'s `INTERFACE_THREAD_STACK_SIZE` to 1024 bytes, requires exactly one definition or raises `FATAL_ERROR`, and writes only changed content. `CMAKE_CONFIGURE_DEPENDS` tracks the source so the next build reconfigures and reapplies the patch after CubeMX regeneration; do not hand-edit the generated file. Ordinary MCU presets do not apply this Board block.
- Existing Board Ethernet files are preserved unless `--force` is used. The app patch requires a recognizable `extern "C"` `Init` with `osThreadExit()` and a compatible global C EXTI callback; conflicts or unsupported layouts fail with context rather than adding duplicate definitions.
- `create --skip-init` still writes Board `.ioc`, root metadata, linker layout, and the CMake stack block but skips UserCode, dependencies, and generic C++20/CMake initialization. `--skip-generate-user-code` skips Board files and app patches as well as app/memory generation, but not Board linker layout, the stack block, or dependencies. `generate` restores the Board linker layout and stack block but does not initialize UserCode, dependencies, or generic C++20/CMake configuration.
- An existing `.gitignore` is preserved unless `init --force` is used; new default ignore rules do not retrofit silently.
- `init` expects `cmake/gcc-arm-none-eabi.cmake` to exist when it rewrites the Debug flags from `-O0 -g3` to `-O2 -g3`; a missing file is skipped rather than fatal.

## Optional Tools

- `git` is expected for repository initialization and the initial commit attempt performed by `init`.
- `cpkg` is optional:
  - Initial dependencies are `memory::StaticObject` for all presets, plus `EthernetPHY::DP83822` and `EthernetPHY::LwipPlatform` only for WTR-CoreV2.1 Board.
  - When present, `init` runs `cpkg init` and `cpkg add --offline` for those dependencies, then asks whether to run `cpkg sync` (the prompt is skipped when stderr is not a terminal).
  - When absent, `init` still succeeds, but the corresponding initial dependencies must be integrated manually.
