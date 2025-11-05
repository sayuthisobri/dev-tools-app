#![allow(dead_code)]

pub mod aws;
pub mod aws_s3;
pub mod dock_progress;
pub mod http;
pub mod kube;
pub mod kube_config;
pub mod kube_log;
pub mod request;
pub mod shell;
pub mod wsdl;

pub mod commands {
    use crate::errors::{APIError, ApiResult};
    pub use crate::services::aws::commands::*;
    pub use crate::services::aws_s3::commands::*;
    pub use crate::services::dock_progress::commands::*;
    pub use crate::services::http::commands::*;
    pub use crate::services::kube_config::commands::*;
    pub use crate::services::kube::resources::config::*;
    pub use crate::services::kube::resources::cluster::*;
    pub use crate::services::kube::resources::rbac::*;
    pub use crate::services::kube::resources::custom::*;
    pub use crate::services::kube::resources::pods::*;
    pub use crate::services::kube::resources::deployments::*;
    pub use crate::services::kube::resources::jobs::*;
    pub use crate::services::kube::resources::cronjobs::*;
    pub use crate::services::kube::resources::daemonsets::*;
    pub use crate::services::kube::resources::statefulsets::*;
    pub use crate::services::kube::resources::replicasets::*;
    pub use crate::services::kube::resources::horizontalpodautoscalers::*;
    pub use crate::services::kube::resources::poddisruptionbudgets::*;
    pub use crate::services::wsdl::commands::*;
    use std::env;
    use tauri::ipc::Invoke;
    use tauri::{command, generate_handler};

    #[command(async)]
    pub async fn env() -> ApiResult<Vec<String>> {
        log::info!("invoke env");
        let path_var = env::var("PATH").map_err(|e| {
            log::error!("Failed to get PATH environment variable: {}", e);
            APIError::General("Environment variable PATH not found".to_string())
        })?;
        let env_list: Vec<String> = path_var.split(':').map(String::from).collect();
        log::info!("env: {:?}", env_list);
        Ok(env_list)
    }

