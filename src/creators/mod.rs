use crate::creators::stm32f407vetx::STM32F407VETx;
use crate::creators::stm32g474cbtx::STM32G474CBTx;
use crate::creators::stm32h723vetx::STM32H723VETx;
use crate::creators::wtr_core_v2_1::WtrCoreV2_1;
use crate::render::render_string;
use crate::stm32cubemx::run_script;
use anyhow::Context;
use clap::Parser;
use serde::Serialize;
use tracing::{debug, info};

mod stm32f407vetx;
mod stm32g474cbtx;
mod stm32h723vetx;
mod wtr_core_v2_1;

#[derive(Debug, Parser)]
pub struct CreatorArgs {}

#[derive(Debug, Serialize)]
pub struct CreateContext<'a> {
    pub project_name: &'a str,
    pub project_dir: &'a str,
    pub ioc_file_path: &'a str,
}

pub trait STM32ProjectCreator {
    fn name(&self) -> &'static str;
    fn run(&self, ctx: &CreateContext<'_>) -> anyhow::Result<()>;
}

pub fn all() -> Vec<Box<dyn STM32ProjectCreator>> {
    vec![
        Box::new(STM32F407VETx),
        Box::new(STM32G474CBTx),
        Box::new(STM32H723VETx),
        Box::new(WtrCoreV2_1),
    ]
}

pub fn run_rendered_script(
    step: &str,
    template: &str,
    ctx: &CreateContext<'_>,
) -> anyhow::Result<()> {
    info!("Running {step} script");
    let script =
        render_string(template, ctx).with_context(|| format!("Failed to render {step} script"))?;
    debug!(
        step,
        bytes = script.len(),
        lines = script.lines().count(),
        "Rendered STM32CubeMX script"
    );

    run_script(script).with_context(|| format!("Failed to run {step} script"))
}
