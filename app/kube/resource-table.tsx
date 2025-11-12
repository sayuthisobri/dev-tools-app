"use client";

import React, { useRef } from "react";
import {
  DataTable,
  DataTableColumn,
  DataTableRef,
} from "@/components/ui/data-table";
import { useKubeStore } from "@/stores/kube";
import { add, get, merge, round } from "lodash";
import { useKubeDataStore } from "@/stores/kube-data";
import { DateTime, Duration } from "luxon";
import humanizeDuration from "humanize-duration";

const shortHumanizer = humanizeDuration.humanizer({
  language: "short",
  languages: {
    short: {
      y: () => "y",
      mo: () => "mo",
      w: () => "w",
      d: () => "d",
      h: () => "h",
      m: () => "m",
      s: () => "s",
      ms: () => "ms",
    },
  },
});
import { ICellProps } from "@svar-ui/react-grid";
import {
  Tooltip,
  TooltipTrigger,
  TooltipContent,
} from "@/components/ui/tooltip";
import { useCommandStore } from "@/stores/command";
import { YamlEditorDialog } from "@/components/ui/yaml-editor-dialog";

export type ResourceType =
  | "pods"
  | "deployments"
  | "jobs"
  | "cronjobs"
  | "daemonsets"
  | "statefulsets"
  | "replicasets"
  | "services"
  | "ingresses"
  | "configmaps"
  | "secrets"
  | "namespaces"
  | "nodes";

export const allResourceTypes: { value: ResourceType; label: string }[] = [
  { value: "deployments", label: "Deployments" },
  { value: "pods", label: "Pods" },
  { value: "jobs", label: "Jobs" },
  { value: "cronjobs", label: "CronJobs" },
  { value: "daemonsets", label: "DaemonSets" },
  { value: "statefulsets", label: "StatefulSets" },
  { value: "replicasets", label: "ReplicaSets" },
  { value: "services", label: "Services" },
  { value: "ingresses", label: "Ingresses" },
  { value: "configmaps", label: "ConfigMaps" },
  { value: "secrets", label: "Secrets" },
  { value: "namespaces", label: "Namespaces" },
  { value: "nodes", label: "Nodes" },
];

