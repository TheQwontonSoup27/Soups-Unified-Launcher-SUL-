//! Windows' own safe place for keys: the Credential Manager, Windows only. Windows locks what is in it with the owner's sign-in, and
//! shows it under Control Panel, Credential Manager, where the owner can also remove it.

use std::ffi::c_void;
use std::marker::PhantomData;
use std::ptr::{null, null_mut};
use std::{io, slice};

use zeroize::Zeroize;

use crate::key::{FanKey, Hidden, Key};
use crate::vault::{Locked, Vault};

/// `CREDENTIALW`.
#[repr(C)]
struct Entry {
    flags: u32,
    kind: u32,
    target: *const u16,
    comment: *const u16,
    written: [u32; 2],
    blob_size: u32,
    blob: *const u8,
    persist: u32,
    attribute_count: u32,
    attributes: *const c_void,
    alias: *const u16,
    user: *const u16,
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn CredWriteW(entry: *const Entry, flags: u32) -> i32;
    fn CredReadW(target: *const u16, kind: u32, flags: u32, found: *mut *mut Entry) -> i32;
    fn CredDeleteW(target: *const u16, kind: u32, flags: u32) -> i32;
    fn CredFree(buffer: *const c_void);
}

/// A key of a program, which Windows itself does not use for anything.
const GENERIC: u32 = 1;
/// It stays on this PC, and only for this person.
const ON_THIS_PC: u32 = 2;
const NOT_FOUND: u32 = 1168;
/// The longest name of a user that Windows takes.
const MOST_LETTERS: usize = 513;

/// A key as Windows keeps it: with a name, which Windows shows, and what is secret about it.
pub(crate) trait Kept: Sized {
    fn parts(&self) -> (&str, &Hidden);
    /// None when it is no key.
    fn from_parts(name: &str, proof: &str) -> Option<Self>;
}

impl Kept for Key {
    fn parts(&self) -> (&str, &Hidden) {
        (self.id(), self.proof())
    }

    fn from_parts(name: &str, proof: &str) -> Option<Self> {
        Self::new(name, proof).ok()
    }
}

impl Kept for FanKey {
    fn parts(&self) -> (&str, &Hidden) {
        ("API key", self.proof())
    }

    fn from_parts(_: &str, proof: &str) -> Option<Self> {
        Self::new(proof).ok()
    }
}

/// The safe place for one key of the kind `K`.
pub(crate) struct WindowsVault<K> {
    /// The name under which Windows shows it.
    target: Vec<u16>,
    kind: PhantomData<fn() -> K>,
}

impl<K> WindowsVault<K> {
    pub fn new(target: &str) -> Self {
        Self {
            target: wide(target),
            kind: PhantomData,
        }
    }

    fn put(&self, user: &str, blob: &[u8]) -> Result<(), Locked> {
        let user = wide(user);
        let entry = Entry {
            flags: 0,
            kind: GENERIC,
            target: self.target.as_ptr(),
            comment: null(),
            written: [0; 2],
            blob_size: blob.len() as u32,
            blob: blob.as_ptr(),
            persist: ON_THIS_PC,
            attribute_count: 0,
            attributes: null(),
            alias: null(),
            user: user.as_ptr(),
        };
        // SAFETY: the two names end with a zero, `blob` is as long as it says, all of them outlive the call, and what may be missing
        // is null. Windows keeps a copy.
        if unsafe { CredWriteW(&entry, 0) } == 0 {
            return Err(Locked::Windows(last_error()));
        }
        Ok(())
    }
}

/// What Windows handed out. It is wiped and given back when it is no longer needed.
struct Found(*mut Entry);

impl Found {
    fn key<K: Kept>(&self) -> Option<K> {
        // SAFETY: Windows filled it in, and it stays until this is dropped.
        let Entry {
            user,
            blob,
            blob_size,
            ..
        } = unsafe { &*self.0 };
        if user.is_null() || blob.is_null() {
            return None;
        }
        let letters = (0..MOST_LETTERS)
            // SAFETY: the name ends with a zero, and nothing behind that zero is read.
            .map(|n| unsafe { *user.add(n) })
            .take_while(|letter| *letter != 0);
        let user: Vec<u16> = letters.collect();
        // SAFETY: `blob` is as long as Windows says.
        let blob = unsafe { slice::from_raw_parts(*blob, *blob_size as usize) };
        K::from_parts(&String::from_utf16(&user).ok()?, str::from_utf8(blob).ok()?)
    }
}

