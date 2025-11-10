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
import { debounce, has, isObject, isObjectLike } from "lodash";
import { useKubeStore } from "@/stores/kube";
import { HoverCard, HoverCardContent } from "@/components/ui/hover-card";
import { HoverCardTrigger } from "@radix-ui/react-hover-card";
import { ResourceTable } from "./resource-table";
import { ResourceTypeDropdown } from "./resource-type-dropdown";
import { run } from "@/lib/utils";

function DrawerDemo() {
  return (
    <Drawer>
      <DrawerTrigger>Open</DrawerTrigger>
      <DrawerContent>
        <DrawerHeader>
          <DrawerTitle>Are you absolutely sure?</DrawerTitle>
          <DrawerDescription>This action cannot be undone.</DrawerDescription>
        </DrawerHeader>
        <DrawerFooter>
          <Button>Submit</Button>
          <DrawerClose>
            <Button variant="outline">Cancel</Button>
          </DrawerClose>
        </DrawerFooter>
      </DrawerContent>
    </Drawer>
  );
}

function ContextDropdown({
  contexts,
  onChange,
}: {
  contexts: ValueData<NamedContext>[];
  onChange?: (context: NamedContext) => void;
}) {
  const { currentContext, setCurrentContext } = useKubeStore();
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

function ContextInfo() {
  const { currentContext, kube } = useKubeStore();
  const ctx = useMemo(() => {
    if (currentContext && kube) {
      return kube.contexts.find((c) => c.name === currentContext);
    }
    return null;
  }, [currentContext, kube]);
  const user = useMemo(() => {
    if (currentContext && kube) {
      return kube.users.find((c) => c.name === ctx?.context.user);
    }
    return null;
  }, [ctx, kube]);
  const cluster = useMemo(() => {
    if (currentContext && kube) {
      return kube.clusters.find((c) => c.name === ctx?.context.cluster);
    }
    return null;
  }, [ctx, kube]);
  return (
    <div className="flex flex-col text-sm text-gray-400">
      <div>
        Context:{" "}
        <div className="text-gray-600 inline-block">
          <HoverInfo text={ctx?.name || ""}>
            <div className="font-mono text-xs">
              <span>Namespace: {ctx?.context.namespace || "default"}</span>
            </div>
          </HoverInfo>
        </div>{" "}
        <b className="text-blue-400 ml-2">
          ({ctx?.context.namespace || "default"})
        </b>
      </div>
      <div>
        Cluster:{" "}
        <span className="text-gray-600">
          <HoverInfo text={cluster?.name || ""}>
            <div className="font-mono text-xs">
              <span>Server: {cluster?.cluster.server}</span>
            </div>
          </HoverInfo>
        </span>
      </div>
      <div className="flex items-start gap-2">
        <span>User: </span>
        {(user?.user.exec && (
          <HoverInfo text={user?.name || ""}>
            <div className="font-mono text-xs">
              <span>
                Command: {user.user.exec.command}
                {" " + user.user.exec.args?.join(" ")}
              </span>
              {user.user.exec.env && (
                <div className="flex flex-col">
                  <span>Environment:</span>
                  <ul className="list-inside list-none ml-2">
                    {user.user.exec.env.map((e) => (
                      <li key={e.name}>
                        {e.name}: {e.value}
                      </li>
                    ))}
                  </ul>
                </div>
              )}
            </div>
          </HoverInfo>
        )) || <span className="text-gray-600">{user?.name}</span>}
      </div>
    </div>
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
    loadKubeConfig,
    configPath,
    resources,
    namespace,
    setResources,
    loading,
    setLoading,
    error,
    setError,
    currentContext,
  } = useKubeStore();

  const fetchResources = async () => {
    if (!selectedResourceType || !currentContext) return;

    setLoading(true);
    setError(undefined);

    try {
      const result = await run(selectedResourceType, {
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

  const debouncedRefresh = debounce(() => {
    loadKubeConfig().then((k) => {
      console.debug(
        `Loaded ${k?.clusters.length} clusters, current context: ${k?.currentContext}`
      );
      if (selectedResourceType) {
        fetchResources();
      }
      return k;
    });
  }, 250);

  // useEffect(() => {
  //   debouncedRefresh();
  // }, []);

  useEffect(() => {
    setLoading(true);
    if (selectedResourceType) {
      debouncedRefresh();
    }
  }, [selectedResourceType, currentContext]);

  return (
    <div className="flex flex-col gap-2 p-2 h-full overflow-hidden">
      <PageTitle
        rightSection={
          <div className="flex gap-2 items-center">
            <Button
              className="px-1 py-1 w-8 text-gray-500 bg-gray-200 rounded-full hover:bg-gray-300"
              onClick={debouncedRefresh}
            >
              <RefreshCwIcon />
            </Button>
            <ContextDropdown
              contexts={kube?.contexts.map((c) => ({ value: c })) || []}
              onChange={(ctx) => {
                toast.success(`Switched to context: ${ctx.name}`);
              }}
            />
          </div>
        }
      >
        Kubernetes
      </PageTitle>
      <ContextInfo />
      <ResourceTypeDropdown />
      <ResourceTable />
    </div>
  );
}
