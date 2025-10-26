use crate::errors::kube_error::{KubeError, KubeErrorWrapper, KubeResult};
use dashmap::DashMap;
use futures_util::stream::{self, StreamExt};
use kube::api::{ListParams, ObjectList, Resource};
use kube_core::NamespaceResourceScope;
use kube::{Api, Client, ResourceExt};
use moka::future::Cache;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt::Debug;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Semaphore;
use tokio::time::timeout;
use tracing::{debug, info, instrument};

/// Configuration for connection pooling and performance optimizations
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectionConfig {
    pub max_connections: usize,
    pub connection_timeout: Duration,
    pub request_timeout: Duration,
    pub retry_attempts: u32,
    pub cache_ttl: Duration,
    pub cache_max_capacity: u64,
}

impl Default for ConnectionConfig {
    fn default() -> Self {
        Self {
            max_connections: 10,
            connection_timeout: Duration::from_secs(30),
            request_timeout: Duration::from_secs(60),
            retry_attempts: 3,
            cache_ttl: Duration::from_secs(300), // 5 minutes
            cache_max_capacity: 1000,
        }
    }
}

/// Connection pool for managing Kubernetes API connections
#[derive(Clone)]
pub struct ConnectionPool {
    semaphore: Arc<Semaphore>,
    config: ConnectionConfig,
}

impl ConnectionPool {
    pub fn new(config: ConnectionConfig) -> Self {
        Self {
            semaphore: Arc::new(Semaphore::new(config.max_connections)),
            config,
        }
    }

    pub async fn acquire(&self) -> Result<ConnectionPermit<'_>, KubeError> {
        let permit = self.semaphore.acquire().await
            .map_err(|e| KubeError::Generic(KubeErrorWrapper(Box::new(e))))?;
        Ok(ConnectionPermit {
            _permit: permit,
            config: self.config.clone(),
        })
    }
}

pub struct ConnectionPermit<'a> {
    _permit: tokio::sync::SemaphorePermit<'a>,
    config: ConnectionConfig,
}

impl<'a> ConnectionPermit<'a> {
    pub fn config(&self) -> &ConnectionConfig {
        &self.config
    }
}

/// Generic cache for Kubernetes resources
pub type ResourceCache<K, V> = Cache<K, V>;

/// Pagination configuration
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PaginationConfig {
    pub limit: Option<u32>,
    pub continue_token: Option<String>,
    pub field_selector: Option<String>,
    pub label_selector: Option<String>,
}

impl From<PaginationConfig> for ListParams {
    fn from(config: PaginationConfig) -> Self {
        let mut params = ListParams::default();
        if let Some(limit) = config.limit {
            params = params.limit(limit);
        }
        if let Some(continue_token) = config.continue_token {
            params = params.continue_token(&continue_token);
        }
        if let Some(field_selector) = config.field_selector {
            params = params.fields(&field_selector);
        }
        if let Some(label_selector) = config.label_selector {
            params = params.labels(&label_selector);
        }
        params
    }
}

/// Common operation patterns for Kubernetes resources
pub struct KubeOperations {
    client: Client,
    cache: ResourceCache<String, serde_json::Value>,
    connection_pool: ConnectionPool,
    metrics: Arc<MetricsCollector>,
}

impl KubeOperations {
    pub fn new(client: Client, config: ConnectionConfig) -> Self {
        let cache = Cache::builder()
            .max_capacity(config.cache_max_capacity)
            .time_to_live(config.cache_ttl)
            .build();

        Self {
            client,
            cache,
            connection_pool: ConnectionPool::new(config),
            metrics: Arc::new(MetricsCollector::new()),
        }
    }

