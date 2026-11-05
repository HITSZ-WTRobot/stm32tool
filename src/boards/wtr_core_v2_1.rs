use anyhow::{Context, Result, bail, ensure};
use regex::Regex;
use std::fs;

use crate::{configs, render::render_file, templates};

const LINKER_PATH: &str = "STM32H723xx_FLASH.ld";
const APP_PATH: &str = "UserCode/app.cpp";
const CMAKE_PATH: &str = "CMakeLists.txt";
const EXTI_CALLBACK: &str = "extern \"C\" void HAL_GPIO_EXTI_Callback(uint16_t GPIO_Pin)\n{\n    bsp::gpio::DispatchExtiInterrupt(GPIO_Pin);\n}\n";
const LINKER_BLOCK: &str = r#"/* User-owned Ethernet layout: keep OUTSIDE CubeMX's MEMORYMAP section markers. */
.RxDescripSection 0x24000000 (NOLOAD) :
{
  . = ALIGN(32);
  KEEP(*(.RxDescripSection))
  . = ALIGN(32);
} >RAM_AXI

.TxDescripSection 0x24000100 (NOLOAD) :
{
  . = ALIGN(32);
  KEEP(*(.TxDescripSection))
  . = ALIGN(32);
} >RAM_AXI

.Rx_PoolSection 0x24000200 (NOLOAD) :
{
  . = ALIGN(32);
  KEEP(*(.Rx_PoolSection))
  . = ALIGN(32);
} >RAM_AXI

/* LWIP_RAM_HEAP_POINTER and MEM_SIZE are generated from the WTR-CoreV2.1 board IOC. */
.LWIP_HEAP 0x24005000 (NOLOAD) :
{
  . = ALIGN(32);
  __lwip_heap_start__ = .;
  . = . + 0x4000;
  __lwip_heap_end__ = .;
} >RAM_AXI

ASSERT(SIZEOF(.RxDescripSection) <= 0x100,
       "ETH RX descriptor section exceeds 256 bytes")
ASSERT(SIZEOF(.TxDescripSection) <= 0x100,
       "ETH TX descriptor section exceeds 256 bytes")
ASSERT((ADDR(.Rx_PoolSection) + SIZEOF(.Rx_PoolSection)) <= 0x24005000,
       "ETH RX pool overlaps the lwIP heap")

"#;

pub(super) fn generate_user_code(force: bool) -> Result<()> {
    // Validate the existing application before installing any board files.
    let app = fs::read_to_string(APP_PATH)
        .with_context(|| format!("WTR-CoreV2.1: reading {APP_PATH}"))?;
    let patched = patch_app(&app).with_context(|| format!("WTR-CoreV2.1: patching {APP_PATH}"))?;
    for (path, template) in [
        ("UserCode/eth/msp.cpp", templates::WTR_CORE_V2_1_ETH_MSP_CPP),
        ("UserCode/eth/eth.cpp", templates::WTR_CORE_V2_1_ETH_CPP),
        ("UserCode/eth/eth.hpp", templates::WTR_CORE_V2_1_ETH_HPP),
    ] {
        render_file(path, template, &(), force)
            .with_context(|| format!("WTR-CoreV2.1: rendering {path}"))?;
    }
    if patched != app {
        fs::write(APP_PATH, patched)
            .with_context(|| format!("WTR-CoreV2.1: writing {APP_PATH}"))?;
    }
    Ok(())
}

pub(super) fn patch_cmake() -> Result<()> {
    let source = fs::read_to_string(CMAKE_PATH).with_context(|| {
        format!("WTR-CoreV2.1: reading generated {CMAKE_PATH}; generate the board project with STM32CubeMX first")
    })?;
    let patched = patch_cmake_source(&source)
        .with_context(|| format!("WTR-CoreV2.1: patching {CMAKE_PATH}"))?;
    if patched != source {
        fs::write(CMAKE_PATH, patched)
            .with_context(|| format!("WTR-CoreV2.1: writing {CMAKE_PATH}"))?;
    }
    Ok(())
}

