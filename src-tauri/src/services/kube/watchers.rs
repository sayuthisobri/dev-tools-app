use crate::errors::kube_error::{KubeError, KubeResult};
use crate::errors::kube_error::KubeErrorWrapper;
use circuit_breaker::CircuitBreaker;
use futures_util::stream::{self, Stream, StreamExt};
use kube::api::{WatchEvent, WatchParams};
use kube_core::NamespaceResourceScope;
use kube::core::object::HasSpec;
use kube::runtime::watcher::{self, Event};
use kube::{Api, Client, Resource};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::marker::PhantomData;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{broadcast, RwLock};
use tracing::{debug, error, info, instrument, warn};

/// Configuration for watch operations
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchConfig {
    pub reconnect_delay: Duration,
    pub max_reconnect_attempts: u32,
    pub circuit_breaker_threshold: u32,
    pub circuit_breaker_timeout: Duration,
    pub buffer_size: usize,
    pub heartbeat_interval: Duration,
}

impl Default for WatchConfig {
    fn default() -> Self {
        Self {
            reconnect_delay: Duration::from_secs(5),
            max_reconnect_attempts: 10,
            circuit_breaker_threshold: 5,
            circuit_breaker_timeout: Duration::from_secs(60),
            buffer_size: 1000,
            heartbeat_interval: Duration::from_secs(30),
        }
    }
}

/// Circuit breaker for watch operations
#[derive(Clone)]
pub struct WatchCircuitBreaker {
    breaker: Arc<RwLock<CircuitBreaker>>,
    config: WatchConfig,
}

impl WatchCircuitBreaker {
    pub fn new(config: WatchConfig) -> Self {
        let breaker = CircuitBreaker::new(
            config.circuit_breaker_threshold,
            config.circuit_breaker_timeout,
        );
        Self {
            breaker: Arc::new(RwLock::new(breaker)),
            config,
        }
    }

    pub async fn call<F, Fut, T>(&self, f: F) -> KubeResult<T>
    where
        F: FnOnce() -> Fut,
        Fut: std::future::Future<Output = KubeResult<T>>,
    {
        let breaker = self.breaker.read().await;
        if breaker.state() == circuit_breaker::CircuitState::Open {
            return Err(KubeError::Connection(KubeErrorWrapper(Box::new(std::io::Error::new(std::io::ErrorKind::Other, "Circuit breaker is open")))));
        }
        drop(breaker);

        match f().await {
            Ok(result) => {
                let breaker = self.breaker.write().await;
                breaker.handle_success();
                Ok(result)
            }
            Err(e) => {
                let breaker = self.breaker.write().await;
                breaker.handle_failure();
                Err(e)
            }
        }
    }

    pub async fn is_open(&self) -> bool {
        self.breaker.read().await.state() == circuit_breaker::CircuitState::Open
    }
}

/// Watch event with metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchEventData<T> {
    pub event: WatchEvent<T>,
    pub timestamp: chrono::DateTime<chrono::Utc>,
    pub sequence: u64,
}

impl<T> WatchEventData<T> {
    pub fn new(event: WatchEvent<T>, sequence: u64) -> Self {
        Self {
            event,
            timestamp: chrono::Utc::now(),
            sequence,
        }
    }
}

/// Watch stream for a specific resource type
pub struct ResourceWatcher<T> {
    client: Client,
    namespace: String,
    resource_name: Option<String>,
    config: WatchConfig,
    circuit_breaker: WatchCircuitBreaker,
    sequence_counter: Arc<RwLock<u64>>,
    _phantom: PhantomData<T>,
}

