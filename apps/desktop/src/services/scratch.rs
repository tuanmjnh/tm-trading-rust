//! Scratch directory utilities for tests.
//! Kept under the package's gitignored `target` folder because some environments
//! deny writes under the system temp dir.

use std::path::PathBuf;

/// Creates a temporary scratch directory with the given prefix for tests.
pub fn scratch_dir(prefix: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("test-tmp")
        .join(format!("{}-{}", prefix, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create test scratch directory");
    dir
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scratch_dir_creation() {
        let dir = scratch_dir("test");
        assert!(dir.exists());
        assert!(dir.is_dir());
        assert!(dir.to_string_lossy().contains("test-tmp"));
        assert!(dir.to_string_lossy().contains("test"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_scratch_dir_unique_per_process() {
        let dir1 = scratch_dir("unique1");
        let dir2 = scratch_dir("unique2");
        assert_ne!(dir1, dir2);
        let _ = std::fs::remove_dir_all(&dir1);
        let _ = std::fs::remove_dir_all(&dir2);
    }
}
