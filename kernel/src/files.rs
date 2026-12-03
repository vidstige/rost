//! Open files of a process, on the root file system. A file's contents
//! are read whole when it is opened, and every write stores them whole
//! again, so nothing is left to flush.

use crate::global::Global;
use crate::console;
use crate::syscall::Errno;
use crate::gpt::Partition;
use crate::drivers::nvme::Nvme;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use ext2::Fs;

pub type Fd = usize;

pub const OPEN_WRITE: usize = 2;
pub const OPEN_CREATE: usize = 4;
pub const OPEN_TRUNCATE: usize = 8;
pub const OPEN_APPEND: usize = 16;

pub type Root = Fs<Partition<Nvme>>;

static ROOT: Global<Option<Root>> = Global::new(None);

pub fn mount(fs: Root) {
    *ROOT.get() = Some(fs);
}

fn root() -> &'static mut Root {
    ROOT.get().as_mut().expect("no root file system")
}

enum Handle {
    Console,
    File { path: String, data: Vec<u8>, pos: usize, writable: bool },
    /// Names other than "." and "..", in directory order.
    Dir { names: Vec<String>, next: usize },
}

fn open_file(path: &str, flags: usize) -> Result<Handle, Errno> {
    let data = if flags & OPEN_TRUNCATE != 0 {
        root().write(path, &[])?;
        Vec::new()
    } else {
        root().read(path)?
    };
    let pos = if flags & OPEN_APPEND != 0 { data.len() } else { 0 };
    let writable = flags & OPEN_WRITE != 0;
    Ok(Handle::File { path: path.into(), data, pos, writable })
}

fn open_dir(path: &str) -> Result<Handle, Errno> {
    let entries = root().read_dir(path)?.into_iter().map(|e| e.name);
    let names = entries.filter(|n| n != "." && n != "..").collect();
    Ok(Handle::Dir { names, next: 0 })
}

/// File descriptors index this table; 0, 1 and 2 are the console.
pub struct Files(Vec<Option<Handle>>);

impl Files {
    pub fn new() -> Self {
        Self(vec![Some(Handle::Console), Some(Handle::Console), Some(Handle::Console)])
    }

    fn get(&mut self, fd: Fd) -> Result<&mut Handle, Errno> {
        self.0.get_mut(fd).and_then(Option::as_mut).ok_or(Errno::BadFd)
    }

    pub fn open(&mut self, path: &str, flags: usize) -> Result<Fd, Errno> {
        let handle = match root().is_dir(path) {
            Ok(true) if flags & OPEN_WRITE != 0 => return Err(Errno::IsADirectory),
            Ok(true) => open_dir(path)?,
            Ok(false) => open_file(path, flags)?,
            Err(ext2::Error::NotFound) if flags & OPEN_CREATE != 0 => {
                open_file(path, flags | OPEN_TRUNCATE)?
            }
            Err(e) => return Err(e.into()),
        };
        match self.0.iter().position(Option::is_none) {
            Some(fd) => {
                self.0[fd] = Some(handle);
                Ok(fd)
            }
            None => {
                self.0.push(Some(handle));
                Ok(self.0.len() - 1)
            }
        }
    }

    pub fn close(&mut self, fd: Fd) -> Result<usize, Errno> {
        let handle = self.0.get_mut(fd).and_then(Option::take);
        handle.map(|_| 0).ok_or(Errno::BadFd)
    }

    pub fn read(&mut self, fd: Fd, buf: &mut [u8]) -> Result<usize, Errno> {
        match self.get(fd)? {
            Handle::Console => Ok(console::read(buf)),
            Handle::File { data, pos, .. } => {
                let n = buf.len().min(data.len() - *pos);
                buf[..n].copy_from_slice(&data[*pos..*pos + n]);
                *pos += n;
                Ok(n)
            }
            Handle::Dir { .. } => Err(Errno::IsADirectory),
        }
    }

    pub fn write(&mut self, fd: Fd, bytes: &[u8]) -> Result<usize, Errno> {
        match self.get(fd)? {
            Handle::Console => console::write(bytes),
            Handle::File { path, data, pos, writable: true } => {
                let end = *pos + bytes.len();
                if data.len() < end {
                    let more = end - data.len();
                    data.try_reserve(more).map_err(|_| Errno::NoSpace)?;
                    data.resize(end, 0);
                }
                data[*pos..end].copy_from_slice(bytes);
                *pos = end;
                root().write(path, data)?;
            }
            _ => return Err(Errno::BadFd),
        }
        Ok(bytes.len())
    }

    /// Copies the next name into `buf` and returns its length, or 0 at
    /// the end.
    pub fn read_dir(&mut self, fd: Fd, buf: &mut [u8]) -> Result<usize, Errno> {
        let Handle::Dir { names, next } = self.get(fd)? else {
            return Err(Errno::NotADirectory);
        };
        let Some(name) = names.get(*next) else {
            return Ok(0);
        };
        let to = buf.get_mut(..name.len()).ok_or(Errno::InvalidInput)?;
        to.copy_from_slice(name.as_bytes());
        *next += 1;
        Ok(name.len())
    }
}
