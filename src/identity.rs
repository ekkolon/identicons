use core::{fmt, str::FromStr};

use sha3::{Digest, Sha3_512};

const IDENTITY_DOMAIN: &[u8] = b"identicons\0\x01\x01\x01";
const HEX: &[u8; 16] = b"0123456789abcdef";
const DIGEST_BYTES: usize = 64;

/// A complete SHA3-512 digest under the identicons identity v1 specification.
///
/// Digest equality compares all 64 bytes. A public digest does not authenticate
/// its producer or conceal guessable input. Debug output redacts the digest.
/// Use `Display` or [`Self::to_hex`] only when disclosure is intentional.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct IdentityDigest([u8; DIGEST_BYTES]);

impl IdentityDigest {
    /// Stable identifier to store alongside the raw or hexadecimal digest.
    pub const FORMAT: &'static str = "identicons-identity-v1-sha3-512";

    /// Hash the canonical decimal ASCII representation of an unsigned ID.
    ///
    /// An ID and its decimal text intentionally share an identity. Use
    /// separate namespaces when your application distinguishes these types.
    ///
    /// ```
    /// use identicons::IdentityDigest;
    /// let id = IdentityDigest::from_user_id(b"app.users", 42);
    /// assert_eq!(id, IdentityDigest::in_namespace(b"app.users", b"42"));
    /// assert_ne!(id, IdentityDigest::in_namespace(b"app.names", b"42"));
    /// ```
    #[must_use]
    pub fn from_user_id(namespace: &[u8], mut id: u64) -> Self {
        // Every u64 has 1–20 decimal digits, including zero itself.
        let mut bytes = [0; 20];
        let mut start = bytes.len();
        loop {
            start -= 1;
            bytes[start] = b"0123456789"[(id % 10) as usize];
            id /= 10;
            if id == 0 {
                return Self::in_namespace(namespace, &bytes[start..]);
            }
        }
    }

    /// Derive an identity in the empty namespace.
    #[must_use]
    pub fn from_seed(seed: &[u8]) -> Self {
        Self::in_namespace(b"", seed)
    }

    /// Derive an identity from exact namespace and seed bytes.
    #[must_use]
    pub fn in_namespace(namespace: &[u8], seed: &[u8]) -> Self {
        let mut state = identity_state(namespace, seed.len() as u64);
        state.update(seed);
        Self(state.finalize().into())
    }

    /// Import bytes already known to use the identicons identity v1 format.
    ///
    /// The caller is responsible for authenticating the bytes if required.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; DIGEST_BYTES]) -> Self {
        Self(bytes)
    }

    /// Borrow the full digest.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; DIGEST_BYTES] {
        &self.0
    }

    /// Return the full digest bytes.
    #[must_use]
    pub const fn into_bytes(self) -> [u8; DIGEST_BYTES] {
        self.0
    }

    /// Return 128 lowercase ASCII hexadecimal digits without allocation.
    #[must_use]
    pub fn to_hex(self) -> [u8; DIGEST_BYTES * 2] {
        let mut output = [0; DIGEST_BYTES * 2];
        for (pair, byte) in output.chunks_exact_mut(2).zip(self.0) {
            pair[0] = HEX[usize::from(byte >> 4)];
            pair[1] = HEX[usize::from(byte & 0x0f)];
        }
        output
    }
}

impl AsRef<[u8]> for IdentityDigest {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

impl fmt::Display for IdentityDigest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(core::str::from_utf8(&self.to_hex()).map_err(|_| fmt::Error)?)
    }
}

impl fmt::Debug for IdentityDigest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("IdentityDigest([redacted])")
    }
}

impl FromStr for IdentityDigest {
    type Err = ParseIdentityError;

    fn from_str(hex: &str) -> Result<Self, Self::Err> {
        fn digit(byte: u8) -> Result<u8, ParseIdentityError> {
            match byte {
                b'0'..=b'9' => Ok(byte - b'0'),
                b'a'..=b'f' => Ok(byte - b'a' + 10),
                b'A'..=b'F' => Ok(byte - b'A' + 10),
                _ => Err(ParseIdentityError(())),
            }
        }

        if hex.len() != DIGEST_BYTES * 2 {
            return Err(ParseIdentityError(()));
        }

        let mut bytes = [0; DIGEST_BYTES];
        for (byte, pair) in bytes.iter_mut().zip(hex.as_bytes().chunks_exact(2)) {
            *byte = (digit(pair[0])? << 4) | digit(pair[1])?;
        }
        Ok(Self(bytes))
    }
}

