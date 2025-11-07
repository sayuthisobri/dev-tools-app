"use client";

import * as React from "react";
import ReactSelect, {
  Props as SelectProps,
  MultiValue,
  SingleValue,
} from "react-select";
import { Check, ChevronDown } from "lucide-react";

import { cn } from "@/lib/utils";

// Custom styles for react-select to match our design system
const selectStyles = {
  control: (provided: any, state: any) => ({
    ...provided,
    minHeight: "18px",
    borderColor: state.isFocused ? "hsl(var(--ring)/0.3)" : "hsl(var(--input))",
    outline: "none",
    boxShadow: state.isFocused ? "0 0 0 2px hsl(var(--ring)/0.1)" : "none",

    "&:hover": {
      borderColor: "hsl(var(--input))",
      boxShadow: "0 0 0 2px hsl(var(--ring)/0.1)",
    },
    backgroundColor: "hsl(var(--background)/0.2)",
    // fontSize: "14px",
  }),
  input: (provided: any) => ({
    ...provided,
    color: "hsl(var(--foreground))",
  }),
  placeholder: (provided: any) => ({
    ...provided,
    color: "hsl(var(--muted-foreground))",
    fontSize: "12px",
  }),
  valueContainer: (provided: any) => ({
    ...provided,
    padding: "0 6px",
    // gap: "4px",
  }),
  singleValue: (provided: any) => ({
    ...provided,
    color: "hsl(var(--foreground))",
    fontSize: "12px",
  }),
  multiValue: (provided: any) => ({
    ...provided,
    backgroundColor: "hsl(var(--accent))",
    color: "hsl(var(--accent-foreground))",
    borderRadius: "6px",
  }),
  multiValueLabel: (provided: any) => ({
    ...provided,
    color: "hsl(var(--accent-foreground))",
    fontSize: "12px",
    padding: "2px 6px",
  }),
  multiValueRemove: (provided: any) => ({
    ...provided,
    color: "hsl(var(--accent-foreground))",
    "&:hover": {
      backgroundColor: "hsl(var(--destructive))",
      color: "hsl(var(--destructive-foreground))",
    },
  }),
  dropdownIndicator: (provided: any) => ({
    ...provided,
    color: "hsl(var(--muted-foreground)/0.4)",
    "&:hover": {
      color: "hsl(var(--foreground)/0.5)",
    },
  }),
  indicatorSeparator: (provided: any) => ({
    ...provided,
    backgroundColor: "hsl(var(--muted))",
  }),
  menu: (provided: any) => ({
    ...provided,
    backgroundColor: "hsl(var(--accent)/0.85)",
    border: "1px solid hsl(var(--border))",
    borderRadius: "8px",
    boxShadow:
      "0 4px 6px -1px rgb(0 0 0 / 0.1), 0 2px 4px -2px rgb(0 0 0 / 0.1)",
    zIndex: 50,
  }),
  menuList: (provided: any) => ({
    ...provided,
    maxHeight: "200px",
  }),
  option: (provided: any, state: any) => ({
    ...provided,
    backgroundColor: state.isSelected
      ? "hsl(var(--primary)/0.4)"
      : state.isFocused
      ? "hsl(var(--accent))"
      : "transparent",
    color: state.isSelected
      ? "hsl(var(--primary-foreground))"
      : state.isFocused
      ? "hsl(var(--accent-foreground))"
      : "hsl(var(--popover-foreground))",
    fontSize: "12px",
    padding: "2px 8px",
    borderRadius: "var(--radius)",
    "&:hover": {
      backgroundColor: state.isSelected
        ? "hsl(var(--primary)/0.5)"
        : "hsl(var(--primary)/0.1)",
      color: state.isSelected
        ? "hsl(var(--primary-foreground))"
        : "hsl(var(--accent-foreground))",
    },
  }),
};

// Enhanced Select component with react-select
export interface CustomSelectProps
  extends Omit<SelectProps<any>, "onChange" | "value"> {
  onValueChange?: (value: string) => void;
  onChange?: (value: string | string[]) => void;
  value?: string | string[];
  placeholder?: string;
  children?: React.ReactNode;
}