    pub fn setup_handler() -> fn(Invoke) -> bool {
        generate_handler![
            http_send_request,
            http_generate_soap_request,
            http_get_history,
            http_clear_history,
            http_get_environments,
            http_save_environment,
            http_delete_environment,
            load_kube_config,
            aws_profiles,
            aws_s3_buckets,
            aws_s3_objects,
            set_dock_progress,
            clear_dock,
            test_dock_progress,
            set_dock_badge,
            simulate_panic,
            clear_dock_badge,
            env,
            load_wsdl,
            list_services,
            list_operations,
            generate_soap_request,
            clear_wsdl_cache,
            invalidate_wsdl_cache,
            // ConfigMap commands
            kube_list_configmaps,
            kube_get_configmap,
            kube_create_configmap,
            kube_update_configmap,
            kube_patch_configmap,
            kube_delete_configmap,
            // Secret commands
            kube_list_secrets,
            kube_get_secret,
            kube_create_secret,
            kube_update_secret,
            kube_patch_secret,
            kube_delete_secret,
            // PersistentVolume commands
            kube_list_persistent_volumes,
            kube_get_persistent_volume,
            kube_create_persistent_volume,
            kube_update_persistent_volume,
            kube_patch_persistent_volume,
            kube_delete_persistent_volume,
            // PersistentVolumeClaim commands
            kube_list_persistent_volume_claims,
            kube_get_persistent_volume_claim,
            kube_create_persistent_volume_claim,
            kube_update_persistent_volume_claim,
            kube_patch_persistent_volume_claim,
            kube_delete_persistent_volume_claim,
            // StorageClass commands
            kube_list_storage_classes,
            kube_get_storage_class,
            kube_create_storage_class,
            kube_update_storage_class,
            kube_patch_storage_class,
            kube_delete_storage_class,
            // Namespace commands
            kube_list_namespaces,
            kube_get_namespace,
            kube_create_namespace,
            kube_update_namespace,
            kube_patch_namespace,
            kube_delete_namespace,
            // Node commands
            kube_list_nodes,
            kube_get_node,
            kube_update_node,
            kube_patch_node,
            // Event commands
            kube_list_events,
            kube_get_event,
            kube_create_event,
            kube_update_event,
            kube_patch_event,
            kube_delete_event,
            kube_stream_events,
            // ComponentStatus commands
            kube_list_component_statuses,
            kube_get_component_status,
            kube_get_cluster_health,
            // ServiceAccount commands
            kube_list_service_accounts,
            kube_get_service_account,
            kube_create_service_account,
            kube_update_service_account,
            kube_patch_service_account,
            kube_delete_service_account,
            // Role commands
            kube_list_roles,
            kube_get_role,
            kube_create_role,
            kube_update_role,
            kube_patch_role,
            kube_delete_role,
            // RoleBinding commands
            kube_list_role_bindings,
            kube_get_role_binding,
            kube_create_role_binding,
            kube_update_role_binding,
            kube_patch_role_binding,
            kube_delete_role_binding,
            // ClusterRole commands
            kube_list_cluster_roles,
            kube_get_cluster_role,
            kube_create_cluster_role,
            kube_update_cluster_role,
            kube_patch_cluster_role,
            kube_delete_cluster_role,
            // ClusterRoleBinding commands
            kube_list_cluster_role_bindings,
            kube_get_cluster_role_binding,
            kube_create_cluster_role_binding,
            kube_update_cluster_role_binding,
            kube_patch_cluster_role_binding,
            kube_delete_cluster_role_binding,
            // CustomResourceDefinition commands
            kube_list_custom_resource_definitions,
            kube_get_custom_resource_definition,
            kube_create_custom_resource_definition,
            kube_update_custom_resource_definition,
            kube_patch_custom_resource_definition,
            kube_delete_custom_resource_definition,
            // Custom Resource commands
            kube_list_custom_resources,
            kube_get_custom_resource,
            kube_create_custom_resource,
            kube_update_custom_resource,
            kube_patch_custom_resource,
            kube_delete_custom_resource,
            // Pod commands
            kube_list_pods,
            kube_get_pod,
            kube_create_pod,
            kube_update_pod,
            kube_patch_pod,
            kube_delete_pod,
            kube_get_pod_logs,
            kube_exec_in_pod,
            kube_scale_pod,
            // Deployment commands
            kube_list_deployments,
            kube_get_deployment,
            kube_create_deployment,
            kube_update_deployment,
            kube_patch_deployment,
            kube_delete_deployment,
            kube_scale_deployment,
            // Job commands
            kube_list_jobs,
            kube_get_job,
            kube_create_job,
            kube_update_job,
            kube_patch_job,
            kube_delete_job,
            kube_scale_job,
            // CronJob commands
            kube_list_cronjobs,
            kube_get_cronjob,
            kube_create_cronjob,
            kube_update_cronjob,
            kube_patch_cronjob,
            kube_delete_cronjob,
            kube_update_cronjob_schedule,
            // DaemonSet commands
            kube_list_daemonsets,
            kube_get_daemonset,
            kube_create_daemonset,
            kube_update_daemonset,
            kube_patch_daemonset,
            kube_delete_daemonset,
            // StatefulSet commands
            kube_list_statefulsets,
            kube_get_statefulset,
            kube_create_statefulset,
            kube_update_statefulset,
            kube_patch_statefulset,
            kube_delete_statefulset,
            kube_scale_statefulset,
            // ReplicaSet commands
            kube_list_replicasets,
            kube_get_replicaset,
            kube_create_replicaset,
            kube_update_replicaset,
            kube_patch_replicaset,
            kube_delete_replicaset,
            kube_scale_replicaset,
            // HorizontalPodAutoscaler commands
            kube_list_horizontalpodautoscalers,
            kube_get_horizontalpodautoscaler,
            kube_create_horizontalpodautoscaler,
            kube_update_horizontalpodautoscaler,
            kube_patch_horizontalpodautoscaler,
            kube_delete_horizontalpodautoscaler,
            kube_update_hpa_scaling,
            // PodDisruptionBudget commands
            kube_list_poddisruptionbudgets,
            kube_get_poddisruptionbudget,
            kube_create_poddisruptionbudget,
            kube_update_poddisruptionbudget,
            kube_patch_poddisruptionbudget,
            kube_delete_poddisruptionbudget,
            kube_update_pdb_disruption,
            // Job commands
            kube_list_jobs,
            kube_get_job,
            kube_create_job,
            kube_update_job,
            kube_patch_job,
            kube_delete_job,
            kube_scale_job,
            // CronJob commands
            kube_list_cronjobs,
            kube_get_cronjob,
            kube_create_cronjob,
            kube_update_cronjob,
            kube_patch_cronjob,
            kube_delete_cronjob,
            kube_update_cronjob_schedule,
            // DaemonSet commands
            kube_list_daemonsets,
            kube_get_daemonset,
            kube_create_daemonset,
            kube_update_daemonset,
            kube_patch_daemonset,
            kube_delete_daemonset,
            // StatefulSet commands
            kube_list_statefulsets,
            kube_get_statefulset,
            kube_create_statefulset,
            kube_update_statefulset,
            kube_patch_statefulset,
            kube_delete_statefulset,
            kube_scale_statefulset,
            // ReplicaSet commands
            kube_list_replicasets,
            kube_get_replicaset,
            kube_create_replicaset,
            kube_update_replicaset,
            kube_patch_replicaset,
            kube_delete_replicaset,
            kube_scale_replicaset,
            // HorizontalPodAutoscaler commands
            kube_list_horizontalpodautoscalers,
            kube_get_horizontalpodautoscaler,
            kube_create_horizontalpodautoscaler,
            kube_update_horizontalpodautoscaler,
            kube_patch_horizontalpodautoscaler,
            kube_delete_horizontalpodautoscaler,
            kube_update_hpa_scaling,
            // PodDisruptionBudget commands
            kube_list_poddisruptionbudgets,
            kube_get_poddisruptionbudget,
            kube_create_poddisruptionbudget,
            kube_update_poddisruptionbudget,
            kube_patch_poddisruptionbudget,
            kube_delete_poddisruptionbudget,
            kube_update_pdb_disruption,
            // Metrics commands
            kube_get_metrics,
            kube_get_cluster_metrics,
        ]
    }
}