impl Drop for Found {
    fn drop(&mut self) {
        // SAFETY: Windows gave this memory to SUL, all of `blob` lies in it, and nothing uses it any more.
        unsafe {
            let Entry {
                blob, blob_size, ..
            } = *self.0;
            if !blob.is_null() {
                slice::from_raw_parts_mut(blob.cast_mut(), blob_size as usize).zeroize();
            }
            CredFree(self.0.cast());
        }
    }
}

impl<K: Kept> Vault<K> for WindowsVault<K> {
    fn read(&self) -> Result<Option<K>, Locked> {
        let mut found = null_mut();
        // SAFETY: the name ends with a zero, and both outlive the call.
        if unsafe { CredReadW(self.target.as_ptr(), GENERIC, 0, &mut found) } == 0 {
            return match last_error() {
                NOT_FOUND => Ok(None),
                code => Err(Locked::Windows(code)),
            };
        }
        Ok(Found(found).key())
    }

    fn write(&self, key: &K) -> Result<(), Locked> {
        let (name, proof) = key.parts();
        self.put(name, proof.expose().as_bytes())
    }

    fn remove(&self) -> Result<(), Locked> {
        // SAFETY: the name ends with a zero and outlives the call.
        if unsafe { CredDeleteW(self.target.as_ptr(), GENERIC, 0) } == 0 {
            return match last_error() {
                NOT_FOUND => Ok(()),
                code => Err(Locked::Windows(code)),
            };
        }
        Ok(())
    }
}

fn last_error() -> u32 {
    io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{ID, PROOF, fan_key, key};

    /// A place of its own for each test, which is empty again when the test ends. The owner's real one is never touched: these tests
    /// run on the owner's PC, too.
    struct Mine<K: Kept>(WindowsVault<K>);

    impl<K: Kept> Mine<K> {
        fn new(test: &str) -> Self {
            let mine = Self(WindowsVault::new(&format!(
                "SUL test {test} {}",
                std::process::id()
            )));
            mine.0.remove().unwrap();
            mine
        }
    }

    impl<K: Kept> Drop for Mine<K> {
        fn drop(&mut self) {
            let _ = self.0.remove();
        }
    }

    fn stays_until_it_is_removed<K: Kept + PartialEq + std::fmt::Debug>(test: &str, key: K) {
        let mine = Mine::new(test);
        assert_eq!(mine.0.read(), Ok(None));
        mine.0.write(&key).unwrap();
        assert_eq!(mine.0.read(), Ok(Some(key)));
        mine.0.remove().unwrap();
        assert_eq!(mine.0.read(), Ok(None));
        mine.0.remove().unwrap();
    }

    #[test]
    fn a_key_is_there_until_it_is_removed() {
        stays_until_it_is_removed("one key", key());
        stays_until_it_is_removed("one key of one text", fan_key());
    }

    #[test]
    fn a_new_key_takes_the_place_of_the_old_one() {
        let mine = Mine::new("two keys");
        mine.0.write(&key()).unwrap();
        let new = Key::new(&PROOF.repeat(2), &ID.repeat(2)).unwrap();
        mine.0.write(&new).unwrap();
        assert_eq!(mine.0.read(), Ok(Some(new)));
    }

    #[test]
    fn places_with_other_names_do_not_know_of_each_other() {
        let (one, other) = (Mine::new("here"), Mine::<FanKey>::new("there"));
        one.0.write(&key()).unwrap();
        assert_eq!(other.0.read(), Ok(None));
    }

    #[test]
    fn what_is_no_key_counts_as_none() {
        let mine = Mine::<Key>::new("odd");
        for (user, blob) in [("someone", PROOF.as_bytes()), (ID, b"\xFF\xFE")] {
            mine.0.put(user, blob).unwrap();
            assert_eq!(mine.0.read(), Ok(None));
        }
    }
}
