import { KubeConfig, NamedContext } from "@/app/kube/api";
import { create, StateCreator } from "zustand";
import { devtools, persist } from "zustand/middleware";

export interface KubeState {
  currentContext?: string;
  setCurrentContext?: (context: string) => void;
  kube?: KubeConfig;
  setKube: (kube?: KubeConfig) => void;
  selectedResourceType?: string;
  setSelectedResourceType?: (type: string) => void;
  resources?: any[];
  setResources: (resources?: any[]) => void;
  loading: boolean;
  setLoading: (loading: boolean) => void;
  error?: string;
  setError: (error?: string) => void;
}

const initializer: StateCreator<KubeState> = (set) => ({
  currentContext: undefined,
  setCurrentContext: (context: string) => set({ currentContext: context }),
  kube: undefined,
  setKube: (kube?: KubeConfig) => set({ kube }),
  selectedResourceType: undefined,
  setSelectedResourceType: (type: string) => set({ selectedResourceType: type }),
  resources: undefined,
  setResources: (resources?: any[]) => set({ resources }),
  loading: false,
  setLoading: (loading: boolean) => set({ loading }),
  error: undefined,
  setError: (error?: string) => set({ error }),
});

function middleware(initializer: StateCreator<KubeState>) {
  return devtools(
    persist(initializer, {
      name: "kube-state",
    })
  );
}

export const useKubeStore = create<KubeState>()(middleware(initializer));
