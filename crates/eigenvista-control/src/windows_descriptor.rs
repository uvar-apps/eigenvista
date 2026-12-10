//! A descriptor is private before its first byte is written. Validate the
//! security of the opened handle before reading or removing its contents.
use crate::{
    Connection, RpcError,
    windows_fs::{self, LocalPath, StagedFile},
};
use std::{
    ffi::{OsStr, c_void},
    fs::File,
    io::{self, Write},
    mem::size_of,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    path::Path,
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::{HANDLE, LocalFree},
    Security::{
        ACCESS_ALLOWED_ACE, ACL,
        Authorization::{
            ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
            GetSecurityInfo, SDDL_REVISION_1, SE_FILE_OBJECT,
        },
        DACL_SECURITY_INFORMATION, EqualSid, GetAce, GetSecurityDescriptorControl,
        GetTokenInformation, OWNER_SECURITY_INFORMATION, PSID, SE_DACL_PROTECTED, TOKEN_QUERY,
        TOKEN_USER, TokenUser,
    },
    Storage::FileSystem::{DELETE, FILE_GENERIC_READ, FILE_SHARE_READ},
    System::{
        SystemServices::ACCESS_ALLOWED_ACE_TYPE,
        Threading::{GetCurrentProcess, OpenProcessToken},
    },
};

struct LocalAllocation(*mut c_void);

impl Drop for LocalAllocation {
    fn drop(&mut self) {
        // SAFETY: Windows allocated this pointer for LocalFree.
        unsafe { LocalFree(self.0) };
    }
}

struct CurrentUser(Vec<usize>);

impl CurrentUser {
    fn get() -> io::Result<Self> {
        let mut raw: HANDLE = null_mut();
        // SAFETY: raw is writable and the current process pseudo-handle is valid.
        if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut raw) } == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: the successful token query returned an owned handle.
        let token = unsafe { OwnedHandle::from_raw_handle(raw) };
        let mut bytes = 0;
        // SAFETY: the first call requests the required storage size.
        unsafe { GetTokenInformation(token.as_raw_handle(), TokenUser, null_mut(), 0, &mut bytes) };
        if (bytes as usize) < size_of::<TOKEN_USER>() {
            return Err(io::Error::last_os_error());
        }
        let words = (bytes as usize).div_ceil(size_of::<usize>());
        let mut buffer: Vec<usize> = Vec::new();
        buffer.try_reserve_exact(words).map_err(io::Error::other)?;
        buffer.resize(words, 0);
        // SAFETY: buffer is aligned and holds at least the requested bytes.
        if unsafe {
            GetTokenInformation(
                token.as_raw_handle(),
                TokenUser,
                buffer.as_mut_ptr().cast(),
                bytes,
                &mut bytes,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(buffer))
    }

    fn sid(&self) -> PSID {
        // SAFETY: GetTokenInformation wrote a TOKEN_USER (with SID in this
        // still-live buffer) on construction.
        unsafe { (*self.0.as_ptr().cast::<TOKEN_USER>()).User.Sid }
    }

    fn private_descriptor(&self) -> io::Result<LocalAllocation> {
        let mut sid_string = null_mut();
        // SAFETY: the SID originates in the current token and output is writable.
        if unsafe { ConvertSidToStringSidW(self.sid(), &mut sid_string) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let sid_allocation = LocalAllocation(sid_string.cast());
        let mut len = 0;
        // SAFETY: this allocation is a NUL-terminated Win32 SID string.
        while unsafe { *sid_string.add(len) } != 0 {
            len += 1;
        }
        let sid = unsafe { std::slice::from_raw_parts(sid_string, len) };
        let sddl: Vec<u16> = "O:"
            .encode_utf16()
            .chain(sid.iter().copied())
            .chain("D:P(A;;FA;;;".encode_utf16())
            .chain(sid.iter().copied())
            .chain(")".encode_utf16())
            .chain([0])
            .collect();
        drop(sid_allocation);
        let mut descriptor = null_mut();
        // SAFETY: sddl is NUL-terminated and descriptor is writable output.
        if unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                SDDL_REVISION_1,
                &mut descriptor,
                null_mut(),
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(LocalAllocation(descriptor))
    }
}

fn denied() -> RpcError {
    RpcError::new(
        -32007,
        "scope_denied",
        "Connection file must have a private Windows ACL for the current user",
    )
}

