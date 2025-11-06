import React from 'react';
import { Table, Column } from '@/components/ui/table';
import { useKubeStore } from '@/stores/kube';

// Define column configurations for different resource types
const getColumnsForResourceType = (resourceType: string): Column<any>[] => {
  switch (resourceType) {
    case 'kube_list_pods':
      return [
        { key: 'metadata.name', header: 'Name', render: (item) => item.metadata?.name || '-', sortable: true },
        { key: 'metadata.namespace', header: 'Namespace', render: (item) => item.metadata?.namespace || '-', sortable: true },
        { key: 'status.phase', header: 'Status', render: (item) => item.status?.phase || '-', sortable: true },
        { key: 'spec.nodeName', header: 'Node', render: (item) => item.spec?.nodeName || '-', sortable: true },
        { key: 'status.podIP', header: 'Pod IP', render: (item) => item.status?.podIP || '-' },
      ];

    case 'kube_list_deployments':
      return [
        { key: 'metadata.name', header: 'Name', render: (item) => item.metadata?.name || '-', sortable: true },
        { key: 'metadata.namespace', header: 'Namespace', render: (item) => item.metadata?.namespace || '-', sortable: true },
        { key: 'spec.replicas', header: 'Replicas', render: (item) => item.spec?.replicas || '-', sortable: true },
        { key: 'status.readyReplicas', header: 'Ready', render: (item) => item.status?.readyReplicas || '0' },
        { key: 'status.availableReplicas', header: 'Available', render: (item) => item.status?.availableReplicas || '0' },
      ];

    case 'kube_list_jobs':
      return [
        { key: 'metadata.name', header: 'Name', render: (item) => item.metadata?.name || '-', sortable: true },
        { key: 'metadata.namespace', header: 'Namespace', render: (item) => item.metadata?.namespace || '-', sortable: true },
        { key: 'status.active', header: 'Active', render: (item) => item.status?.active || '0' },
        { key: 'status.succeeded', header: 'Succeeded', render: (item) => item.status?.succeeded || '0' },
        { key: 'status.failed', header: 'Failed', render: (item) => item.status?.failed || '0' },
      ];

    case 'kube_list_cronjobs':
      return [
        { key: 'metadata.name', header: 'Name', render: (item) => item.metadata?.name || '-', sortable: true },
        { key: 'metadata.namespace', header: 'Namespace', render: (item) => item.metadata?.namespace || '-', sortable: true },
        { key: 'spec.schedule', header: 'Schedule', render: (item) => item.spec?.schedule || '-' },
        { key: 'status.lastScheduleTime', header: 'Last Schedule', render: (item) => item.status?.lastScheduleTime || '-' },
        { key: 'status.active', header: 'Active Jobs', render: (item) => item.status?.active?.length || '0' },
      ];

    case 'kube_list_daemonsets':
      return [
        { key: 'metadata.name', header: 'Name', render: (item) => item.metadata?.name || '-' },
        { key: 'metadata.namespace', header: 'Namespace', render: (item) => item.metadata?.namespace || '-' },
        { key: 'status.desiredNumberScheduled', header: 'Desired', render: (item) => item.status?.desiredNumberScheduled || '-' },
        { key: 'status.currentNumberScheduled', header: 'Current', render: (item) => item.status?.currentNumberScheduled || '-' },
        { key: 'status.numberReady', header: 'Ready', render: (item) => item.status?.numberReady || '-' },
      ];

    case 'kube_list_statefulsets':
      return [
        { key: 'metadata.name', header: 'Name', render: (item) => item.metadata?.name || '-' },
        { key: 'metadata.namespace', header: 'Namespace', render: (item) => item.metadata?.namespace || '-' },
        { key: 'spec.replicas', header: 'Replicas', render: (item) => item.spec?.replicas || '-' },
        { key: 'status.readyReplicas', header: 'Ready', render: (item) => item.status?.readyReplicas || '0' },
        { key: 'status.currentReplicas', header: 'Current', render: (item) => item.status?.currentReplicas || '0' },
      ];

    case 'kube_list_replicasets':
      return [
        { key: 'metadata.name', header: 'Name', render: (item) => item.metadata?.name || '-' },
        { key: 'metadata.namespace', header: 'Namespace', render: (item) => item.metadata?.namespace || '-' },
        { key: 'spec.replicas', header: 'Replicas', render: (item) => item.spec?.replicas || '-' },
        { key: 'status.readyReplicas', header: 'Ready', render: (item) => item.status?.readyReplicas || '0' },
        { key: 'status.availableReplicas', header: 'Available', render: (item) => item.status?.availableReplicas || '0' },
      ];

    case 'kube_list_services':
      return [
        { key: 'metadata.name', header: 'Name', render: (item) => item.metadata?.name || '-', sortable: true },
        { key: 'metadata.namespace', header: 'Namespace', render: (item) => item.metadata?.namespace || '-', sortable: true },
        { key: 'spec.type', header: 'Type', render: (item) => item.spec?.type || '-' },
        { key: 'spec.clusterIP', header: 'Cluster IP', render: (item) => item.spec?.clusterIP || '-' },
        { key: 'spec.ports', header: 'Ports', render: (item) => {
          const ports = item.spec?.ports;
          if (!ports || !Array.isArray(ports)) return '-';
          return ports.map((port: any) => `${port.port}/${port.protocol || 'TCP'}`).join(', ');
        }},
      ];

    case 'kube_list_ingresses':
      return [
        { key: 'metadata.name', header: 'Name', render: (item) => item.metadata?.name || '-', sortable: true },
        { key: 'metadata.namespace', header: 'Namespace', render: (item) => item.metadata?.namespace || '-', sortable: true },
        { key: 'spec.rules', header: 'Hosts', render: (item) => {
          const rules = item.spec?.rules;
          if (!rules || !Array.isArray(rules)) return '-';
          return rules.map((rule: any) => rule.host).filter(Boolean).join(', ');
        }},
        { key: 'status.loadBalancer', header: 'Load Balancer', render: (item) => {
          const lb = item.status?.loadBalancer?.ingress;
          if (!lb || !Array.isArray(lb)) return '-';
          return lb.map((ingress: any) => ingress.ip || ingress.hostname).filter(Boolean).join(', ');
        }},
      ];

    case 'kube_list_configmaps':
    case 'kube_list_secrets':
      return [
        { key: 'metadata.name', header: 'Name', render: (item) => item.metadata?.name || '-', sortable: true },
        { key: 'metadata.namespace', header: 'Namespace', render: (item) => item.metadata?.namespace || '-', sortable: true },
        { key: 'data', header: 'Keys', render: (item) => {
          const data = item.data || item.stringData;
          if (!data) return '-';
          return Object.keys(data).length;
        }},
      ];

    case 'kube_list_namespaces':
      return [
        { key: 'metadata.name', header: 'Name', render: (item) => item.metadata?.name || '-', sortable: true },
        { key: 'status.phase', header: 'Status', render: (item) => item.status?.phase || '-' },
      ];

    case 'kube_list_nodes':
      return [
        { key: 'metadata.name', header: 'Name', render: (item) => item.metadata?.name || '-' },
        { key: 'status.conditions', header: 'Status', render: (item) => {
          const conditions = item.status?.conditions;
          if (!conditions || !Array.isArray(conditions)) return '-';
          const readyCondition = conditions.find((c: any) => c.type === 'Ready');
          return readyCondition?.status === 'True' ? 'Ready' : 'Not Ready';
        }},
        { key: 'status.nodeInfo.kubeletVersion', header: 'Version', render: (item) => item.status?.nodeInfo?.kubeletVersion || '-' },
        { key: 'status.capacity.cpu', header: 'CPU', render: (item) => item.status?.capacity?.cpu || '-' },
        { key: 'status.capacity.memory', header: 'Memory', render: (item) => item.status?.capacity?.memory || '-' },
      ];

    default:
      // Generic columns for unknown resource types
      return [
        { key: 'metadata.name', header: 'Name', render: (item) => item.metadata?.name || '-' },
        { key: 'metadata.namespace', header: 'Namespace', render: (item) => item.metadata?.namespace || '-' },
        { key: 'kind', header: 'Kind', render: (item) => item.kind || '-' },
        { key: 'apiVersion', header: 'API Version', render: (item) => item.apiVersion || '-' },
      ];
  }
};

export function ResourceTable() {
  const { resources, loading, error, selectedResourceType } = useKubeStore();

  const columns = React.useMemo(() => {
    return getColumnsForResourceType(selectedResourceType || '');
  }, [selectedResourceType]);

  const emptyMessage = error ? `Error: ${error}` : "No resources found";

  // Enable virtualization for large datasets (>100 rows)
  const shouldVirtualize = (resources?.length || 0) > 50;

  return (
    <div className="mt-4">
      {/* <Table
        data={resources || []}
        columns={columns}
        loading={loading}
        emptyMessage={emptyMessage}
        virtualized={shouldVirtualize}
        height={shouldVirtualize ? 600 : undefined}
        className="border rounded-lg"
      /> */}
    </div>
  );
}