import React from 'react';
import { Combobox } from '@/components/ui/combobox';
import { useKubeStore } from '@/stores/kube';
import { toast } from 'sonner';

export function ResourceTypeDropdown() {
  const { selectedResourceType, setSelectedResourceType } = useKubeStore();

  const resourceTypes = [
    { value: 'kube_list_pods', label: 'Pods' },
    { value: 'kube_list_deployments', label: 'Deployments' },
    { value: 'kube_list_jobs', label: 'Jobs' },
    { value: 'kube_list_cronjobs', label: 'CronJobs' },
    { value: 'kube_list_daemonsets', label: 'DaemonSets' },
    { value: 'kube_list_statefulsets', label: 'StatefulSets' },
    { value: 'kube_list_replicasets', label: 'ReplicaSets' },
    { value: 'kube_list_services', label: 'Services' },
    { value: 'kube_list_ingresses', label: 'Ingresses' },
    { value: 'kube_list_network_policies', label: 'NetworkPolicies' },
    { value: 'kube_list_configmaps', label: 'ConfigMaps' },
    { value: 'kube_list_secrets', label: 'Secrets' },
    { value: 'kube_list_persistent_volumes', label: 'PersistentVolumes' },
    { value: 'kube_list_persistent_volume_claims', label: 'PersistentVolumeClaims' },
    { value: 'kube_list_storage_classes', label: 'StorageClasses' },
    { value: 'kube_list_service_accounts', label: 'ServiceAccounts' },
    { value: 'kube_list_roles', label: 'Roles' },
    { value: 'kube_list_role_bindings', label: 'RoleBindings' },
    { value: 'kube_list_cluster_roles', label: 'ClusterRoles' },
    { value: 'kube_list_cluster_role_bindings', label: 'ClusterRoleBindings' },
    { value: 'kube_list_namespaces', label: 'Namespaces' },
    { value: 'kube_list_nodes', label: 'Nodes' },
    { value: 'kube_list_events', label: 'Events' },
    { value: 'kube_list_component_statuses', label: 'ComponentStatuses' },
    { value: 'kube_list_horizontalpodautoscalers', label: 'HorizontalPodAutoscalers' },
    { value: 'kube_list_poddisruptionbudgets', label: 'PodDisruptionBudgets' },
    { value: 'kube_list_custom_resource_definitions', label: 'CustomResourceDefinitions' },
    { value: 'kube_list_custom_resources', label: 'Custom Resources' },
  ];

  return (
    <Combobox
      data={resourceTypes}
      value={selectedResourceType}
      placeholder="Select Resource Type"
      onChange={(id, value) => {
        setSelectedResourceType?.(value);
        toast.success(`Selected resource type: ${resourceTypes.find((rt) => rt.value === value)?.label}`);
      }}
    />
  );
}