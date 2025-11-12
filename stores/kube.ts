import { KubeConfig, loadKubeConfig as loadKube } from "@/app/kube/api";
import { run } from "@/lib/utils";
import { merge } from "lodash";
import { create, StateCreator } from "zustand";
import { devtools, persist } from "zustand/middleware";

export interface KubeState {
  configPath?: string;
  loadKubeConfig: (path?: string) => Promise<KubeConfig | undefined>;
  namespace?: string;
  setNamespace?: (namespace: string) => void;
  context?: string;
  setCurrentContext?: (context: string) => void;
  kube?: KubeConfig;
  selectedResourceType?: string;
  setSelectedResourceType?: (type: string) => void;
  loading: boolean;
  setLoading: (loading: boolean) => void;
  error?: string;
  setError: (error?: string) => void;
  resourceConfig: {
    [resourceType: string]: {
      columns?: {
        [key: string]: {
          hidden?: boolean;
          width?: number;
        };
      };
    };
  };
  setResourceConfig?: (config: KubeState["resourceConfig"]) => void;
}

const initializer: StateCreator<KubeState> = (set, get) => ({
  setCurrentContext: (context: string) => {
    set({ context: context });
    if (get().kube) {
      const namespace = get().kube?.contexts?.find((c) => c.name === context)
        ?.context.namespace;
      if (namespace) set({ namespace });
    }
  },
  setNamespace: (namespace: string) => set({ namespace }),
  setSelectedResourceType: (type: string) =>
    set({ selectedResourceType: type }),
  loading: false,
  setLoading: (loading: boolean) => set({ loading }),
  setError: (error?: string) => set(error ? { error } : {}),
  loadKubeConfig: async (path: string = "~/.kube/config") => {
    const kube = await loadKube(path);
    const namespace = kube?.contexts?.find(
      (c) => c.name === kube?.currentContext
    )?.context.namespace;
    const currentContext = get().context || kube?.currentContext;

    set({
      ...(kube && { kube }),
      configPath: path,
      ...(namespace && { namespace }),
      ...(currentContext && { context: currentContext }),
    });
    return kube;
  },
  resourceConfig: {},
  setResourceConfig: (v) =>
    set(({ resourceConfig }) => ({
      resourceConfig: merge({}, resourceConfig, v),
    })),
});

function middleware(initializer: StateCreator<KubeState>) {
  return devtools(
    persist(initializer, {
      name: "kube-state",
    })
  );
}

export const useKubeStore = create<KubeState>()(middleware(initializer));
