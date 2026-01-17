use anyhow::{Context, Result};
use glob::Pattern;
use std::path::{Path, PathBuf};
use tracing::warn;

/// Path sandbox for secure file operations
pub struct PathSandbox {
    workspace_root: PathBuf,
    forbidden_patterns: Vec<Pattern>,
    max_file_size: u64,
}

impl PathSandbox {
    pub fn new(workspace_root: &str) -> Result<Self> {
        let root = PathBuf::from(workspace_root)
            .canonicalize()
            .context("Invalid workspace root")?;

        let forbidden_patterns = vec![
            // Secrets and credentials
            Pattern::new("**/.env").unwrap(),
            Pattern::new("**/.env.*").unwrap(),
            Pattern::new("**/credentials*").unwrap(),
            Pattern::new("**/password*").unwrap(),
            Pattern::new("**/secret*").unwrap(),
            Pattern::new("**/*.key").unwrap(),
            Pattern::new("**/*.pem").unwrap(),
            Pattern::new("**/*.p12").unwrap(),
            Pattern::new("**/*.pfx").unwrap(),
            // SSH
            Pattern::new("**/.ssh/**").unwrap(),
            // Git internals
            Pattern::new("**/.git/objects/**").unwrap(),
            Pattern::new("**/.git/hooks/**").unwrap(),
            // Config files with potential secrets
            Pattern::new("**/config.json").unwrap(),
            Pattern::new("**/settings.json").unwrap(),
            // Package manager caches
            Pattern::new("**/node_modules/**").unwrap(),
            Pattern::new("**/.npm/**").unwrap(),
            Pattern::new("**/target/**").unwrap(),
            Pattern::new("**/dist/**").unwrap(),
            // Binary files
            Pattern::new("**/*.exe").unwrap(),
            Pattern::new("**/*.dll").unwrap(),
            Pattern::new("**/*.so").unwrap(),
            Pattern::new("**/*.dylib").unwrap(),
        ];

        Ok(Self {
            workspace_root: root,
            forbidden_patterns,
            max_file_size: 5 * 1024 * 1024, // 5MB default
        })
    }

    pub fn with_max_file_size(mut self, size: u64) -> Self {
        self.max_file_size = size;
        self
    }

    pub fn add_forbidden_pattern(&mut self, pattern: &str) -> Result<()> {
        let pat = Pattern::new(pattern).context("Invalid glob pattern")?;
        self.forbidden_patterns.push(pat);
        Ok(())
    }

    /// Validate a path is safe to access
    pub fn validate_path(&self, requested_path: &str) -> Result<PathBuf> {
        // 1. Resolve relative to workspace
        let full_path = if Path::new(requested_path).is_absolute() {
            PathBuf::from(requested_path)
        } else {
            self.workspace_root.join(requested_path)
        };

        // 2. Canonicalize to resolve symlinks and '..'
        let canonical = full_path
            .canonicalize()
            .context(format!("Cannot resolve path: {}", requested_path))?;

        // 3. Prevent directory traversal
        if !canonical.starts_with(&self.workspace_root) {
            return Err(anyhow::anyhow!(
                "Access denied: path '{}' is outside workspace",
                requested_path
            ));
        }

        // 4. Check forbidden patterns
        let relative_path = canonical
            .strip_prefix(&self.workspace_root)
            .unwrap_or(&canonical);

        for pattern in &self.forbidden_patterns {
            if pattern.matches_path(relative_path) {
                return Err(anyhow::anyhow!(
                    "Access denied: path '{}' matches forbidden pattern",
                    requested_path
                ));
            }
        }

        Ok(canonical)
    }

    /// Validate a file can be read (exists, not too large, not binary)
    pub fn validate_file_read(&self, requested_path: &str) -> Result<PathBuf> {
        let path = self.validate_path(requested_path)?;

        // Check it's a file
        if !path.is_file() {
            return Err(anyhow::anyhow!("Not a file: {}", requested_path));
        }

        // Check file size
        let metadata = std::fs::metadata(&path)?;
        if metadata.len() > self.max_file_size {
            return Err(anyhow::anyhow!(
                "File too large: {} bytes (max {} bytes)",
                metadata.len(),
                self.max_file_size
            ));
        }

        // Check if binary (simple heuristic)
        if self.is_likely_binary(&path)? {
            return Err(anyhow::anyhow!("Binary file detected: {}", requested_path));
        }

        Ok(path)
    }

