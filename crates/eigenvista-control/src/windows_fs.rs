//! Local Windows file opens and publication anchored to owned directory handles.
use std::{
    ffi::OsStr,
    fs::{File, OpenOptions},
    io,
    mem::{offset_of, size_of},
    os::windows::{
        ffi::OsStrExt,
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle},
    },
    path::{Component, Path, Prefix},
    ptr::{null, null_mut},
};
use windows_sys::{
    Wdk::{
        Foundation::OBJECT_ATTRIBUTES,
        Storage::FileSystem::{
            FILE_CREATE, FILE_DIRECTORY_FILE, FILE_NON_DIRECTORY_FILE, FILE_OPEN, FILE_OPEN_IF,
            FILE_OPEN_REPARSE_POINT, FILE_RENAME_INFORMATION, FILE_RENAME_INFORMATION_0,
            FILE_RENAME_POSIX_SEMANTICS, FILE_RENAME_REPLACE_IF_EXISTS,
            FILE_SYNCHRONOUS_IO_NONALERT, FileRenameInformation, FileRenameInformationEx,
            NtCreateFile, NtSetInformationFile,
        },
    },
    Win32::{
        Foundation::{
            ERROR_INVALID_FUNCTION, ERROR_INVALID_PARAMETER, ERROR_NOT_SUPPORTED, HANDLE,
            OBJ_CASE_INSENSITIVE, RtlNtStatusToDosError, UNICODE_STRING,
        },
        Globalization::{CSTR_EQUAL, CompareStringOrdinal},
        Security::{PSECURITY_DESCRIPTOR, SECURITY_DESCRIPTOR},
        Storage::FileSystem::{
            DELETE, FILE_ACCESS_RIGHTS, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL,
            FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_TAG_INFO, FILE_DISPOSITION_INFO,
            FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_GENERIC_WRITE,
            FILE_ID_INFO, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ,
            FILE_SHARE_WRITE, FILE_TRAVERSE, FILE_TYPE_DISK, FileAttributeTagInfo,
            FileDispositionInfo, FileIdInfo, GetDriveTypeW, GetFileInformationByHandleEx,
            GetFileType, READ_CONTROL, SYNCHRONIZE, SetFileInformationByHandle,
        },
        System::IO::IO_STATUS_BLOCK,
    },
};

#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) struct FileIdentity(u64, [u8; 16]);

pub(crate) struct LocalPath {
    drive: u8,
    names: Vec<Vec<u16>>,
}

pub(crate) fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

fn denied(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, message)
}

pub(crate) fn name(value: &OsStr) -> io::Result<Vec<u16>> {
    let name: Vec<u16> = value.encode_wide().collect();
    if name.is_empty()
        || name
            .iter()
            .any(|&c| matches!(c, 0..=31 | 34 | 42 | 47 | 58 | 60 | 62 | 63 | 92 | 124))
        || name.last().is_some_and(|&c| matches!(c, 32 | 46))
        || name.len() > (u16::MAX as usize / size_of::<u16>())
    {
        return Err(invalid(
            "Use a normal Windows filename without streams or trailing dots/spaces",
        ));
    }
    Ok(name)
}

impl LocalPath {
    pub(crate) fn parse(path: &Path) -> io::Result<Self> {
        let mut components = path.components();
        let Some(Component::Prefix(prefix)) = components.next() else {
            return Err(invalid("Use an absolute Windows drive path"));
        };
        let (Prefix::Disk(drive) | Prefix::VerbatimDisk(drive)) = prefix.kind() else {
            return Err(invalid("Use an absolute path on a local Windows drive"));
        };
        if components.next() != Some(Component::RootDir) {
            return Err(invalid("Drive-relative paths are not permitted"));
        }
        let mut names = Vec::new();
        for component in components {
            let Component::Normal(part) = component else {
                return Err(invalid("Path traversal is not permitted"));
            };
            names.try_reserve(1).map_err(io::Error::other)?;
            names.push(name(part)?);
        }
        Ok(Self {
            drive: drive.to_ascii_uppercase(),
            names,
        })
    }