impl<T> ResourceWatcher<T>
where
    T: Resource<Scope = NamespaceResourceScope> + Clone + Serialize + for<'de> Deserialize<'de> + HasSpec + Send + std::fmt::Debug + 'static,
    T::DynamicType: Default,
{
    pub fn new(client: Client, namespace: impl Into<String>, config: WatchConfig) -> Self {
        Self {
            client,
            namespace: namespace.into(),
            resource_name: None,
            config: config.clone(),
            circuit_breaker: WatchCircuitBreaker::new(config),
            sequence_counter: Arc::new(RwLock::new(0)),
            _phantom: PhantomData,
        }
    }

    pub fn with_resource_name(mut self, name: impl Into<String>) -> Self {
        self.resource_name = Some(name.into());
        self
    }

    /// Start watching resources and return a stream of events
    #[instrument(skip(self), fields(resource = %T::kind(&T::DynamicType::default())))]
    pub fn watch(
        &self,
    ) -> Pin<Box<dyn Stream<Item = KubeResult<WatchEventData<T>>> + Send + 'static>> {
        let client = self.client.clone();
        let namespace = self.namespace.clone();
        let resource_name = self.resource_name.clone();
        let config = self.config.clone();
        let circuit_breaker = self.circuit_breaker.clone();
        let sequence_counter = Arc::clone(&self.sequence_counter);

        let stream = stream::unfold(
            (client, namespace, resource_name, config, circuit_breaker, sequence_counter, 0u32),
            move |(client, namespace, resource_name, config, circuit_breaker, sequence_counter, reconnect_count)| async move {
                if reconnect_count >= config.max_reconnect_attempts {
                    warn!("Max reconnect attempts reached for {} watch", T::kind(&T::DynamicType::default()));
                    return None;
                }

                let result = circuit_breaker.call(|| async {
                    Self::create_watch_stream(&client, &namespace, &resource_name).await
                }).await;

                match result {
                    Ok(watch_stream) => {
                        info!("Successfully established watch stream for {}", T::kind(&T::DynamicType::default()));
                        // DEBUG: Log circuit breaker state
                        debug!("Circuit breaker state: open={}, failure_count={}", circuit_breaker.is_open().await, "unknown");
                        Some((watch_stream, (client, namespace, resource_name, config, circuit_breaker, sequence_counter, 0)))
                    }
                    Err(e) => {
                        error!("Failed to establish watch stream: {:?}", e);
                        // DEBUG: Log circuit breaker state on failure
                        debug!("Circuit breaker state after failure: open={}", circuit_breaker.is_open().await);
                        // Wait before reconnecting
                        tokio::time::sleep(config.reconnect_delay).await;
                        Some((stream::empty().boxed(), (client, namespace, resource_name, config, circuit_breaker, sequence_counter, reconnect_count + 1)))
                    }
                }
            }
        ).flatten();

        let sequence_counter = Arc::clone(&self.sequence_counter);
        stream.map(move |event_result| {
            let sequence = {
                let mut counter = sequence_counter.blocking_write();
                *counter += 1;
                *counter
            };

            match event_result {
                Ok(event) => Ok(WatchEventData::new(event, sequence)),
                Err(e) => Err(e),
            }
        }).boxed()
    }

    async fn create_watch_stream(
        client: &Client,
        namespace: &String,
        resource_name: &Option<String>,
    ) -> KubeResult<Pin<Box<dyn Stream<Item = KubeResult<WatchEvent<T>>> + Send + 'static>>> {
        let api = Api::<T>::namespaced(client.clone(), namespace);

        let _watch_params = match resource_name {
            Some(name) => WatchParams::default().fields(&format!("metadata.name={}", name)),
            None => WatchParams::default(),
        };

        let config = kube::runtime::watcher::Config::default();
        let watcher = watcher::watcher(api, config).boxed();

        Ok(watcher.map(|event| match event {
            Ok(Event::Apply(obj)) => Ok(WatchEvent::Added(obj)),
            Ok(Event::Delete(obj)) => Ok(WatchEvent::Deleted(obj)),
            Ok(Event::Init) => Err(KubeError::Generic(KubeErrorWrapper(Box::new(std::io::Error::new(std::io::ErrorKind::Other, "Init events not supported"))))),
            Ok(Event::InitApply(obj)) => Ok(WatchEvent::Added(obj)),
            Ok(Event::InitDone) => Err(KubeError::Generic(KubeErrorWrapper(Box::new(std::io::Error::new(std::io::ErrorKind::Other, "InitDone events not supported"))))),
            Err(e) => Err(KubeError::Generic(KubeErrorWrapper(Box::new(e)))),
        }).boxed())
    }
}

/// Multi-resource watcher that can watch multiple resource types simultaneously
pub struct MultiResourceWatcher {
    client: Client,
    config: WatchConfig,
    watchers: HashMap<String, Box<dyn std::any::Any + Send + Sync>>,
}

impl MultiResourceWatcher {
    pub fn new(client: Client, config: WatchConfig) -> Self {
        Self {
            client,
            config,
            watchers: HashMap::new(),
        }
    }

    /// Add a resource type to watch
    pub fn add_watcher<T>(&mut self, key: String, watcher: ResourceWatcher<T>)
    where
        T: Resource<Scope = NamespaceResourceScope> + Clone + Serialize + for<'de> Deserialize<'de> + HasSpec + Send + std::fmt::Debug + Sync + 'static,
        T::DynamicType: Default,
    {
        self.watchers.insert(key, Box::new(watcher));
    }

    /// Get a watcher for a specific resource type
    pub fn get_watcher<T>(&self, key: &str) -> Option<&ResourceWatcher<T>>
    where
        T: Resource<Scope = NamespaceResourceScope> + Clone + Serialize + for<'de> Deserialize<'de> + HasSpec + Send + std::fmt::Debug + Sync + 'static,
        T::DynamicType: Default,
    {
        self.watchers.get(key)?
            .downcast_ref::<ResourceWatcher<T>>()
    }
}

/// Watch manager for coordinating multiple watch operations
pub struct WatchManager {
    client: Client,
    config: WatchConfig,
    active_watches: Arc<RwLock<HashMap<String, Box<dyn std::any::Any + Send + Sync>>>>,
    shutdown_tx: broadcast::Sender<()>,
}

