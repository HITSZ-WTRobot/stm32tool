# stm32tool

本工具遵照 [STM32 + Git 多人合作方案](https://syhanjin.moe/20250908/698d9cb67753/) 初始化 STM32 CMake 项目结构。

当前仅支持 STM32CubeMX 的 CMake 工具链；不再提供 Makefile、STM32CubeIDE、Keil、IAR 等非 CMake 生成架构的初始化或生成入口。纯 CMake 项目应保留并跟踪 `CMakeLists.txt`。

**Windows 下需要配置环境变量 `STM32CubeMX_PATH` 为 `STM32CubeMX` 的安装路径**

**macOS 下 `generate` 会调用 `PATH` 中的 `stm32cubemx`**，可把 `/Applications/STMicroelectronics/STM32CubeMX.app/Contents/MacOS/STM32CubeMX` 链接为 `/usr/local/bin/stm32cubemx`。

## 安装

从 [GitHub Releases](https://github.com/HITSZ-WTRobot/stm32tool/releases) 下载对应平台的发布包：

- Windows：`stm32tool-windows-<tag>.exe`
- Linux：`stm32tool-linux-<tag>`
- macOS（Apple Silicon 与 Intel 通用）：`stm32tool-macos-<tag>`，另附 `stm32tool-macos-<tag>.tar.gz`

macOS 直接下载裸二进制后需要 `chmod +x`，并清除浏览器附加的隔离标记：`xattr -d com.apple.quarantine stm32tool-macos-<tag>`；下载 `.tar.gz` 解压可保留可执行位。已安装的发布版可直接用 `stm32tool update` 更新。

## 项目结构

- `src/commands/`：各个 CLI 子命令的执行入口，按命令拆分，避免逻辑堆在单文件中。
- `src/configs/`：内置配置资产；其中 `gitignore/` 存放 `.gitignore` 片段，`stm32cubemx/scripts/` 存放按 MCU 分类的 CubeMX 脚本模板。
- `src/templates/`：项目初始化时写入目标工程的文本模板。
- `src/configs.rs` 与 `src/templates.rs`：统一管理内置资产入口，业务代码不再直接引用深层相对路径。

## 生成结果

- 默认生成 C++20 的 STM32CubeMX CMake 工作区，并启用 `C CXX ASM` 语言；重新 `init` 时会将旧的 C++17 默认配置提升为 C++20。
- 初始化 CMake 配置及执行 `generate` 时输出兼容性 warning：`stm32tool defaults to C++20; ensure your compiler and dependencies support C++20.`。`generate` 调用 CubeMX，并为已记录的 Board 恢复下述链接布局和 CMake 栈补丁块；它不初始化 UserCode、依赖或通用 CMake 配置，生成后使用 `init` 应用 C++20 默认配置。
- `UserCode/` 默认生成 `app.cpp`；仅当项目唯一 `.ioc` 文件声明 `Mcu.CPN=STM32H723VET6` 时，另生成 `memory.hpp`，不按 H7 系列或 `Mcu.Name=STM32H723VETx` 通配名称判断。显式选择 WTR-CoreV2.1 Board 时，还会生成 Ethernet 文件并补丁现有 `app.cpp`，详见下文。
- 工具内部维护初始依赖表，默认依赖为 `memory::StaticObject`；仅 WTR-CoreV2.1 Board 另加 `EthernetPHY::DP83822` 与 `EthernetPHY::LwipPlatform`。若环境中存在 `cpkg`，初始化时会静默调用 `cpkg init` 与 `cpkg add --offline <初始依赖列表>`，并在根 `CMakeLists.txt` 中接入 `cmake/wtr_modules.cmake`；随后会询问是否立即执行 `cpkg sync`，在非交互环境（stderr 未连接终端）下跳过询问并提示手动执行。
- 若环境中缺少 `cpkg`，工具会继续初始化，但需要手动将上述对应预设的初始依赖加入项目。
- 默认 `.gitignore` 不忽略 `.ld` 链接脚本，忽略 CubeMX 生成的 `cmake/stm32cubemx/`；`cmake/gcc-arm-none-eabi.cmake` 保持跟踪，并在 `init` 时把 C/C++ 的 Debug 优化档由 `-O0 -g3` 改写为 `-O2 -g3`。已有 `.gitignore` 保持不变，只有 `init --force` 才会按新默认规则重写。

### STM32H723VET6 内存段头文件

`UserCode/memory.hpp` 提供 `MEM_DTCMRAM`、`MEM_RAM_AXI`、`MEM_RAM_D2`、`MEM_RAM_D3`、`MEM_ITCMRAM`、`MEM_BKUPRAM`；`MEM_DMA` 指向 AXI RAM，`MEM_DEFAULT` 指向 DTCMRAM。匹配该芯片时会输出 `Detected STM32H723VET6 MCU, generating UserCode/memory.hpp`。

- 默认 `create` 和直接 `init` 都会为 STM32H723VET6 生成；其他芯片不生成。`--skip-generate-user-code` 同时跳过源文件和头文件，已有文件仅在 `--force` 时覆盖。
- 宏仅设置 section，适用于全局或 static 变量；专用段首次读取前须显式写入，DMA 可达性、Cache 一致性和备份 RAM 供电由调用方处理。
- 头文件按 STM32H723VET6 使用的 `STM32H723xx_FLASH.ld` section 名称生成；生成此头文件本身不修改链接脚本。下述 WTR-CoreV2.1 Board 有独立的链接布局补丁，普通 MCU 预设不应用该补丁。
- 模板注释保留 `.data/.bss` 位于 DTCMRAM 的使用场景；仓库当前 H723 内存配置将 `RAM` 标为默认数据区，实际放置应以项目链接脚本为准。

### WTR-CoreV2.1 Board

交互选择示例（Board 与三个 MCU 预设同级，不属于 STM32H723VETx 子菜单）：

```text
Choose MCU or Board
  STM32F407VETx
  STM32G474CBTx
  STM32H723VETx
> WTR-CoreV2.1 (Board)
```

`create` 在 MCU 预设之外提供第四个同级选项 `WTR-CoreV2.1 (Board)`。普通使用方式：

```sh
stm32tool create MyCore
# 在交互列表中选择 WTR-CoreV2.1 (Board)，默认继续执行 init
cd MyCore
cpkg sync                 # 若 init 中未执行同步
stm32tool generate        # 修改 .ioc 后重新生成
```

- Board 使用内嵌的完整 `.ioc`，仅将 `ProjectManager.ProjectName` 与 `ProjectManager.ProjectFileName` 改为目标项目名称，不重新拼装 MCU 配置。
- 工程根目录写入并应跟踪 `stm32tool.toml`，显式记录 Board 身份；`init` 与 `generate` 读取此元数据。仅检测到 STM32H723VET6 不会推断工程属于 Board，普通 MCU 预设的行为不变。

```toml
version = 1
board = "WTR-CoreV2.1"
```

- `init` 为 Board 生成 `UserCode/eth/msp.cpp`、`eth.cpp`、`eth.hpp`，已有这三个文件时默认保留，只有 `--force` 才覆盖。同时在现有 `UserCode/app.cpp` 中加入 `eth/eth.hpp`、`gpio_driver.hpp`，在 `extern "C"` 的 `Init` 中、`osThreadExit()` 前调用 `ETH_Init()`，并添加全局 C 链接的 `HAL_GPIO_EXTI_Callback(uint16_t GPIO_Pin)`，转发至 `bsp::gpio::DispatchExtiInterrupt(GPIO_Pin)`。重复初始化不重复插入；回调冲突或无法识别的 app 布局会附带上下文报错，不另造重复定义。
- Board 会修改确切的 `STM32H723xx_FLASH.ld`：在 `SECTIONS` 内、CubeMX 自动生成段和 `MEMORYMAP` 标记之外放置 Ethernet 布局。RX/TX 描述符分别位于 `0x24000000` / `0x24000100`，RX pool 位于 `0x24000200`，lwIP heap 位于 `0x24005000`、大小 `0x4000`；均位于 `RAM_AXI`，按 32 字节对齐，并包含描述符大小及 pool/heap 重叠断言。`create`、`init` 应用此布局，`generate` 在 CubeMX 完成后恢复布局。`.ld` 仍应纳入版本控制；这是仅限 Board 的修改例外。
- Board 的 `create`、`init` 和 CubeMX 生成后的 `generate` 还会在根 `CMakeLists.txt` 的有效 `add_executable(${CMAKE_PROJECT_NAME})` 后直接插入 CMake 栈补丁块。该块在 CMake 配置阶段将 `LWIP/Target/ethernetif.c` 的 `INTERFACE_THREAD_STACK_SIZE` 设置为 1024 字节；必须恰有一个定义，否则 `FATAL_ERROR`。仅内容变化时写入，并通过 `CMAKE_CONFIGURE_DEPENDS` 跟踪此源文件，CubeMX 重新生成后，下次构建会重新配置并恢复栈大小，无需手改生成的源文件。此行为仅由根 `stm32tool.toml` 的显式 Board 身份启用，普通 MCU 预设不变。
- `create --skip-init` 仍生成 Board `.ioc`、元数据、链接布局和 CMake 栈补丁块，但跳过 UserCode、依赖以及通用 C++20/CMake 初始化等其他 `init` 操作。
- `--skip-generate-user-code` 同时跳过 `app.cpp`、条件生成的 `memory.hpp`、三个 Board Ethernet 文件及 app 补丁；不跳过 Board 链接布局、CMake 栈补丁块或依赖初始化。`generate` 负责 CubeMX 以及 Board 链接布局和栈补丁块，不初始化 UserCode、依赖或通用 C++20/CMake 配置。

## 自动检查更新

默认启用，但不等待 GitHub：当 stdin、stdout、stderr 都连接终端、未设置 `CI` 时，在 `init`、`create`、`generate`、`purge` 开始执行前按需启动后台检查，命令结束时读取结果。帮助、显式 `update` 命令和重定向场景不会触发自动检查。

- 后台进程查询 GitHub 最新正式 Release，网络请求总超时 3 秒；主命令不等待网络。只有成功获取并保存版本结果后，滚动 24 小时内才不再自动检查；没有新版本也视为检查成功。连接失败、响应无效或结果保存失败不记录成功时间，下次符合条件的命令可以再次检查。错误静默处理，不改变项目命令的退出码。
- 命令结束时若已获取到更高正式版本，立即在 stderr 提示，每个更高版本只提示一次；检查尚未完成时不等待、不终止后台进程，结果可在之后符合条件的命令结束时提示。不打断交互，不自动下载或安装；手动运行 `stm32tool update` 才更新。
- 只查询公开版本信息，不发送工程路径或 MCU 配置，沿用 HTTP 客户端的环境代理设置。
- 限频依据最近一次成功检查；旧缓存中的尝试时间不会当作成功时间，已有版本结果仍可用于提醒。

```sh
stm32tool update --auto-check off     # 永久关闭，仅修改本地用户配置
stm32tool update --auto-check on      # 重新启用
stm32tool update --auto-check status  # 查看保存的设置及环境变量覆盖状态
stm32tool --no-update-check init      # 仅本次关闭，也可放在子命令后
```

设置环境变量 `STM32TOOL_NO_UPDATE_CHECK=1` 也可关闭自动检查；该变量只要存在就生效，包括空值。自动检查的开关不影响显式 `stm32tool update --check`。`--auto-check` 不能与 `--check` 或 `--yes` 同用，配置命令不联网。

用户状态不写入工程目录：

- Linux / macOS：配置为 `$XDG_CONFIG_HOME/stm32tool/update-check.json`，缓存目录为 `$XDG_CACHE_HOME/stm32tool/`；未设置有效绝对路径时分别回退到 `$HOME/.config`、`$HOME/.cache`。
- Windows：配置为 `%APPDATA%\stm32tool\update-check.json`，缓存目录为 `%LOCALAPPDATA%\stm32tool\`。
- 无法找到有效绝对用户目录、配置损坏或状态读写失败时，自动检查静默跳过；显式配置命令会报告错误。损坏配置可用 `--auto-check on` / `off` 重写。

从源码构建需要 Rust 1.89 或更高版本，以使用标准库的跨平台非阻塞文件锁。

## Help

```
STM32 CMake project helper tool

Usage: stm32tool [OPTIONS] <COMMAND>

Commands:
  init      初始化 STM32 CMake 项目
  create    创建新的 STM32 CMake 项目
  purge     清除生成的代码和构建文件
  generate  使用 STM32CubeMX 生成 CMake 代码
  update    更新 stm32tool 到最新版本
  help      Print this message or the help of the given subcommand(s)

Options:
  -v, --verbose          输出调试信息，包括外部命令的 stdout/stderr
      --no-update-check  仅本次禁用自动更新检查，不影响 update --check
  -h, --help             Print help

项目命令开始时在后台检查更新，结束时提示已获取的新版本；未完成的检查继续后台运行。
成功检查后 24 小时内不再检查，失败可在下次命令重试；不自动安装。
永久关闭：stm32tool update --auto-check off
```