    pub(crate) fn len(&self) -> usize {
        self.names.len()
    }

    pub(crate) fn tail(&self, prefix: &Self) -> Option<&[Vec<u16>]> {
        if self.drive != prefix.drive || self.len() < prefix.len() {
            return None;
        }
        for (left, right) in self.names.iter().zip(&prefix.names) {
            // SAFETY: both buffers are live UTF-16 components and the lengths fit i32.
            let equal = unsafe {
                CompareStringOrdinal(
                    left.as_ptr(),
                    left.len() as i32,
                    right.as_ptr(),
                    right.len() as i32,
                    1,
                )
            };
            if equal != CSTR_EQUAL {
                return None;
            }
        }
        Some(&self.names[prefix.len()..])
    }

    pub(crate) fn same(&self, other: &Self) -> bool {
        self.len() == other.len() && self.tail(other).is_some()
    }

    pub(crate) fn open_directory(&self) -> io::Result<Directories> {
        self.open_directories(&self.names, false)
    }

    pub(crate) fn create_directories(&self) -> io::Result<Directories> {
        self.open_directories(&self.names, true)
    }

    pub(crate) fn open_parent(&self) -> io::Result<(Directories, &[u16])> {
        let (name, parents) = self
            .names
            .split_last()
            .ok_or_else(|| invalid("A filename is required"))?;
        Ok((self.open_directories(parents, false)?, name))
    }

    fn open_directories(&self, names: &[Vec<u16>], create: bool) -> io::Result<Directories> {
        let drive = format!("{}:\\", self.drive as char);
        let wide: Vec<u16> = drive.encode_utf16().chain([0]).collect();
        // SAFETY: wide is NUL-terminated and lives for the duration of the call.
        let drive_type = unsafe { GetDriveTypeW(wide.as_ptr()) };
        if matches!(drive_type, 0 | 1 | 4) {
            return Err(denied("Choose a mounted local Windows drive"));
        }
        let root = OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES | FILE_TRAVERSE | SYNCHRONIZE)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(drive)?;
        check_type(&root, true)?;
        let descendants = Directories::walk(&root, names, create)?;
        Ok(Directories { root, descendants })
    }
}

/// Retain every ancestor handle without delete sharing so a validated subtree
/// cannot be renamed or moved while its directory handles are in use.
pub(crate) struct Directories {
    root: File,
    descendants: Vec<File>,
}

impl Directories {
    pub(crate) fn below(parent: &File, names: &[Vec<u16>]) -> io::Result<Vec<File>> {
        Self::walk(parent, names, false)
    }

    fn walk(parent: &File, names: &[Vec<u16>], create: bool) -> io::Result<Vec<File>> {
        let mut pinned = Vec::new();
        pinned
            .try_reserve_exact(names.len())
            .map_err(io::Error::other)?;
        for name in names {
            let directory = open_child(
                pinned.last().unwrap_or(parent),
                name,
                FILE_READ_ATTRIBUTES | FILE_TRAVERSE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                Child::Directory { create },
            )?;
            pinned.push(directory);
        }
        Ok(pinned)
    }

    pub(crate) fn last(&self) -> &File {
        self.descendants.last().unwrap_or(&self.root)
    }
}

enum Child {
    Directory { create: bool },
    NewDirectory(PSECURITY_DESCRIPTOR),
    File,
    New(PSECURITY_DESCRIPTOR),
}

