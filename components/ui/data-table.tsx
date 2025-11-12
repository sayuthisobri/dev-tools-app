"use client";

import React, { useState, useCallback, useRef, useEffect } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Search, Download, RefreshCw, Loader2 } from "lucide-react";
import {
  Grid,
  HeaderMenu,
  IApi,
  IColumn,
  WillowDark,
} from "@svar-ui/react-grid";
import { debounce, get } from "lodash";

// Enhanced types
export interface DataTableColumn extends IColumn {
  autoWidth?: "data" | "header";
}

export interface DataTableRef {
  focusSearch: () => void;
  isFocused?: () => boolean;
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
export interface DataTableProps<T extends { [key: string]: any }> {
  data: T[];
  columns: DataTableColumn[];
  loading?: boolean;
  error?: string;
  errorMessage?: string;
  enableGlobalSearch?: boolean;
  className?: string;
  onExport?: (format: "csv" | "json") => void;
  onRefresh?: () => void;
  onColumnVisibilityChange?: (columnId: string, isVisible: boolean) => void;
  onColumnWidthChange?: (columnId: string, newWidth: number) => void;
  onCellFocus?: (cell: {
    rowId: string;
    column: {
      id: string;
      header: string;
    };
    row: any;
    value: any;
  }) => void;
  title?: string;
  subtitle?: string;
}
// Main DataTable component
export const DataTable = React.forwardRef<DataTableRef, DataTableProps<any>>(
  (
    {
      data,
      columns,
      loading = false,
      error,
      errorMessage: errorMessage = "No data available",
      enableGlobalSearch = true,
      className = "",
      onExport,
      onRefresh,
      onColumnVisibilityChange,
      onColumnWidthChange: _onColumnWidthChange,
      onCellFocus,
      title,
      subtitle,
    },
    ref
  ) => {
    // State management
    const [currentFilter, setCurrentFilter] = useState("");
    const [api, setApi] = useState<IApi | null>(null);
    const [filteredLength, setFilteredLength] = useState(data.length);
    const searchInputRef = useRef<HTMLInputElement>(null);
    const onColumnWidthChange =
      _onColumnWidthChange && debounce(_onColumnWidthChange, 100);

    function onGridInit(api: IApi): void {
      setApi(api);
      api.on("resize-column", ({ inProgress, id, width, auto }) => {
        // console.log("Column resized:", { inProgress, id, width, auto });
        if (inProgress || isNaN(width ?? NaN)) return;
        // console.log("Column resized exec:", { inProgress, id, width, auto });
        onColumnWidthChange?.(id, width!);
        // onColumnWidthChange?.(columnId, newWidth);
      });

      api.on("hide-column", ({ id, mode }) => {
        // console.trace("Column hidden:", { id, mode });
        onColumnVisibilityChange?.(id, !mode);
      });

      api.on("focus-cell", ({ row: rid, column: columnId, ...all }) => {
        const row = rid && api.getRow(rid);
        onCellFocus?.({
          column: columnId && {
            id: columnId,
            header: api.getColumn(columnId).header,
          },
          rowId: rid,
          row,
          value: getNestedValue(row, String(columnId)),
        });
      });
    }
    // const handleAutoColumnWidth = debounce(() => {
    //   if (!api) return;
    //   columns
    //     .filter((col) => col.autoWidth)
    //     .forEach((col) => {
    //       const key = String(col.id);

    //       api.exec("resize-column", {
    //         id: key,
    //         auto: col.autoWidth,
    //       });
    //     });
    // }, 200);

    const debouncedFilter = debounce((keyword: string) => {
      setFilteredLength(data.length);
      api?.exec("filter-rows", {
        filter: (row: any) => {
          // console.log("Filtering row", { row, globalFilter });
          const match = gridColumns.some((col) => {
            // console.log("Filtering", { row, col })
            const value = getNestedValue(row, String(col.id));
            return formatCellValue(value)
              .toLowerCase()
              .includes(keyword.toLowerCase());
          });
          if (!match && filteredLength > 0) {
            setFilteredLength((prev) => prev - 1);
          }
          return match;
        },
      });
    }, 200);

    // Filter data
    useEffect(() => {
      if (!currentFilter || !enableGlobalSearch || !api) return;
      debouncedFilter(currentFilter);
    }, [data, columns, currentFilter, enableGlobalSearch]);

    // Focus search method
    const focusSearch = useCallback(() => {
      searchInputRef.current?.focus();
    }, []);

    // Expose focusSearch method via ref
    React.useImperativeHandle(ref, () => ({
      focusSearch,
      isFocused: () => document.activeElement === searchInputRef.current,
    }));

    // Grid implementation
    const gridColumns = React.useMemo(() => {
      return transformColumnsForGrid(columns);
    }, [columns]);

    // useEffect(() => {
    //   if (columns.length > 0) handleAutoColumnWidth();
    // }, [columns]);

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

    return (
      <div className={`space-y-2 ${className} flex flex-col flex-1 min-h-0`}>
        {/* Header */}
        {(title || enableGlobalSearch) && (
          <div className="flex items-center justify-between">
            <div>
              {title && <h2 className="text-lg font-semibold">{title}</h2>}
              {subtitle && <p className="text-sm text-gray-600">{subtitle}</p>}
            </div>
            <div className="flex items-center space-x-2">
              {enableGlobalSearch && (
                <div className="relative">
                  <Search className="absolute left-2 top-2 h-4 w-4 text-muted-foreground" />
                  <Input
                    ref={searchInputRef}
                    placeholder="Search here"
                    value={currentFilter}
                    onChange={(event) => setCurrentFilter(event.target.value)}
                    className="h-8 pl-8 pr-3 py-2 w-[200px]"
                  />
                </div>
              )}
              {onExport && (
                <DropdownMenu>
                  <DropdownMenuTrigger asChild>
                    <Button variant="outline" size="sm">
                      <Download className="h-4 w-4" />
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

        {/* Grid */}
        <div className="min-h-0 flex flex-col gap-2">
          {(data.length === 0 && (
            <div className="flexjustify-center">
              <div className="flex space-x-2">
                <span>No data</span>
              </div>
            </div>
          )) ||
            (data.length > 0 && (
              <WillowDark>
                {/* <Tooltip api={api as any}> */}
                <HeaderMenu api={api!}>
                  <Grid
                    data={data}
                    columns={gridColumns}
                    init={onGridInit}
                    sizes={{ rowHeight: 26 }}
                  />
                </HeaderMenu>
                {/* </Tooltip> */}
              </WillowDark>
            ))}
          <div className="text-xs  text-gray-300">
            Showing: {currentFilter.length > 0 && `${filteredLength} from`}{" "}
            {data.length} {data.length > 1 ? "records" : "record"}
          </div>
        </div>
      </div>
    );
  }
);

DataTable.displayName = "DataTable";

// Export utility function for getting nested object values
export { getNestedValue };
