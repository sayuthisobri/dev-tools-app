"use client";

import React, {
  useState,
  useMemo,
  useCallback,
  useRef,
  use,
  useEffect,
  FC,
} from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
  DropdownMenuCheckboxItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
} from "@/components/ui/dropdown-menu";
import { Search, Download, RefreshCw, Loader2, Settings } from "lucide-react";
import {
  Grid,
  IApi,
  ICellProps,
  IColumn,
  IColumnConfig,
  IRow,
  WillowDark,
} from "@svar-ui/react-grid";
import { get } from "lodash";

// Enhanced types
export interface DataTableColumn extends IColumn {}

export interface DataTableProps<T extends { [key: string]: any }> {
  data: T[];
  columns: DataTableColumn[];
  loading?: boolean;
  error?: string;
  emptyMessage?: string;
  enableGlobalSearch?: boolean;
  className?: string;
  onExport?: (format: "csv" | "json") => void;
  onRefresh?: () => void;
  title?: string;
  subtitle?: string;
}

export interface DataTableRef {
  focusSearch: () => void;
}

// Utility functions
const getNestedValue = (obj: any, path: string) => {
  return get(obj, path);
};

const formatCellValue = (
  value: any,
  getVisibleValue?: (value: any, row?: any) => string
) => {
  if (value === null || value === undefined) return "-";
  if (getVisibleValue) return getVisibleValue(value);
  if (typeof value === "boolean") return value ? "Yes" : "No";
  if (typeof value === "object") return JSON.stringify(value);
  return String(value);
};

// Grid-specific utility functions
const transformColumnsForGrid = (dataTableColumns: DataTableColumn[]) => {
  return dataTableColumns.map(
    (col) =>
      ({
        getter: (row: any) => getNestedValue(row, String(col.id)),
        resize: true,
        sort: true,
        ...col,
      } as IColumn)
  );
};