fn open_child(
    parent: &File,
    name: &[u16],
    access: FILE_ACCESS_RIGHTS,
    sharing: u32,
    child: Child,
) -> io::Result<File> {
    let len = std::mem::size_of_val(name) as u16;
    let object_name = UNICODE_STRING {
        Length: len,
        MaximumLength: len,
        Buffer: name.as_ptr().cast_mut(),
    };
    let security = match child {
        Child::New(descriptor) | Child::NewDirectory(descriptor) => {
            descriptor.cast::<SECURITY_DESCRIPTOR>()
        }
        _ => null_mut(),
    };
    let directory = matches!(child, Child::Directory { .. } | Child::NewDirectory(_));
    let attrs = OBJECT_ATTRIBUTES {
        Length: size_of::<OBJECT_ATTRIBUTES>() as u32,
        RootDirectory: parent.as_raw_handle(),
        ObjectName: &object_name,
        Attributes: OBJ_CASE_INSENSITIVE,
        SecurityDescriptor: security,
        SecurityQualityOfService: null(),
    };
    let options = if directory {
        FILE_DIRECTORY_FILE
    } else {
        FILE_NON_DIRECTORY_FILE
    };
    let disposition = match child {
        Child::New(_) | Child::NewDirectory(_) => FILE_CREATE,
        Child::Directory { create: true } => FILE_OPEN_IF,
        _ => FILE_OPEN,
    };
    let mut handle: HANDLE = null_mut();
    let mut status = IO_STATUS_BLOCK::default();
    // SAFETY: a single relative name, pinned parent and optional security
    // descriptor stay live. The synchronous open writes handle and status.
    nt_result(unsafe {
        NtCreateFile(
            &mut handle,
            access | SYNCHRONIZE,
            &attrs,
            &mut status,
            null(),
            FILE_ATTRIBUTE_NORMAL,
            sharing,
            disposition,
            options | FILE_OPEN_REPARSE_POINT | FILE_SYNCHRONOUS_IO_NONALERT,
            null(),
            0,
        )
    })?;
    // SAFETY: success transfers a new owned file handle exactly once.
    let file = unsafe { File::from_raw_handle(handle) };
    if let Err(error) = check_type(&file, directory) {
        if matches!(child, Child::New(_) | Child::NewDirectory(_)) {
            let _ = mark_deleted(&file);
        }
        return Err(error);
    }
    Ok(file)
}

pub(crate) fn open_file(parent: &File, name: &[u16], access: u32, share: u32) -> io::Result<File> {
    open_child(parent, name, access, share, Child::File)
}

pub(crate) fn new_private_directory(
    parent: &File,
    name: &[u16],
    security: PSECURITY_DESCRIPTOR,
) -> io::Result<File> {
    open_child(
        parent,
        name,
        FILE_READ_ATTRIBUTES | FILE_TRAVERSE | READ_CONTROL,
        FILE_SHARE_READ | FILE_SHARE_WRITE,
        Child::NewDirectory(security),
    )
}

fn check_type(file: &File, directory: bool) -> io::Result<()> {
    let mut attributes = FILE_ATTRIBUTE_TAG_INFO::default();
    // SAFETY: the file is live and attributes is writable typed storage.
    let ok = unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FileAttributeTagInfo,
            (&mut attributes as *mut FILE_ATTRIBUTE_TAG_INFO).cast(),
            size_of::<FILE_ATTRIBUTE_TAG_INFO>() as u32,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the borrowed file handle stays live.
    if unsafe { GetFileType(file.as_raw_handle()) } != FILE_TYPE_DISK
        || attributes.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || (attributes.FileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0) != directory
    {
        return Err(denied(
            "Use a regular file or directory without reparse points",
        ));
    }
    Ok(())
}

pub(crate) fn identity(file: &File) -> io::Result<FileIdentity> {
    let mut info = FILE_ID_INFO::default();
    // SAFETY: info is writable output storage for this live file handle.
    if unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FileIdInfo,
            (&mut info as *mut FILE_ID_INFO).cast(),
            size_of::<FILE_ID_INFO>() as u32,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(FileIdentity(
        info.VolumeSerialNumber,
        info.FileId.Identifier,
    ))
}

