use anyhow::{bail, Context, Result};
use argh::FromArgs;
use std::fs;
use std::path::PathBuf;

use crate::table;

/// A fast markdown table formatter.
#[derive(FromArgs)]
pub struct Args {
    /// the markdown file to format
    #[argh(positional)]
    pub file: PathBuf,

    /// copy the file to <file>.backup before formatting (errors if backup already exists)
    #[argh(switch)]
    pub backup: bool,
}

impl Args {
    pub fn run(&self) -> Result<()> {
        if !self.file.exists() {
            bail!("file not found: {}", self.file.display());
        }

        if self.backup {
            let mut backup_path = self.file.clone().into_os_string();
            backup_path.push(".backup");
            let backup_path = PathBuf::from(backup_path);
            if backup_path.exists() {
                bail!("backup file already exists: {}", backup_path.display());
            }
            fs::copy(&self.file, &backup_path).context("failed to create backup")?;
        }

        let content = fs::read_to_string(&self.file).context("failed to read file")?;
        let formatted = table::format_tables(&content)?;
        fs::write(&self.file, &formatted).context("failed to write file")?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::Args;
    use anyhow::{bail, Context, Result};
    use std::fs;
    use std::path::Path;
    use tempfile::TempDir;

    fn run_test_file(name: &str) -> Result<()> {
        let test_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("test-files");
        let input_path = test_dir.join(format!("{name}.input.md"));
        let expected_path = test_dir.join(format!("{name}.expected.md"));

        let tmp_dir = TempDir::new().context("failed to create tempdir")?;
        let tmp_file = tmp_dir.path().join(format!("{name}.md"));
        fs::copy(&input_path, &tmp_file).context("failed to copy input to temp")?;

        let args = Args {
            file: tmp_file.clone(),
            backup: false,
        };
        args.run().context("run failed")?;

        let actual = fs::read_to_string(&tmp_file).context("failed to read temp file")?;
        let expected =
            fs::read_to_string(&expected_path).context("failed to read expected file")?;

        if actual != expected {
            bail!(
                "mismatch for {name}\n--- expected ---\n{expected}\n--- actual ---\n{actual}"
            );
        }
        Ok(())
    }

    #[test]
    fn edge_alignment_markers() {
        run_test_file("edge-alignment-markers").unwrap();
    }

    #[test]
    fn edge_empty_cells() {
        run_test_file("edge-empty-cells").unwrap();
    }

    #[test]
    fn edge_minimal_table() {
        run_test_file("edge-minimal-table").unwrap();
    }

    #[test]
    fn edge_uneven_widths() {
        run_test_file("edge-uneven-widths").unwrap();
    }

    #[test]
    fn mtp_alignments_with_border() {
        run_test_file("mtp-alignments-with-border").unwrap();
    }

    #[test]
    fn mtp_code_block_escape() {
        run_test_file("mtp-code-block-escape").unwrap();
    }

    #[test]
    fn mtp_empty_cells_with_border() {
        run_test_file("mtp-empty-cells-with-border").unwrap();
    }

    #[test]
    fn mtp_header_only() {
        run_test_file("mtp-header-only").unwrap();
    }

    #[test]
    fn mtp_multiple_tables() {
        run_test_file("mtp-multiple-tables").unwrap();
    }

    #[test]
    fn no_table_code() {
        run_test_file("no-table-code").unwrap();
    }

    #[test]
    fn no_table_mixed() {
        run_test_file("no-table-mixed").unwrap();
    }

    #[test]
    fn no_table_prose() {
        run_test_file("no-table-prose").unwrap();
    }

    #[test]
    fn backup_flag() {
        let tmp_dir = TempDir::new().unwrap();
        let file_path = tmp_dir.path().join("test.md");
        let input = "|a|b|\n|---|---|\n|c|d|\n";
        fs::write(&file_path, input).unwrap();

        let args = Args {
            file: file_path.clone(),
            backup: true,
        };
        args.run().unwrap();

        let backup_path = tmp_dir.path().join("test.md.backup");
        assert!(backup_path.exists(), "backup file should exist");

        let backup_content = fs::read_to_string(&backup_path).unwrap();
        assert_eq!(backup_content, input, "backup should match original input");

        let formatted = fs::read_to_string(&file_path).unwrap();
        assert_ne!(formatted, input, "formatted file should differ from input");
    }
}
