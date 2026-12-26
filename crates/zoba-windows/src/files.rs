//
//  Zoba
//  files.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What Windows knows about files that others can't: which one a file is,
//! where it has gone, and what else belongs to it.

use std::{
    ffi::{OsStr, OsString},
    fs::{self, File, OpenOptions},
    io,
    os::windows::{
        ffi::OsStringExt as _,
        fs::{MetadataExt as _, OpenOptionsExt as _},
    },
    path::{Component, Path, PathBuf, Prefix},
    thread,
    time::{Duration, Instant},
};

use windows::{
    Win32::{
        Foundation::{
            ERROR_ACCESS_DENIED, ERROR_LOCK_VIOLATION, ERROR_SHARING_VIOLATION,
            ERROR_USER_MAPPED_FILE, HANDLE, WIN32_ERROR,
        },
        Security::{
            ACL,
            Authorization::{GetSecurityInfo, SE_FILE_OBJECT, SetSecurityInfo},
            DACL_SECURITY_INFORMATION, GetSecurityDescriptorControl,
            PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, SE_DACL_PROTECTED,
        },
        Storage::FileSystem::{
            BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_NOT_CONTENT_INDEXED,
            FILE_ATTRIBUTE_SYSTEM, FILE_FLAGS_AND_ATTRIBUTES, FILE_ID_INFO, FILE_NAME_NORMALIZED,
            FileIdInfo, FindClose, FindFirstStreamW, FindNextStreamW, FindStreamInfoStandard,
            GetFileInformationByHandle, GetFileInformationByHandleEx, GetFinalPathNameByHandleW,
            MOVE_FILE_FLAGS, MoveFileExW, READ_CONTROL, SetFileAttributesW, WIN32_FIND_STREAM_DATA,
            WRITE_DAC,
        },
    },
    core::HSTRING,
};

use crate::handle::{Lent, raw, wrong};

/// Which file it is, whatever it is called.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Identity {
    disk: u64,
    file: u128,
}

impl Identity {
    /// Asks Windows about an open file.
    ///
    /// # Errors
    ///
    /// Says why the disk doesn't tell.
    pub fn of(file: &File) -> io::Result<Self> {
        let mut about = FILE_ID_INFO::default();
        let long = u32::try_from(size_of_val(&about)).map_err(io::Error::other)?;
        // SAFETY: the file is open, and there is room for what is asked for.
        let told = unsafe {
            GetFileInformationByHandleEx(raw(file), FileIdInfo, (&raw mut about).cast(), long)
        };
        if told.is_ok() {
            return Ok(Self {
                disk: about.VolumeSerialNumber,
                file: u128::from_le_bytes(about.FileId.Identifier),
            });
        }
        // Disks on a network often only know the old way.
        let mut about = BY_HANDLE_FILE_INFORMATION::default();
        // SAFETY: the file is open, and there is room for the answer.
        unsafe { GetFileInformationByHandle(raw(file), &raw mut about) }
            .map_err(|error| wrong(&error))?;
        let file = u64::from(about.nFileIndexHigh) << 32 | u64::from(about.nFileIndexLow);
        Ok(Self {
            disk: about.dwVolumeSerialNumber.into(),
            file: file.into(),
        })
    }
}

/// Where an open file is now, whatever has been done with it. One that was
/// deleted has a path too, but nothing is there.
///
/// # Errors
///
/// Says why Windows can't tell.
pub fn whereabouts(file: &File) -> io::Result<PathBuf> {
    let mut path = vec![0_u16; 512];
    loop {
        // SAFETY: the file is open, and Windows is told how much room there is.
        let long = unsafe { GetFinalPathNameByHandleW(raw(file), &mut path, FILE_NAME_NORMALIZED) };
        let long = usize::try_from(long).map_err(io::Error::other)?;
        match long {
            0 => return Err(io::Error::last_os_error()),
            long if long < path.len() => {
                return Ok(plain(Path::new(&OsString::from_wide(&path[..long]))));
            }
            // It says how much it needs.
            long => path.resize(long + 1, 0),
        }
    }
}

/// Whether a path is in a recycle bin.
#[must_use]
pub fn is_binned(path: &Path) -> bool {
    path.components()
        .any(|part| part.as_os_str().eq_ignore_ascii_case("$Recycle.Bin"))
}