// Define column configurations for different resource types
const getColumnsForResourceType = (
  resourceType?: ResourceType
): DataTableColumn[] => {
  function calculateBytes(v: string) {
    return Buffer.from(v, "utf8").length;
  }
  const dtColumn: (
    base: DataTableColumn,
    { invertValue }?: { invertValue?: boolean }
  ) => DataTableColumn = (base, { invertValue = false } = {}) => ({
    ...base,
    width: 150,
    cell: ({ row, column }: ICellProps) => {
      const v = get(row, column.id!);
      const ms = DateTime.fromISO(v).diffNow().negate().as("milliseconds");
      const ageText =
        shortHumanizer(ms, {
          largest: 3,
          round: true,
          spacer: "",
          delimiter: " ",
          units: ["y", "mo", "w", "d", "h", "m", "s"],
        }) + " ago";
      const fullDate = DateTime.fromISO(v).toLocaleString({
        timeStyle: "medium",
        dateStyle: "short",
      });
      return (
        <Tooltip>
          <TooltipTrigger asChild>
            <span className="cursor-pointer text-xs font-medium">
              {invertValue ? ageText : fullDate}
            </span>
          </TooltipTrigger>
          <TooltipContent>{invertValue ? fullDate : ageText}</TooltipContent>
        </Tooltip>
      );
    },
  });
  switch (resourceType) {
    case "pods":
      return [
        { id: "metadata.name", header: "Name", width: 300 },
        {
          id: "metadata.namespace",
          header: "Namespace",
          hidden: true,
        },
        {
          header: "Service Account",
          id: "spec.serviceAccount",
          width: 180,
          hidden: true,
        },
        { id: "status.phase", header: "Status", width: 90 },
        dtColumn({ id: "metadata.creationTimestamp", header: "Created At" }),
        dtColumn({ id: "status.startTime", header: "Start At" }),

        // {
        //   id: "status.startTime",
        //   header: "Start At",
        //   width: 180,
        //   cell: ({ row, column }: ICellProps) => (
        //     <b>{column?.template!(get(row, column.id!), row, column)}</b>
        //   ),
        //   template: (v) => {
        //     return DateTime.fromISO(v).toLocaleString({
        //       timeStyle: "medium",
        //       dateStyle: "short",
        //     });
        //   },
        // },
        { id: "status.podIP", header: "Pod IP", width: 130 },
        { id: "spec.nodeName", header: "Node", width: 420, hidden: true },
        { id: "spec.containers[0].image", header: "Image", width: 550 },
      ];

    case "deployments":
      return [
        {
          id: "metadata.name",
          header: "Name",
          width: 200,
        },
        {
          id: "metadata.namespace",
          header: "Namespace",
          hidden: true,
        },
        { id: "status.readyReplicas", header: "Ready", width: 80 },
        {
          id: "spec.replicas",
          header: "Replicas",
          width: 80,
        },
        { id: "status.availableReplicas", header: "Available", width: 80 },
        {
          id: "spec.template.spec.containers[0].image",
          header: "Image",
          width: 400,
          autoWidth: "data",
        },
      ];

    case "jobs":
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

    case "cronjobs":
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

    case "daemonsets":
      return [
        { id: "metadata.name", header: "Name" },
        { id: "metadata.namespace", header: "Namespace" },
        { id: "status.desiredNumberScheduled", header: "Desired" },
        { id: "status.currentNumberScheduled", header: "Current" },
        { id: "status.numberReady", header: "Ready" },
      ];

    case "statefulsets":
      return [
        { id: "metadata.name", header: "Name" },
        { id: "metadata.namespace", header: "Namespace" },
        { id: "spec.replicas", header: "Replicas" },
        { id: "status.readyReplicas", header: "Ready" },
        { id: "status.currentReplicas", header: "Current" },
      ];

    case "replicasets":
      return [
        { id: "metadata.name", header: "Name" },
        { id: "metadata.namespace", header: "Namespace" },
        { id: "spec.replicas", header: "Replicas" },
        { id: "status.readyReplicas", header: "Ready" },
        { id: "status.availableReplicas", header: "Available" },
      ];

    case "services":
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
            return (value || [])
              .map((port: any) => `${port.port}/${port.protocol || "TCP"}`)
              .join(", ");
          },
        },
      ];

    case "ingresses":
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

    case "configmaps":
    case "secrets":
      return [
        { id: "metadata.name", header: "Name", width: 300 },
        {
          id: "metadata.namespace",
          header: "Namespace",
        },
        {
          id: "data",
          header: "Keys",
          cell: ({ row, column }: ICellProps) => {
            const value = get(row, column.id!);
            const keys = Object.keys(value || {});
            return (
              <div className="flex flex-wrap gap-1">
                {keys.map((key) => {
                  let content = value[key];
                  if (resourceType === "secrets") {
                    try {
                      content = atob(content);
                    } catch {
                      // keep as is if not base64
                    }
                  }
                  return (
                    <Tooltip key={key}>
                      <TooltipTrigger asChild>
                        <span className="inline-flex items-center px-2 py-1 rounded-full text-xs font-medium font-mono bg-blue-100 text-blue-800 cursor-pointer">
                          {key}{" "}
                          <span className="font-sans font-thin text-xs text-gray-500/50 ml-2">
                            {calculateBytes(value[key])}bytes
                          </span>
                        </span>
                      </TooltipTrigger>
                      <TooltipContent>
                        <pre className="whitespace-break-spaces max-w-screen-md break-all">
                          {content}
                        </pre>
                      </TooltipContent>
                    </Tooltip>
                  );
                })}
              </div>
            );
          },
          width: 500,
          autoWidth: "data",
        },
      ];

    case "namespaces":
      return [
        { id: "metadata.name", header: "Name" },
        { id: "status.phase", header: "Status" },
      ];

    case "nodes":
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

