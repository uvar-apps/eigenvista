use super::{FileReceipt, RpcError, invalid};
use crate::windows_fs::{self, Directories, FileIdentity, LocalPath, StagedFile};
use std::{
    collections::HashSet,
    ffi::OsStr,
    fs::{File, OpenOptions},
    io::{self, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    ptr::null_mut,
    sync::{Mutex, MutexGuard},
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_GENERIC_READ, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
};

struct Root {
    path: LocalPath,
    directories: Directories,
}

#[derive(Default)]
struct Protected {
    paths: Vec<LocalPath>,
    identities: HashSet<FileIdentity>,
}

pub struct ScopedFiles {
    roots: Vec<Root>,
    protected: Mutex<Protected>,
}

struct Parent<'a> {
    root: &'a Root,
    descendants: Vec<File>,
    name: &'a [u16],
}

impl Parent<'_> {
    fn directory(&self) -> &File {
        self.descendants
            .last()
            .unwrap_or_else(|| self.root.directories.last())
    }
}

const SHARE_FILE: u32 = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;

fn denied(message: &str) -> RpcError {
    RpcError::new(-32007, "scope_denied", message)
}

fn protected_source() -> RpcError {
    RpcError::new(
        -32008,
        "source_protected",
        "The imported source cannot be replaced",
    )
}

fn exists() -> RpcError {
    RpcError::new(
        -32009,
        "destination_exists",
        "The destination already exists",
    )
}

fn allocation(error: impl std::fmt::Display) -> RpcError {
    RpcError::new(-32005, "allocation_failed", error.to_string())
}

impl Protected {
    fn record(
        &mut self,
        path: Option<LocalPath>,
        identity: Option<FileIdentity>,
    ) -> Result<(), RpcError> {
        if let Some(path) = path {
            self.paths.try_reserve(1).map_err(allocation)?;
            self.paths.push(path);
        }
        if let Some(identity) = identity {
            self.identities.try_reserve(1).map_err(allocation)?;
            self.identities.insert(identity);
        }
        Ok(())
    }

    fn check(
        &self,
        path: &LocalPath,
        parent: &Parent<'_>,
        overwrite: bool,
    ) -> Result<(), RpcError> {
        if self.paths.iter().any(|protected| protected.same(path)) {
            return Err(protected_source());
        }
        let destination = match windows_fs::open_file(
            parent.directory(),
            parent.name,
            FILE_READ_ATTRIBUTES,
            SHARE_FILE,
        ) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(_) => return Err(denied("Only regular files are valid export destinations")),
        };
        if self
            .identities
            .contains(&windows_fs::identity(&destination).map_err(RpcError::io)?)
        {
            return Err(protected_source());
        }
        if !overwrite {
            return Err(exists());
        }
        Ok(())
    }
}

impl ScopedFiles {
    pub fn new(paths: &[PathBuf]) -> Result<Self, RpcError> {
        if paths.is_empty() {
            return Err(invalid("Control mode needs at least one explicit root"));
        }
        let mut roots = Vec::<Root>::new();
        for path in paths {
            let path = LocalPath::parse(path).map_err(|error| invalid(&error.to_string()))?;
            if roots.iter().any(|root| root.path.same(&path)) {
                continue;
            }
            let directories = path.open_directory().map_err(RpcError::io)?;
            roots.try_reserve(1).map_err(allocation)?;
            roots.push(Root { path, directories });
        }
        roots.sort_by_key(|root| std::cmp::Reverse(root.path.len()));
        Ok(Self {
            roots,
            protected: Mutex::new(Protected::default()),
        })
    }

    fn parent<'a>(&'a self, path: &'a LocalPath) -> Result<Parent<'a>, RpcError> {
        let (root, parts) = self
            .roots
            .iter()
            .find_map(|root| path.tail(&root.path).map(|tail| (root, tail)))
            .ok_or_else(|| denied("Path is outside the configured control roots"))?;
        let (name, subdirs) = parts
            .split_last()
            .ok_or_else(|| invalid("A regular filename within a control root is required"))?;
        let descendants = Directories::below(root.directories.last(), subdirs)
            .map_err(|_| denied("Path is unavailable or contains a reparse point"))?;
        Ok(Parent {
            root,
            descendants,
            name,
        })
    }

    fn protection(&self) -> Result<MutexGuard<'_, Protected>, RpcError> {
        self.protected
            .lock()
            .map_err(|_| RpcError::io("Source protection state unavailable"))
    }

    pub fn read(&self, path: &Path) -> Result<Vec<u8>, RpcError> {
        let path = LocalPath::parse(path).map_err(|error| invalid(&error.to_string()))?;
        let parent = self.parent(&path)?;
        let mut file = windows_fs::open_file(
            parent.directory(),
            parent.name,
            FILE_GENERIC_READ,
            FILE_SHARE_READ,
        )
        .map_err(|_| denied("Only regular files without reparse points can be read"))?;
        let identity = windows_fs::identity(&file).map_err(RpcError::io)?;
        let bytes = crate::buffer::read(&mut file)?;
        if bytes.is_empty() {
            return Err(invalid("Empty molecular file"));
        }
        self.protection()?.record(Some(path), Some(identity))?;
        Ok(bytes)
    }

    pub(super) fn protect_hints(&self, paths: &[String]) -> Result<(), RpcError> {
        let mut protected = self.protection()?;
        for value in paths {
            let path = Path::new(value);
            if !path.is_absolute() {
                return Err(invalid("Use an absolute path for each protected source"));
            }
            // GUI opens can use a symlink or a drive alias. Inspect only the
            // file identity so a different name cannot replace that input.
            let identity = OpenOptions::new()
                .access_mode(FILE_READ_ATTRIBUTES)
                .share_mode(SHARE_FILE)
                .open(path)
                .ok()
                .and_then(|file| windows_fs::identity(&file).ok());
            protected.record(LocalPath::parse(path).ok(), identity)?;
        }
        Ok(())
    }

    pub(super) fn write_atomic(
        &self,
        path: &Path,
        bytes: &[u8],
        overwrite: bool,
    ) -> Result<FileReceipt, RpcError> {
        let parsed = LocalPath::parse(path).map_err(|error| invalid(&error.to_string()))?;
        let parent = self.parent(&parsed)?;
        self.protection()?.check(&parsed, &parent, overwrite)?;
        let name = format!(".eigenvista-control-save-{}", crate::random_hex(16)?);
        let name = windows_fs::name(OsStr::new(&name)).map_err(RpcError::io)?;
        let dir = parent.directory();
        let mut temporary = StagedFile::new(dir, &name, null_mut()).map_err(RpcError::io)?;
        temporary.file().write_all(bytes).map_err(RpcError::io)?;
        temporary.file().sync_all().map_err(RpcError::io)?;
        // Serialize final source validation with reads that add protection.
        let protected = self.protection()?;
        protected.check(&parsed, &parent, overwrite)?;
        temporary
            .publish(dir, parent.name, overwrite)
            .map_err(|error| {
                if error.kind() == io::ErrorKind::AlreadyExists {
                    exists()
                } else {
                    RpcError::io(error)
                }
            })?;
        Ok(FileReceipt {
            path: path.to_string_lossy().into_owned(),
            bytes: bytes.len(),
        })
    }
}
