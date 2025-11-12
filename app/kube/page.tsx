"use client";

import Button from "@/components/ui/button";
import { Combobox, ValueData } from "@/components/ui/combobox";
import {
  Drawer,
  DrawerClose,
  DrawerContent,
  DrawerDescription,
  DrawerFooter,
  DrawerHeader,
  DrawerTitle,
  DrawerTrigger,
} from "@/components/ui/drawer";
import { PageTitle } from "@/components/ui/typography";
import { RefreshCwIcon } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { toast } from "sonner";
import { handleAuthError, NamedContext } from "./api";
import { debounce, get, has, isObject, isObjectLike, set } from "lodash";
import { useKubeStore } from "@/stores/kube";
import { HoverCard, HoverCardContent } from "@/components/ui/hover-card";
import { HoverCardTrigger } from "@radix-ui/react-hover-card";
import { allResourceTypes, ResourceTable } from "./resource-table";
import { ResourceTypeDropdown } from "./resource-type-dropdown";
import { run } from "@/lib/utils";
import { useKubeDataStore } from "@/stores/kube-data";
import { useCommandStore } from "@/stores/command";

function ContextDropdown({
  contexts,
  onChange,
}: {
  contexts: ValueData<NamedContext>[];
  onChange?: (context: NamedContext) => void;
}) {
  const { context: currentContext, setCurrentContext } = useKubeStore();
  return (
    <Combobox
      data={contexts}
      idFn={(c) => c?.name || ""}
      displayFn={(item) =>
        `${item?.name || ""} (${item?.context.namespace || "default"})`
      }
      value={contexts.find((c) => c.value.name === currentContext)?.value}
      placeholder="Context"
      onChange={(v) => {
        const selected = contexts.find((c) => c.value.name === v);
        onChange && selected && onChange(selected.value);
        setCurrentContext?.(selected?.value.name!);
      }}
    />
  );
}

function HoverInfo({
  text,
  children,
}: {
  text: string;
  children: React.ReactNode;
}) {
  return (
    <HoverCard>
      <HoverCardTrigger>
        <span className="text-blue-600">{text}</span>
      </HoverCardTrigger>
      <HoverCardContent className="ml-0 md:ml-16 w-[90vw] md:w-[100%]">
        {children}
      </HoverCardContent>
    </HoverCard>
  );
}

export default function KubePage() {
  const {
    kube,
    selectedResourceType,
    setSelectedResourceType,
    loadKubeConfig,
    configPath,
    namespace,
    setNamespace,
    setLoading,
    setError,
    context: currentContext,
    setCurrentContext,
  } = useKubeStore();
  const { setResources } = useKubeDataStore();
  const {
    addGroup,
    removeGroup,
    setOpen,
    setInputMode,
    enterSubgroup,
    back: exitSubgroup,
  } = useCommandStore();

  const fetchResources = async () => {
    if (!selectedResourceType || !currentContext) return;

    setLoading(true);
    setError(undefined);

    try {
      const result = await run(`kube_list_${selectedResourceType}`, {
        context: currentContext,
        namespace: namespace || "",
        kubeConfig: configPath || "~/.kube/config",
        labelSelector: "",
        fieldSelector: "",
      }).catch(handleAuthError);
      setResources(result as any[]);
      toast.success(
        `Fetched ${Array.isArray(result) ? result.length : 0} resources`
      );
    } catch (err: any) {
      console.log("err:", err);
      const errorMessage = has(err, "message")
        ? err?.message
        : "Failed to fetch resources";
      setError(errorMessage);
      toast.error(errorMessage, {
        description: has(err, "details") ? err?.details : undefined,
      });
    } finally {
      setLoading(false);
    }
  };

  const debouncedRefresh = debounce(async () => {
    console.debug("Debounced refresh", namespace, selectedResourceType);
    if (!kube) {
      await loadKubeConfig().then((k) => {
        console.debug(
          `Loaded ${k?.clusters.length} clusters, current context: ${k?.currentContext}`
        );
        return k;
      });
    }

    if (selectedResourceType) {
      fetchResources();
    }
  }, 250);

  // useEffect(() => {
  //   debouncedRefresh();
  // }, []);

  useEffect(() => {
    setLoading(true);
    if (selectedResourceType) {
      debouncedRefresh();
    }
  }, [selectedResourceType, currentContext, namespace]);

  useEffect(() => {
    if (!kube) return;

    console.log("Adding k8s commands");
    addGroup("Kubernetes", [
      {
        key: "refresh",
        name: "Refresh",
        onSelect: () => {
          debouncedRefresh();
          setOpen(false);
        },
      },
      ...allResourceTypes.map((rt) => ({
        key: `show-${rt.value}`,
        name: `Show ${rt.label}`,
        onSelect: () => {
          setSelectedResourceType?.(rt.value);
          setOpen(false);
        },
      })),
      {
        key: "change-context",
        name: "Change Context",
        onSelect: () => {
          const contexts = kube?.contexts || [];
          enterSubgroup(
            "Contexts",
            Promise.resolve(
              contexts.map((c) => ({
                key: c.name,
                name: c.name,
                onSelect: () => {
                  setCurrentContext?.(c.name);
                  exitSubgroup();
                  setOpen(false);
                  toast.success(`Switched to context: ${c.name}`);
                },
              }))
            )
          );
        },
      },
      {
        key: "change-namespace",
        name: "Change Namespace",
        onSelect: () => {
          enterSubgroup(
            "Namespaces",
            run("kube_list_namespaces", {
              context: currentContext,
              kubeConfig: configPath || "~/.kube/config",
            })
              .catch(handleAuthError)
              .then((res: any) => {
                if (!Array.isArray(res)) return [];
                return (res as any[])
                  .map((n) => ({
                    uid: get(n, "metadata.uid"),
                    name: get(n, "metadata.name"),
                    ...n,
                  }))
                  .map(({ uid, name, ...n }) => ({
                    key: uid,
                    name,
                    onSelect: () => {
                      setNamespace?.(name);
                      exitSubgroup();
                      setOpen(false);
                      toast.success(`Switched to namespace: ${name}`);
                    },
                  }));
              })
          );
        },
      },
    ]);

    return () => {
      removeGroup("Kubernetes");
    };
  }, [kube]);

  return (
    <div className="flex flex-col gap-2 p-2 h-full overflow-hidden">
      <PageTitle
        rightSection={
          <div className="flex gap-2 items-center">
            <Button
              className="px-1 py-1 w-8 text-gray-500 bg-gray-200 border border-gray-300 rounded-full hover:bg-gray-300"
              onClick={debouncedRefresh}
            >
              <RefreshCwIcon />
            </Button>
            {/* <ContextDropdown
              contexts={kube?.contexts.map((c) => ({ value: c })) || []}
              onChange={(ctx) => {
                toast.success(`Switched to context: ${ctx.name}`);
              }}
            /> */}
            {/* <ResourceTypeDropdown /> */}
          </div>
        }
      >
        Kubernetes
      </PageTitle>
      {/* <ContextInfo /> */}
      <ResourceTable />
    </div>
  );
}
