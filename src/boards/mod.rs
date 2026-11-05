use anyhow::{Context, anyhow, bail};
use serde::Deserialize;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

mod wtr_core_v2_1;

const METADATA_FILE: &str = "stm32tool.toml";
const METADATA_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Board {
    WtrCoreV2_1,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Metadata {
    version: u32,
    board: String,
}

impl Board {
    pub fn load() -> anyhow::Result<Option<Self>> {
        Self::load_from_path(Path::new(METADATA_FILE))
    }

    fn load_from_path(path: &Path) -> anyhow::Result<Option<Self>> {
        let content = match fs::read_to_string(path) {
            Ok(content) => content,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => {
                return Err(error)
                    .with_context(|| format!("Failed to read board metadata {}", path.display()));
            }
        };
        Self::parse_metadata(&content)
            .with_context(|| format!("Invalid board metadata {}", path.display()))
            .map(Some)
    }

    fn parse_metadata(content: &str) -> anyhow::Result<Self> {
        let metadata: Metadata = toml::from_str(content).context("Malformed board metadata")?;
        if metadata.version != METADATA_VERSION {
            bail!(
                "Unsupported board metadata version {}; expected {}",
                metadata.version,
                METADATA_VERSION
            );
        }
        match metadata.board.as_str() {
            "WTR-CoreV2.1" => Ok(Self::WtrCoreV2_1),
            name => Err(anyhow!("Unknown board identity {name:?}")),
        }
    }

    pub fn save(self) -> anyhow::Result<()> {
        self.save_to_path(Path::new(METADATA_FILE))
    }

    fn save_to_path(self, path: &Path) -> anyhow::Result<()> {
        let content = match self {
            Self::WtrCoreV2_1 => "version = 1\nboard = \"WTR-CoreV2.1\"\n",
        };
        fs::write(path, content)
            .with_context(|| format!("Failed to save board metadata {}", path.display()))
    }

    pub fn generate_user_code(self, force: bool) -> anyhow::Result<()> {
        match self {
            Self::WtrCoreV2_1 => wtr_core_v2_1::generate_user_code(force),
        }
    }

    pub fn patch_generated_files(self) -> anyhow::Result<()> {
        match self {
            Self::WtrCoreV2_1 => {
                wtr_core_v2_1::patch_cmake()?;
                wtr_core_v2_1::patch_linker()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Board;
    use std::{env, fs};

    #[test]
    fn missing_metadata_preserves_mcu_identity_and_saved_board_survives_ioc_changes() {
        let root = env::temp_dir().join(format!(
            "stm32tool-board-test-{:016x}",
            rand::random::<u64>()
        ));
        fs::create_dir(&root).unwrap();
        let metadata = root.join("stm32tool.toml");
        assert_eq!(Board::load_from_path(&metadata).unwrap(), None);
        Board::WtrCoreV2_1.save_to_path(&metadata).unwrap();
        fs::write(root.join("project.ioc"), "Mcu.Name=unrelated\n").unwrap();
        assert_eq!(
            Board::load_from_path(&metadata).unwrap(),
            Some(Board::WtrCoreV2_1)
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_unknown_board_and_metadata_version() {
        let unknown_board = Board::parse_metadata("version = 1\nboard = \"OtherBoard\"\n")
            .unwrap_err()
            .to_string();
        assert!(unknown_board.contains("Unknown board identity"));
        assert!(unknown_board.contains("OtherBoard"));

        let unknown_version = Board::parse_metadata("version = 2\nboard = \"WTR-CoreV2.1\"\n")
            .unwrap_err()
            .to_string();
        assert!(unknown_version.contains("Unsupported board metadata version 2"));
    }

    #[test]
    fn rejects_malformed_or_incomplete_metadata() {
        for content in [
            "",
            "version = 1",
            "board = \"WTR-CoreV2.1\"",
            "version = \"1\"\nboard = \"WTR-CoreV2.1\"",
            "version = 1\nboard = [",
            "version = 1\nboard = \"WTR-CoreV2.1\"\nunknown = true",
        ] {
            assert!(
                Board::parse_metadata(content)
                    .unwrap_err()
                    .to_string()
                    .contains("Malformed board metadata"),
                "unexpectedly accepted {content:?}"
            );
        }
    }
}