fn validate(file: &File, user: &CurrentUser) -> Result<(), RpcError> {
    let mut owner: PSID = null_mut();
    let mut dacl: *mut ACL = null_mut();
    let mut security = null_mut();
    // SAFETY: file is live and all requested outputs are writable.
    let status = unsafe {
        GetSecurityInfo(
            file.as_raw_handle(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            &mut owner,
            null_mut(),
            &mut dacl,
            null_mut(),
            &mut security,
        )
    };
    if status != 0 {
        return Err(denied());
    }
    let security = LocalAllocation(security);
    let mut control = 0;
    let mut revision = 0;
    if owner.is_null() || dacl.is_null() || security.0.is_null() {
        return Err(denied());
    }
    // SAFETY: owner and dacl point into the still-live security descriptor.
    if unsafe {
        EqualSid(owner, user.sid()) == 0
            || GetSecurityDescriptorControl(security.0, &mut control, &mut revision) == 0
            || control & SE_DACL_PROTECTED == 0
            || (*dacl).AceCount != 1
    } {
        return Err(denied());
    }
    let mut ace = null_mut();
    // SAFETY: the DACL contains exactly one ACE, and ace is writable output.
    if unsafe { GetAce(dacl, 0, &mut ace) } == 0 || ace.is_null() {
        return Err(denied());
    }
    // SAFETY: GetAce returns a validated ACL entry. Only the ordinary allow
    // ACE layout is used for the SID comparison.
    unsafe {
        let ace = ace.cast::<ACCESS_ALLOWED_ACE>();
        if (*ace).Header.AceType != ACCESS_ALLOWED_ACE_TYPE as u8
            || (*ace).Header.AceFlags != 0
            || ((*ace).Header.AceSize as usize) < size_of::<ACCESS_ALLOWED_ACE>()
            || EqualSid((&raw mut (*ace).SidStart).cast(), user.sid()) == 0
        {
            return Err(denied());
        }
    }
    Ok(())
}

pub(crate) fn load(path: &Path) -> Result<File, RpcError> {
    open_private(path, 0)
}

fn open_private(path: &Path, extra_access: u32) -> Result<File, RpcError> {
    let path = LocalPath::parse(path).map_err(RpcError::io)?;
    let (dirs, name) = path.open_parent().map_err(RpcError::io)?;
    let file = windows_fs::open_file(
        dirs.last(),
        name,
        FILE_GENERIC_READ | extra_access,
        FILE_SHARE_READ,
    )
    .map_err(RpcError::io)?;
    validate(&file, &CurrentUser::get().map_err(RpcError::io)?)?;
    Ok(file)
}

pub(crate) fn create_private_directory(parent: &File, name: &[u16]) -> Result<File, RpcError> {
    let user = CurrentUser::get().map_err(RpcError::io)?;
    let security = user.private_descriptor().map_err(RpcError::io)?;
    let directory =
        windows_fs::new_private_directory(parent, name, security.0).map_err(RpcError::io)?;
    validate(&directory, &user)?;
    Ok(directory)
}

pub(crate) fn write(path: &Path, connection: &Connection) -> Result<(), RpcError> {
    let path = LocalPath::parse(path).map_err(RpcError::io)?;
    let (dirs, name) = path.open_parent().map_err(RpcError::io)?;
    let directory = dirs.last();
    let temporary = format!(".eigenvista-control-{}", crate::random_hex(16)?);
    let temporary = windows_fs::name(OsStr::new(&temporary)).map_err(RpcError::io)?;
    let user = CurrentUser::get().map_err(RpcError::io)?;
    let security = user.private_descriptor().map_err(RpcError::io)?;
    let mut staged = StagedFile::new(directory, &temporary, security.0).map_err(RpcError::io)?;
    // Filesystems that cannot enforce the private DACL must never receive the token.
    validate(staged.file(), &user)?;
    serde_json::to_writer(staged.file(), connection).map_err(RpcError::io)?;
    staged.file().write_all(b"\n").map_err(RpcError::io)?;
    staged.file().sync_all().map_err(RpcError::io)?;
    staged.publish(directory, name, false).map_err(|error| {
        if error.kind() == io::ErrorKind::AlreadyExists {
            RpcError::new(-32009, "destination_exists", "Choose a new connection file")
        } else {
            RpcError::io(error)
        }
    })
}

pub(crate) fn remove(path: &Path, expected: &Connection) {
    let result = || -> Result<(), RpcError> {
        let mut file = open_private(path, DELETE)?;
        let bytes = crate::buffer::read(&mut file)?;
        if let Ok(connection) = serde_json::from_slice::<Connection>(&bytes)
            && connection.instance_id == expected.instance_id
            && connection.token == expected.token
        {
            windows_fs::mark_deleted(&file).map_err(RpcError::io)?;
        }
        Ok(())
    };
    let _ = result();
}
