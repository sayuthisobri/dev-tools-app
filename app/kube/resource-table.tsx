'use client';

import React, { useRef } from "react";
import { DataTable, DataTableColumn, DataTableRef } from "@/components/ui/data-table";
import { useKubeStore } from "@/stores/kube";

// Define column configurations for different resource types
const getColumnsForResourceType = (
  resourceType: string
): DataTableColumn<any>[] => {
  switch (resourceType) {
    case "kube_list_pods":
      return [
        { accessorKey: "metadata.name", header: "Name", enableSorting: true },
        {
          accessorKey: "metadata.namespace",
          header: "Namespace",
          enableSorting: true,
        },
        { accessorKey: "status.phase", header: "Status", enableSorting: true },
        { accessorKey: "spec.nodeName", header: "Node", enableSorting: true },
        { accessorKey: "status.podIP", header: "Pod IP" },
      ];

    case "kube_list_deployments":
      return [
        { accessorKey: "metadata.name", header: "Name", enableSorting: true },
        {
          accessorKey: "metadata.namespace",
          header: "Namespace",
          enableSorting: true,
        },
        {
          accessorKey: "spec.replicas",
          header: "Replicas",
          enableSorting: true,
        },
        { accessorKey: "status.readyReplicas", header: "Ready" },
        { accessorKey: "status.availableReplicas", header: "Available" },
      ];

    case "kube_list_jobs":
      return [
        { accessorKey: "metadata.name", header: "Name", enableSorting: true },
        {
          accessorKey: "metadata.namespace",
          header: "Namespace",
          enableSorting: true,
        },
        { accessorKey: "status.active", header: "Active" },
        { accessorKey: "status.succeeded", header: "Succeeded" },
        { accessorKey: "status.failed", header: "Failed" },
      ];

    case "kube_list_cronjobs":
      return [
        { accessorKey: "metadata.name", header: "Name", enableSorting: true },
        {
          accessorKey: "metadata.namespace",
          header: "Namespace",
          enableSorting: true,
        },
        { accessorKey: "spec.schedule", header: "Schedule" },
        { accessorKey: "status.lastScheduleTime", header: "Last Schedule" },
        { accessorKey: "status.active", header: "Active Jobs" },
      ];

    case "kube_list_daemonsets":
      return [
        { accessorKey: "metadata.name", header: "Name" },
        { accessorKey: "metadata.namespace", header: "Namespace" },
        { accessorKey: "status.desiredNumberScheduled", header: "Desired" },
        { accessorKey: "status.currentNumberScheduled", header: "Current" },
        { accessorKey: "status.numberReady", header: "Ready" },
      ];

    case "kube_list_statefulsets":
      return [
        { accessorKey: "metadata.name", header: "Name" },
        { accessorKey: "metadata.namespace", header: "Namespace" },
        { accessorKey: "spec.replicas", header: "Replicas" },
        { accessorKey: "status.readyReplicas", header: "Ready" },
        { accessorKey: "status.currentReplicas", header: "Current" },
      ];

    case "kube_list_replicasets":
      return [
        { accessorKey: "metadata.name", header: "Name" },
        { accessorKey: "metadata.namespace", header: "Namespace" },
        { accessorKey: "spec.replicas", header: "Replicas" },
        { accessorKey: "status.readyReplicas", header: "Ready" },
        { accessorKey: "status.availableReplicas", header: "Available" },
      ];

    case "kube_list_services":
      return [
        { accessorKey: "metadata.name", header: "Name", enableSorting: true },
        {
          accessorKey: "metadata.namespace",
          header: "Namespace",
          enableSorting: true,
        },
        { accessorKey: "spec.type", header: "Type" },
        { accessorKey: "spec.clusterIP", header: "Cluster IP" },
        {
          accessorKey: "spec.ports",
          header: "Ports",
          cell: ({ row }) => {
            const ports = row.spec?.ports;
            if (!ports || !Array.isArray(ports)) return "-";
            return ports
              .map((port: any) => `${port.port}/${port.protocol || "TCP"}`)
              .join(", ");
          },
        },
      ];

    case "kube_list_ingresses":
      return [
        { accessorKey: "metadata.name", header: "Name", enableSorting: true },
        {
          accessorKey: "metadata.namespace",
          header: "Namespace",
          enableSorting: true,
        },
        {
          accessorKey: "spec.rules",
          header: "Hosts",
          cell: ({ row }) => {
            const rules = row.spec?.rules;
            if (!rules || !Array.isArray(rules)) return "-";
            return rules
              .map((rule: any) => rule.host)
              .filter(Boolean)
              .join(", ");
          },
        },
        {
          accessorKey: "status.loadBalancer",
          header: "Load Balancer",
          cell: ({ row }) => {
            const lb = row.status?.loadBalancer?.ingress;
            if (!lb || !Array.isArray(lb)) return "-";
            return lb
              .map((ingress: any) => ingress.ip || ingress.hostname)
              .filter(Boolean)
              .join(", ");
          },
        },
      ];

    case "kube_list_configmaps":
    case "kube_list_secrets":
      return [
        { accessorKey: "metadata.name", header: "Name", enableSorting: true },
        {
          accessorKey: "metadata.namespace",
          header: "Namespace",
          enableSorting: true,
        },
        {
          accessorKey: "data",
          header: "Keys",
          cell: ({ row }) => {
            const data = row.data || row.stringData;
            if (!data) return "-";
            return Object.keys(data).length;
          },
        },
      ];

    case "kube_list_namespaces":
      return [
        { accessorKey: "metadata.name", header: "Name", enableSorting: true },
        { accessorKey: "status.phase", header: "Status" },
      ];

    case "kube_list_nodes":
      return [
        { accessorKey: "metadata.name", header: "Name" },
        {
          accessorKey: "status.conditions",
          header: "Status",
          cell: ({ row }) => {
            const conditions = row.status?.conditions;
            if (!conditions || !Array.isArray(conditions)) return "-";
            const readyCondition = conditions.find(
              (c: any) => c.type === "Ready"
            );
            return readyCondition?.status === "True" ? "Ready" : "Not Ready";
          },
        },
        { accessorKey: "status.nodeInfo.kubeletVersion", header: "Version" },
        { accessorKey: "status.capacity.cpu", header: "CPU" },
        { accessorKey: "status.capacity.memory", header: "Memory" },
      ];

    default:
      // Generic columns for unknown resource types
      return [
        { accessorKey: "metadata.name", header: "Name" },
        { accessorKey: "metadata.namespace", header: "Namespace" },
        { accessorKey: "kind", header: "Kind" },
        { accessorKey: "apiVersion", header: "API Version" },
      ];
  }
};

