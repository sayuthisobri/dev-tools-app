# Persistent Kubernetes Session Management Design

## Overview

This design document outlines a persistent session mechanism for Kubernetes management in the MSMS Dev Tools application. The solution enables sessions to remain active across application restarts, maintaining state for cluster connections, contexts, namespaces, and active watchers while ensuring backward compatibility with existing ephemeral sessions.

## Current Architecture Analysis

### Key Components

1. **KubeClient**: Central client managing Kubernetes operations, watchers, and observability
2. **KubeOperations**: Handles CRUD operations with caching, connection pooling, and retry logic
3. **WatchManager**: Manages multiple watch operations with circuit breakers and reconnection logic
4. **ConnectionConfig**: Defines connection parameters and performance settings
5. **WatchConfig**: Configures watch behavior and reconnection strategies

### State Management

- Current state is ephemeral and lost on application restart
- Shared state managed via `Arc<Mutex<Option<KubeClient>>>` in Tauri
- No persistence mechanism for active connections or watchers

## Design Requirements

### Functional Requirements

1. **Session Persistence**: Sessions survive application restarts
2. **State Recovery**: Automatic restoration of connections and watchers
3. **Backward Compatibility**: Existing code continues to work unchanged
4. **Error Handling**: Robust recovery from connection/authentication failures
5. **Performance**: Minimal impact on startup and runtime performance

### Non-Functional Requirements

1. **Storage**: File-based persistence with optional database support
2. **Security**: Secure storage of sensitive connection data
3. **Observability**: Comprehensive logging and metrics for session operations
4. **Scalability**: Support for multiple concurrent sessions

## Session Data Structures

### Core Session Types

```rust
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
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum SessionStatus {
    Active,
    Suspended,
    Failed { reason: String, retry_count: u32 },
    Recovering,
}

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
```

### Session Manager

```rust
pub struct SessionManager {
    sessions: Arc<RwLock<HashMap<String, KubeSession>>>,
    storage: Box<dyn SessionStorage>,
    recovery_strategy: RecoveryStrategy,
    metrics: SessionMetrics,
}

#[async_trait]
pub trait SessionStorage: Send + Sync {
    async fn save_session(&self, session: &KubeSession) -> KubeResult<()>;
    async fn load_session(&self, session_id: &str) -> KubeResult<Option<KubeSession>>;
    async fn list_sessions(&self) -> KubeResult<Vec<String>>;
    async fn delete_session(&self, session_id: &str) -> KubeResult<()>;
    async fn cleanup_expired(&self, max_age: Duration) -> KubeResult<usize>;
}
```

## Storage Mechanism

### File-Based Storage

```rust
pub struct FileSessionStorage {
    base_path: PathBuf,
    encryption_key: Option<Vec<u8>>,
}

impl FileSessionStorage {
    pub fn new(base_path: PathBuf, encryption_key: Option<Vec<u8>>) -> Self {
        Self { base_path, encryption_key }
    }

    fn session_file_path(&self, session_id: &str) -> PathBuf {
        self.base_path.join(format!("{}.session", session_id))
    }
}
```

### Storage Format

Sessions stored as encrypted JSON files with the following structure:

```json
{
  "version": "1.0",
  "session": {
    "id": "session-123",
    "context_name": "production-cluster",
    "namespace": "default",
    "created_at": "2024-01-01T00:00:00Z",
    "last_accessed": "2024-01-01T01:00:00Z",
    "status": "Active",
    "connection_config": { ... },
    "watch_config": { ... },
    "active_watchers": [ ... ],
    "metadata": { ... }
  },
  "checksum": "sha256-hash"
}
```

## Session Lifecycle Management

### Session Creation

```rust
impl SessionManager {
    pub async fn create_session(
        &self,
        context_name: String,
        namespace: Option<String>,
        connection_config: ConnectionConfig,
        watch_config: WatchConfig,
    ) -> KubeResult<String> {
        let session_id = generate_session_id();
        let session = KubeSession {
            id: session_id.clone(),
            context_name,
            namespace,
            created_at: Utc::now(),
            last_accessed: Utc::now(),
            status: SessionStatus::Active,
            connection_config,
            watch_config,
            active_watchers: Vec::new(),
            metadata: HashMap::new(),
        };

        self.storage.save_session(&session).await?;
        self.sessions.write().await.insert(session_id.clone(), session);

        Ok(session_id)
    }
}
```

### Session Recovery

