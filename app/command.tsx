import {
  CommandDialog,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
  CommandShortcut,
} from "@/components/ui/command";
import React, { useRef } from "react";
import { useRouter } from "next/navigation";
import { set } from "lodash";
import { useCommandStore } from "@/stores/command";

export function CommandMenu() {
  const {
    isOpen,
    setOpen,
    groups,
    setNavigate,
    groupSorting,
    inputMode,
    setInputMode,
    subgroupMode,
    subgroupGroups,
    back,
    inputValue,
    setInputValue,
  } = useCommandStore();
  const displayGroups = subgroupMode ? subgroupGroups : groups;
  const router = useRouter();
  const inputRef = useRef<HTMLInputElement>(null);
  React.useEffect(() => {
    setNavigate(router.push);
  }, [router, setNavigate]);

  React.useEffect(() => {
    const onKeydown = (e: KeyboardEvent) => {
      // if (e.key === "a" && (e.metaKey || e.ctrlKey)) {
      //   e.preventDefault();
      //   setOpen((open) => !open);
      // }
      // console.log("keydown", e);
      if (e.key === ":" && !(e.target instanceof HTMLInputElement)) {
        e.preventDefault();
        setOpen(true);
      }else if (e.key === "k" && e.metaKey) {
        e.preventDefault();
        setOpen(true);
      }
    };
    document.addEventListener("keydown", onKeydown);
    return () => document.removeEventListener("keydown", onKeydown);
  }, []);

  return (
    <CommandDialog
      open={isOpen}
      onOpenChange={(o) => {
        setOpen(o);
        if (!o) {
          setInputMode({ active: false });
        }
      }}
      commandProps={{
        onKeyDown: (e) => {
          if (e.key === "Escape" && (subgroupMode || inputValue.length > 0)) {
            e.preventDefault();
            e.stopPropagation();
            back();
            setOpen(true);
          }
        },
      }}
    >
      <CommandInput
        ref={inputRef}
        value={inputValue}
        onValueChange={setInputValue}
        placeholder={
          inputMode.active
            ? inputMode.placeholder || "Type a command or search..."
            : "Type a command or search..."
        }
        onKeyDown={(e) => {
          if (inputMode.active && e.key === "Enter" && inputMode.onSubmit) {
            inputMode.onSubmit((e.target as HTMLInputElement).value);
            setOpen(false);
            setInputMode({ active: false });
          }
        }}
      />
      {!inputMode.active && (
        <CommandList>
          <CommandEmpty>No results found 😅</CommandEmpty>
          {Object.entries(displayGroups)
            .filter(([_, group]) => group.length > 0)
            .sort(([a], [b]) => {
              // console.log("Sorting", { a, b }, groupSorting.indexOf(a), groupSorting.indexOf(b));
              return groupSorting.indexOf(a) - groupSorting.indexOf(b);
            })
            .map(([groupKey, group]) => (
              <CommandGroup key={groupKey} heading={groupKey}>
                {group.map((item) => (
                  <CommandItem
                    key={item.key}
                    onSelect={item.onSelect}
                    keywords={item.keywords || []}
                  >
                    {item.name}
                    {item.shortcut && (
                      <CommandShortcut>{item.shortcut}</CommandShortcut>
                    )}
                  </CommandItem>
                ))}
              </CommandGroup>
            ))}

          {/* <CommandGroup heading="Modules">
            {links.map((link) => (
              <CommandItem key={link.href} keywords={link.keywords || []}
                onSelect={() => {
                  // console.trace("push link", link.href);
                  router.push(link.href);
                  setOpen(false);
                }}
              >
                {link.name}
              </CommandItem>
            ))}
          </CommandGroup> */}
        </CommandList>
      )}
    </CommandDialog>
  );
}