/// The usual way to write a path that Windows gives in its own, such as
/// `\\?\C:\one.zob`. Most programs, and all people, only know that one.
#[must_use]
pub fn plain(path: &Path) -> PathBuf {
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return path.to_owned();
    };
    let start = match prefix.kind() {
        Prefix::VerbatimDisk(disk) => OsString::from(format!("{}:", char::from(disk))),
        Prefix::VerbatimUNC(server, share) => {
            let mut start = OsString::from(r"\\");
            start.push(server);
            start.push(r"\");
            start.push(share);
            start
        }
        _ => return path.to_owned(),
    };
    let mut plain = start;
    for part in parts {
        match part {
            Component::RootDir => plain.push(r"\"),
            Component::Normal(name) if !is_odd(name) => {
                if !plain.as_encoded_bytes().ends_with(br"\") {
                    plain.push(r"\");
                }
                plain.push(name);
            }
            // Some names only mean what they say in that way.
            _ => return path.to_owned(),
        }
    }
    plain.into()
}

/// Whether Windows reads this name as another one.
fn is_odd(name: &OsStr) -> bool {
    const DEVICES: [&str; 6] = ["con", "prn", "aux", "nul", "conin$", "conout$"];
    let Some(name) = name.to_str() else {
        return false;
    };
    if name.ends_with(['.', ' ']) || name.contains('/') {
        return true;
    }
    let start = name.split(['.', ':']).next().unwrap_or(name);
    let start = start.trim_end().to_lowercase();
    let is_port = |port: &str| {
        let number = start.strip_prefix(port);
        number.is_some_and(|own| {
            let mut own = own.chars();
            let first = own.next();
            own.next().is_none()
                && first.is_some_and(|own| matches!(own, '0'..='9' | '¹' | '²' | '³'))
        })
    };
    DEVICES.contains(&&*start) || is_port("com") || is_port("lpt")
}

/// Gives a file another name or place on the same disk. Another file that is
/// there stays, and this one where it is.
///
/// # Errors
///
/// Says why it can't be there.
pub fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    // In Windows' own way they can be as long as they need to be.
    let whole = |path: &Path| {
        let (folder, name) = path.parent().zip(path.file_name())?;
        Some(fs::canonicalize(folder).map(|folder| HSTRING::from(&*folder.join(name))))
    };
    let [Some(from), Some(to)] = [from, to].map(whole) else {
        return Err(io::ErrorKind::InvalidFilename.into());
    };
    // SAFETY: both paths end with a zero. Without a flag nothing is replaced.
    unsafe { MoveFileExW(&from?, &to?, MOVE_FILE_FLAGS(0)) }.map_err(|error| wrong(&error))
}

/// How long to put up with another program that has a file for itself.
const PATIENCE: Duration = Duration::from_secs(2);

/// Does something with a file, and again when another program has it for
/// itself right now. Those that look for viruses, keep an index or bring
/// files elsewhere do that all the time, for a moment.
///
/// # Errors
///
/// Those of what is done, and when it takes too long that another program is
/// in the way.
pub fn patiently<T>(work: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    within(PATIENCE, work)
}

fn within<T>(most: Duration, mut work: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let since = Instant::now();
    let mut pause = Duration::from_millis(1);
    loop {
        let error = match work() {
            Err(error) => error,
            done => return done,
        };
        let code = error
            .raw_os_error()
            .map(|own| WIN32_ERROR(own.cast_unsigned()));
        let is_held = [
            ERROR_SHARING_VIOLATION,
            ERROR_LOCK_VIOLATION,
            ERROR_USER_MAPPED_FILE,
        ];
        let is_held = code.is_some_and(|own| is_held.contains(&own));
        // This may also be how somebody else who has it looks, but not for
        // long: mostly it is what it says.
        let is_perhaps = code == Some(ERROR_ACCESS_DENIED);
        let most = if is_perhaps { most / 10 } else { most };
        if !(is_held || is_perhaps) || since.elapsed() >= most {
            return Err(if is_held {
                let what = "another program has it open and lets nobody else at it";
                io::Error::new(io::ErrorKind::ResourceBusy, what)
            } else {
                error
            });
        }
        thread::sleep(pause);
        pause = (pause * 2).min(Duration::from_millis(50));
    }
}

/// Gives a new file what belongs to an old one besides its content: who may
/// do what with it, whether it is hidden, and what other programs have noted
/// about it. Does as much of that as the disk can.
///
/// # Errors
///
/// Says why something couldn't be done. The rest was still tried.
pub fn dress_as(old: &File, new: &File) -> io::Result<()> {
    let [old_path, new_path] = [whereabouts(old)?, whereabouts(new)?];
    // Whoever writes a file can't change who may use it, unless they say so.
    let mut how = OpenOptions::new();
    let how = how.access_mode((READ_CONTROL | WRITE_DAC).0);
    let rights = how.open(&new_path).and_then(|new| share_rights(old, &new));
    let all = [
        rights,
        copy_notes(&old_path, &new_path),
        old.metadata().and_then(|meta| {
            let kept =
                FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM | FILE_ATTRIBUTE_NOT_CONTENT_INDEXED;
            let kept = FILE_FLAGS_AND_ATTRIBUTES(meta.file_attributes()) & kept;
            if kept.0 == 0 {
                return Ok(());
            }
            let kept = FILE_FLAGS_AND_ATTRIBUTES(new.metadata()?.file_attributes()) | kept;
            // SAFETY: the path ends with a zero.
            unsafe { SetFileAttributesW(&HSTRING::from(&*new_path), kept) }
                .map_err(|error| wrong(&error))
        }),
    ];
    all.into_iter().collect()
}

/// Gives a file the rights of another. What both get from their folder comes
/// from there again.
fn share_rights(old: &File, new: &File) -> io::Result<()> {
    let mut rights: *mut ACL = std::ptr::null_mut();
    let mut about = PSECURITY_DESCRIPTOR::default();
    // SAFETY: the file is open, and both places are ours to be written to.
    let read = unsafe {
        GetSecurityInfo(
            raw(old),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            None,
            None,
            Some(&raw mut rights),
            None,
            Some(&raw mut about),
        )
    };
    read.ok().map_err(|error| wrong(&error))?;
    let _lent = Lent(about.0);
    let (mut control, mut version) = (0, 0);
    // SAFETY: Windows has just made it, and both places are ours.
    unsafe { GetSecurityDescriptorControl(about, &raw mut control, &raw mut version) }
        .map_err(|error| wrong(&error))?;
    let mut what = DACL_SECURITY_INFORMATION;
    if control & SE_DACL_PROTECTED.0 != 0 {
        what |= PROTECTED_DACL_SECURITY_INFORMATION;
    }
    // SAFETY: the file is open, and the rights live until `_lent` goes. It is
    // null for a file that anybody can use, which means the same here.
    let written = unsafe {
        SetSecurityInfo(
            raw(new),
            SE_FILE_OBJECT,
            what,
            None,
            None,
            Some(rights),
            None,
        )
    };
    written.ok().map_err(|error| wrong(&error))
}

/// The most that is copied of one note. Nobody keeps so much in one.
const MOST: u64 = 1 << 20;

/// Copies what other programs keep beside a file's content under a name.
fn copy_notes(old: &Path, new: &Path) -> io::Result<()> {
    let mut done = Ok(());
    for name in notes(old) {
        let [from, to] = [old, new].map(|path| {
            let mut path = path.as_os_str().to_owned();
            path.push(&name);
            path
        });
        let copied = File::open(from).and_then(|from| {
            if from.metadata()?.len() > MOST {
                return Err(io::ErrorKind::FileTooLarge.into());
            }
            io::copy(&mut io::Read::take(from, MOST), &mut File::create(to)?)
        });
        done = done.and(copied.map(drop));
    }
    done
}

/// A list Windows goes through.
struct Search(HANDLE);

impl Drop for Search {
    fn drop(&mut self) {
        // SAFETY: it was opened for this, and is closed once.
        drop(unsafe { FindClose(self.0) });
    }
}

/// The names of what is kept beside a file's content, such as
/// `:Zone.Identifier:$DATA`. None on a disk that can't.
fn notes(path: &Path) -> Vec<OsString> {
    let mut names = Vec::new();
    let mut found = WIN32_FIND_STREAM_DATA::default();
    // SAFETY: the path ends with a zero, and there is room for one of them.
    let search = unsafe {
        FindFirstStreamW(
            &HSTRING::from(path),
            FindStreamInfoStandard,
            (&raw mut found).cast(),
            None,
        )
    };
    let Ok(search) = search.map(Search) else {
        return names;
    };
    loop {
        let name = &found.cStreamName;
        let end = name.iter().position(|own| *own == 0).unwrap_or(name.len());
        // The content itself has no name.
        let name = OsString::from_wide(&name[..end]);
        if name != "::$DATA" {
            names.push(name);
        }
        // SAFETY: the search is open, and there is room for the next one.
        if unsafe { FindNextStreamW(search.0, (&raw mut found).cast()) }.is_err() {
            return names;
        }
    }
}

/// The path that somebody wrote down, in Windows' own way. Agents know several:
/// `C:/Users`, `/C:/Users` from a link, and `/c/Users` from the shell that
/// comes with git.
#[must_use]
pub fn typed(path: &str) -> PathBuf {
    let own = path.strip_prefix('/').and_then(|rest| {
        let (disk, rest) = rest.split_once('/').unwrap_or((rest, ""));
        let letter = disk.strip_suffix(':').unwrap_or(disk);
        let is_disk = letter.len() == 1 && letter.as_bytes()[0].is_ascii_alphabetic();
        is_disk.then(|| format!("{letter}:/{rest}"))
    });
    // This writes them with a backslash between all parts.
    let own = own.as_deref().unwrap_or(path).replace('/', r"\");
    Path::new(&own).components().collect()
}

#[cfg(test)]
#[path = "files_tests.rs"]
mod tests;
