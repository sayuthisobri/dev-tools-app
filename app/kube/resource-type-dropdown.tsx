import React from "react";
import { Combobox } from "@/components/ui/combobox";
import { useKubeStore } from "@/stores/kube";
import { toast } from "sonner";
import { allResourceTypes } from "./resource-table";

export function ResourceTypeDropdown() {
  const { selectedResourceType, setSelectedResourceType } = useKubeStore();

  return (
    <div>
      <Combobox
        data={allResourceTypes}
        value={selectedResourceType}
        placeholder="Select Resource Type"
        onChange={(id, value) => {
          setSelectedResourceType?.(value || "");
          toast.success(
            `Selected resource type: ${
              allResourceTypes.find((rt) => rt.value === value)?.label
            }`
          );
        }}
      />
    </div>
  );
}
