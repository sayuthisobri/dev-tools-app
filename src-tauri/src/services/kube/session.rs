use crate::errors::kube_error::{KubeError, KubeResult};
use crate::services::kube::{ConnectionConfig, WatchConfig};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;
use uuid::Uuid;

/// Session metrics for observability
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionMetrics {
    pub sessions_loaded: u64,
    pub sessions_failed: u64,
    pub recovery_attempts: u64,
    pub recovery_successes: u64,
    pub encryption_failures: u64,
    pub decryption_failures: u64,
    pub validation_failures: u64,
    pub corruption_detected: u64,
}

impl Default for SessionMetrics {
    fn default() -> Self {
        Self {
            sessions_loaded: 0,
            sessions_failed: 0,
            recovery_attempts: 0,
            recovery_successes: 0,
            encryption_failures: 0,
            decryption_failures: 0,
            validation_failures: 0,
            corruption_detected: 0,
        }
    }
}

/// Session status enumeration
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum SessionStatus {
    Active,
    Suspended,
    Failed { reason: String, retry_count: u32 },
    Recovering,
}

/// Watcher snapshot for session persistence
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct WatcherSnapshot {
    pub id: String,
    pub resource_type: String,
    pub namespace: String,
    pub resource_name: Option<String>,
    pub last_event_sequence: u64,
    pub filters: HashMap<String, String>,
    pub created_at: DateTime<Utc>,
}

/// Core session data structure
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct KubeSession {
    pub id: String,
    pub context_name: String,
    pub namespace: Option<String>,
    pub created_at: DateTime<Utc>,
    pub last_accessed: DateTime<Utc>,
    pub status: SessionStatus,
    pub connection_config: ConnectionConfig,
    pub watch_config: WatchConfig,
    pub active_watchers: Vec<WatcherSnapshot>,
    pub metadata: HashMap<String, serde_json::Value>,
    pub version: String,
    pub checksum: Option<String>,
}

impl KubeSession {
    pub fn new(
        context_name: String,
        namespace: Option<String>,
        connection_config: ConnectionConfig,
        watch_config: WatchConfig,
    ) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4().to_string(),
            context_name,
            namespace,
            created_at: now,
            last_accessed: now,
            status: SessionStatus::Active,
            connection_config,
            watch_config,
            active_watchers: Vec::new(),
            metadata: HashMap::new(),
            version: "1.0".to_string(),
            checksum: None,
        }
    }

    pub fn update_accessed(&mut self) {
        self.last_accessed = Utc::now();
    }

    pub fn add_watcher(&mut self, snapshot: WatcherSnapshot) {
        self.active_watchers.push(snapshot);
    }

    pub fn remove_watcher(&mut self, watcher_id: &str) {
        self.active_watchers.retain(|w| w.id != watcher_id);
    }
}

/// Session storage trait for persistence
#[async_trait]
pub trait SessionStorage: Send + Sync {
    async fn save_session(&self, session: &KubeSession) -> KubeResult<()>;
    async fn load_session(&self, session_id: &str) -> KubeResult<Option<KubeSession>>;
    async fn list_sessions(&self) -> KubeResult<Vec<String>>;
    async fn delete_session(&self, session_id: &str) -> KubeResult<()>;
    async fn cleanup_expired(&self, max_age: chrono::Duration) -> KubeResult<usize>;
}

/// File-based session storage implementation
pub struct FileSessionStorage {
    base_path: PathBuf,
    encryption_key: Option<Vec<u8>>,
}

impl FileSessionStorage {
    pub fn new(base_path: PathBuf, encryption_key: Option<Vec<u8>>) -> Self {
        Self {
            base_path,
            encryption_key,
        }
    }

    fn session_file_path(&self, session_id: &str) -> PathBuf {
        self.base_path.join(format!("{}.session", session_id))
    }

    fn generate_checksum(&self, data: &[u8]) -> String {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(data);
        format!("{:x}", hasher.finalize())
    }

