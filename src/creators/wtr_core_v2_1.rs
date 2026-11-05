use crate::boards::Board;
use crate::configs::boards;
use crate::creators::{CreateContext, STM32ProjectCreator};
use crate::stm32cubemx;
use anyhow::Context;
use std::fs;
use tracing::debug;

pub struct WtrCoreV2_1;

impl STM32ProjectCreator for WtrCoreV2_1 {
    fn name(&self) -> &'static str {
        "WTR-CoreV2.1 (Board)"
    }

    fn run(&self, ctx: &CreateContext<'_>) -> anyhow::Result<()> {
        debug!(?ctx, "Running WTR-CoreV2.1 board project creator");
        let mut ioc =
            String::with_capacity(boards::WTR_CORE_V2_1.len() + ctx.project_name.len() * 2);
        for line in boards::WTR_CORE_V2_1.split_inclusive('\n') {
            if line.starts_with("ProjectManager.ProjectName=") {
                ioc.push_str("ProjectManager.ProjectName=");
                ioc.push_str(ctx.project_name);
                ioc.push('\n');
            } else if line.starts_with("ProjectManager.ProjectFileName=") {
                ioc.push_str("ProjectManager.ProjectFileName=");
                ioc.push_str(ctx.project_name);
                ioc.push_str(".ioc\n");
            } else {
                ioc.push_str(line);
            }
        }
        fs::write(ctx.ioc_file_path, ioc)
            .with_context(|| format!("Failed to write board IOC {}", ctx.ioc_file_path))?;
        Board::WtrCoreV2_1.save()?;
        stm32cubemx::generate_code()
    }
}
