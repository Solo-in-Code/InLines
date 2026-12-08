// SPDX-License-Identifier: GPL-3.0-or-later
//! Error type for the whole core. Every failure is reported as a value:
//! the core never terminates the host application on bad input
//! (Sushitrain audit, observation L8).

use std::io;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),

    #[error("cryptographic operation failed")]
    Crypto,

    #[error("authentication failed: {0}")]
    Auth(&'static str),

    #[error("protocol violation: {0}")]
    Protocol(&'static str),

    #[error("invalid file name: {0}")]
    InvalidName(&'static str),

    #[error("not a valid KeePass database: {0}")]
    NotKdbx(&'static str),

    #[error("integrity check failed: {0}")]
    Integrity(&'static str),

    #[error("limit exceeded: {0}")]
    Limit(&'static str),

    #[error("not found: {0}")]
    NotFound(String),

    #[error("cannot reach the device: {0}")]
    Unreachable(String),

    #[error("invalid input: {0}")]
    Invalid(String),

    #[error("secret store error: {0}")]
    SecretStore(String),

    #[error("TLS error: {0}")]
    Tls(String),

    #[error("serialization error")]
    Encoding,

    #[error("timed out")]
    Timeout,

    #[error("node is not running")]
    NotRunning,
}

pub type Result<T> = std::result::Result<T, Error>;

impl From<aws_lc_rs::error::Unspecified> for Error {
    fn from(_: aws_lc_rs::error::Unspecified) -> Self {
        Error::Crypto
    }
}

impl From<aws_lc_rs::error::KeyRejected> for Error {
    fn from(_: aws_lc_rs::error::KeyRejected) -> Self {
        Error::Crypto
    }
}

impl From<postcard::Error> for Error {
    fn from(_: postcard::Error) -> Self {
        Error::Encoding
    }
}

impl From<serde_json::Error> for Error {
    fn from(_: serde_json::Error) -> Self {
        Error::Encoding
    }
}

impl From<rustls::Error> for Error {
    fn from(e: rustls::Error) -> Self {
        Error::Tls(e.to_string())
    }
}

impl From<tokio::time::error::Elapsed> for Error {
    fn from(_: tokio::time::error::Elapsed) -> Self {
        Error::Timeout
    }
}
