import { KubeConfig, loadKubeConfig as loadKube } from "@/app/kube/api";
import { run } from "@/lib/utils";
import { create, StateCreator } from "zustand";
import { devtools, persist } from "zustand/middleware";

export interface KubeState {
  configPath?: string;
  loadKubeConfig: (path?: string) => Promise<KubeConfig | undefined>;
  namespace?: string;
  setNamespace?: (namespace: string) => void;
  currentContext?: string;
  setCurrentContext?: (context: string) => void;
  kube?: KubeConfig;
  selectedResourceType?: string;
  setSelectedResourceType?: (type: string) => void;
  resources?: any[];
  setResources: (resources?: any[]) => void;
  loading: boolean;
  setLoading: (loading: boolean) => void;
  error?: string;
  setError: (error?: string) => void;
}

const initializer: StateCreator<KubeState> = (set, get) => ({
  currentContext: undefined,
  setCurrentContext: (context: string) => {
    set({ currentContext: context });
    if (get().kube) {
      const namespace = get().kube?.contexts?.find((c) => c.name === context)
        ?.context.namespace;
      set({ namespace });
    }
  },
  namespace: undefined,
  setNamespace: (namespace: string) => set({ namespace }),
  configPath: undefined,
  kube: undefined,
  selectedResourceType: undefined,
  setSelectedResourceType: (type: string) =>
    set({ selectedResourceType: type }),
  resources: undefined,
  setResources: (resources?: any[]) => set({ resources }),
  loading: false,
  setLoading: (loading: boolean) => set({ loading }),
  error: undefined,
  setError: (error?: string) => set({ error }),
  loadKubeConfig: async (path: string = "~/.kube/config") => {
    const kube = await loadKube(path);
    set({
      kube,
      configPath: path,
      namespace: kube?.contexts?.find((c) => c.name === kube?.currentContext)
        ?.context.namespace,
      currentContext: get().currentContext || kube?.currentContext,
    });
    return kube;
  },
});

function middleware(initializer: StateCreator<KubeState>) {
  return devtools(
    persist(initializer, {
      name: "kube-state",
    })
  );
}

export const useKubeStore = create<KubeState>()(middleware(initializer));
