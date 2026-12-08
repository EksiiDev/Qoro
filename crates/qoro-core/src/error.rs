//! Core error types exposed across UniFFI and internal audio modules.

use thiserror::Error;

/// Errors returned by `qoro-core`.
#[derive(Debug, Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum CoreError {
    #[error("audio codec error: {0}")]
    Codec(String),

    #[error("AEC initialization or processing error: {0}")]
    Aec(String),

    #[error("invalid server or invite URL: {0}")]
    InvalidConfig(String),

    #[error("network transport error: {0}")]
    Network(String),

    #[error("audio slot limit reached")]
    SlotExhausted,

    #[error("engine is not connected")]
    NotConnected,
}