/// A digest was not exactly 128 ASCII hexadecimal digits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParseIdentityError(());

impl fmt::Display for ParseIdentityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("expected 128 ASCII hexadecimal digits")
    }
}

impl core::error::Error for ParseIdentityError {}

/// Derive a SHA3-512 identity incrementally from a seed of known length.
///
/// ```
/// use identicons::{IdentityDigest, IdentityHasher, SeedLengthError};
/// # fn main() -> Result<(), SeedLengthError> {
/// let mut state = IdentityHasher::new(b"files", 5);
/// state.update(b"al")?;
/// state.update(b"ice")?;
/// assert_eq!(state.finalize()?, IdentityDigest::in_namespace(b"files", b"alice"));
/// # Ok(()) }
/// ```
#[must_use = "call finalize to obtain the identity digest"]
pub struct IdentityHasher {
    state: Sha3_512,
    remaining: u64,
}

impl fmt::Debug for IdentityHasher {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IdentityHasher")
            .field("remaining", &self.remaining)
            .finish_non_exhaustive()
    }
}

impl IdentityHasher {
    /// Start hashing a seed with a declared byte length.
    pub fn new(namespace: &[u8], seed_bytes: u64) -> Self {
        Self {
            state: identity_state(namespace, seed_bytes),
            remaining: seed_bytes,
        }
    }

    /// Return the number of seed bytes still required before finalization.
    #[must_use]
    pub const fn remaining(&self) -> u64 {
        self.remaining
    }

    /// Add the next chunk of seed bytes.
    ///
    /// # Errors
    ///
    /// Returns an error without changing the state if the chunk exceeds the
    /// declared number of remaining bytes.
    pub fn update(&mut self, seed: &[u8]) -> Result<(), SeedLengthError> {
        let supplied = seed.len() as u64;
        let Some(remaining) = self.remaining.checked_sub(supplied) else {
            return Err(SeedLengthError(SeedLengthErrorKind::Oversized {
                remaining: self.remaining,
                supplied,
            }));
        };
        self.state.update(seed);
        self.remaining = remaining;
        Ok(())
    }

    /// Finish hashing and return the full identity digest.
    ///
    /// # Errors
    ///
    /// Returns an error if fewer than the declared bytes were supplied.
    pub fn finalize(self) -> Result<IdentityDigest, SeedLengthError> {
        if self.remaining != 0 {
            return Err(SeedLengthError(SeedLengthErrorKind::Incomplete {
                remaining: self.remaining,
            }));
        }
        Ok(IdentityDigest(self.state.finalize().into()))
    }
}

/// The supplied seed bytes did not match the declared byte length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeedLengthError(SeedLengthErrorKind);

/// The reason a streaming seed did not match its declared length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SeedLengthErrorKind {
    /// An update was rejected without consuming any bytes.
    Oversized {
        /// Bytes still expected before the rejected update.
        remaining: u64,
        /// Bytes supplied by the rejected update.
        supplied: u64,
    },
    /// Finalization was attempted before supplying the complete seed.
    Incomplete {
        /// Bytes still expected at finalization.
        remaining: u64,
    },
}

impl SeedLengthError {
    /// Inspect the failure without parsing its display text.
    #[must_use]
    pub const fn kind(&self) -> SeedLengthErrorKind {
        self.0
    }
}

impl fmt::Display for SeedLengthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            SeedLengthErrorKind::Oversized {
                remaining,
                supplied,
            } => write!(
                f,
                "seed update supplied {supplied} bytes but only {remaining} remain"
            ),
            SeedLengthErrorKind::Incomplete { remaining } => {
                write!(f, "seed is missing {remaining} declared bytes")
            }
        }
    }
}

impl core::error::Error for SeedLengthError {}

fn identity_state(namespace: &[u8], seed_bytes: u64) -> Sha3_512 {
    let mut state = Sha3_512::new();
    state.update(IDENTITY_DOMAIN);
    state.update((namespace.len() as u64).to_be_bytes());
    state.update(namespace);
    state.update(seed_bytes.to_be_bytes());
    state
}
