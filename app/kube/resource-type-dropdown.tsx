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
    { value: 'kube_list_services', label: 'Services' },
    { value: 'kube_list_configmaps', label: 'ConfigMaps' },
    { value: 'kube_list_secrets', label: 'Secrets' },
    { value: 'kube_list_ingresses', label: 'Ingresses' },
    { value: 'kube_list_persistentvolumes', label: 'PersistentVolumes' },
    { value: 'kube_list_persistentvolumeclaims', label: 'PersistentVolumeClaims' },
    { value: 'kube_list_namespaces', label: 'Namespaces' },
  ];

  return (
    <div>
      <Combobox
        data={resourceTypes}
        value={selectedResourceType}
        placeholder="Select Resource Type"
        onChange={(id, value) => {
          setSelectedResourceType?.(value || '');
          toast.success(`Selected resource type: ${resourceTypes.find((rt) => rt.value === value)?.label}`);
        }}
      />
    </div>
  );
}