    /// Validate a path for writing
    pub fn validate_file_write(&self, requested_path: &str) -> Result<PathBuf> {
        // For writes, the file may not exist yet, so we validate the parent directory
        let full_path = if Path::new(requested_path).is_absolute() {
            PathBuf::from(requested_path)
        } else {
            self.workspace_root.join(requested_path)
        };

        // Get parent directory
        let parent = full_path
            .parent()
            .context("Invalid path: no parent directory")?;

        // Validate parent exists and is within workspace
        let canonical_parent = parent
            .canonicalize()
            .context("Parent directory does not exist")?;

        if !canonical_parent.starts_with(&self.workspace_root) {
            return Err(anyhow::anyhow!(
                "Access denied: path '{}' is outside workspace",
                requested_path
            ));
        }

        // Check forbidden patterns on the target file
        let relative_path = full_path
            .strip_prefix(&self.workspace_root)
            .unwrap_or(&full_path);

        for pattern in &self.forbidden_patterns {
            if pattern.matches_path(relative_path) {
                return Err(anyhow::anyhow!(
                    "Access denied: cannot write to path matching forbidden pattern"
                ));
            }
        }

        // Return the path where the file should be written
        Ok(canonical_parent.join(full_path.file_name().unwrap()))
    }

    /// Validate a directory for listing
    pub fn validate_directory(&self, requested_path: &str) -> Result<PathBuf> {
        let path = self.validate_path(requested_path)?;

        if !path.is_dir() {
            return Err(anyhow::anyhow!("Not a directory: {}", requested_path));
        }

        Ok(path)
    }

    /// Check if a file is likely binary
    fn is_likely_binary(&self, path: &Path) -> Result<bool> {
        // Check extension first
        if let Some(ext) = path.extension() {
            let ext_str = ext.to_string_lossy().to_lowercase();
            let binary_extensions = [
                "exe", "dll", "so", "dylib", "bin", "obj", "o", "a", "lib", "png", "jpg", "jpeg",
                "gif", "bmp", "ico", "pdf", "doc", "docx", "xls", "xlsx", "zip", "tar", "gz",
                "rar", "7z", "mp3", "mp4", "avi", "mov", "wav", "woff", "woff2", "ttf", "otf",
                "eot", "class", "jar", "war", "pyc", "pyo", "sqlite", "db",
            ];

            if binary_extensions.contains(&ext_str.as_str()) {
                return Ok(true);
            }
        }

        // Read first few bytes and check for null bytes
        let mut file = std::fs::File::open(path)?;
        let mut buffer = [0u8; 8192];
        use std::io::Read;
        let bytes_read = file.read(&mut buffer)?;

        // Check for null bytes (common in binary files)
        for &byte in &buffer[..bytes_read] {
            if byte == 0 {
                return Ok(true);
            }
        }

        Ok(false)
    }

    /// Get files matching a glob pattern
    pub fn glob_files(&self, pattern: &str) -> Result<Vec<PathBuf>> {
        let glob_pattern = self.workspace_root.join(pattern);
        let glob_str = glob_pattern.to_string_lossy();

        let paths: Vec<PathBuf> = glob::glob(&glob_str)?
            .filter_map(|result| result.ok())
            .filter(|path| {
                // Double-check each path is safe
                if let Some(path_str) = path.to_str() {
                    self.validate_path(path_str).is_ok()
                } else {
                    false
                }
            })
            .collect();

        Ok(paths)
    }

    pub fn workspace_root(&self) -> &Path {
        &self.workspace_root
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn test_directory_traversal_blocked() {
        let temp = tempdir().unwrap();
        let sandbox = PathSandbox::new(temp.path().to_str().unwrap()).unwrap();

        // Create a file outside workspace
        assert!(sandbox.validate_path("../../../etc/passwd").is_err());
        assert!(sandbox.validate_path("/etc/passwd").is_err());
    }

    #[test]
    fn test_valid_paths_allowed() {
        let temp = tempdir().unwrap();
        let test_file = temp.path().join("test.txt");
        fs::write(&test_file, "hello").unwrap();

        let sandbox = PathSandbox::new(temp.path().to_str().unwrap()).unwrap();
        assert!(sandbox.validate_path("test.txt").is_ok());
    }

    #[test]
    fn test_forbidden_patterns() {
        let temp = tempdir().unwrap();
        let env_file = temp.path().join(".env");
        fs::write(&env_file, "SECRET=value").unwrap();

        let sandbox = PathSandbox::new(temp.path().to_str().unwrap()).unwrap();
        assert!(sandbox.validate_path(".env").is_err());
    }
}
