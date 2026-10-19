# stm32tool

本工具遵照 [STM32 + Git 多人合作方案](https://syhanjin.moe/20250908/698d9cb67753/) 初始化 STM32 CMake 项目结构。

当前仅支持 STM32CubeMX 的 CMake 工具链；不再提供 Makefile、STM32CubeIDE、Keil、IAR 等非 CMake 生成架构的初始化或生成入口。纯 CMake 项目应保留并跟踪 `CMakeLists.txt`。

**Windows 下需要配置环境变量 `STM32CubeMX_PATH` 为 `STM32CubeMX` 的安装路径**

## 项目结构

- `src/commands/`：各个 CLI 子命令的执行入口，按命令拆分，避免逻辑堆在单文件中。
- `src/configs/`：内置配置资产；其中 `gitignore/` 存放 `.gitignore` 片段，`stm32cubemx/scripts/` 存放按 MCU 分类的 CubeMX 脚本模板。
- `src/templates/`：项目初始化时写入目标工程的文本模板。
- `src/configs.rs` 与 `src/templates.rs`：统一管理内置资产入口，业务代码不再直接引用深层相对路径。

## 生成结果

- 默认生成 C++20 的 STM32CubeMX CMake 工作区，并启用 `C CXX ASM` 语言；重新 `init` 时会将旧的 C++17 默认配置提升为 C++20。
- 初始化 CMake 配置及执行 `generate` 时输出兼容性 warning：`stm32tool defaults to C++20; ensure your compiler and dependencies support C++20.`。`generate` 仍只调用 CubeMX，生成后使用 `init` 应用 C++20 默认配置。
- `UserCode/` 默认生成 `app.cpp`；仅当项目唯一 `.ioc` 文件声明 `Mcu.CPN=STM32H723VET6` 时，另生成 `memory.hpp`，不按 H7 系列或 `Mcu.Name=STM32H723VETx` 通配名称判断。
- 工具内部维护初始依赖表，默认依赖为 `memory::StaticObject`；若环境中存在 `cpkg`，初始化时会静默调用 `cpkg init` 与 `cpkg add --offline memory::StaticObject`，并在根 `CMakeLists.txt` 中接入 `cmake/wtr_modules.cmake`；随后会询问是否立即执行 `cpkg sync`，在非交互环境（stderr 未连接终端）下跳过询问并提示手动执行。
- 若环境中缺少 `cpkg`，工具会继续初始化，但需要手动将初始依赖表中的包（默认 `memory::StaticObject`）加入项目。
- 默认 `.gitignore` 不忽略 `.ld` 链接脚本，忽略 CubeMX 生成的 `cmake/stm32cubemx/`；`cmake/gcc-arm-none-eabi.cmake` 保持跟踪，并在 `init` 时把 C/C++ 的 Debug 优化档由 `-O0 -g3` 改写为 `-O2 -g3`。已有 `.gitignore` 保持不变，只有 `init --force` 才会按新默认规则重写。

### STM32H723VET6 内存段头文件

`UserCode/memory.hpp` 提供 `MEM_DTCMRAM`、`MEM_RAM_AXI`、`MEM_RAM_D2`、`MEM_RAM_D3`、`MEM_ITCMRAM`、`MEM_BKUPRAM`；`MEM_DMA` 指向 AXI RAM，`MEM_DEFAULT` 指向 DTCMRAM。匹配该芯片时会输出 `Detected STM32H723VET6 MCU, generating UserCode/memory.hpp`。

- 默认 `create` 和直接 `init` 都会为 STM32H723VET6 生成；其他芯片不生成。`--skip-generate-user-code` 同时跳过源文件和头文件，已有文件仅在 `--force` 时覆盖。
- 宏仅设置 section，适用于全局或 static 变量；专用段首次读取前须显式写入，DMA 可达性、Cache 一致性和备份 RAM 供电由调用方处理。
- 头文件按 STM32H723VET6 使用的 `STM32H723xx_FLASH.ld` section 名称生成，不修改链接脚本。
- 模板注释保留 `.data/.bss` 位于 DTCMRAM 的使用场景；仓库当前 H723 内存配置将 `RAM` 标为默认数据区，实际放置应以项目链接脚本为准。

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

- Linux：配置为 `$XDG_CONFIG_HOME/stm32tool/update-check.json`，缓存目录为 `$XDG_CACHE_HOME/stm32tool/`；未设置有效绝对路径时分别回退到 `$HOME/.config`、`$HOME/.cache`。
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