export function ResourceTable() {
  const { resources, loading, error, selectedResourceType } = useKubeStore();
  const dataTableRef = useRef<DataTableRef>(null);

  const columns = React.useMemo(() => {
    return getColumnsForResourceType(selectedResourceType || "");
  }, [selectedResourceType]);

  const emptyMessage = error ? `Error: ${error}` : "No resources found";

  const shouldVirtualize = (resources?.length || 0) > 50;

  // Handle '/' key to focus search
  React.useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === '/' && !event.ctrlKey && !event.metaKey && !event.altKey) {
        event.preventDefault();
        dataTableRef.current?.focusSearch();
      }
    };

    document.addEventListener('keydown', handleKeyDown);
    return () => {
      document.removeEventListener('keydown', handleKeyDown);
    };
  }, []);

  return (
    <div className="flex-1 flex flex-col h-full min-h-0">
      <DataTable
        ref={dataTableRef}
        data={resources || []}
        columns={columns}
        loading={loading}
        emptyMessage={emptyMessage}
        enableVirtualization={shouldVirtualize}
        virtualRowHeight={40}
        enableRowSelection={true}
        enableColumnVisibility={true}
        enableGlobalSearch={true}
        // enableColumnFilters={true}
        enableSorting={true}
        enablePagination={false}
        pageSizeOptions={[50, 100, 500, 1000]}
        defaultPageSize={100}
        stickyHeader={true}
        // title={
        //   selectedResourceType
        //     ? `${selectedResourceType
        //         .replace("kube_list_", "")
        //         .replace("_", " ").replace(/\b\w/g, (c) => c.toUpperCase())}`
        //     : "Resources"
        // }
        // maxHeight="calc(100vh - 500px)" // Dynamic height calculation
        // maxHeight="100%" // Dynamic height calculation
        className="flex-1 flex flex-col h-full"
        onRowClick={(row) => {
          console.log("Row clicked:", row);
          // Add row click functionality here
        }}
        onSelectionChange={(selectedRows) => {
          console.log("Selection changed:", selectedRows);
          // Add selection change functionality here
        }}
        onExport={(format) => {
          console.log("Export requested:", format);
          // Add custom export functionality here
        }}
      />
    </div>
  );
}