    /// Generic list operation with caching, pagination, and retry logic
    #[instrument(skip(self), fields(operation = "list_resources"))]
    pub async fn list_resources<T>(
        &self,
        namespace: &str,
        pagination: Option<PaginationConfig>,
    ) -> KubeResult<ObjectList<T>>
    where
        T: Resource<Scope = NamespaceResourceScope> + Clone + Serialize + for<'de> Deserialize<'de> + Debug + Send + Sync + 'static,
        T::DynamicType: Default,
    {
        let pagination = pagination.clone();
        self.execute_with_retry(
            move || {
                let pagination = pagination.clone();
                async move {
                let _permit = self.connection_pool.acquire().await?;
                let start_time = std::time::Instant::now();

                let cache_key = format!(
                    "list:{:?}:{:?}",
                    T::kind(&T::DynamicType::default()),
                    namespace
                );

                // Check cache first
                if let Some(cached) = self.cache.get(&cache_key).await {
                    self.metrics.record_cache_hit("list_resources");
                    debug!("Cache hit for {}", cache_key);
                    return serde_json::from_value(cached)
                        .map_err(|e| KubeError::Serialization(KubeErrorWrapper(Box::new(e))));
                }

                let api = Api::<T>::namespaced(self.client.clone(), namespace);

                let params: ListParams = pagination.unwrap_or_default().into();

                let timeout_duration = self.connection_pool.acquire().await?.config().request_timeout;
                let result = timeout(timeout_duration, api.list(&params)).await
                    .map_err(|_| KubeError::Timeout {
                        duration: timeout_duration.as_millis() as u64,
                        operation: "list_resources".to_string(),
                    })?
                .map_err(|e| {
                    self.metrics.record_error("list_resources");
                    KubeError::Kube(KubeErrorWrapper(Box::new(e)))
                })?;

                // Cache the result
                if let Ok(json_value) = serde_json::to_value(&result) {
                    self.cache.insert(cache_key.clone(), json_value).await;
                }

                let duration = start_time.elapsed();
                self.metrics.record_operation_duration("list_resources", duration);

                info!(
                    "Listed {} {} resources in {:?}",
                    result.items.len(),
                    T::kind(&T::DynamicType::default()),
                    duration
                );

                // DEBUG: Log connection pool state
                debug!("Connection pool permit acquired for list_resources, active permits: {}", self.connection_pool.semaphore.available_permits());

                Ok(result)
            }
            },
            "list_resources",
        ).await
    }