    fn encrypt_data(&self, data: &[u8]) -> KubeResult<Vec<u8>> {
        if let Some(key) = &self.encryption_key {
            use aes_gcm::aead::{Aead, KeyInit};
            use aes_gcm::Aes256Gcm;

            let cipher = Aes256Gcm::new_from_slice(key.as_slice())
                .map_err(|e| KubeError::SessionEncryptionFailed {
                    session_id: "unknown".to_string(),
                    reason: format!("Invalid encryption key: {}", e),
                })?;
            let nonce = *b"unique nonce"; // In production, use unique nonce

            cipher
                .encrypt(&nonce.into(), data)
                .map_err(|e| KubeError::SessionEncryptionFailed {
                    session_id: "unknown".to_string(),
                    reason: format!("Encryption failed: {}", e),
                })
        } else {
            Ok(data.to_vec())
        }
    }

    fn decrypt_data(&self, data: &[u8]) -> KubeResult<Vec<u8>> {
        if let Some(key) = &self.encryption_key {
            use aes_gcm::aead::{Aead, KeyInit};
            use aes_gcm::Aes256Gcm;

            let cipher = Aes256Gcm::new_from_slice(key.as_slice())
                .map_err(|e| KubeError::SessionDecryptionFailed {
                    session_id: "unknown".to_string(),
                    reason: format!("Invalid decryption key: {}", e),
                })?;
            let nonce = *b"unique nonce"; // In production, use unique nonce

            cipher
                .decrypt(&nonce.into(), data)
                .map_err(|e| KubeError::SessionDecryptionFailed {
                    session_id: "unknown".to_string(),
                    reason: format!("Decryption failed: {}", e),
                })
        } else {
            Ok(data.to_vec())
        }
    }
}

#[async_trait]
impl SessionStorage for FileSessionStorage {
    async fn save_session(&self, session: &KubeSession) -> KubeResult<()> {
        // Create directory if it doesn't exist
        tokio::fs::create_dir_all(&self.base_path).await
            .map_err(|e| KubeError::Generic(crate::errors::kube_error::KubeErrorWrapper(Box::new(e))))?;

        let session_data = serde_json::to_vec(session)
            .map_err(|e| KubeError::Serialization(crate::errors::kube_error::KubeErrorWrapper(Box::new(e))))?;

        let checksum = self.generate_checksum(&session_data);

        let storage_data = serde_json::json!({
            "version": session.version.clone(),
            "session": session,
            "checksum": checksum
        });

        let storage_bytes = serde_json::to_vec(&storage_data)
            .map_err(|e| KubeError::Serialization(crate::errors::kube_error::KubeErrorWrapper(Box::new(e))))?;

        let encrypted_data = self.encrypt_data(&storage_bytes)?;

        let file_path = self.session_file_path(&session.id);
        tokio::fs::write(&file_path, &encrypted_data).await
            .map_err(|e| KubeError::Generic(crate::errors::kube_error::KubeErrorWrapper(Box::new(e))))?;

        Ok(())
    }

