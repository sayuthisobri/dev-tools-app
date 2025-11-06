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
  setCurrentContext: (context: string) => {
    set({ currentContext: context });
    if (get().kube) {
      const namespace = get().kube?.contexts?.find((c) => c.name === context)
        ?.context.namespace;
      if (namespace) set({ namespace });
    }
  },
  setNamespace: (namespace: string) => set({ namespace }),
  setSelectedResourceType: (type: string) =>
    set({ selectedResourceType: type }),
  setResources: (resources?: any[]) => set({ resources: resources ?? [] }),
  loading: false,
  setLoading: (loading: boolean) => set({ loading }),
  setError: (error?: string) => set(error ? { error } : {}),
  loadKubeConfig: async (path: string = "~/.kube/config") => {
    const kube = await loadKube(path);
    const namespace = kube?.contexts?.find((c) => c.name === kube?.currentContext)
      ?.context.namespace;
    const currentContext = get().currentContext || kube?.currentContext;
    
    set({
      ...(kube && { kube }),
      configPath: path,
      ...(namespace && { namespace }),
      ...(currentContext && { currentContext }),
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