    /// Generic get operation with caching
    #[instrument(skip(self), fields(operation = "get_resource"))]
    pub async fn get_resource<T>(
        &self,
        name: &str,
        namespace: &str,
    ) -> KubeResult<T>
    where
        T: Resource<Scope = NamespaceResourceScope> + Clone + Serialize + for<'de> Deserialize<'de> + Debug + Send + Sync + 'static,
        T::DynamicType: Default,
    {
        let _permit = self.connection_pool.acquire().await?;
        let start_time = std::time::Instant::now();

        let cache_key = format!(
            "get:{:?}:{:?}:{}",
            T::kind(&T::DynamicType::default()),
            namespace,
            name
        );

        // Check cache first
        if let Some(cached) = self.cache.get(&cache_key).await {
            self.metrics.record_cache_hit("get_resource");
            debug!("Cache hit for {}", cache_key);
            return serde_json::from_value(cached)
                .map_err(|e| KubeError::Generic(KubeErrorWrapper(Box::new(e))));
        }

        let api = Api::<T>::namespaced(self.client.clone(), namespace);

        let result = api.get(name).await
            .map_err(|e| {
                self.metrics.record_error("get_resource");
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

        // Cache the result
        if let Ok(json_value) = serde_json::to_value(&result) {
            self.cache.insert(cache_key.clone(), json_value).await;
        }

        let duration = start_time.elapsed();
        self.metrics.record_operation_duration("get_resource", duration);

        debug!(
            "Retrieved {} resource '{}' in {:?}",
            T::kind(&T::DynamicType::default()),
            name,
            duration
        );

        Ok(result)
    }

    /// Generic create operation
    #[instrument(skip(self, resource), fields(operation = "create_resource"))]
    pub async fn create_resource<T>(
        &self,
        resource: &T,
        namespace: &str,
    ) -> KubeResult<T>
    where
        T: Resource<Scope = NamespaceResourceScope> + Clone + Serialize + for<'de> Deserialize<'de> + Debug + Send + Sync + 'static,
        T::DynamicType: Default,
    {
        let _permit = self.connection_pool.acquire().await?;
        let start_time = std::time::Instant::now();

        let api = Api::<T>::namespaced(self.client.clone(), namespace);

        let result = api.create(&Default::default(), resource).await
            .map_err(|e| {
                self.metrics.record_error("create_resource");
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

        // Invalidate related cache entries
        self.invalidate_cache_pattern(&format!(
            "list:{:?}:{:?}",
            T::kind(&T::DynamicType::default()),
            namespace
        )).await;

        let duration = start_time.elapsed();
        self.metrics.record_operation_duration("create_resource", duration);

        info!(
            "Created {} resource '{}' in {:?}",
            T::kind(&T::DynamicType::default()),
            resource.name_any(),
            duration
        );

        Ok(result)
    }

    /// Generic update operation
    #[instrument(skip(self, resource), fields(operation = "update_resource"))]
    pub async fn update_resource<T>(
        &self,
        resource: &T,
        namespace: &str,
    ) -> KubeResult<T>
    where
        T: Resource<Scope = NamespaceResourceScope> + Clone + Serialize + for<'de> Deserialize<'de> + Debug + Send + Sync + 'static,
        T::DynamicType: Default,
    {
        let _permit = self.connection_pool.acquire().await?;
        let start_time = std::time::Instant::now();

        let api = Api::<T>::namespaced(self.client.clone(), namespace);

        let result = api.replace(&resource.name_any(), &Default::default(), resource).await
            .map_err(|e| {
                self.metrics.record_error("update_resource");
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

        // Invalidate cache entries
        let resource_name = resource.name_any();
        self.invalidate_cache_pattern(&format!(
            "get:{:?}:{:?}:{}",
            T::kind(&T::DynamicType::default()),
            namespace,
            resource_name
        )).await;
        self.invalidate_cache_pattern(&format!(
            "list:{:?}:{:?}",
            T::kind(&T::DynamicType::default()),
            namespace
        )).await;

        let duration = start_time.elapsed();
        self.metrics.record_operation_duration("update_resource", duration);

        info!(
            "Updated {} resource '{}' in {:?}",
            T::kind(&T::DynamicType::default()),
            resource_name,
            duration
        );

        Ok(result)
    }

    /// Generic delete operation
    #[instrument(skip(self), fields(operation = "delete_resource"))]
    pub async fn delete_resource<T>(
        &self,
        name: &str,
        namespace: &str,
    ) -> KubeResult<()>
    where
        T: Resource<Scope = NamespaceResourceScope> + Clone + Serialize + for<'de> Deserialize<'de> + Debug + Send + Sync + 'static,
        T::DynamicType: Default,
    {
        let _permit = self.connection_pool.acquire().await?;
        let start_time = std::time::Instant::now();

        let api = Api::<T>::namespaced(self.client.clone(), namespace);

        api.delete(name, &Default::default()).await
            .map_err(|e| {
                self.metrics.record_error("delete_resource");
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })?;

        // Invalidate cache entries
        self.invalidate_cache_pattern(&format!(
            "get:{:?}:{:?}:{}",
            T::kind(&T::DynamicType::default()),
            namespace,
            name
        )).await;
        self.invalidate_cache_pattern(&format!(
            "list:{:?}:{:?}",
            T::kind(&T::DynamicType::default()),
            namespace
        )).await;

        let duration = start_time.elapsed();
        self.metrics.record_operation_duration("delete_resource", duration);

        info!(
            "Deleted {} resource '{}' in {:?}",
            T::kind(&T::DynamicType::default()),
            name,
            duration
        );

        Ok(())
    }

    /// Batch operation for multiple resources
    #[instrument(skip(self, operations), fields(operation = "batch_operation"))]
    pub async fn batch_operation<T, F, Fut>(
        &self,
        operations: Vec<F>,
        concurrency_limit: usize,
    ) -> KubeResult<Vec<KubeResult<T>>>
    where
        F: FnOnce() -> Fut + Send + 'static,
        Fut: std::future::Future<Output = KubeResult<T>> + Send + 'static,
        T: Send + 'static,
    {
        let start_time = std::time::Instant::now();

        let results = stream::iter(operations)
            .map(|op| async move { op().await })
            .buffer_unordered(concurrency_limit)
            .collect::<Vec<_>>()
            .await;

        let duration = start_time.elapsed();
        self.metrics.record_operation_duration("batch_operation", duration);

        info!("Completed batch operation with {} items in {:?}", results.len(), duration);

        Ok(results)
    }

    /// Invalidate cache entries matching a pattern
    async fn invalidate_cache_pattern(&self, pattern: &str) {
        // Simple pattern matching - in production, consider more sophisticated cache invalidation
        let keys_to_remove: Vec<String> = self.cache.iter()
            .filter(|(key, _)| key.starts_with(pattern))
            .map(|(key, _)| (*key).clone())
            .collect();

        for key in &keys_to_remove {
            self.cache.invalidate(key).await;
        }

        debug!("Invalidated {} cache entries matching pattern: {}", keys_to_remove.len(), pattern);
    }

    /// Get metrics collector
    pub fn metrics(&self) -> Arc<MetricsCollector> {
        Arc::clone(&self.metrics)
    }

    /// Clear all cache entries
    pub async fn clear_cache(&self) {
        self.cache.invalidate_all();
        self.cache.run_pending_tasks().await;
        info!("Cleared all cache entries");
    }

    /// Execute operation with retry logic
    async fn execute_with_retry<F, Fut, T>(
        &self,
        operation: F,
        operation_name: &str,
    ) -> KubeResult<T>
    where
        F: Fn() -> Fut,
        Fut: std::future::Future<Output = KubeResult<T>>,
    {
        let mut attempts = 0;
        let max_attempts = self.connection_pool.acquire().await?.config().retry_attempts;

        loop {
            attempts += 1;
            match operation().await {
                Ok(result) => return Ok(result),
                Err(e) => {
                    if attempts >= max_attempts {
                        return Err(KubeError::Retry {
                            attempts,
                            source: KubeErrorWrapper(Box::new(e)),
                        });
                    }

                    // Check if error is retryable
                    if self.is_retryable_error(&e) {
                        let backoff_duration = Duration::from_millis(100 * attempts as u64);
                        debug!("Retrying {} operation in {:?} (attempt {}/{})", operation_name, backoff_duration, attempts, max_attempts);
                        tokio::time::sleep(backoff_duration).await;
                        continue;
                    } else {
                        return Err(e);
                    }
                }
            }
        }
    }

    /// Determine if an error is retryable
    fn is_retryable_error(&self, error: &KubeError) -> bool {
        match error {
            KubeError::Kube(e) => {
                // Retry on network errors, timeouts, and server errors
                let error_str = e.to_string();
                error_str.contains("timeout") ||
                error_str.contains("connection refused") ||
                error_str.contains("connection reset") ||
                error_str.contains("broken pipe") ||
                error_str.contains("502") || // Bad Gateway
                error_str.contains("503") || // Service Unavailable
                error_str.contains("504")    // Gateway Timeout
            },
            KubeError::Connection(_) => true,
            KubeError::Timeout { .. } => true,
            _ => false,
        }
    }
}

/// Metrics collector for observability
pub struct MetricsCollector {
    counters: DashMap<String, u64>,
    histograms: DashMap<String, Vec<Duration>>,
}

impl MetricsCollector {
    pub fn new() -> Self {
        Self {
            counters: DashMap::new(),
            histograms: DashMap::new(),
        }
    }

    pub fn record_cache_hit(&self, operation: &str) {
        let key = format!("cache_hit_{}", operation);
        *self.counters.entry(key).or_insert(0) += 1;
    }

    pub fn record_error(&self, operation: &str) {
        let key = format!("error_{}", operation);
        *self.counters.entry(key).or_insert(0) += 1;
    }

    pub fn record_operation_duration(&self, operation: &str, duration: Duration) {
        let key = format!("duration_{}", operation);
        self.histograms.entry(key).or_insert_with(Vec::new).push(duration);
    }

    pub fn get_metrics(&self) -> HashMap<String, serde_json::Value> {
        let mut metrics = HashMap::new();

        for entry in self.counters.iter() {
            metrics.insert(entry.key().clone(), serde_json::json!(entry.value()));
        }

        for entry in self.histograms.iter() {
            let durations: Vec<u64> = entry.value().iter().map(|d| d.as_millis() as u64).collect();
            metrics.insert(entry.key().clone(), serde_json::json!(durations));
        }

        metrics
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Error, ErrorKind};
    use std::time::Duration;

    #[tokio::test]
    async fn test_connection_pool() {
        let config = ConnectionConfig::default();
        let pool = ConnectionPool::new(config);

        let permit = pool.acquire().await.unwrap();
        assert_eq!(permit.config().max_connections, 10);
    }

    #[tokio::test]
    async fn test_metrics_collector() {
        let metrics = MetricsCollector::new();

        metrics.record_cache_hit("test_operation");
        metrics.record_error("test_operation");
        metrics.record_operation_duration("test_operation", Duration::from_millis(100));

        let collected = metrics.get_metrics();
        assert!(collected.contains_key("cache_hit_test_operation"));
        assert!(collected.contains_key("error_test_operation"));
        assert!(collected.contains_key("duration_test_operation"));
    }

    #[tokio::test]
    async fn test_execute_with_retry_success() {
        let config = ConnectionConfig::default();
        let client = kube::Client::try_default().await.unwrap();
        let ops = KubeOperations::new(client, config);

        let result = ops.execute_with_retry(
            || async { Ok("success".to_string()) },
            "test_operation"
        ).await;

        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "success");
    }

    #[tokio::test]
    async fn test_execute_with_retry_failure() {
        let config = ConnectionConfig::default();
        let client = kube::Client::try_default().await.unwrap();
        let ops = KubeOperations::new(client, config);

        let result: Result<String, KubeError> = ops.execute_with_retry(
            || async { Err(KubeError::Generic(KubeErrorWrapper(Box::new(Error::new(ErrorKind::Other, "test error"))))) },
            "test_operation"
        ).await;

        assert!(result.is_err());
        match result.unwrap_err() {
            KubeError::Retry { attempts, source } => {
                assert_eq!(attempts, 3); // max_attempts
                assert_eq!(source.to_string(), "test error");
            }
            _ => panic!("Expected Retry error"),
        }
    }

    #[tokio::test]
    async fn test_is_retryable_error() {
        let config = ConnectionConfig::default();
        let client = kube::Client::try_default().await.unwrap();
        let ops = KubeOperations::new(client, config);

        // Test retryable errors
        assert!(ops.is_retryable_error(&KubeError::Connection(KubeErrorWrapper(Box::new(Error::new(ErrorKind::Other, "connection failed"))))));
        assert!(ops.is_retryable_error(&KubeError::Timeout { duration: 1000, operation: "test".to_string() }));
        assert!(ops.is_retryable_error(&KubeError::Kube(KubeErrorWrapper(Box::new(Error::new(ErrorKind::Other, "connection refused"))))));

        // Test non-retryable errors
        assert!(!ops.is_retryable_error(&KubeError::Generic(KubeErrorWrapper(Box::new(Error::new(ErrorKind::Other, "generic error"))))));
        assert!(!ops.is_retryable_error(&KubeError::KubeAuth(KubeErrorWrapper(Box::new(Error::new(ErrorKind::Other, "auth failed"))))));
    }
}