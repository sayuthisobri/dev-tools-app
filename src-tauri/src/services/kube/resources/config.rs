use crate::errors::kube_error::{KubeResult, KubeError};
use crate::errors::kube_error::KubeErrorWrapper;
use k8s_openapi::api::core::v1::{ConfigMap, Secret, PersistentVolume, PersistentVolumeClaim};
use k8s_openapi::api::storage::v1::StorageClass;
use kube::api::{Api, DeleteParams, ListParams, Patch, PatchParams, PostParams, ResourceExt};
use kube::Client;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use tracing::{error, info};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use aes_gcm::aead::{Aead, KeyInit};
use rand::Rng;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ConfigMapData {
    pub data: BTreeMap<String, String>,
    pub binary_data: Option<BTreeMap<String, String>>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SecretData {
    pub data: BTreeMap<String, String>, // base64 encoded
    pub secret_type: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PersistentVolumeSpec {
    pub capacity: BTreeMap<String, String>,
    pub access_modes: Vec<String>,
    pub persistent_volume_reclaim_policy: Option<String>,
    pub storage_class_name: Option<String>,
    pub host_path: Option<String>,
    pub nfs: Option<NfsVolumeSource>,
    pub aws_elastic_block_store: Option<AwsElasticBlockStoreVolumeSource>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct NfsVolumeSource {
    pub server: String,
    pub path: String,
    pub read_only: Option<bool>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct AwsElasticBlockStoreVolumeSource {
    pub volume_id: String,
    pub fs_type: Option<String>,
    pub partition: Option<i32>,
    pub read_only: Option<bool>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PersistentVolumeClaimSpec {
    pub access_modes: Vec<String>,
    pub resources: Resources,
    pub storage_class_name: Option<String>,
    pub volume_name: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Resources {
    pub requests: BTreeMap<String, String>,
    pub limits: Option<BTreeMap<String, String>>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct StorageClassSpec {
    pub provisioner: String,
    pub parameters: Option<BTreeMap<String, String>>,
    pub reclaim_policy: Option<String>,
    pub allow_volume_expansion: Option<bool>,
    pub volume_binding_mode: Option<String>,
}

pub struct Config {
    client: Client,
}

impl Config {
    pub fn new(client: Client) -> Self {
        Config { client }
    }

    // ConfigMap operations

    /// List all ConfigMaps in a namespace
    pub async fn list_configmaps(&self, namespace: &str) -> KubeResult<Vec<ConfigMap>> {
        let configmaps: Api<ConfigMap> = Api::namespaced(self.client.clone(), namespace);
        let lp = ListParams::default();

        configmaps
            .list(&lp)
            .await
            .map(|list| list.items)
            .map_err(|e| {
                error!("Failed to list ConfigMaps in namespace {}: {}", namespace, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })
    }

    /// Get a specific ConfigMap
    pub async fn get_configmap(&self, namespace: &str, name: &str) -> KubeResult<ConfigMap> {
        let configmaps: Api<ConfigMap> = Api::namespaced(self.client.clone(), namespace);

        configmaps.get(name).await.map_err(|e| {
            error!("Failed to get ConfigMap {}/{}: {}", namespace, name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Create a new ConfigMap
    pub async fn create_configmap(&self, namespace: &str, configmap: &ConfigMap) -> KubeResult<ConfigMap> {
        let configmaps: Api<ConfigMap> = Api::namespaced(self.client.clone(), namespace);
        let pp = PostParams::default();

        configmaps.create(&pp, configmap).await.map_err(|e| {
            error!("Failed to create ConfigMap in namespace {}: {}", namespace, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Update an existing ConfigMap
    pub async fn update_configmap(&self, namespace: &str, configmap: &ConfigMap) -> KubeResult<ConfigMap> {
        let configmaps: Api<ConfigMap> = Api::namespaced(self.client.clone(), namespace);

        configmaps.replace(configmap.name_any().as_str(), &Default::default(), configmap).await.map_err(|e| {
            error!("Failed to update ConfigMap {}/{}: {}", namespace, configmap.name_any(), e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Patch a ConfigMap
    pub async fn patch_configmap(&self, namespace: &str, name: &str, patch: serde_json::Value) -> KubeResult<ConfigMap> {
        let configmaps: Api<ConfigMap> = Api::namespaced(self.client.clone(), namespace);
        let patch_params = PatchParams::default();

        configmaps.patch(name, &patch_params, &Patch::Merge(patch)).await.map_err(|e| {
            error!("Failed to patch ConfigMap {}/{}: {}", namespace, name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Delete a ConfigMap
    pub async fn delete_configmap(&self, namespace: &str, name: &str) -> KubeResult<()> {
        let configmaps: Api<ConfigMap> = Api::namespaced(self.client.clone(), namespace);
        let dp = DeleteParams::default();

        configmaps.delete(name, &dp).await.map_err(|e| {
            error!("Failed to delete ConfigMap {}/{}: {}", namespace, name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })?;

        Ok(())
    }

    // Secret operations

    /// List all Secrets in a namespace
    pub async fn list_secrets(&self, namespace: &str) -> KubeResult<Vec<Secret>> {
        let secrets: Api<Secret> = Api::namespaced(self.client.clone(), namespace);
        let lp = ListParams::default();

        secrets
            .list(&lp)
            .await
            .map(|list| list.items)
            .map_err(|e| {
                error!("Failed to list Secrets in namespace {}: {}", namespace, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })
    }

    /// Get a specific Secret
    pub async fn get_secret(&self, namespace: &str, name: &str) -> KubeResult<Secret> {
        let secrets: Api<Secret> = Api::namespaced(self.client.clone(), namespace);

        secrets.get(name).await.map_err(|e| {
            error!("Failed to get Secret {}/{}: {}", namespace, name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Create a new Secret
    pub async fn create_secret(&self, namespace: &str, secret: &Secret) -> KubeResult<Secret> {
        let secrets: Api<Secret> = Api::namespaced(self.client.clone(), namespace);
        let pp = PostParams::default();

        secrets.create(&pp, secret).await.map_err(|e| {
            error!("Failed to create Secret in namespace {}: {}", namespace, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Update an existing Secret
    pub async fn update_secret(&self, namespace: &str, secret: &Secret) -> KubeResult<Secret> {
        let secrets: Api<Secret> = Api::namespaced(self.client.clone(), namespace);

        secrets.replace(secret.name_any().as_str(), &Default::default(), secret).await.map_err(|e| {
            error!("Failed to update Secret {}/{}: {}", namespace, secret.name_any(), e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Patch a Secret
    pub async fn patch_secret(&self, namespace: &str, name: &str, patch: serde_json::Value) -> KubeResult<Secret> {
        let secrets: Api<Secret> = Api::namespaced(self.client.clone(), namespace);
        let patch_params = PatchParams::default();

        secrets.patch(name, &patch_params, &Patch::Merge(patch)).await.map_err(|e| {
            error!("Failed to patch Secret {}/{}: {}", namespace, name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Delete a Secret
    pub async fn delete_secret(&self, namespace: &str, name: &str) -> KubeResult<()> {
        let secrets: Api<Secret> = Api::namespaced(self.client.clone(), namespace);
        let dp = DeleteParams::default();

        secrets.delete(name, &dp).await.map_err(|e| {
            error!("Failed to delete Secret {}/{}: {}", namespace, name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })?;

        Ok(())
    }

    // PersistentVolume operations

    /// List all PersistentVolumes (cluster-scoped)
    pub async fn list_persistent_volumes(&self) -> KubeResult<Vec<PersistentVolume>> {
        let pvs: Api<PersistentVolume> = Api::all(self.client.clone());
        let lp = ListParams::default();

        pvs
            .list(&lp)
            .await
            .map(|list| list.items)
            .map_err(|e| {
                error!("Failed to list PersistentVolumes: {}", e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })
    }

    /// Get a specific PersistentVolume
    pub async fn get_persistent_volume(&self, name: &str) -> KubeResult<PersistentVolume> {
        let pvs: Api<PersistentVolume> = Api::all(self.client.clone());

        pvs.get(name).await.map_err(|e| {
            error!("Failed to get PersistentVolume {}: {}", name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Create a new PersistentVolume
    pub async fn create_persistent_volume(&self, pv: &PersistentVolume) -> KubeResult<PersistentVolume> {
        let pvs: Api<PersistentVolume> = Api::all(self.client.clone());
        let pp = PostParams::default();

        pvs.create(&pp, pv).await.map_err(|e| {
            error!("Failed to create PersistentVolume: {}", e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Update an existing PersistentVolume
    pub async fn update_persistent_volume(&self, pv: &PersistentVolume) -> KubeResult<PersistentVolume> {
        let pvs: Api<PersistentVolume> = Api::all(self.client.clone());

        pvs.replace(pv.name_any().as_str(), &Default::default(), pv).await.map_err(|e| {
            error!("Failed to update PersistentVolume {}: {}", pv.name_any(), e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Patch a PersistentVolume
    pub async fn patch_persistent_volume(&self, name: &str, patch: serde_json::Value) -> KubeResult<PersistentVolume> {
        let pvs: Api<PersistentVolume> = Api::all(self.client.clone());
        let patch_params = PatchParams::default();

        pvs.patch(name, &patch_params, &Patch::Merge(patch)).await.map_err(|e| {
            error!("Failed to patch PersistentVolume {}: {}", name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Delete a PersistentVolume
    pub async fn delete_persistent_volume(&self, name: &str) -> KubeResult<()> {
        let pvs: Api<PersistentVolume> = Api::all(self.client.clone());
        let dp = DeleteParams::default();

        pvs.delete(name, &dp).await.map_err(|e| {
            error!("Failed to delete PersistentVolume {}: {}", name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })?;

        Ok(())
    }

    // PersistentVolumeClaim operations

    /// List all PersistentVolumeClaims in a namespace
    pub async fn list_persistent_volume_claims(&self, namespace: &str) -> KubeResult<Vec<PersistentVolumeClaim>> {
        let pvcs: Api<PersistentVolumeClaim> = Api::namespaced(self.client.clone(), namespace);
        let lp = ListParams::default();

        pvcs
            .list(&lp)
            .await
            .map(|list| list.items)
            .map_err(|e| {
                error!("Failed to list PersistentVolumeClaims in namespace {}: {}", namespace, e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })
    }

    /// Get a specific PersistentVolumeClaim
    pub async fn get_persistent_volume_claim(&self, namespace: &str, name: &str) -> KubeResult<PersistentVolumeClaim> {
        let pvcs: Api<PersistentVolumeClaim> = Api::namespaced(self.client.clone(), namespace);

        pvcs.get(name).await.map_err(|e| {
            error!("Failed to get PersistentVolumeClaim {}/{}: {}", namespace, name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Create a new PersistentVolumeClaim
    pub async fn create_persistent_volume_claim(&self, namespace: &str, pvc: &PersistentVolumeClaim) -> KubeResult<PersistentVolumeClaim> {
        let pvcs: Api<PersistentVolumeClaim> = Api::namespaced(self.client.clone(), namespace);
        let pp = PostParams::default();

        pvcs.create(&pp, pvc).await.map_err(|e| {
            error!("Failed to create PersistentVolumeClaim in namespace {}: {}", namespace, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Update an existing PersistentVolumeClaim
    pub async fn update_persistent_volume_claim(&self, namespace: &str, pvc: &PersistentVolumeClaim) -> KubeResult<PersistentVolumeClaim> {
        let pvcs: Api<PersistentVolumeClaim> = Api::namespaced(self.client.clone(), namespace);

        pvcs.replace(pvc.name_any().as_str(), &Default::default(), pvc).await.map_err(|e| {
            error!("Failed to update PersistentVolumeClaim {}/{}: {}", namespace, pvc.name_any(), e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Patch a PersistentVolumeClaim
    pub async fn patch_persistent_volume_claim(&self, namespace: &str, name: &str, patch: serde_json::Value) -> KubeResult<PersistentVolumeClaim> {
        let pvcs: Api<PersistentVolumeClaim> = Api::namespaced(self.client.clone(), namespace);
        let patch_params = PatchParams::default();

        pvcs.patch(name, &patch_params, &Patch::Merge(patch)).await.map_err(|e| {
            error!("Failed to patch PersistentVolumeClaim {}/{}: {}", namespace, name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Delete a PersistentVolumeClaim
    pub async fn delete_persistent_volume_claim(&self, namespace: &str, name: &str) -> KubeResult<()> {
        let pvcs: Api<PersistentVolumeClaim> = Api::namespaced(self.client.clone(), namespace);
        let dp = DeleteParams::default();

        pvcs.delete(name, &dp).await.map_err(|e| {
            error!("Failed to delete PersistentVolumeClaim {}/{}: {}", namespace, name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })?;

        Ok(())
    }

    // StorageClass operations

    /// List all StorageClasses (cluster-scoped)
    pub async fn list_storage_classes(&self) -> KubeResult<Vec<StorageClass>> {
        let storage_classes: Api<StorageClass> = Api::all(self.client.clone());
        let lp = ListParams::default();

        storage_classes
            .list(&lp)
            .await
            .map(|list| list.items)
            .map_err(|e| {
                error!("Failed to list StorageClasses: {}", e);
                KubeError::Kube(KubeErrorWrapper(Box::new(e)))
            })
    }

    /// Get a specific StorageClass
    pub async fn get_storage_class(&self, name: &str) -> KubeResult<StorageClass> {
        let storage_classes: Api<StorageClass> = Api::all(self.client.clone());

        storage_classes.get(name).await.map_err(|e| {
            error!("Failed to get StorageClass {}: {}", name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Create a new StorageClass
    pub async fn create_storage_class(&self, sc: &StorageClass) -> KubeResult<StorageClass> {
        let storage_classes: Api<StorageClass> = Api::all(self.client.clone());
        let pp = PostParams::default();

        storage_classes.create(&pp, sc).await.map_err(|e| {
            error!("Failed to create StorageClass: {}", e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Update an existing StorageClass
    pub async fn update_storage_class(&self, sc: &StorageClass) -> KubeResult<StorageClass> {
        let storage_classes: Api<StorageClass> = Api::all(self.client.clone());

        storage_classes.replace(sc.name_any().as_str(), &Default::default(), sc).await.map_err(|e| {
            error!("Failed to update StorageClass {}: {}", sc.name_any(), e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Patch a StorageClass
    pub async fn patch_storage_class(&self, name: &str, patch: serde_json::Value) -> KubeResult<StorageClass> {
        let storage_classes: Api<StorageClass> = Api::all(self.client.clone());
        let patch_params = PatchParams::default();

        storage_classes.patch(name, &patch_params, &Patch::Merge(patch)).await.map_err(|e| {
            error!("Failed to patch StorageClass {}: {}", name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })
    }

    /// Delete a StorageClass
    pub async fn delete_storage_class(&self, name: &str) -> KubeResult<()> {
        let storage_classes: Api<StorageClass> = Api::all(self.client.clone());
        let dp = DeleteParams::default();

        storage_classes.delete(name, &dp).await.map_err(|e| {
            error!("Failed to delete StorageClass {}: {}", name, e);
            KubeError::Kube(KubeErrorWrapper(Box::new(e)))
        })?;

        Ok(())
    }
}

// Encryption utilities for sensitive data
pub struct SecretEncryption {
    key: Key<Aes256Gcm>,
}

impl SecretEncryption {
    pub fn new(key_data: &[u8; 32]) -> Self {
        let key = Key::<Aes256Gcm>::try_from(key_data.as_slice()).unwrap();
        Self { key }
    }

    pub fn encrypt(&self, plaintext: &str) -> KubeResult<String> {
        let cipher = Aes256Gcm::new(&self.key);
        let mut nonce_bytes = [0u8; 12];
        rand::rng().fill(&mut nonce_bytes);
        let nonce = Nonce::try_from(&nonce_bytes[..]).unwrap();

        let ciphertext = cipher.encrypt(&nonce, plaintext.as_bytes())
            .map_err(|e| KubeError::Generic(KubeErrorWrapper(Box::new(std::io::Error::new(std::io::ErrorKind::Other, format!("Encryption failed: {}", e))))))?;

        // Combine nonce and ciphertext
        let mut result = nonce_bytes.to_vec();
        result.extend(ciphertext);

        Ok(base64::Engine::encode(&base64::engine::general_purpose::STANDARD, result))
    }

    pub fn decrypt(&self, encrypted_data: &str) -> KubeResult<String> {
        let cipher = Aes256Gcm::new(&self.key);
        let data = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, encrypted_data)
            .map_err(|e| KubeError::Generic(KubeErrorWrapper(Box::new(std::io::Error::new(std::io::ErrorKind::Other, format!("Base64 decode failed: {}", e))))))?;

        if data.len() < 12 {
            return Err(KubeError::Generic(KubeErrorWrapper(Box::new(std::io::Error::new(std::io::ErrorKind::Other, "Invalid encrypted data")))));
        }

        let nonce = Nonce::try_from(&data[..12]).unwrap();
        let ciphertext = &data[12..];

        let plaintext = cipher.decrypt(&nonce, ciphertext)
            .map_err(|e| KubeError::Generic(KubeErrorWrapper(Box::new(std::io::Error::new(std::io::ErrorKind::Other, format!("Decryption failed: {}", e))))))?;

        String::from_utf8(plaintext)
            .map_err(|e| KubeError::Generic(KubeErrorWrapper(Box::new(std::io::Error::new(std::io::ErrorKind::Other, format!("UTF-8 conversion failed: {}", e))))))
    }
}

// Helper functions for base64 encoding/decoding
pub fn encode_secret_data(data: &str) -> String {
    use base64::{Engine as _, engine::general_purpose};
    general_purpose::STANDARD.encode(data)
}

pub fn decode_secret_data(data: &str) -> KubeResult<String> {
    use base64::{Engine as _, engine::general_purpose};
    general_purpose::STANDARD.decode(data)
        .map_err(|e| KubeError::Kube(KubeErrorWrapper(Box::new(std::io::Error::new(std::io::ErrorKind::Other, format!("Failed to decode base64: {}", e))))))
        .and_then(|bytes| {
            String::from_utf8(bytes)
                .map_err(|e| KubeError::Kube(KubeErrorWrapper(Box::new(std::io::Error::new(std::io::ErrorKind::Other, format!("Failed to convert to string: {}", e))))))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encode_decode_secret_data() {
        let original = "sensitive data";
        let encoded = encode_secret_data(original);
        let decoded = decode_secret_data(&encoded).unwrap();
        assert_eq!(original, decoded);
    }

    #[test]
    fn test_secret_encryption() {
        let key = [42u8; 32]; // Test key
        let encryption = SecretEncryption::new(&key);

        let plaintext = "secret message";
        let encrypted = encryption.encrypt(plaintext).unwrap();
        let decrypted = encryption.decrypt(&encrypted).unwrap();

        assert_eq!(plaintext, decrypted);
        assert_ne!(plaintext, encrypted); // Ensure it's actually encrypted
    }

    #[test]
    fn test_secret_encryption_invalid_key() {
        let key1 = [42u8; 32];
        let key2 = [43u8; 32];
        let encryption1 = SecretEncryption::new(&key1);
        let encryption2 = SecretEncryption::new(&key2);

        let plaintext = "secret message";
        let encrypted = encryption1.encrypt(plaintext).unwrap();

        // Should fail to decrypt with different key
        assert!(encryption2.decrypt(&encrypted).is_err());
    }
}

// Tauri commands

// ConfigMap commands
#[tauri::command]
pub async fn kube_list_configmaps(namespace: String) -> KubeResult<Vec<ConfigMap>> {
    info!("Listing ConfigMaps in namespace {}", namespace);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = Config::new(client);
    config.list_configmaps(&namespace).await
}

#[tauri::command]
pub async fn kube_get_configmap(namespace: String, name: String) -> KubeResult<ConfigMap> {
    info!("Getting ConfigMap {}/{}", namespace, name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = Config::new(client);
    config.get_configmap(&namespace, &name).await
}

#[tauri::command]
pub async fn kube_create_configmap(namespace: String, configmap: ConfigMap) -> KubeResult<ConfigMap> {
    info!("Creating ConfigMap in namespace {}", namespace);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = Config::new(client);
    config.create_configmap(&namespace, &configmap).await
}

#[tauri::command]
pub async fn kube_update_configmap(namespace: String, configmap: ConfigMap) -> KubeResult<ConfigMap> {
    info!("Updating ConfigMap in namespace {}", namespace);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = Config::new(client);
    config.update_configmap(&namespace, &configmap).await
}

#[tauri::command]
pub async fn kube_patch_configmap(namespace: String, name: String, patch: serde_json::Value) -> KubeResult<ConfigMap> {
    info!("Patching ConfigMap {}/{}", namespace, name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = Config::new(client);
    config.patch_configmap(&namespace, &name, patch).await
}

#[tauri::command]
pub async fn kube_delete_configmap(namespace: String, name: String) -> KubeResult<()> {
    info!("Deleting ConfigMap {}/{}", namespace, name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = Config::new(client);
    config.delete_configmap(&namespace, &name).await
}

// Secret commands
#[tauri::command]
pub async fn kube_list_secrets(namespace: String) -> KubeResult<Vec<Secret>> {
    info!("Listing Secrets in namespace {}", namespace);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = Config::new(client);
    config.list_secrets(&namespace).await
}

#[tauri::command]
pub async fn kube_get_secret(namespace: String, name: String) -> KubeResult<Secret> {
    info!("Getting Secret {}/{}", namespace, name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = Config::new(client);
    config.get_secret(&namespace, &name).await
}

#[tauri::command]
pub async fn kube_create_secret(namespace: String, secret: Secret) -> KubeResult<Secret> {
    info!("Creating Secret in namespace {}", namespace);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = Config::new(client);
    config.create_secret(&namespace, &secret).await
}

#[tauri::command]
pub async fn kube_update_secret(namespace: String, secret: Secret) -> KubeResult<Secret> {
    info!("Updating Secret in namespace {}", namespace);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = Config::new(client);
    config.update_secret(&namespace, &secret).await
}

#[tauri::command]
pub async fn kube_patch_secret(namespace: String, name: String, patch: serde_json::Value) -> KubeResult<Secret> {
    info!("Patching Secret {}/{}", namespace, name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = Config::new(client);
    config.patch_secret(&namespace, &name, patch).await
}

#[tauri::command]
pub async fn kube_delete_secret(namespace: String, name: String) -> KubeResult<()> {
    info!("Deleting Secret {}/{}", namespace, name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = Config::new(client);
    config.delete_secret(&namespace, &name).await
}

// PersistentVolume commands
#[tauri::command]
pub async fn kube_list_persistent_volumes() -> KubeResult<Vec<PersistentVolume>> {
    info!("Listing PersistentVolumes");

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = Config::new(client);
    config.list_persistent_volumes().await
}

#[tauri::command]
pub async fn kube_get_persistent_volume(name: String) -> KubeResult<PersistentVolume> {
    info!("Getting PersistentVolume {}", name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = Config::new(client);
    config.get_persistent_volume(&name).await
}

#[tauri::command]
pub async fn kube_create_persistent_volume(pv: PersistentVolume) -> KubeResult<PersistentVolume> {
    info!("Creating PersistentVolume");

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = Config::new(client);
    config.create_persistent_volume(&pv).await
}

#[tauri::command]
pub async fn kube_update_persistent_volume(pv: PersistentVolume) -> KubeResult<PersistentVolume> {
    info!("Updating PersistentVolume");

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = Config::new(client);
    config.update_persistent_volume(&pv).await
}

#[tauri::command]
pub async fn kube_patch_persistent_volume(name: String, patch: serde_json::Value) -> KubeResult<PersistentVolume> {
    info!("Patching PersistentVolume {}", name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = Config::new(client);
    config.patch_persistent_volume(&name, patch).await
}

#[tauri::command]
pub async fn kube_delete_persistent_volume(name: String) -> KubeResult<()> {
    info!("Deleting PersistentVolume {}", name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = Config::new(client);
    config.delete_persistent_volume(&name).await
}

// PersistentVolumeClaim commands
#[tauri::command]
pub async fn kube_list_persistent_volume_claims(namespace: String) -> KubeResult<Vec<PersistentVolumeClaim>> {
    info!("Listing PersistentVolumeClaims in namespace {}", namespace);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = Config::new(client);
    config.list_persistent_volume_claims(&namespace).await
}

#[tauri::command]
pub async fn kube_get_persistent_volume_claim(namespace: String, name: String) -> KubeResult<PersistentVolumeClaim> {
    info!("Getting PersistentVolumeClaim {}/{}", namespace, name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = Config::new(client);
    config.get_persistent_volume_claim(&namespace, &name).await
}

#[tauri::command]
pub async fn kube_create_persistent_volume_claim(namespace: String, pvc: PersistentVolumeClaim) -> KubeResult<PersistentVolumeClaim> {
    info!("Creating PersistentVolumeClaim in namespace {}", namespace);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = Config::new(client);
    config.create_persistent_volume_claim(&namespace, &pvc).await
}

#[tauri::command]
pub async fn kube_update_persistent_volume_claim(namespace: String, pvc: PersistentVolumeClaim) -> KubeResult<PersistentVolumeClaim> {
    info!("Updating PersistentVolumeClaim in namespace {}", namespace);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = Config::new(client);
    config.update_persistent_volume_claim(&namespace, &pvc).await
}

#[tauri::command]
pub async fn kube_patch_persistent_volume_claim(namespace: String, name: String, patch: serde_json::Value) -> KubeResult<PersistentVolumeClaim> {
    info!("Patching PersistentVolumeClaim {}/{}", namespace, name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = Config::new(client);
    config.patch_persistent_volume_claim(&namespace, &name, patch).await
}

#[tauri::command]
pub async fn kube_delete_persistent_volume_claim(namespace: String, name: String) -> KubeResult<()> {
    info!("Deleting PersistentVolumeClaim {}/{}", namespace, name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = Config::new(client);
    config.delete_persistent_volume_claim(&namespace, &name).await
}

// StorageClass commands
#[tauri::command]
pub async fn kube_list_storage_classes() -> KubeResult<Vec<StorageClass>> {
    info!("Listing StorageClasses");

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = Config::new(client);
    config.list_storage_classes().await
}

#[tauri::command]
pub async fn kube_get_storage_class(name: String) -> KubeResult<StorageClass> {
    info!("Getting StorageClass {}", name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = Config::new(client);
    config.get_storage_class(&name).await
}

#[tauri::command]
pub async fn kube_create_storage_class(sc: StorageClass) -> KubeResult<StorageClass> {
    info!("Creating StorageClass");

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = Config::new(client);
    config.create_storage_class(&sc).await
}

#[tauri::command]
pub async fn kube_update_storage_class(sc: StorageClass) -> KubeResult<StorageClass> {
    info!("Updating StorageClass");

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = Config::new(client);
    config.update_storage_class(&sc).await
}

#[tauri::command]
pub async fn kube_patch_storage_class(name: String, patch: serde_json::Value) -> KubeResult<StorageClass> {
    info!("Patching StorageClass {}", name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = Config::new(client);
    config.patch_storage_class(&name, patch).await
}

#[tauri::command]
pub async fn kube_delete_storage_class(name: String) -> KubeResult<()> {
    info!("Deleting StorageClass {}", name);

    let client = kube::Client::try_default().await.map_err(|e| {
        error!("Failed to create kube client: {}", e);
        KubeError::Kube(KubeErrorWrapper(Box::new(e)))
    })?;

    let config = Config::new(client);
    config.delete_storage_class(&name).await
}