const Select = React.forwardRef<any, CustomSelectProps>(
  (
    {
      className,
      onValueChange,
      onChange,
      value,
      placeholder,
      isMulti = false,
      options = [],
      children,
      ...props
    },
    ref
  ) => {
    // Convert children to options if provided
    const selectOptions = React.useMemo(() => {
      const contentChildren: React.ReactNode[] = React.Children.toArray(
        children
      )
        .filter(
          (c) =>
            React.isValidElement(c) &&
            (c.type as any)?.displayName === SelectContent.displayName
        )
        .flatMap((c) => React.Children.toArray((c as any)?.props?.children))
        .filter(
          (child) =>
            React.isValidElement(child) &&
            (child.type as any)?.displayName === SelectItem.displayName
        ) as React.ReactNode[];

      // console.log("contentChildren", contentChildren);
      if (contentChildren?.length > 0) {
        // console.log("itemProps", contentChildren);
        return contentChildren
          .map((child) => {
            if (React.isValidElement(child)) {
              const itemProps = child.props as {
                value: string;
                children: React.ReactNode;
              };
              return {
                value: itemProps.value,
                label: itemProps.children,
              };
            }
            return null;
          })
          .filter(Boolean) as any[];
      }
      return options;
    }, [children, options]);

    // Handle value conversion
    const selectValue = React.useMemo(() => {
      if (isMulti) {
        return Array.isArray(value)
          ? selectOptions.filter((option: any) => value.includes(option.value))
          : [];
      } else {
        const singleValue = typeof value === "string" ? value : "";
        return (
          selectOptions.find((option: any) => option.value === singleValue) ||
          null
        );
      }
    }, [value, selectOptions, isMulti]);

    // Handle onChange
    const handleChange = React.useCallback(
      (selectedOption: SingleValue<any> | MultiValue<any>) => {
        if (isMulti && Array.isArray(selectedOption)) {
          const values = selectedOption.map((option) => option.value);
          onChange?.(values);
          onValueChange?.(values.join(","));
        } else if (
          !isMulti &&
          selectedOption &&
          !Array.isArray(selectedOption)
        ) {
          const value = selectedOption.value;
          onChange?.(value);
          onValueChange?.(value);
        } else if (!isMulti) {
          onChange?.("");
          onValueChange?.("");
        }
      },
      [isMulti, onChange, onValueChange]
    );

    return (
      <ReactSelect
        ref={ref}
        isMulti={isMulti}
        options={selectOptions}
        value={selectValue}
        onChange={handleChange}
        placeholder={placeholder}
        menuPlacement="auto"
        styles={selectStyles}
        className={cn("react-select-container", className)}
        classNamePrefix="react-select"
        {...props}
      />
    );
  }
);
Select.displayName = "Select";

// Group component for grouping options
const SelectGroup = ({ children }: { children: React.ReactNode }) => {
  return <>{children}</>;
};

// Value component to get selected value (for compatibility)
const SelectValue = ({ placeholder }: { placeholder?: string }) => {
  return null; // This is handled by react-select internally
};

// Trigger component (for compatibility)
const SelectTrigger = React.forwardRef<
  HTMLDivElement,
  React.HTMLAttributes<HTMLDivElement>
>(({ className, children, ...props }, ref) => (
  <div
    ref={ref}
    className={cn(
      "flex h-10 w-full items-center justify-between rounded-md border border-input bg-background/20 px-3 py-2 text-sm ring-offset-background data-[placeholder]:text-muted-foreground focus:outline-none focus:ring-2 focus:ring-ring focus:ring-offset-2 disabled:cursor-not-allowed disabled:opacity-50 [&>span]:line-clamp-1",
      className
    )}
    {...props}
  >
    {children}
    <ChevronDown className="h-4 w-4 opacity-50" />
  </div>
));
SelectTrigger.displayName = "SelectTrigger";

// Content component (for compatibility)
const SelectContent = React.forwardRef<
  HTMLDivElement,
  React.HTMLAttributes<HTMLDivElement>
>(({ className, children, ...props }, ref) => (
  <div
    ref={ref}
    className={cn(
      "relative z-50 max-h-[--radix-select-content-available-height] min-w-[8rem] overflow-y-auto overflow-x-hidden rounded-md border bg-popover text-popover-foreground shadow-md",
      className
    )}
    {...props}
  >
    {children}
  </div>
));
SelectContent.displayName = "SelectContent";

// Label component
const SelectLabel = React.forwardRef<
  HTMLDivElement,
  React.HTMLAttributes<HTMLDivElement>
>(({ className, ...props }, ref) => (
  <div
    ref={ref}
    className={cn("py-1.5 pl-8 pr-2 text-sm font-semibold", className)}
    {...props}
  />
));
SelectLabel.displayName = "SelectLabel";

// Item component
const SelectItem = React.forwardRef<
  HTMLDivElement,
  React.HTMLAttributes<HTMLDivElement> & {
    value: string;
  }
>(({ className, children, value, ...props }, ref) => (
  <div
    ref={ref}
    className={cn(
      "relative flex w-full cursor-default select-none items-center rounded-sm py-1.5 pl-8 pr-2 text-sm outline-none focus:bg-accent focus:text-accent-foreground data-[disabled]:pointer-events-none data-[disabled]:opacity-50",
      className
    )}
    {...props}
  >
    <span className="absolute left-2 flex h-3.5 w-3.5 items-center justify-center">
      <Check className="h-4 w-4" />
    </span>
    {children}
  </div>
));
SelectItem.displayName = "SelectItem";

// Separator component
const SelectSeparator = React.forwardRef<
  HTMLDivElement,
  React.HTMLAttributes<HTMLDivElement>
>(({ className, ...props }, ref) => (
  <div
    ref={ref}
    className={cn("-mx-1 my-1 h-px bg-muted", className)}
    {...props}
  />
));
SelectSeparator.displayName = "SelectSeparator";

// Scroll buttons (for compatibility - not used in react-select)
const SelectScrollUpButton = () => null;
const SelectScrollDownButton = () => null;

// Export all components
export {
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectLabel,
  SelectSeparator,
  SelectTrigger,
  SelectValue,
  Select,
  SelectScrollDownButton,
  SelectScrollUpButton,
};
