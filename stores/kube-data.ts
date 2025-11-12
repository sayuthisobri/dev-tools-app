import { KubeConfig, loadKubeConfig as loadKube } from "@/app/kube/api";
import { run } from "@/lib/utils";
import { merge } from "lodash";
import { create, StateCreator } from "zustand";
import { createJSONStorage, devtools, persist } from "zustand/middleware";

export interface KubeDataState {
  resources?: any[];
  setResources: (resources?: any[]) => void;
}

const initializer: StateCreator<KubeDataState> = (set, get) => ({
  resources: [],
  setResources: (resources?: any[]) => set({ resources: resources ?? [] }),
});

function middleware(initializer: StateCreator<KubeDataState>) {
  return devtools(
    persist(initializer, {
      name: "kube-data-state",
      storage: createJSONStorage(() => sessionStorage),
    })
  );
}

export const useKubeDataStore = create<KubeDataState>()(
  middleware(initializer)
);