export function ResourceTable() {
  const { loading, resourceConfig, setResourceConfig, selectedResourceType } =
    useKubeStore();
  const { resources } = useKubeDataStore();
  const { addGroup, removeGroup, setOpen } = useCommandStore();
  const dataTableRef = useRef<DataTableRef>(null);
  const [yamlDialogOpen, setYamlDialogOpen] = React.useState(false);
  const [yamlDialogParams, setYamlDialogParams] = React.useState<{
    resourceType: string;
    resourceName: string;
    namespace?: string;
    readOnly?: boolean;
  } | null>(null);
  const columns = React.useMemo(() => {
    return getColumnsForResourceType(
      (selectedResourceType as ResourceType) ?? undefined
    ).map((col) => {
      if (col.id) {
        const colConfig = get(
          resourceConfig,
          `${selectedResourceType}.columns['${col.id}']`,
          {}
        );
        return merge(col, colConfig);
      }
      return col;
    });
  }, [selectedResourceType]);

  // Handle '/' key to focus search
  React.useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      // console.log("Key down event", { key: event.key });
      if (event.key === "/") {
        if (
          dataTableRef.current?.isFocused &&
          dataTableRef.current.isFocused()
        ) {
          return;
        }
        event.preventDefault();
        dataTableRef.current?.focusSearch();
        // console.log("Focus search triggered", {
        //   meta: event.metaKey,
        //   ctrl: event.ctrlKey,
        //   alt: event.altKey,
        //   shift: event.shiftKey,
        // });
      }
    };

    document.addEventListener("keydown", handleKeyDown);
    return () => {
      document.removeEventListener("keydown", handleKeyDown);
    };
  }, []);

  return (
    <>
      <DataTable
        ref={dataTableRef}
        data={resources || []}
        columns={columns}
        loading={loading}
        className="flex-1 flex flex-col min-h-0"
        onExport={(format) => {
          console.log("Export requested:", format);
          // Add custom export functionality here
        }}
        onColumnVisibilityChange={(colId, isVisible) => {
          // console.log("Column visibility changed:", { colId, isVisible });
          if (!selectedResourceType || !setResourceConfig) return;
          const updatedConfig = {
            [selectedResourceType]: {
              columns: {
                [colId]: {
                  hidden: !isVisible,
                },
              },
            },
          };
          setResourceConfig(updatedConfig);
        }}
        onColumnWidthChange={(col, width) => {
          if (!selectedResourceType || !setResourceConfig) return;
          console.log(`column width changed`, col, width);
          const updatedConfig = {
            [selectedResourceType]: {
              columns: {
                [col]: {
                  width: width,
                },
              },
            },
          };
          setResourceConfig(updatedConfig);
        }}
        onCellFocus={({ row, column, value }) => {
          // console.log("Cell focused:", { row, value });
          if (!column) {
            removeGroup("Cell Actions");
            removeGroup("Row Actions");
            return;
          }
          addGroup("Cell Actions", [
            {
              key: "cell-copy",
              name: `Copy '${column.header}' value to clipboard`,
              // icon: Copy,
              onSelect: () => {
                navigator.clipboard.writeText(value);
                setOpen(false);
              },
            },
          ]);
          addGroup("Row Actions", [
            {
              key: "edit-yaml",
              name: "Edit YAML",
              onSelect: () => {
                const resourceType = row.kind.toLowerCase();
                const resourceName = row.metadata.name;
                const namespace = row.metadata.namespace;
                setYamlDialogParams({
                  resourceType,
                  resourceName,
                  namespace,
                  readOnly: false,
                });
                setYamlDialogOpen(true);
                setOpen(false);
              },
            },
            {
              key: "view-yaml",
              name: "View YAML",
              onSelect: () => {
                const resourceType = row.kind.toLowerCase();
                const resourceName = row.metadata.name;
                const namespace = row.metadata.namespace;
                setYamlDialogParams({
                  resourceType,
                  resourceName,
                  namespace,
                  readOnly: true,
                });
                setYamlDialogOpen(true);
                setOpen(false);
              },
            },
          ]);
        }}
      />
      {yamlDialogParams && (
        <YamlEditorDialog
          open={yamlDialogOpen}
          onOpenChange={setYamlDialogOpen}
          resourceType={yamlDialogParams.resourceType}
          resourceName={yamlDialogParams.resourceName}
          namespace={yamlDialogParams.namespace}
          readOnly={yamlDialogParams.readOnly}
        />
      )}
    </>
  );
}