```rust
impl SessionManager {
    pub async fn recover_sessions(&self) -> KubeResult<Vec<String>> {
        let session_ids = self.storage.list_sessions().await?;
        let mut recovered_sessions = Vec::new();

        for session_id in session_ids {
            match self.recover_session(&session_id).await {
                Ok(_) => recovered_sessions.push(session_id),
                Err(e) => {
                    warn!("Failed to recover session {}: {}", session_id, e);
                    // Mark session as failed but keep for manual recovery
                    if let Some(mut session) = self.sessions.write().await.get_mut(&session_id) {
                        session.status = SessionStatus::Failed {
                            reason: e.to_string(),
                            retry_count: 0,
                        };
                    }
                }
            }
        }

        Ok(recovered_sessions)
    }

    async fn recover_session(&self, session_id: &str) -> KubeResult<()> {
        let session = self.storage.load_session(session_id).await?
            .ok_or_else(|| KubeError::Generic("Session not found".into()))?;

        // Validate session can still connect
        let client = get_client(Some(session.context_name.clone())).await?;

        // Test connection
        client.apiserver_version().await?;

        // Restore watchers
        for watcher_snapshot in &session.active_watchers {
            // Recreate watcher with last known state
            self.restore_watcher(&session, watcher_snapshot).await?;
        }

        // Update session status
        let mut sessions = self.sessions.write().await;
        if let Some(session) = sessions.get_mut(session_id) {
            session.status = SessionStatus::Active;
            session.last_accessed = Utc::now();
        }

        Ok(())
    }
}
```

### Session Cleanup

```rust
impl SessionManager {
    pub async fn cleanup_sessions(&self, max_age: Duration) -> KubeResult<usize> {
        let cutoff = Utc::now() - max_age;
        let mut sessions = self.sessions.write().await;

        // Remove expired sessions from memory
        sessions.retain(|_, session| session.last_accessed > cutoff);

        // Remove from storage
        self.storage.cleanup_expired(max_age).await
    }

    pub async fn suspend_session(&self, session_id: &str) -> KubeResult<()> {
        let mut sessions = self.sessions.write().await;
        if let Some(session) = sessions.get_mut(session_id) {
            session.status = SessionStatus::Suspended;
            self.storage.save_session(session).await?;
        }
        Ok(())
    }
}
```

## Integration Points

### KubeClient Integration

```rust
impl KubeClient {
    pub async fn with_session(
        session_id: String,
        session_manager: Arc<SessionManager>,
    ) -> KubeResult<Self> {
        let session = session_manager.get_session(&session_id).await?
            .ok_or_else(|| KubeError::Generic("Session not found".into()))?;

        let client = get_client(Some(session.context_name.clone())).await?;

        // Initialize with session configs
        let operations = KubeOperations::new(client.clone(), session.connection_config);
        let watch_manager = WatchManager::new(client.clone(), session.watch_config);

        // Restore observability components
        let observability_config = ObservabilityConfig::default();
        TracingUtils::init_tracing(&observability_config)?;
        let metrics_recorder = Arc::new(MetricsRecorder::new(observability_config.clone()));
        let performance_profiler = PerformanceProfiler::new(observability_config.clone());
        let health_checker = HealthChecker::new();
        let alert_manager = AlertManager::new(observability_config.clone());

        Ok(KubeClient {
            client,
            operations,
            watch_manager,
            metrics_recorder,
            performance_profiler,
            health_checker,
            alert_manager,
        })
    }
}
```

### Watcher Integration

```rust
impl WatchManager {
    pub async fn restore_watcher(
        &self,
        session: &KubeSession,
        snapshot: &WatcherSnapshot,
    ) -> KubeResult<String> {
        let watcher = ResourceWatcher::<SomeResource>::new(
            self.client.clone(),
            snapshot.namespace.clone(),
            session.watch_config.clone(),
        );

        if let Some(resource_name) = &snapshot.resource_name {
            watcher.with_resource_name(resource_name.clone());
        }

        // Start watcher with recovery from last sequence
        let watch_id = format!("restored-{}-{}", snapshot.id, Utc::now().timestamp());
        let receiver = self.start_watch(watch_id.clone(), watcher).await?;

        // Skip to last known sequence if needed
        // Implementation depends on specific watcher requirements

        Ok(watch_id)
    }
}
```

## Error Handling Scenarios

### Connection Failures

```rust
#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error("Connection failed: {source}")]
    ConnectionFailed { source: KubeError },
    #[error("Authentication expired for session {session_id}")]
    AuthExpired { session_id: String },
    #[error("Session corrupted: {reason}")]
    Corrupted { reason: String },
    #[error("Recovery timeout after {attempts} attempts")]
    RecoveryTimeout { attempts: u32 },
}

impl SessionManager {
    async fn handle_connection_failure(
        &self,
        session_id: &str,
        error: &KubeError,
    ) -> KubeResult<()> {
        let mut sessions = self.sessions.write().await;
        if let Some(session) = sessions.get_mut(session_id) {
            match &mut session.status {
                SessionStatus::Failed { retry_count, .. } => {
                    *retry_count += 1;
                    if *retry_count >= MAX_RETRY_ATTEMPTS {
                        session.status = SessionStatus::Suspended;
                    }
                }
                _ => {
                    session.status = SessionStatus::Failed {
                        reason: error.to_string(),
                        retry_count: 1,
                    };
                }
            }
            self.storage.save_session(session).await?;
        }
        Ok(())
    }
}
```

