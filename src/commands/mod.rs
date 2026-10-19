mod create;
mod init;
mod purge;

use crate::cli::Commands;

pub fn run(command: Commands) -> anyhow::Result<()> {
    match command {
        Commands::Init(args) => init::run(args),
        Commands::Create(args) => create::run(args),
        Commands::Purge => purge::run(),
        Commands::Generate => crate::stm32cubemx::generate_code(),
        Commands::Update(args) => match args.auto_check {
            Some(mode) => crate::update_check::configure(mode),
            None => crate::update::run(args),
        },
        Commands::CheckUpdate => {
            crate::update_check::run_worker();
            Ok(())
        }
    }
}