    async fn load_session(&self, session_id: &str) -> KubeResult<Option<KubeSession>> {
        let file_path = self.session_file_path(session_id);

        if !file_path.exists() {
            return Err(KubeError::SessionNotFound { session_id: session_id.to_string() });
        }

        let encrypted_data = tokio::fs::read(&file_path).await
            .map_err(|e| KubeError::SessionCorrupted {
                session_id: session_id.to_string(),
                reason: format!("Failed to read session file: {}", e),
            })?;

        let storage_bytes = self.decrypt_data(&encrypted_data)
            .map_err(|e| match e {
                KubeError::SessionDecryptionFailed { .. } => KubeError::SessionDecryptionFailed {
                    session_id: session_id.to_string(),
                    reason: "Decryption failed".to_string(),
                },
                _ => e,
            })?;

        let storage_data: serde_json::Value = serde_json::from_slice(&storage_bytes)
            .map_err(|e| KubeError::SessionCorrupted {
                session_id: session_id.to_string(),
                reason: format!("Invalid JSON format: {}", e),
            })?;

        // Validate version compatibility
        let version = storage_data["version"].as_str()
            .ok_or_else(|| KubeError::SessionVersionIncompatible {
                session_id: session_id.to_string(),
                version: "unknown".to_string(),
            })?;

        if version != "1.0" {
            return Err(KubeError::SessionVersionIncompatible {
                session_id: session_id.to_string(),
                version: version.to_string(),
            });
        }

        let session: KubeSession = serde_json::from_value(storage_data["session"].clone())
            .map_err(|e| KubeError::SessionCorrupted {
                session_id: session_id.to_string(),
                reason: format!("Invalid session data: {}", e),
            })?;

        // Verify checksum
        let expected_checksum = storage_data["checksum"].as_str()
            .ok_or_else(|| KubeError::SessionValidationFailed {
                session_id: session_id.to_string(),
                reason: "Missing checksum".to_string(),
            })?;

        let session_data = serde_json::to_vec(&session)
            .map_err(|e| KubeError::SessionValidationFailed {
                session_id: session_id.to_string(),
                reason: format!("Failed to serialize session for validation: {}", e),
            })?;

        let actual_checksum = self.generate_checksum(&session_data);

        if actual_checksum != expected_checksum {
            return Err(KubeError::SessionValidationFailed {
                session_id: session_id.to_string(),
                reason: "Checksum mismatch - session data corrupted".to_string(),
            });
        }

        Ok(Some(session))
    }

    async fn list_sessions(&self) -> KubeResult<Vec<String>> {
        let mut sessions = Vec::new();

        if !self.base_path.exists() {
            return Ok(sessions);
        }

        let mut entries = tokio::fs::read_dir(&self.base_path).await
            .map_err(|e| KubeError::Generic(crate::errors::kube_error::KubeErrorWrapper(Box::new(e))))?;

        while let Some(entry) = entries.next_entry().await
            .map_err(|e| KubeError::Generic(crate::errors::kube_error::KubeErrorWrapper(Box::new(e))))? {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("session") {
                if let Some(file_stem) = path.file_stem().and_then(|s| s.to_str()) {
                    sessions.push(file_stem.to_string());
                }
            }
        }

        Ok(sessions)
    }

    async fn delete_session(&self, session_id: &str) -> KubeResult<()> {
        let file_path = self.session_file_path(session_id);
        tokio::fs::remove_file(&file_path).await
            .map_err(|e| KubeError::Generic(crate::errors::kube_error::KubeErrorWrapper(Box::new(e))))?;
        Ok(())
    }

    async fn cleanup_expired(&self, max_age: chrono::Duration) -> KubeResult<usize> {
        let sessions = self.list_sessions().await?;
        let mut deleted_count = 0;
        let cutoff = Utc::now() - max_age;

        for session_id in sessions {
            if let Ok(Some(session)) = self.load_session(&session_id).await {
                if session.last_accessed < cutoff {
                    if self.delete_session(&session_id).await.is_ok() {
                        deleted_count += 1;
                    }
                }
            }
        }

        Ok(deleted_count)
    }
}

/// Recovery strategy for session restoration
#[derive(Debug, Clone)]
pub enum RecoveryStrategy {
    Immediate,
    ExponentialBackoff {
        base_delay: std::time::Duration,
        max_delay: std::time::Duration,
    },
    Manual,
}

impl RecoveryStrategy {
    pub async fn execute_recovery<F, Fut>(
        &self,
        operation: F,
        _session_id: &str,
    ) -> KubeResult<()>
    where
        F: Fn() -> Fut,
        Fut: std::future::Future<Output = KubeResult<()>>,
    {
        match self {
            RecoveryStrategy::Immediate => operation().await,
            RecoveryStrategy::ExponentialBackoff { base_delay, max_delay } => {
                let mut delay = *base_delay;
                loop {
                    match operation().await {
                        Ok(()) => return Ok(()),
                        Err(e) => {
                            if delay >= *max_delay {
                                return Err(e);
                            }
                            tokio::time::sleep(delay).await;
                            delay = delay.saturating_mul(2).min(*max_delay);
                        }
                    }
                }
            }
            RecoveryStrategy::Manual => {
                Err(KubeError::Generic(crate::errors::kube_error::KubeErrorWrapper(Box::new(std::io::Error::new(std::io::ErrorKind::Other, "Manual recovery required")))))
            }
        }
    }
}