// Main DataTable component
export const DataTable = React.forwardRef<DataTableRef, DataTableProps<any>>(
  (
    {
      data,
      columns,
      loading = false,
      error,
      emptyMessage = "No data available",
      enableGlobalSearch = true,
      className = "",
      onExport,
      onRefresh,
      title,
      subtitle,
    },
    ref
  ) => {
    // State management
    const [globalFilter, setGlobalFilter] = useState("");
    const [api, setApi] = useState<IApi | null>(null);
    const [columnVisibility, setColumnVisibility] = useState<Record<string, boolean>>({});
    const searchInputRef = useRef<HTMLInputElement>(null);

    // Filter data
    useEffect(() => {
      if (!globalFilter || !enableGlobalSearch || !api) return;

      api.exec("filter-rows", {
        filter: (row: any) => {
          console.log("Filtering row", { row, globalFilter });
          return gridColumns.some((col) => {
            // console.log("Filtering", { row, col })
            const value = getNestedValue(row, String(col.id));
            return formatCellValue(value)
              .toLowerCase()
              .includes(globalFilter.toLowerCase());
          });
        },
      });
    }, [data, columns, globalFilter, enableGlobalSearch]);

    // Focus search method
    const focusSearch = useCallback(() => {
      searchInputRef.current?.focus();
    }, []);

    // Expose focusSearch method via ref
    React.useImperativeHandle(ref, () => ({
      focusSearch,
    }));

    // Grid implementation
    const gridColumns = React.useMemo(() => {
      return transformColumnsForGrid(columns);
    }, [columns]);

    // Loading state
    if (loading) {
      return (
        <div className={`space-y-4 ${className}`}>
          {title && (
            <div className="flex items-center justify-between">
              <div>
                {title && <h2 className="text-lg font-semibold">{title}</h2>}
                {subtitle && (
                  <p className="text-sm text-gray-600">{subtitle}</p>
                )}
              </div>
            </div>
          )}
          <div className="flex items-center justify-center h-64">
            <div className="flex items-center space-x-2">
              <Loader2 className="h-6 w-6 animate-spin" />
              <span>Loading data...</span>
            </div>
          </div>
        </div>
      );
    }

    // Error state
    if (error) {
      return (
        <div className={`space-y-4 ${className}`}>
          {title && (
            <div className="flex items-center justify-between">
              <div>
                {title && <h2 className="text-lg font-semibold">{title}</h2>}
                {subtitle && (
                  <p className="text-sm text-gray-600">{subtitle}</p>
                )}
              </div>
            </div>
          )}
          <div className="flex items-center justify-center h-64 border border-red-200 rounded-lg bg-red-50">
            <div className="text-center">
              <div className="text-red-600 font-medium">Error loading data</div>
              <div className="text-red-500 text-sm mt-1">{error}</div>
              {onRefresh && (
                <Button
                  onClick={onRefresh}
                  variant="outline"
                  size="sm"
                  className="mt-2"
                >
                  <RefreshCw className="h-4 w-4 mr-2" />
                  Retry
                </Button>
              )}
            </div>
          </div>
        </div>
      );
    }

    function handleColumnVisibilityChange(columnId: string, isVisible: boolean) {
      setColumnVisibility(prev => ({
        ...prev,
        [columnId]: isVisible
      }));
      api?.exec("hide-column", {
        id: columnId,
        mode: !isVisible,
      });
    }

    function onGridInit(api: IApi): void {
      setApi(api);
    }

    return (
      <div
        className={`space-y-2 ${className} flex flex-col h-full flex-1 min-h-0`}
      >
        {/* Header */}
        {(title || enableGlobalSearch) && (
          <div className="flex items-center justify-between">
            <div>
              {title && <h2 className="text-lg font-semibold">{title}</h2>}
              {subtitle && <p className="text-sm text-gray-600">{subtitle}</p>}
            </div>
            <div className="flex items-center space-x-2">
              <DropdownMenu>
                <DropdownMenuTrigger asChild>
                  <Button variant="outline" size="sm" className="ml-auto h-8">
                    <Settings className="h-4 w-4" />
                    <span className="sr-only">Toggle columns</span>
                  </Button>
                </DropdownMenuTrigger>
                <DropdownMenuContent align="end" className="w-[150px]">
                  <DropdownMenuLabel>Toggle columns</DropdownMenuLabel>
                  <DropdownMenuSeparator />
                  {columns.map((column) => {
                    const key = String(column.id);
                    return (
                      <DropdownMenuCheckboxItem
                        key={key}
                        className="capitalize"
                        checked={columnVisibility[key] ?? true}
                        onCheckedChange={(value) =>
                          handleColumnVisibilityChange(key, !!value)
                        }
                      >
                        <div className="flex items-center gap-2">
                          {String(column.header)}
                        </div>
                      </DropdownMenuCheckboxItem>
                    );
                  })}
                </DropdownMenuContent>
              </DropdownMenu>
              {onExport && (
                <DropdownMenu>
                  <DropdownMenuTrigger asChild>
                    <Button variant="outline" size="sm">
                      <Download className="h-4 w-4 mr-2" />
                      Export
                    </Button>
                  </DropdownMenuTrigger>
                  <DropdownMenuContent align="end">
                    <DropdownMenuItem onClick={() => onExport?.("csv")}>
                      Export as CSV
                    </DropdownMenuItem>
                    <DropdownMenuItem onClick={() => onExport?.("json")}>
                      Export as JSON
                    </DropdownMenuItem>
                  </DropdownMenuContent>
                </DropdownMenu>
              )}
              {onRefresh && (
                <Button variant="outline" size="sm" onClick={onRefresh}>
                  <RefreshCw className="h-4 w-4" />
                </Button>
              )}
            </div>
          </div>
        )}

        {/* Global search and filters */}
        <div className="flex items-center space-x-2">
          {enableGlobalSearch && (
            <div className="relative flex-1">
              <Search className="absolute left-2 top-2 h-4 w-4 text-muted-foreground" />
              <Input
                ref={searchInputRef}
                placeholder="Filter rows..."
                value={globalFilter}
                onChange={(event) => setGlobalFilter(event.target.value)}
                className="pl-8 h-8"
              />
            </div>
          )}
        </div>

        {/* Grid */}
        <div className="min-h-0">
          <WillowDark>
            <Grid data={data} columns={gridColumns} init={onGridInit} />
          </WillowDark>
        </div>
      </div>
    );
  }
);

DataTable.displayName = "DataTable";

// Export utility function for getting nested object values
export { getNestedValue };
