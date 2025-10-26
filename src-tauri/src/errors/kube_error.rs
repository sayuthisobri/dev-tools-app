use kube::config::KubeconfigError;
use kube::Error;
use serde::Serialize;
use std::error::Error as StdError;
use std::fmt;

#[derive(Debug)]
pub struct KubeErrorWrapper(pub Box<dyn StdError + Send + Sync>);

impl fmt::Display for KubeErrorWrapper {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl StdError for KubeErrorWrapper {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        self.0.source()
    }
}

impl Serialize for KubeErrorWrapper {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.0.to_string())
    }
}

pub type KubeResult<T> = anyhow::Result<T, KubeError>;

#[derive(Debug, thiserror::Error, Serialize)]
pub enum KubeError {
    #[error("[Kube] {0}")]
    Kube(KubeErrorWrapper),
    #[error("[Config] {0}")]
    Kubeconfig(KubeErrorWrapper),
    #[error("[Auth] {0}")]
    KubeAuth(KubeErrorWrapper),
    #[error("[Generic] {0}")]
    Generic(KubeErrorWrapper),
    #[error("[Serialization] {0}")]
    Serialization(KubeErrorWrapper),
    #[error("[Retry] Operation failed after {attempts} attempts: {source}")]
    Retry { attempts: u32, source: KubeErrorWrapper },
    #[error("[Timeout] Operation timed out after {duration}ms: {operation}")]
    Timeout { duration: u64, operation: String },
    #[error("[Connection] Connection error: {0}")]
    Connection(KubeErrorWrapper),
}

impl From<Error> for KubeError {
    fn from(error: Error) -> Self {
        match error {
            Error::Auth(_) => KubeError::KubeAuth(KubeErrorWrapper(Box::new(error))),
            _ => KubeError::Kube(KubeErrorWrapper(Box::new(error))),
        }
    }
}

impl From<KubeconfigError> for KubeError {
    fn from(error: KubeconfigError) -> Self {
        KubeError::Kubeconfig(KubeErrorWrapper(Box::new(error)))
    }
}