/// Session manager for coordinating session operations
pub struct SessionManager {
    sessions: Arc<RwLock<HashMap<String, KubeSession>>>,
    storage: Box<dyn SessionStorage>,
    recovery_strategy: RecoveryStrategy,
    metrics: Arc<RwLock<SessionMetrics>>,
}

impl SessionManager {
    pub fn new(storage: Box<dyn SessionStorage>, recovery_strategy: RecoveryStrategy) -> Self {
        Self {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            storage,
            recovery_strategy,
            metrics: Arc::new(RwLock::new(SessionMetrics::default())),
        }
    }

    pub async fn create_session(
        &self,
        context_name: String,
        namespace: Option<String>,
        connection_config: ConnectionConfig,
        watch_config: WatchConfig,
    ) -> KubeResult<String> {
        let session = KubeSession::new(context_name, namespace, connection_config, watch_config);
        let session_id = session.id.clone();

        self.storage.save_session(&session).await?;
        self.sessions.write().await.insert(session_id.clone(), session);

        Ok(session_id)
    }

    pub async fn get_session(&self, session_id: &str) -> KubeResult<Option<KubeSession>> {
        let sessions = self.sessions.read().await;
        if let Some(session) = sessions.get(session_id) {
            let mut session = session.clone();
            session.update_accessed();
            // Update in storage
            if let Err(e) = self.storage.save_session(&session).await {
                log::warn!("Failed to update session access time: {}", e);
            }
            Ok(Some(session))
        } else {
            // Try to load from storage with recovery strategy
            match self.attempt_session_recovery(session_id).await {
                Ok(session_opt) => Ok(session_opt),
                Err(e) => {
                    log::error!("Session recovery failed for {}: {}", session_id, e);
                    // Return None instead of error for not found sessions
                    if let KubeError::SessionNotFound { .. } = e {
                        Ok(None)
                    } else {
                        Err(e)
                    }
                }
            }
        }
    }

    async fn attempt_session_recovery(&self, session_id: &str) -> KubeResult<Option<KubeSession>> {
        {
            let mut metrics = self.metrics.write().await;
            metrics.recovery_attempts += 1;
        }

        match self.recovery_strategy.execute_recovery(
            || async {
                match self.storage.load_session(session_id).await {
                    Ok(Some(session)) => {
                        let mut session = session.clone();
                        session.update_accessed();
                        self.sessions.write().await.insert(session_id.to_string(), session.clone());
                        if let Err(e) = self.storage.save_session(&session).await {
                            log::warn!("Failed to update session access time: {}", e);
                        }
                        {
                            let mut metrics = self.metrics.write().await;
                            metrics.sessions_loaded += 1;
                            metrics.recovery_successes += 1;
                        }
                        Ok(())
                    }
                    Ok(None) => Ok(()),
                    Err(e) => {
                        let mut metrics = self.metrics.write().await;
                        match &e {
                            KubeError::SessionCorrupted { .. } => metrics.corruption_detected += 1,
                            KubeError::SessionDecryptionFailed { .. } => metrics.decryption_failures += 1,
                            KubeError::SessionValidationFailed { .. } => metrics.validation_failures += 1,
                            _ => {}
                        }
                        metrics.sessions_failed += 1;
                        Err(e)
                    }
                }
            },
            session_id,
        ).await {
            Ok(_) => {
                // Recovery successful, get the session from memory
                Ok(self.sessions.read().await.get(session_id).cloned())
            }
            Err(e) => {
                log::error!("Session recovery failed for {}: {}", session_id, e);
                Err(e)
            }
        }
    }

    pub async fn save_session(&self, session: &KubeSession) -> KubeResult<()> {
        match self.storage.save_session(session).await {
            Ok(_) => {
                self.sessions.write().await.insert(session.id.clone(), session.clone());
                Ok(())
            }
            Err(e) => {
                let mut metrics = self.metrics.write().await;
                if let KubeError::SessionEncryptionFailed { .. } = &e {
                    metrics.encryption_failures += 1;
                }
                Err(e)
            }
        }
    }

