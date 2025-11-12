import { AppRouterInstance } from "next/dist/shared/lib/app-router-context.shared-runtime";
import { create, StateCreator } from "zustand";
import { createJSONStorage, devtools, persist } from "zustand/middleware";

let previousFocusedElement: Element | null = null;

const modules: { name: string; href: string; keywords?: string[] }[] = [
  { name: "Dashboard", href: "/", keywords: ["home", "main"] },
  { name: "Kubernetes", href: "/kube", keywords: ["k8s", "kube"] },
  { name: "Network", href: "/network" },
  { name: "Databases", href: "/databases" },
  { name: "Http Client", href: "/http" },
  { name: "SOAP", href: "/soap" },
  { name: "Files", href: "/files" },
  { name: "Settings", href: "/settings" },
];

export interface CommandItemState {
  key: string;
  name: string;
  keywords?: string[];
  onSelect: () => void;
  shortcut?: string;
}

export interface CommandState {
  isOpen: boolean;
  setOpen: (open: boolean) => void;
  groupSorting: string[];
  subGroup: string[];
  groups: {
    [key: string]: CommandItemState[];
  };
  navigateFn: ((href: string) => void) | null;
  navigate: (href: string) => void;
  setNavigate: (navigate: (href: string) => void) => void;
  addGroup: (groupName: string, items: CommandItemState[]) => void;
  removeGroup: (groupName: string) => void;
  refreshRouter: (router?: AppRouterInstance) => void;
  inputMode: {
    active: boolean;
    placeholder?: string;
    onSubmit?: (value: string) => void;
  };
  setInputMode: (mode: {
    active: boolean;
    placeholder?: string;
    onSubmit?: (value: string) => void;
  }) => void;
  subgroupMode: boolean;
  subgroupGroups: Record<string, CommandItemState[]>;
  enterSubgroup(
    groupName: string,
    itemsPromise: Promise<CommandItemState[]>
  ): void;
  back(): void;
  inputValue: string;
  previousInput: string;
  setInputValue(value: string): void;
}

const initializer: StateCreator<CommandState> = (set, get) => ({
  isOpen: false,
  setOpen: (open: boolean) => {
    if (open) {
      previousFocusedElement = document.activeElement as Element;
      set((state) => ({ ...state, isOpen: true }));
    } else {
      set((state) => ({ ...state, isOpen: false }));
      if (previousFocusedElement && previousFocusedElement !== document.body) {
        setTimeout(() => {
          (previousFocusedElement as HTMLElement).focus();
          previousFocusedElement = null;
        }, 200);
        // console.trace("Focus restored to ", previousFocusedElement);
      }
    }
  },
  subGroup: [],
  groupSorting: [
    "Row Actions",
    "Cell Actions",
    "Dashboard",
    "Kubernetes",
    "Network",
    "Databases",
    "Http Client",
    "SOAP",
    "Files",
    "Settings",
    "Page",
  ],
  groups: {},
  navigateFn: null,
  navigate: (href: string) => {
    const fn = get().navigateFn;
    if (fn) {
      fn(href);
    }
  },
  setNavigate: (navigate: (href: string) => void) => {
    set({ navigateFn: navigate });
  },
  addGroup: (groupName: string, items: CommandItemState[]) => {
    set(
      (state) => ({
        ...state,
        groups: { ...state.groups, [groupName]: items },
      }),
      true
    );
  },
  removeGroup: (groupName: string) => {
    set((state) => {
      const { [groupName]: _, ...rest } = state.groups;
      return { groups: rest };
    });
  },
  refreshRouter: (router) => {
    set({
      groups: {
        Page: modules.map((m) => ({
          key: m.name,
          name: m.name,
          keywords: m.keywords,
          onSelect: () => {
            if (router) {
              router.push(m.href);
            } else {
              history.pushState(null, "", m.href);
            }
            get().setOpen(false);
          },
        })),
      },
    });
  },
  inputMode: { active: false, placeholder: "", onSubmit: undefined },
  setInputMode: (mode) => set({ inputMode: mode }),
  subgroupMode: false,
  subgroupGroups: {},
  enterSubgroup: (
    groupName: string,
    itemsPromise: Promise<CommandItemState[]>
  ) => {
    set({
      subgroupMode: true,
      subgroupGroups: {
        [groupName]: [
          { key: "loading", name: "Loading...", onSelect: () => {} },
        ],
      },
      previousInput: get().inputValue,
      inputValue: "",
    });
    itemsPromise
      .then((items) => set({ subgroupGroups: { [groupName]: items } }))
      .catch((error) =>
        set({
          subgroupGroups: {
            [groupName]: [
              { key: "error", name: "Error loading items", onSelect: () => {} },
            ],
          },
        })
      );
  },
  back: () => {
    set({
      subgroupMode: false,
      subgroupGroups: {},
      inputValue: get().previousInput,
      previousInput: "",
    });
  },
  inputValue: "",
  previousInput: "",
  setInputValue: (value: string) => set({ inputValue: value }),
});

function middleware(initializer: StateCreator<CommandState>) {
  return devtools(
    persist(initializer, {
      name: "command-state",
      storage: createJSONStorage(() => sessionStorage),
    })
  );
}

export const useCommandStore = create<CommandState>()(middleware(initializer));
