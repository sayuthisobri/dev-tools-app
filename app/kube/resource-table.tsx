"use client";

import React, { useRef } from "react";
import {
  DataTable,
  DataTableColumn,
  DataTableRef,
} from "@/components/ui/data-table";
import { useKubeStore } from "@/stores/kube";

// Define column configurations for different resource types
const getColumnsForResourceType = (
  resourceType: string
): DataTableColumn[] => {
  switch (resourceType) {
    case "kube_list_pods":
      return [
        { id: "metadata.name", header: "Name" },
        {
          id: "metadata.namespace",
          header: "Namespace",
        },
        { id: "status.phase", header: "Status" },
        { id: "spec.nodeName", header: "Node" },
        { id: "status.podIP", header: "Pod IP" },
      ];

    case "kube_list_deployments":
      return [
        {
          id: "metadata.name",
          header: "Name",
        },
        {
          id: "metadata.namespace",
          header: "Namespace",
        },
        {
          id: "spec.replicas",
          header: "Replicas",
          width: 80,
        },
        { id: "status.readyReplicas", header: "Ready",
          width: 80, },
        { id: "status.availableReplicas", header: "Available",
          width: 80, },
        { id: "spec.template.spec.containers[0].image", header: "Image", width:400 },
      ];

    case "kube_list_jobs":
      return [
        { id: "metadata.name", header: "Name" },
        {
          id: "metadata.namespace",
          header: "Namespace",
        },
        { id: "status.active", header: "Active" },
        { id: "status.succeeded", header: "Succeeded" },
        { id: "status.failed", header: "Failed" },
      ];

    case "kube_list_cronjobs":
      return [
        { id: "metadata.name", header: "Name" },
        {
          id: "metadata.namespace",
          header: "Namespace",
        },
        { id: "spec.schedule", header: "Schedule" },
        { id: "status.lastScheduleTime", header: "Last Schedule" },
        { id: "status.active", header: "Active Jobs" },
      ];

    case "kube_list_daemonsets":
      return [
        { id: "metadata.name", header: "Name" },
        { id: "metadata.namespace", header: "Namespace" },
        { id: "status.desiredNumberScheduled", header: "Desired" },
        { id: "status.currentNumberScheduled", header: "Current" },
        { id: "status.numberReady", header: "Ready" },
      ];

    case "kube_list_statefulsets":
      return [
        { id: "metadata.name", header: "Name" },
        { id: "metadata.namespace", header: "Namespace" },
        { id: "spec.replicas", header: "Replicas" },
        { id: "status.readyReplicas", header: "Ready" },
        { id: "status.currentReplicas", header: "Current" },
      ];

    case "kube_list_replicasets":
      return [
        { id: "metadata.name", header: "Name" },
        { id: "metadata.namespace", header: "Namespace" },
        { id: "spec.replicas", header: "Replicas" },
        { id: "status.readyReplicas", header: "Ready" },
        { id: "status.availableReplicas", header: "Available" },
      ];

    case "kube_list_services":
      return [
        { id: "metadata.name", header: "Name" },
        {
          id: "metadata.namespace",
          header: "Namespace",
        },
        { id: "spec.type", header: "Type" },
        { id: "spec.clusterIP", header: "Cluster IP" },
        {
          id: "spec.ports",
          header: "Ports",
          template: (value) => {
            return (value || []).map((port: any) => `${port.port}/${port.protocol || "TCP"}`).join(", ");
          },
        },
      ];

    case "kube_list_ingresses":
      return [
        { id: "metadata.name", header: "Name" },
        {
          id: "metadata.namespace",
          header: "Namespace",
        },
        {
          id: "spec.rules",
          header: "Hosts",
        },
        {
          id: "status.loadBalancer",
          header: "Load Balancer",
        },
      ];

    case "kube_list_configmaps":
    case "kube_list_secrets":
      return [
        { id: "metadata.name", header: "Name" },
        {
          id: "metadata.namespace",
          header: "Namespace",
        },
        {
          id: "data",
          header: "Keys",
        },
      ];

    case "kube_list_namespaces":
      return [
        { id: "metadata.name", header: "Name" },
        { id: "status.phase", header: "Status" },
      ];

    case "kube_list_nodes":
      return [
        { id: "metadata.name", header: "Name" },
        {
          id: "status.conditions",
          header: "Status",
        },
        { id: "status.nodeInfo.kubeletVersion", header: "Version" },
        { id: "status.capacity.cpu", header: "CPU" },
        { id: "status.capacity.memory", header: "Memory" },
      ];

    default:
      // Generic columns for unknown resource types
      return [
        { id: "metadata.name", header: "Name" },
        { id: "metadata.namespace", header: "Namespace" },
        { id: "kind", header: "Kind" },
        { id: "apiVersion", header: "API Version" },
      ];
  }
};

// Helper function to get nested value from object
const getNestedValue = (obj: any, path: any) => {
  return String(path)
    .split(/\.|__/)
    .reduce((current, key) => current?.[key], obj);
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
  // React.useEffect(() => {
  //   const handleKeyDown = (event: KeyboardEvent) => {
  //     console.log("Key down event", { key: event.key });
  //     if (
  //       event.key === "/"
  //     ) {
  //       event.preventDefault();
  //       // dataTableRef.current?.focusSearch();
  //       console.log("Focus search triggered", {
  //         meta: event.metaKey,
  //         ctrl: event.ctrlKey,
  //         alt: event.altKey,
  //         shift: event.shiftKey,
  //       });
  //     }
  //   };

  //   document.addEventListener("keydown", handleKeyDown);
  //   return () => {
  //     document.removeEventListener("keydown", handleKeyDown);
  //   };
  // }, []);

  return (
    <DataTable
      ref={dataTableRef}
      data={resources || []}
      columns={columns}
      loading={loading}
      emptyMessage={emptyMessage}
      className="flex-1 flex flex-col h-full"
      onExport={(format) => {
        console.log("Export requested:", format);
        // Add custom export functionality here
      }}
    />
  );
}