    pub async fn delete_session(&self, session_id: &str) -> KubeResult<()> {
        self.storage.delete_session(session_id).await?;
        self.sessions.write().await.remove(session_id);
        Ok(())
    }

    pub async fn list_sessions(&self) -> KubeResult<Vec<String>> {
        self.storage.list_sessions().await
    }

    pub async fn recover_sessions(&self) -> KubeResult<Vec<String>> {
        let session_ids = self.storage.list_sessions().await?;
        let mut recovered_sessions = Vec::new();
        let mut failed_sessions = Vec::new();

        for session_id in session_ids {
            match self.recover_session(&session_id).await {
                Ok(_) => recovered_sessions.push(session_id),
                Err(e) => {
                    log::warn!("Failed to recover session {}: {}", session_id, e);
                    failed_sessions.push(session_id.clone());
                    // Mark session as failed but keep for manual recovery
                    if let Some(session) = self.sessions.write().await.get_mut(&session_id) {
                        session.status = SessionStatus::Failed {
                            reason: e.to_string(),
                            retry_count: 0,
                        };
                    }
                }
            }
        }

        if !failed_sessions.is_empty() && recovered_sessions.is_empty() {
            let mut metrics = self.metrics.write().await;
            metrics.sessions_failed += failed_sessions.len() as u64;
            return Err(KubeError::SessionRecoveryFailed {
                session_id: "all".to_string(),
                reason: "No sessions could be recovered".to_string(),
            });
        }

        if !failed_sessions.is_empty() {
            log::warn!("Partial session recovery: {} recovered, {} failed", recovered_sessions.len(), failed_sessions.len());
            let mut metrics = self.metrics.write().await;
            metrics.sessions_failed += failed_sessions.len() as u64;
            // Return partial recovery error but still provide recovered sessions
            return Err(KubeError::SessionPartialRecovery {
                session_id: "batch".to_string(),
                recovered: recovered_sessions,
                failed: failed_sessions,
            });
        }

        Ok(recovered_sessions)
    }

    async fn recover_session(&self, session_id: &str) -> KubeResult<()> {
        // Try to load the session first
        let session = match self.storage.load_session(session_id).await {
            Ok(Some(session)) => session,
            Ok(None) => return Err(KubeError::SessionNotFound { session_id: session_id.to_string() }),
            Err(e) => return Err(KubeError::SessionRecoveryFailed {
                session_id: session_id.to_string(),
                reason: format!("Failed to load session: {}", e),
            }),
        };

        // Try partial recovery if full recovery fails
        match self.attempt_partial_recovery(&session).await {
            Ok(_) => {
                log::info!("Successfully recovered session {}", session_id);
                Ok(())
            }
            Err(e) => {
                log::warn!("Partial recovery failed for session {}, attempting graceful degradation: {}", session_id, e);
                self.graceful_degradation_recovery(&session).await
            }
        }
    }

    async fn attempt_partial_recovery(&self, session: &KubeSession) -> KubeResult<()> {
        // Try to recover client connection
        // This would involve testing the connection with session config
        // For now, just validate the session data
        if session.context_name.is_empty() {
            return Err(KubeError::SessionValidationFailed {
                session_id: session.id.clone(),
                reason: "Invalid context name".to_string(),
            });
        }

        // Store the recovered session
        self.sessions.write().await.insert(session.id.clone(), session.clone());
        Ok(())
    }

    async fn graceful_degradation_recovery(&self, session: &KubeSession) -> KubeResult<()> {
        // Create a minimal session with only basic info
        let degraded_session = KubeSession {
            id: session.id.clone(),
            context_name: session.context_name.clone(),
            namespace: session.namespace.clone(),
            created_at: session.created_at,
            last_accessed: Utc::now(),
            status: SessionStatus::Failed {
                reason: "Graceful degradation - limited functionality".to_string(),
                retry_count: 0,
            },
            connection_config: session.connection_config.clone(),
            watch_config: session.watch_config.clone(),
            active_watchers: Vec::new(), // No watchers in degraded mode
            metadata: session.metadata.clone(),
            version: session.version.clone(),
            checksum: session.checksum.clone(),
        };

        self.sessions.write().await.insert(session.id.clone(), degraded_session);

        log::warn!("Session {} recovered in degraded mode", session.id);
        Ok(())
    }

