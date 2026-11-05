use include_dir::{Dir, include_dir};

pub static DEFAULT_GITIGNORE_CONFIG_DIR: Dir<'static> = include_dir!("src/configs/gitignore");

pub mod boards {
    pub const WTR_CORE_V2_1: &str = include_str!("configs/boards/wtr_core_v2_1.ioc");
    pub const WTR_CORE_V2_1_ETH_STACK_CMAKE: &str =
        include_str!("configs/boards/wtr_core_v2_1_eth_stack.cmake");
}

pub mod cubemx_scripts {
    pub mod stm32f407vetx {
        pub const BOOTSTRAP: &str =
            include_str!("configs/stm32cubemx/scripts/stm32f407vetx/bootstrap.tmpl");
        pub const GENERATE: &str =
            include_str!("configs/stm32cubemx/scripts/stm32f407vetx/generate.tmpl");
    }

    pub mod stm32g474cbtx {
        pub const BOOTSTRAP: &str =
            include_str!("configs/stm32cubemx/scripts/stm32g474cbtx/bootstrap.tmpl");
    }

    pub mod stm32h723vetx {
        pub const BOOTSTRAP: &str =
            include_str!("configs/stm32cubemx/scripts/stm32h723vetx/bootstrap.tmpl");
        pub const DEFAULT_MEMORY_MAP: &str =
            include_str!("configs/stm32cubemx/scripts/stm32h723vetx/default_memory_map.tmpl");
        pub const GENERATE: &str =
            include_str!("configs/stm32cubemx/scripts/stm32h723vetx/generate.tmpl");
    }
}