fn nt_result(status: i32) -> io::Result<()> {
    if status >= 0 {
        return Ok(());
    }
    // SAFETY: this converts a status value without taking any pointers.
    Err(io::Error::from_raw_os_error(
        unsafe { RtlNtStatusToDosError(status) } as i32,
    ))
}

pub(crate) fn mark_deleted(file: &File) -> io::Result<()> {
    let info = FILE_DISPOSITION_INFO { DeleteFile: true };
    // SAFETY: info is initialized and the handle was opened with DELETE.
    if unsafe {
        SetFileInformationByHandle(
            file.as_raw_handle(),
            FileDispositionInfo,
            (&info as *const FILE_DISPOSITION_INFO).cast(),
            size_of::<FILE_DISPOSITION_INFO>() as u32,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub(crate) struct StagedFile {
    file: File,
    published: bool,
}

impl StagedFile {
    pub(crate) fn new(
        parent: &File,
        name: &[u16],
        security: PSECURITY_DESCRIPTOR,
    ) -> io::Result<Self> {
        let file = open_child(
            parent,
            name,
            FILE_GENERIC_WRITE | FILE_READ_ATTRIBUTES | DELETE,
            FILE_SHARE_READ | FILE_SHARE_DELETE,
            Child::New(security),
        )?;
        Ok(Self {
            file,
            published: false,
        })
    }

    pub(crate) fn file(&mut self) -> &mut File {
        &mut self.file
    }

    pub(crate) fn publish(mut self, parent: &File, name: &[u16], replace: bool) -> io::Result<()> {
        let offset = offset_of!(FILE_RENAME_INFORMATION, FileName);
        let length = size_of::<FILE_RENAME_INFORMATION>() + std::mem::size_of_val(name);
        let words = length.div_ceil(size_of::<usize>());
        let mut buffer = Vec::<usize>::new();
        buffer.try_reserve_exact(words).map_err(io::Error::other)?;
        buffer.resize(words, 0);
        let info = buffer.as_mut_ptr().cast::<FILE_RENAME_INFORMATION>();
        // SAFETY: the buffer is aligned and holds the header and entire UTF-16 name.
        unsafe {
            (*info).RootDirectory = parent.as_raw_handle();
            (*info).FileNameLength = std::mem::size_of_val(name) as u32;
            buffer
                .as_mut_ptr()
                .cast::<u8>()
                .add(offset)
                .cast::<u16>()
                .copy_from_nonoverlapping(name.as_ptr(), name.len());
        }
        let rename = |class, flags| {
            let mut status = IO_STATUS_BLOCK::default();
            // SAFETY: both the staged file and its destination parent remain live.
            nt_result(unsafe {
                (*info).Anonymous = FILE_RENAME_INFORMATION_0 { Flags: flags };
                NtSetInformationFile(
                    self.file.as_raw_handle(),
                    &mut status,
                    info.cast(),
                    length as u32,
                    class,
                )
            })
        };
        if replace {
            // Existing readers that shared delete keep their old handle while
            // subsequent readers see the newly published file.
            match rename(
                FileRenameInformationEx,
                FILE_RENAME_REPLACE_IF_EXISTS | FILE_RENAME_POSIX_SEMANTICS,
            ) {
                Ok(()) => {}
                Err(error)
                    if matches!(
                        error.raw_os_error().map(|e| e as u32),
                        Some(
                            ERROR_INVALID_PARAMETER | ERROR_NOT_SUPPORTED | ERROR_INVALID_FUNCTION
                        )
                    ) =>
                {
                    rename(FileRenameInformation, FILE_RENAME_REPLACE_IF_EXISTS)?
                }
                Err(error) => return Err(error),
            }
        } else {
            rename(FileRenameInformation, 0)?;
        }
        self.published = true;
        Ok(())
    }
}

impl Drop for StagedFile {
    fn drop(&mut self) {
        if !self.published {
            let _ = mark_deleted(&self.file);
        }
    }
}
