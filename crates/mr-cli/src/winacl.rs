//! Off unix: the old heir file's access list (DACL) carried to the file that
//! replaces it (errata E111). Windows only; the module is compiled there alone.

/// The old file's access list (DACL), kept for the new file when it
/// holds anything the folder does not give a new file there: an explicit
/// entry, a protected list, inherited entries that are not this folder's
/// (a file moved in from another folder), or no list. `None` on a volume
/// that keeps no ACLs (FAT, exFAT). `give` sets nothing when the new file
/// already has this list byte for byte.
pub(crate) struct OldDacl {
    sd: windows_sys::Win32::Security::PSECURITY_DESCRIPTOR,
    dacl: *mut windows_sys::Win32::Security::ACL,
    protected: bool,
}

impl OldDacl {
    pub(crate) fn of(f: &std::fs::File) -> std::io::Result<Option<Self>> {
        use std::os::windows::io::AsRawHandle as _;
        use windows_sys::Win32::Security as sec;
        use windows_sys::Win32::Security::Authorization as az;
        // FILE_PERSISTENT_ACLS (Win32_System_SystemServices, not enabled).
        const PERSISTENT_ACLS: u32 = 0x8;
        let h = f.as_raw_handle();
        let mut flags = 0u32;
        // SAFETY: `h` is `f`'s open handle; every out-pointer but the flags
        // is null with a zero length, as the call allows.
        let ok = unsafe {
            windows_sys::Win32::Storage::FileSystem::GetVolumeInformationByHandleW(
                h,
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut flags,
                std::ptr::null_mut(),
                0,
            )
        };
        if ok == 0 {
            return Err(std::io::Error::last_os_error());
        }
        if flags & PERSISTENT_ACLS == 0 {
            return Ok(None);
        }
        let mut dacl: *mut sec::ACL = std::ptr::null_mut();
        let mut sd: sec::PSECURITY_DESCRIPTOR = std::ptr::null_mut();
        // SAFETY: `h` was opened for writing, which includes READ_CONTROL;
        // the call allocates `sd` (freed by `Drop`) and points `dacl` into it.
        let e = unsafe {
            az::GetSecurityInfo(
                h,
                az::SE_FILE_OBJECT,
                sec::DACL_SECURITY_INFORMATION,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut dacl,
                std::ptr::null_mut(),
                &mut sd,
            )
        };
        if e != 0 {
            return Err(std::io::Error::from_raw_os_error(e as i32));
        }
        let mut old = Self {
            sd,
            dacl,
            protected: false,
        };
        let (mut control, mut revision) = (0u16, 0u32);
        // SAFETY: `sd` is the descriptor the call above returned.
        if unsafe { sec::GetSecurityDescriptorControl(sd, &mut control, &mut revision) } == 0 {
            return Err(std::io::Error::last_os_error());
        }
        old.protected = control & sec::SE_DACL_PROTECTED != 0;
        Ok(Some(old))
    }

    /// Opens the new file with WRITE_DAC as well, so `give` can set the list
    /// before any byte is written (std's `access_mode` replaces the computed
    /// access, and `write(true).create_new(true)` stay set).
    pub(crate) fn for_new_file(o: &mut std::fs::OpenOptions) {
        use std::os::windows::fs::OpenOptionsExt as _;
        use windows_sys::Win32::Storage::FileSystem as fs;
        o.access_mode(fs::FILE_GENERIC_WRITE | fs::WRITE_DAC)
            .share_mode(0);
    }

    /// Whether `t`'s list is byte for byte this one.
    fn same_as(&self, t: &std::fs::File) -> std::io::Result<bool> {
        use std::os::windows::io::AsRawHandle as _;
        use windows_sys::Win32::Security as sec;
        use windows_sys::Win32::Security::Authorization as az;
        let mut dacl: *mut sec::ACL = std::ptr::null_mut();
        let mut sd: sec::PSECURITY_DESCRIPTOR = std::ptr::null_mut();
        // SAFETY: as in `of`; FILE_GENERIC_WRITE includes READ_CONTROL.
        let e = unsafe {
            az::GetSecurityInfo(
                t.as_raw_handle(),
                az::SE_FILE_OBJECT,
                sec::DACL_SECURITY_INFORMATION,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut dacl,
                std::ptr::null_mut(),
                &mut sd,
            )
        };
        if e != 0 {
            return Err(std::io::Error::from_raw_os_error(e as i32));
        }
        let now = Self {
            sd,
            dacl,
            protected: false,
        };
        let bytes = |a: *mut sec::ACL| {
            // SAFETY: a non-null list is `AclSize` bytes inside its live `sd`.
            unsafe { std::slice::from_raw_parts(a.cast::<u8>(), usize::from((*a).AclSize)) }
        };
        Ok(match (self.dacl.is_null(), now.dacl.is_null()) {
            (true, true) => true,
            (false, false) => bytes(self.dacl) == bytes(now.dacl),
            _ => false,
        })
    }

    /// Gives `t` (opened with WRITE_DAC) this list, protected as the old
    /// one was; an unprotected list keeps the folder's inherited entries.
    pub(crate) fn give(&self, t: &std::fs::File) -> std::io::Result<()> {
        if !self.protected && self.same_as(t)? {
            return Ok(());
        }
        self.set(t, self.protected)?;
        // An unprotected list whose inherited entries are not this
        // folder's (a file moved in from another folder): keep it whole.
        if !self.protected && !self.same_as(t)? {
            self.set(t, true)?;
        }
        Ok(())
    }

    fn set(&self, t: &std::fs::File, protected: bool) -> std::io::Result<()> {
        use std::os::windows::io::AsRawHandle as _;
        use windows_sys::Win32::Security as sec;
        use windows_sys::Win32::Security::Authorization as az;
        let info = sec::DACL_SECURITY_INFORMATION
            | if protected {
                sec::PROTECTED_DACL_SECURITY_INFORMATION
            } else {
                sec::UNPROTECTED_DACL_SECURITY_INFORMATION
            };
        // SAFETY: `t` is open with WRITE_DAC; `dacl` lives in `sd`, alive.
        let e = unsafe {
            az::SetSecurityInfo(
                t.as_raw_handle(),
                az::SE_FILE_OBJECT,
                info,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                self.dacl,
                std::ptr::null(),
            )
        };
        if e == 0 {
            Ok(())
        } else {
            Err(std::io::Error::from_raw_os_error(e as i32))
        }
    }
}

impl Drop for OldDacl {
    fn drop(&mut self) {
        // SAFETY: `sd` was allocated by GetSecurityInfo, freed once here.
        unsafe { windows_sys::Win32::Foundation::LocalFree(self.sd) };
    }
}