fn patch_cmake_source(source: &str) -> Result<String> {
    // Mask CMake comments and literal arguments, retaining offsets and newlines.
    // Bracket comments/arguments may contain command-looking lines or quotes.
    let literals =
        Regex::new(r##"(?s)"(?:\\.|[^"\\])*"|(?P<bracket>#?\[=*\[)|#[^\r\n]*"##).unwrap();
    let mut code = source.as_bytes().to_vec();
    let mut position = 0;
    while let Some(captures) = literals.captures_at(source, position) {
        let found = captures.get(0).unwrap();
        let end = if captures.name("bracket").is_some() {
            let closer = found.as_str().trim_start_matches('#').replace('[', "]");
            source[found.end()..]
                .find(&closer)
                .map_or(source.len(), |offset| found.end() + offset + closer.len())
        } else {
            found.end()
        };
        for byte in &mut code[found.start()..end] {
            if *byte != b'\r' && *byte != b'\n' {
                *byte = b' ';
            }
        }
        position = end;
    }
    let code = String::from_utf8(code).expect("mask preserves UTF-8");
    let anchor = Regex::new(
        r"(?im)^[ \t]*add_executable[ \t\r\n]*\([ \t\r\n]*\$\{CMAKE_PROJECT_NAME\}[ \t\r\n]*\)[ \t]*(?:\r?\n|$)",
    )
    .unwrap();
    let mut anchors = anchor.find_iter(&code);
    let insertion = anchors
        .next()
        .context("missing active add_executable(${CMAKE_PROJECT_NAME}) command")?
        .end();
    ensure!(
        anchors.next().is_none(),
        "multiple active add_executable(${{CMAKE_PROJECT_NAME}}) commands; cannot choose a board CMake patch location"
    );
    let newline = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let block = configs::boards::WTR_CORE_V2_1_ETH_STACK_CMAKE.replace('\n', newline);
    if source[insertion..].starts_with(&block) {
        return Ok(source.to_owned());
    }
    let mut patched = source.to_owned();
    let separator = if source[..insertion].ends_with('\n') {
        ""
    } else {
        newline
    };
    patched.insert_str(insertion, &format!("{separator}{block}"));
    Ok(patched)
}

pub(super) fn patch_linker() -> Result<()> {
    let source = fs::read_to_string(LINKER_PATH).with_context(|| {
        format!("WTR-CoreV2.1: reading generated {LINKER_PATH}; generate the board project with STM32CubeMX first")
    })?;
    let patched = patch_linker_source(&source)
        .with_context(|| format!("WTR-CoreV2.1: patching {LINKER_PATH}"))?;
    if patched != source {
        fs::write(LINKER_PATH, patched)
            .with_context(|| format!("WTR-CoreV2.1: writing {LINKER_PATH}"))?;
    }
    Ok(())
}

// Mask comments and literals without changing byte offsets, so braces and names
// in user comments/strings cannot be mistaken for application code.
fn code_mask(source: &str) -> String {
    let literals = Regex::new(r#"(?s)/\*.*?\*/|//[^\r\n]*|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'"#)
        .expect("valid literal regex");
    let mut code = source.as_bytes().to_vec();
    for found in literals.find_iter(source) {
        for byte in &mut code[found.range()] {
            if *byte != b'\n' && *byte != b'\r' {
                *byte = b' ';
            }
        }
    }
    String::from_utf8(code).expect("mask preserves UTF-8")
}

fn closing_brace(code: &str, open: usize) -> Result<usize> {
    let mut depth = 0usize;
    for (offset, byte) in code.bytes().enumerate().skip(open) {
        match byte {
            b'{' => depth += 1,
            b'}' => {
                depth = depth.checked_sub(1).context("unbalanced closing brace")?;
                if depth == 0 {
                    return Ok(offset);
                }
            }
            _ => {}
        }
    }
    bail!("unclosed brace in generated/user code")
}

fn brace_depth(code: &str) -> isize {
    code.bytes().fold(0, |depth, byte| match byte {
        b'{' => depth + 1,
        b'}' => depth - 1,
        _ => depth,
    })
}

fn patch_app(source: &str) -> Result<String> {
    let code = code_mask(source);
    let init_re = Regex::new(r"\bvoid\s+Init\s*\([^)]*\)\s*\{").unwrap();
    let mut inits = init_re.find_iter(&code);
    let init = inits.next().context("expected an existing Init function")?;
    ensure!(
        inits.next().is_none(),
        "multiple Init definitions are unsupported"
    );
    ensure!(
        brace_depth(&code[..init.start()]) == 0,
        "Init must be a global function"
    );
    let body_start = init.end();
    let body_end = closing_brace(&code, body_start - 1)?;
    let body = &code[body_start..body_end];
    let exit_re = Regex::new(r"\bosThreadExit\s*\(\s*\)\s*;").unwrap();
    let mut exits = exit_re.find_iter(body);
    let exit = exits.next().context("Init must call osThreadExit()")?;
    ensure!(
        exits.next().is_none(),
        "Init has multiple osThreadExit() calls; cannot choose an Ethernet initialization point"
    );
    ensure!(
        brace_depth(&body[..exit.start()]) == 0,
        "Init's osThreadExit() must be in its top-level body"
    );
    let exit_position = body_start + exit.start();
    let exit_line = source[..exit_position]
        .rfind('\n')
        .map_or(0, |index| index + 1);
    let indent = &source[exit_line..exit_position];
    ensure!(
        indent.trim().is_empty(),
        "osThreadExit() must be a standalone statement in Init"
    );
    let eth_re = Regex::new(r"\bETH_Init\s*\(\s*\)\s*;").unwrap();
    let mut calls = eth_re.find_iter(body);
    let call = calls.next();
    ensure!(
        calls.next().is_none(),
        "Init has duplicate ETH_Init() calls"
    );
    if let Some(call) = call {
        let position = body_start + call.start();
        let line = source[..position].rfind('\n').map_or(0, |index| index + 1);
        ensure!(
            call.start() < exit.start()
                && brace_depth(&body[..call.start()]) == 0
                && source[line..position].trim().is_empty(),
            "existing ETH_Init() must run unconditionally in Init before osThreadExit()"
        );
    }

    let callback_re =
        Regex::new(r"\bvoid\s+HAL_GPIO_EXTI_Callback\s*\(\s*uint16_t\s+(\w+)\s*\)\s*\{").unwrap();
    let callback_name = Regex::new(r"\bHAL_GPIO_EXTI_Callback\s*\([^;{}]*\)[^;{}]*\{").unwrap();
    let definitions = callback_name.find_iter(&code).count();
    ensure!(
        definitions <= 1,
        "multiple HAL_GPIO_EXTI_Callback definitions conflict with the board dispatcher"
    );
    if definitions == 1 {
        let callback = callback_re
            .captures(&code)
            .context("existing HAL_GPIO_EXTI_Callback has an incompatible signature")?;
        let header = callback.get(0).unwrap();
        let linkage = Regex::new(r#"extern\s+"C"\s*$"#).unwrap();
        ensure!(
            brace_depth(&code[..header.start()]) == 0
                && linkage.is_match(source[..header.start()].trim_end()),
            "existing HAL_GPIO_EXTI_Callback must be a global extern \"C\" definition"
        );
        let end = closing_brace(&code, header.end() - 1)?;
        let callback_body: String = code[header.end()..end].split_whitespace().collect();
        let expected = format!("bsp::gpio::DispatchExtiInterrupt({});", &callback[1]);
        ensure!(
            callback_body == expected,
            "existing HAL_GPIO_EXTI_Callback conflicts with the WTR-CoreV2.1 EXTI dispatcher; merge it explicitly before initializing the board"
        );
    }

    let newline = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut patched = source.to_owned();
    if call.is_none() {
        patched.insert_str(exit_line, &format!("{indent}ETH_Init();{newline}"));
    }
    if definitions == 0 {
        if !patched.ends_with('\n') {
            patched.push_str(newline);
        }
        patched.push_str(newline);
        patched.push_str(&EXTI_CALLBACK.replace('\n', newline));
    }
    for include in ["gpio_driver.hpp", "eth/eth.hpp"] {
        let include_re = Regex::new(&format!(
            r#"(?m)^\s*#\s*include\s*[<"]{}[>"]"#,
            regex::escape(include)
        ))
        .unwrap();
        // Check actual source lines, but ignore commented-out directives.
        let present = include_re.find_iter(source).any(|found| {
            let hash = found.start() + found.as_str().find('#').unwrap();
            code.as_bytes()[hash] == b'#'
        });
        if !present {
            patched.insert_str(0, &format!("#include \"{include}\"{newline}"));
        }
    }
    Ok(patched)
}

fn patch_linker_source(source: &str) -> Result<String> {
    let newline = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let block = LINKER_BLOCK.replace('\n', newline);
    let mut existing = source.match_indices(&block);
    let owned = existing.next().map(|(offset, _)| offset);
    ensure!(
        existing.next().is_none(),
        "duplicate board Ethernet linker layouts"
    );
    let without_owned = if let Some(offset) = owned {
        let mut content = source.to_owned();
        content.replace_range(offset..offset + block.len(), "");
        content
    } else {
        source.to_owned()
    };
    let code = code_mask(&without_owned);
    let conflicts = Regex::new(r"\.(?:RxDescripSection|TxDescripSection|Rx_PoolSection|LWIP_HEAP)\b|\b__lwip_heap_(?:start|end)__\b").unwrap();
    ensure!(
        !conflicts.is_match(&code),
        "preexisting Ethernet linker sections conflict with the WTR-CoreV2.1 layout; remove or migrate them explicitly"
    );
    let region = Regex::new(r"(?m)^\s*RAM_AXI\s*(?:\([^)]*\))?\s*:").unwrap();
    ensure!(
        region.is_match(&code),
        "generated linker script is missing RAM_AXI"
    );
    let sections_re = Regex::new(r"\bSECTIONS\s*\{").unwrap();
    let sections = sections_re.find(&code).context("missing SECTIONS block")?;
    let end = closing_brace(&code, sections.end() - 1)?;
    let marker_re =
        Regex::new(r"/\*\s*Start of\s+Sections-\s*Auto-generated By STM32CubeMX\s*\*/").unwrap();
    let mut markers = marker_re.find_iter(&without_owned);
    let marker = markers
        .next()
        .context("missing CubeMX Start of Sections marker")?;
    ensure!(
        markers.next().is_none(),
        "multiple CubeMX Start of Sections markers"
    );
    ensure!(
        marker.start() >= sections.end()
            && marker.end() < end
            && brace_depth(&code[sections.end()..marker.start()]) == 0,
        "CubeMX Start of Sections marker must be directly inside SECTIONS"
    );
    // A marker in a MEMORYMAP user-code region is not a safe insertion point.
    let prefix = &without_owned[..marker.start()];
    if let Some(begin) = prefix.rfind("USER CODE BEGIN") {
        let closed = prefix
            .rfind("USER CODE END")
            .is_some_and(|close| close > begin);
        ensure!(
            closed,
            "CubeMX Start of Sections marker is inside a user-code/MEMORYMAP region"
        );
    }
    let line_start = prefix.rfind('\n').map_or(0, |index| index + 1);
    ensure!(
        without_owned[line_start..marker.start()].trim().is_empty(),
        "CubeMX section marker must be on its own line"
    );
    let mut patched = without_owned;
    patched.insert_str(line_start, &block);
    if let Some(offset) = owned {
        ensure!(
            source == patched,
            "existing board Ethernet layout is misplaced or modified; keep it immediately before the CubeMX Start of Sections marker"
        );
        // The exact owned block already occupies the required position.
        ensure!(
            offset == line_start,
            "existing board Ethernet layout is misplaced"
        );
    }
    Ok(patched)
}

#[cfg(test)]
mod tests {
    use super::{patch_app, patch_cmake_source, patch_linker_source};

    const APP: &str = "#include \"cmsis_os2.h\"\n\nextern \"C\" void Init(void* argument)\n{\n    // Keep this custom setup, including osThreadExit() in a comment.\n    configure_hardware();\n    const char* note = \"} HAL_GPIO_EXTI_Callback() {\";\n    if (ready()) { start_services(); }\n    osThreadExit();\n}\n\nvoid user_task() { service(); }\n";
    const LINKER: &str = "MEMORY\n{\nRAM_AXI (rwx) : ORIGIN = 0x24000000, LENGTH = 128K\n}\nSECTIONS\n{\n  .text : { *(.text) } >RAM_AXI\n  /* USER CODE BEGIN MEMORYMAP */\n  user_symbol = 7;\n  /* USER CODE END MEMORYMAP */\n/*Start of  Sections- Auto-generated By STM32CubeMX*/\n.generated : { *(.generated) } >RAM_AXI\n/*end of MX sections*/\n}\n";

    #[test]
    fn cmake_preserves_custom_content_ignores_inactive_anchors_and_is_idempotent() {
        let prefix = "# add_executable(${CMAKE_PROJECT_NAME})\n#[==[\nadd_executable(${CMAKE_PROJECT_NAME})\n]==]\nset(note \"\nadd_executable(${CMAKE_PROJECT_NAME})\n\")\nset(note [=[\nadd_executable(${CMAKE_PROJECT_NAME})\n]=])\n# A custom note ending in [\n  add_executable (\n  ${CMAKE_PROJECT_NAME}\n  )  # Keep this comment\n";
        let suffix = "\n# Custom build settings\ntarget_compile_definitions(${CMAKE_PROJECT_NAME} PRIVATE CUSTOM=7)\n";
        for newline in ["\n", "\r\n"] {
            let prefix = prefix.replace('\n', newline);
            let suffix = suffix.replace('\n', newline);
            let source = format!("{prefix}{suffix}");
            let patched = patch_cmake_source(&source).unwrap();
            assert!(patched.starts_with(&prefix));
            assert!(patched.ends_with(&suffix));
            if newline == "\r\n" {
                assert!(!patched.replace("\r\n", "").contains('\n'));
            }
            assert_eq!(patch_cmake_source(&patched).unwrap(), patched);
        }
    }

    #[test]
    fn cmake_requires_exactly_one_active_project_executable() {
        for source in [
            "project(custom)\n",
            "# add_executable(${CMAKE_PROJECT_NAME})\n",
            "#[[\nadd_executable(${CMAKE_PROJECT_NAME})\n]]\n",
            "set(note \"\nadd_executable(${CMAKE_PROJECT_NAME})\n\")\n",
            "set(note [=[\nadd_executable(${CMAKE_PROJECT_NAME})\n]=])\n",
        ] {
            assert!(
                patch_cmake_source(source)
                    .unwrap_err()
                    .to_string()
                    .contains("missing active add_executable"),
                "unexpectedly accepted {source:?}"
            );
        }
        let duplicate = "add_executable(${CMAKE_PROJECT_NAME})\nadd_executable ( ${CMAKE_PROJECT_NAME} ) # another target\n";
        assert!(
            patch_cmake_source(duplicate)
                .unwrap_err()
                .to_string()
                .contains("multiple active add_executable")
        );
    }

    #[test]
    fn cmake_anchor_at_end_of_file_remains_idempotent() {
        let source = "add_executable(${CMAKE_PROJECT_NAME}) # user comment";
        let patched = patch_cmake_source(source).unwrap();
        assert!(patched.starts_with(&format!("{source}\n")));
        assert_eq!(patch_cmake_source(&patched).unwrap(), patched);
    }

    #[test]
    fn app_preserves_custom_setup_and_installs_dispatch_once() {
        let patched = patch_app(APP).unwrap();
        assert!(patched.contains("    configure_hardware();\n    const char* note = \"} HAL_GPIO_EXTI_Callback() {\";\n    if (ready()) { start_services(); }\n    ETH_Init();\n    osThreadExit();"));
        assert!(patched.contains("void user_task() { service(); }"));
        assert!(patched.contains("bsp::gpio::DispatchExtiInterrupt(GPIO_Pin);"));
        assert_eq!(patch_app(&patched).unwrap(), patched);
    }

    #[test]
    fn conflicting_callback_fails_without_discarding_user_behavior() {
        let source = format!(
            "{APP}\nextern \"C\" void HAL_GPIO_EXTI_Callback(uint16_t GPIO_Pin) {{ custom_irq(GPIO_Pin); }}\n"
        );
        assert!(
            patch_app(&source)
                .unwrap_err()
                .to_string()
                .contains("conflicts")
        );
    }

    #[test]
    fn existing_compatible_dispatcher_and_eth_init_are_preserved() {
        let source = APP.replace(
            "    osThreadExit();",
            "    ETH_Init();\n    osThreadExit();",
        ) + "\nextern \"C\" void HAL_GPIO_EXTI_Callback(uint16_t pin) { bsp::gpio::DispatchExtiInterrupt(pin); }\n";
        let patched = patch_app(&source).unwrap();
        assert!(patched.ends_with("extern \"C\" void HAL_GPIO_EXTI_Callback(uint16_t pin) { bsp::gpio::DispatchExtiInterrupt(pin); }\n"));
        assert_eq!(patch_app(&patched).unwrap(), patched);
    }

    #[test]
    fn unreachable_eth_init_is_rejected() {
        let source = APP.replace(
            "    osThreadExit();",
            "    osThreadExit();\n    ETH_Init();",
        );
        assert!(
            patch_app(&source)
                .unwrap_err()
                .to_string()
                .contains("before osThreadExit")
        );
    }

    #[test]
    fn linker_layout_is_outside_memorymap_and_restored_after_regeneration() {
        let patched = patch_linker_source(LINKER).unwrap();
        let memorymap_end = patched.find("/* USER CODE END MEMORYMAP */").unwrap();
        let ethernet = patched.find(".RxDescripSection 0x24000000").unwrap();
        let marker = patched.find("/*Start of  Sections-").unwrap();
        assert!(memorymap_end < ethernet && ethernet < marker);
        assert!(patched.contains("  user_symbol = 7;\n  /* USER CODE END MEMORYMAP */"));
        assert!(patched.contains(".generated : { *(.generated) } >RAM_AXI"));
        assert_eq!(patch_linker_source(&patched).unwrap(), patched);
        // CubeMX regenerates the script with changed generated sections and no board block.
        let regenerated = LINKER.replace(".generated", ".new_generated");
        let restored = patch_linker_source(&regenerated).unwrap();
        assert!(restored.contains(".new_generated : { *(.new_generated) } >RAM_AXI"));
        assert!(restored.contains(".RxDescripSection 0x24000000 (NOLOAD)"));
        assert!(restored.contains(".LWIP_HEAP 0x24005000 (NOLOAD)"));
        assert_eq!(patch_linker_source(&restored).unwrap(), restored);
    }

    #[test]
    fn linker_rejects_conflicting_sections_and_unsafe_markers() {
        let conflict = LINKER.replace(
            "  .text",
            "  .RxDescripSection 0x30000000 : { *(.RxDescripSection) } >RAM_AXI\n  .text",
        );
        assert!(
            patch_linker_source(&conflict)
                .unwrap_err()
                .to_string()
                .contains("conflict")
        );
        let unsafe_marker = LINKER.replace("  /* USER CODE END MEMORYMAP */\n", "");
        assert!(
            patch_linker_source(&unsafe_marker)
                .unwrap_err()
                .to_string()
                .contains("MEMORYMAP")
        );
        let missing_marker =
            LINKER.replace("/*Start of  Sections- Auto-generated By STM32CubeMX*/", "");
        assert!(
            patch_linker_source(&missing_marker)
                .unwrap_err()
                .to_string()
                .contains("missing CubeMX")
        );
    }

    #[test]
    fn crlf_projects_remain_crlf_and_idempotent() {
        let app = patch_app(&APP.replace('\n', "\r\n")).unwrap();
        let linker = patch_linker_source(&LINKER.replace('\n', "\r\n")).unwrap();
        assert!(!app.replace("\r\n", "").contains('\n'));
        assert!(!linker.replace("\r\n", "").contains('\n'));
        assert_eq!(patch_app(&app).unwrap(), app);
        assert_eq!(patch_linker_source(&linker).unwrap(), linker);
    }
}
