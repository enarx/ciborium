// SPDX-License-Identifier: Apache-2.0

use alloc::string::String;
use core::fmt::{Debug, Display, Formatter, Result, Write};

use serde::de::{Error as DeError, StdError};

/// An error occurred during deserialization
#[derive(Clone, Debug)]
pub enum Error<T> {
    /// An error occurred while reading bytes
    ///
    /// Contains the underlying error returned while reading.
    Io(T),

    /// An error occurred while parsing bytes
    ///
    /// Contains the offset into the stream where the syntax error occurred.
    Syntax(usize),

    /// An error occurred while processing a parsed value
    ///
    /// Contains a description of the error that occurred and (optionally)
    /// the offset into the stream indicating the start of the item being
    /// processed when the error occurred.
    Semantic(Option<usize>, String),

    /// The input caused serde to recurse too much
    ///
    /// This error prevents a stack overflow.
    RecursionLimitExceeded,
}

impl<T> Error<T> {
    /// A helper method for composing a semantic error
    #[inline]
    pub fn semantic(offset: impl Into<Option<usize>>, msg: impl Into<String>) -> Self {
        Self::Semantic(offset.into(), msg.into())
    }
}

impl<T> From<T> for Error<T> {
    #[inline]
    fn from(value: T) -> Self {
        Error::Io(value)
    }
}

impl<T> From<ciborium_ll::Error<T>> for Error<T> {
    #[inline]
    fn from(value: ciborium_ll::Error<T>) -> Self {
        match value {
            ciborium_ll::Error::Io(x) => Self::Io(x),
            ciborium_ll::Error::Syntax(x) => Self::Syntax(x),
        }
    }
}

impl<T: Debug> Display for Error<T> {
    #[inline]
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        write!(f, "{self:?}")
    }
}

impl<T: Debug> StdError for Error<T> {}

struct FallibleString(String);

impl Write for FallibleString {
    #[inline]
    fn write_str(&mut self, s: &str) -> Result {
        if self.0.try_reserve(s.len()).is_err() {
            self.0
                .try_reserve_exact(s.len())
                .map_err(|_| core::fmt::Error)?;
        }
        self.0.push_str(s);
        Ok(())
    }
}

#[cold]
pub(crate) fn format_fallible(msg: impl Display) -> String {
    let mut out = FallibleString(String::new());
    if write!(out, "{msg}").is_ok() {
        out.0
    } else {
        String::new()
    }
}

impl<T: Debug> DeError for Error<T> {
    #[inline]
    fn custom<U: Display>(msg: U) -> Self {
        Self::Semantic(None, format_fallible(msg))
    }
}