    pub async fn suspend_session(&self, session_id: &str) -> KubeResult<()> {
        let mut sessions = self.sessions.write().await;
        if let Some(session) = sessions.get_mut(session_id) {
            session.status = SessionStatus::Suspended;
            self.storage.save_session(session).await?;
        }
        Ok(())
    }

    pub async fn cleanup_sessions(&self, max_age: chrono::Duration) -> KubeResult<usize> {
        let cutoff = Utc::now() - max_age;
        let mut sessions = self.sessions.write().await;

        // Remove expired sessions from memory
        sessions.retain(|_, session| session.last_accessed > cutoff);

        // Remove from storage
        self.storage.cleanup_expired(max_age).await
    }

    pub async fn update_session_status(&self, session_id: &str, status: SessionStatus) -> KubeResult<()> {
        let mut sessions = self.sessions.write().await;
        if let Some(session) = sessions.get_mut(session_id) {
            session.status = status.clone();
            if let Err(e) = self.storage.save_session(session).await {
                log::warn!("Failed to persist session status update for {}: {}", session_id, e);
                // Don't fail the operation, just log the issue
            }
        }

        // Update metrics based on status
        let mut metrics = self.metrics.write().await;
        match status {
            SessionStatus::Failed { .. } => metrics.sessions_failed += 1,
            _ => {}
        }

        Ok(())
    }

    /// Get session metrics for observability
    pub async fn get_metrics(&self) -> SessionMetrics {
        self.metrics.read().await.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[tokio::test]
    async fn test_session_creation() {
        let session = KubeSession::new(
            "test-context".to_string(),
            Some("default".to_string()),
            ConnectionConfig::default(),
            WatchConfig::default(),
        );

        assert_eq!(session.context_name, "test-context");
        assert_eq!(session.namespace, Some("default".to_string()));
        assert_eq!(session.status, SessionStatus::Active);
    }

    #[tokio::test]
    async fn test_file_storage() {
        let temp_dir = TempDir::new().unwrap();
        let storage = FileSessionStorage::new(temp_dir.path().to_path_buf(), None);

        let session = KubeSession::new(
            "test-context".to_string(),
            None,
            ConnectionConfig::default(),
            WatchConfig::default(),
        );

        // Save session
        storage.save_session(&session).await.unwrap();

        // Load session
        let loaded = storage.load_session(&session.id).await.unwrap().unwrap();
        assert_eq!(loaded.id, session.id);
        assert_eq!(loaded.context_name, session.context_name);

        // List sessions
        let sessions = storage.list_sessions().await.unwrap();
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0], session.id);

        // Delete session
        storage.delete_session(&session.id).await.unwrap();
        let sessions = storage.list_sessions().await.unwrap();
        assert_eq!(sessions.len(), 0);
    }

    #[tokio::test]
    async fn test_session_manager() {
        let temp_dir = TempDir::new().unwrap();
        let storage = Box::new(FileSessionStorage::new(temp_dir.path().to_path_buf(), None));
        let manager = SessionManager::new(storage, RecoveryStrategy::Immediate);

        let session_id = manager.create_session(
            "test-context".to_string(),
            Some("default".to_string()),
            ConnectionConfig::default(),
            WatchConfig::default(),
        ).await.unwrap();

        let session = manager.get_session(&session_id).await.unwrap().unwrap();
        assert_eq!(session.context_name, "test-context");

        manager.delete_session(&session_id).await.unwrap();
        // After deletion, get_session should return None since it's not in memory and not recoverable
        let session = manager.get_session(&session_id).await.unwrap();
        assert!(session.is_none());
    }
}