### Recovery Strategies

```rust
#[derive(Debug, Clone)]
pub enum RecoveryStrategy {
    Immediate,
    ExponentialBackoff { base_delay: Duration, max_delay: Duration },
    Manual,
}

impl RecoveryStrategy {
    pub async fn execute_recovery<F, Fut>(
        &self,
        operation: F,
        session_id: &str,
    ) -> KubeResult<()>
    where
        F: Fn() -> Fut,
        Fut: Future<Output = KubeResult<()>>,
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
                            delay = (delay * 2).min(*max_delay);
                        }
                    }
                }
            }
            RecoveryStrategy::Manual => {
                // Mark for manual recovery
                Err(KubeError::Generic("Manual recovery required".into()))
            }
        }
    }
}
```

## Architecture Diagrams

### High-Level Architecture

```
┌─────────────────┐    ┌──────────────────┐    ┌─────────────────┐
│   Tauri App     │    │  SessionManager  │    │  SessionStorage │
│                 │    │                  │    │                 │
│ ┌─────────────┐ │    │ ┌──────────────┐ │    │ ┌─────────────┐ │
│ │ KubeClient  │◄────┼──┤Session State │◄────┼──┤ File/DB      │
│ │             │ │    │ │Recovery Logic│ │    │ │Storage      │
│ └─────────────┘ │    │ └──────────────┘ │    │ └─────────────┘ │
└─────────────────┘    └──────────────────┘    └─────────────────┘
         │                           │
         ▼                           ▼
┌─────────────────┐    ┌──────────────────┐
│ WatchManager    │    │ KubeOperations   │
│                 │    │                  │
│ Active Watchers │    │ Connection Pool  │
│ Circuit Breakers│    │ Caching Layer    │
└─────────────────┘    └──────────────────┘
```

### Session Recovery Flow

```mermaid
graph TD
    A[Application Start] --> B[Load Sessions from Storage]
    B --> C{Valid Sessions?}
    C -->|Yes| D[Test Connections]
    C -->|No| E[Mark Failed Sessions]
    D --> F{Connection OK?}
    F -->|Yes| G[Restore Watchers]
    F -->|No| H[Retry with Backoff]
    H --> I{Max Retries?}
    I -->|No| H
    I -->|Yes| J[Mark Session Failed]
    G --> K[Session Active]
    E --> L[Manual Recovery]
    J --> L
    K --> M[Application Ready]
    L --> M
```

## Implementation Plan

### Phase 1: Core Infrastructure

1. Define session data structures and storage traits
2. Implement file-based storage with encryption
3. Create SessionManager with basic CRUD operations
4. Add session serialization/deserialization

### Phase 2: Recovery Logic

1. Implement session recovery on application startup
2. Add connection validation and watcher restoration
3. Implement retry logic with exponential backoff
4. Add session health monitoring

### Phase 3: Integration

1. Modify KubeClient to support session-based initialization
2. Update WatchManager to restore active watchers
3. Integrate with existing Tauri state management
4. Add session management commands

### Phase 4: Error Handling & Observability

1. Implement comprehensive error handling for all failure scenarios
2. Add metrics and logging for session operations
3. Create session health checks and alerts
4. Add manual recovery mechanisms

### Phase 5: Testing & Documentation

1. Unit tests for all session operations
2. Integration tests for recovery scenarios
3. Performance benchmarks
4. Update documentation and examples

## Performance Considerations

### Startup Impact

- Lazy loading of sessions to minimize startup time
- Parallel recovery of multiple sessions
- Configurable recovery timeout to prevent blocking startup

### Runtime Performance

- Efficient serialization/deserialization using Serde
- Minimal memory overhead for session state
- Background cleanup of expired sessions

### Storage Performance

- Asynchronous I/O for session persistence
- Compression for large session data
- Incremental updates to reduce write frequency

## Security Considerations

### Data Protection

- Encryption of sensitive session data at rest
- Secure key management for encryption
- Access controls for session files

### Authentication

- Validation of session ownership
- Secure token storage and refresh
- Audit logging of session access

## Migration Strategy

### Backward Compatibility

- Existing code continues to work without sessions
- Optional session enablement via configuration
- Gradual migration of existing connections to sessions

### Data Migration

- Automatic detection of existing connections
- Migration scripts for converting to session format
- Rollback capability for failed migrations

## Conclusion

This design provides a robust, scalable solution for persistent Kubernetes session management that maintains backward compatibility while adding powerful new capabilities for session recovery and state persistence. The modular architecture allows for easy extension and customization based on specific requirements.

The implementation follows the existing patterns in the MSMS Dev Tools codebase, leveraging Rust's type safety and async capabilities to ensure reliable operation across application restarts.