impl WatchManager {
    pub fn new(client: Client, config: WatchConfig) -> Self {
        let (shutdown_tx, _) = broadcast::channel(1);
        Self {
            client,
            config,
            active_watches: Arc::new(RwLock::new(HashMap::new())),
            shutdown_tx,
        }
    }

    /// Start a watch operation and return a receiver for events
    pub async fn start_watch<T>(
        &self,
        watch_id: String,
        watcher: ResourceWatcher<T>,
    ) -> KubeResult<broadcast::Receiver<WatchEventData<T>>>
    where
        T: Resource<Scope = NamespaceResourceScope> + Clone + Serialize + for<'de> Deserialize<'de> + HasSpec + Send + std::fmt::Debug + 'static,
        T::DynamicType: Default,
    {
        let (tx, rx) = broadcast::channel(self.config.buffer_size);
        let mut shutdown_rx = self.shutdown_tx.subscribe();

        let watch_stream = watcher.watch();
        let active_watches = Arc::clone(&self.active_watches);

        // Store the sender
        {
            let mut watches = active_watches.write().await;
            watches.insert(watch_id.clone(), Box::new(tx.clone()));
        }

        tokio::spawn(async move {
            info!("Starting watch operation: {}", watch_id);
            let mut stream = watch_stream;

            loop {
                tokio::select! {
                    event = stream.next() => {
                        match event {
                            Some(Ok(event_data)) => {
                                if tx.send(event_data).is_err() {
                                    warn!("No receivers for watch {}", watch_id);
                                    break;
                                }
                            }
                            Some(Err(e)) => {
                                error!("Watch error for {}: {:?}", watch_id, e);
                                // Continue watching despite errors
                            }
                            None => {
                                info!("Watch stream ended for {}", watch_id);
                                break;
                            }
                        }
                    }
                    _ = shutdown_rx.recv() => {
                        info!("Shutdown signal received for watch {}", watch_id);
                        break;
                    }
                }
            }

            // Remove from active watches
            let mut watches = active_watches.write().await;
            watches.remove(&watch_id);
            info!("Watch operation ended: {}", watch_id);
        });

        Ok(rx)
    }

    /// Stop a specific watch operation
    pub async fn stop_watch(&self, watch_id: &str) -> bool {
        let mut watches = self.active_watches.write().await;
        watches.remove(watch_id).is_some()
    }

    /// Stop all watch operations
    pub async fn stop_all(&self) {
        let _ = self.shutdown_tx.send(());
        let mut watches = self.active_watches.write().await;
        watches.clear();
        info!("Stopped all watch operations");
    }

    /// Get the number of active watches
    pub async fn active_watch_count(&self) -> usize {
        let watches = self.active_watches.read().await;
        watches.len()
    }

    /// List all active watch IDs
    pub async fn list_active_watches(&self) -> Vec<String> {
        let watches = self.active_watches.read().await;
        watches.keys().cloned().collect()
    }
}

/// Watch event aggregator for combining multiple watch streams
pub struct WatchAggregator {
    receivers: Vec<Box<dyn std::any::Any + Send + Sync>>,
    config: WatchConfig,
}

impl WatchAggregator {
    pub fn new(config: WatchConfig) -> Self {
        Self {
            receivers: Vec::new(),
            config,
        }
    }

    /// Add a receiver to aggregate
    pub fn add_receiver<T>(&mut self, receiver: broadcast::Receiver<WatchEventData<T>>)
    where
        T: Resource<Scope = NamespaceResourceScope> + Send + 'static,
    {
        self.receivers.push(Box::new(receiver));
    }

    /// Aggregate all watch events into a single stream
    pub fn aggregate(&mut self) -> Pin<Box<dyn Stream<Item = serde_json::Value> + Send + 'static>> {
        let streams: Vec<Pin<Box<dyn Stream<Item = serde_json::Value> + Send + 'static>>> = self.receivers.drain(..).enumerate().map(|(_index, _receiver)| {
            // This is a simplified implementation
            // In practice, you'd need to handle the different types properly
            stream::empty().boxed()
        }).collect();

        stream::select_all(streams).boxed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_circuit_breaker() {
        let config = WatchConfig::default();
        let breaker = WatchCircuitBreaker::new(config);

        // Test successful call
        let result = breaker.call(|| async { Ok(42) }).await;
        assert_eq!(result.unwrap(), 42);
        assert!(!breaker.is_open().await);

        // Test failed calls
        for _ in 0..5 {
            let _: KubeResult<i32> = breaker.call(|| async { Err(KubeError::Generic(KubeErrorWrapper(Box::new(std::io::Error::new(std::io::ErrorKind::Other, "test error"))))) }).await;
        }
        assert!(breaker.is_open().await);
    }

    #[tokio::test]
    async fn test_watch_manager() {
        let client = Client::try_default().await.unwrap();
        let config = WatchConfig::default();
        let manager = WatchManager::new(client, config);

        assert_eq!(manager.active_watch_count().await, 0);

        manager.stop_all().await;
        assert_eq!(manager.active_watch_count().await, 0);
    }
}