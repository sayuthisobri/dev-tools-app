"use client";

import React, {
  useState,
  useMemo,
  useCallback,
  useEffect,
  useRef,
} from "react";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Checkbox } from "@/components/ui/checkbox";
import {
  ChevronLeft,
  ChevronRight,
  ChevronsLeft,
  ChevronsRight,
  Settings,
  Search,
  Filter,
  ArrowUpDown,
  ArrowUp,
  ArrowDown,
  Download,
  RefreshCw,
  MoreHorizontal,
  Eye,
  EyeOff,
  SortAsc,
  SortDesc,
  X,
  Loader2,
} from "lucide-react";
import { toast } from "sonner";
import { debounce } from "lodash";

// Enhanced types
export interface DataTableColumn<T> {
  id?: string;
  accessorKey: keyof T | string;
  header: string;
  enableSorting?: boolean;
  enableColumnFilter?: boolean;
  enableGlobalFilter?: boolean;
  enableVisibility?: boolean;
  cell?: ({ row }: { row: T; index: number }) => React.ReactNode;
  size?: number;
  minSize?: number;
  maxSize?: number;
  getVisibleValue?: (value: any, row: T) => string;
}

export interface DataTableProps<T extends { [key: string]: any }> {
  data: T[];
  columns: DataTableColumn<T>[];
  loading?: boolean;
  error?: string;
  emptyMessage?: string;
  enableVirtualization?: boolean;
  virtualRowHeight?: number;
  enableRowSelection?: boolean;
  enableColumnVisibility?: boolean;
  enableGlobalSearch?: boolean;
  enableColumnFilters?: boolean;
  enableSorting?: boolean;
  enablePagination?: boolean;
  pageSizeOptions?: number[];
  defaultPageSize?: number;
  stickyHeader?: boolean;
  stickyFooter?: boolean;
  className?: string;
  onRowClick?: (row: T) => void;
  onSelectionChange?: (selectedRows: T[]) => void;
  onExport?: (format: "csv" | "json") => void;
  onRefresh?: () => void;
  title?: string;
  subtitle?: string;
  footer?: React.ReactNode;
  maxHeight?: number | string;
}

export interface DataTableRef {
  focusSearch: () => void;
}

// Utility functions
const getNestedValue = (obj: any, path: string) => {
  return path.split(".").reduce((current, key) => current?.[key], obj);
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

// Column visibility dropdown component
function ColumnVisibilityDropdown({
  columns,
  visibleColumns,
  onColumnVisibilityChange,
}: {
  columns: { id?: string; accessorKey: any; header: string }[];
  visibleColumns: Set<string>;
  onColumnVisibilityChange: (columnId: string, visible: boolean) => void;
}) {
  return (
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
          const key = String(column.id ?? column.accessorKey);
          return (
            <DropdownMenuCheckboxItem
              key={key}
              className="capitalize"
              checked={visibleColumns.has(key)}
              onCheckedChange={(value) =>
                onColumnVisibilityChange(key, !!value)
              }
            >
              <div className="flex items-center gap-2">
                {visibleColumns.has(key) ? (
                  <Eye className="h-3 w-3" />
                ) : (
                  <EyeOff className="h-3 w-3" />
                )}
                {column.header}
              </div>
            </DropdownMenuCheckboxItem>
          );
        })}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

// Sort indicator component
function SortIndicator({
  sortDirection,
}: {
  sortDirection: "asc" | "desc" | null;
}) {
  if (!sortDirection) {
    return <ArrowUpDown className="h-3 w-3 opacity-30" />;
  }

  return sortDirection === "asc" ? (
    <ArrowUp className="h-3 w-3 text-foreground" />
  ) : (
    <ArrowDown className="h-3 w-3 text-foreground" />
  );
}

// Column filter component
function ColumnFilter({
  filterValue,
  onFilterChange,
  placeholder = "Filter...",
}: {
  filterValue: string;
  onFilterChange: (value: string) => void;
  placeholder?: string;
}) {
  return (
    <Input
      placeholder={placeholder}
      value={filterValue || ""}
      onChange={(event) => onFilterChange(event.target.value)}
      className="h-8 w-[150px]"
    />
  );
}

// Main DataTable component
export const DataTable = React.forwardRef<DataTableRef, DataTableProps<any>>(
  (
    {
      data,
      columns,
      loading = false,
      error,
      emptyMessage = "No data available",
      enableVirtualization = true,
      virtualRowHeight = 40,
      enableRowSelection = false,
      enableColumnVisibility = true,
      enableGlobalSearch = true,
      enableColumnFilters = false,
      enableSorting = true,
      enablePagination = true,
      pageSizeOptions = [10, 25, 50, 100],
      defaultPageSize = 25,
      stickyHeader = true,
      stickyFooter = false,
      className = "",
      onRowClick,
      onSelectionChange,
      onExport,
      onRefresh,
      title,
      subtitle,
      footer,
      maxHeight = 600,
    },
    ref
  ) => {
    // State management
    const [sorting, setSorting] = useState<{
      id: string;
      direction: "asc" | "desc";
    } | null>(null);
    const [columnFilters, setColumnFilters] = useState<Record<string, string>>(
      {}
    );
    const [globalFilter, setGlobalFilter] = useState("");
    const [visibleColumns, setVisibleColumns] = useState<Set<string>>(
      new Set(columns.map((col) => col.id ?? String(col.accessorKey)))
    );
    const [selectedRows, setSelectedRows] = useState<Set<number>>(new Set());
    const [currentPage, setCurrentPage] = useState(0);
    const [pageSize, setPageSize] = useState(defaultPageSize);
    const searchInputRef = useRef<HTMLInputElement>(null);

    // Initialize visible columns
    useEffect(() => {
      setVisibleColumns(new Set(columns.map((col) => String(col.accessorKey))));
    }, [columns]);

    // Optimized selection change handling with memoization and debounce
    
    // 1. Memoize selected data to avoid redundant filtering
    const selectedData = useMemo(() => {
      if (selectedRows.size === 0) return [];
      return data.filter((_, index) => selectedRows.has(index));
    }, [data, selectedRows]);

    // 2. Create debounced callback to reduce frequency of calls
    const debouncedSelectionChange = useCallback(
      debounce((newSelectedRows: any[]) => {
        onSelectionChange?.(newSelectedRows);
      }, 150), // 150ms debounce delay for optimal balance
      [onSelectionChange]
    );

    // 3. Trigger debounced callback only when selected data actually changes
    useEffect(() => {
      if (onSelectionChange && selectedRows.size > 0) {
        debouncedSelectionChange(selectedData);
      }
    }, [selectedData, debouncedSelectionChange]);

    // 4. Cleanup debounced function on unmount
    useEffect(() => {
      return () => {
        debouncedSelectionChange.cancel();
      };
    }, [debouncedSelectionChange]);

    // Filter and sort data
    const filteredAndSortedData = useMemo(() => {
      let result = [...data];

      // Apply global search
      if (globalFilter && enableGlobalSearch) {
        result = result.filter((row) =>
          columns.some((col) => {
            const value = getNestedValue(row, String(col.accessorKey));
            return formatCellValue(value)
              .toLowerCase()
              .includes(globalFilter.toLowerCase());
          })
        );
      }

      // Apply column filters
      if (enableColumnFilters) {
        Object.entries(columnFilters).forEach(([columnKey, filterValue]) => {
          if (filterValue) {
            result = result.filter((row) => {
              const value = getNestedValue(row, columnKey);
              return formatCellValue(value)
                .toLowerCase()
                .includes(filterValue.toLowerCase());
            });
          }
        });
      }

      // Apply sorting
      if (sorting) {
        const { id, direction } = sorting;
        result.sort((a, b) => {
          const aValue = getNestedValue(a, id);
          const bValue = getNestedValue(b, id);

          if (aValue === bValue) return 0;

          let comparison = 0;
          if (typeof aValue === "number" && typeof bValue === "number") {
            comparison = aValue - bValue;
          } else {
            comparison = String(aValue).localeCompare(String(bValue));
          }

          return direction === "asc" ? comparison : -comparison;
        });
      }

      return result;
    }, [
      data,
      columns,
      globalFilter,
      columnFilters,
      sorting,
      enableGlobalSearch,
      enableColumnFilters,
    ]);

    // Pagination
    const totalPages = Math.ceil(filteredAndSortedData.length / pageSize);
    const paginatedData = enablePagination
      ? filteredAndSortedData.slice(
          currentPage * pageSize,
          (currentPage + 1) * pageSize
        )
      : filteredAndSortedData;

    // Export functionality
    const handleExport = useCallback(
      (format: "csv" | "json") => {
        if (onExport) {
          onExport(format);
          return;
        }

        const dataToExport = enableRowSelection
          ? filteredAndSortedData.filter((_, index) => selectedRows.has(index))
          : filteredAndSortedData;

        if (dataToExport.length === 0) {
          toast.error("No data to export");
          return;
        }

        if (format === "csv") {
          const csvContent = convertToCSV(dataToExport);
          downloadCSV(csvContent, "data-table-export.csv");
          toast.success(`Exported ${dataToExport.length} rows to CSV`);
        } else {
          const jsonContent = JSON.stringify(dataToExport, null, 2);
          downloadFile(
            jsonContent,
            "data-table-export.json",
            "application/json"
          );
          toast.success(`Exported ${dataToExport.length} rows to JSON`);
        }
      },
      [filteredAndSortedData, enableRowSelection, selectedRows, onExport]
    );

    const convertToCSV = (data: any[]): string => {
      if (data.length === 0) return "";

      const visibleCols = columns.filter((col) =>
        visibleColumns.has(String(col.accessorKey))
      );
      const headers = visibleCols.map((col) => col.header);
      const csvHeaders = headers.join(",");

      const csvRows = data.map((row) => {
        return visibleCols
          .map((col) => {
            const value = getNestedValue(row, String(col.accessorKey));
            const formattedValue = formatCellValue(value, col.getVisibleValue);
            if (
              typeof formattedValue === "string" &&
              formattedValue.includes(",")
            ) {
              return `"${formattedValue.replace(/"/g, '""')}"`;
            }
            return formattedValue;
          })
          .join(",");
      });

      return [csvHeaders, ...csvRows].join("\n");
    };

    const downloadCSV = (content: string, filename: string) => {
      const blob = new Blob([content], { type: "text/csv;charset=utf-8;" });
      const link = document.createElement("a");
      link.href = URL.createObjectURL(blob);
      link.download = filename;
      link.click();
    };

    const downloadFile = (content: string, filename: string, type: string) => {
      const blob = new Blob([content], { type });
      const link = document.createElement("a");
      link.href = URL.createObjectURL(blob);
      link.download = filename;
      link.click();
    };

    // Handle sorting
    const handleSort = (columnKey: string) => {
      if (!enableSorting) return;

      setSorting((prev) => {
        if (!prev || prev.id !== columnKey) {
          return { id: columnKey, direction: "asc" };
        }
        if (prev.direction === "asc") {
          return { id: columnKey, direction: "desc" };
        }
        return null;
      });
    };

    // Handle column visibility
    const handleColumnVisibility = (columnId: string, visible: boolean) => {
      setVisibleColumns((prev) => {
        const newSet = new Set(prev);
        if (visible) {
          newSet.add(columnId);
        } else {
          newSet.delete(columnId);
        }
        return newSet;
      });
    };

    // Handle row selection
    const handleRowSelection = (index: number, selected: boolean) => {
      setSelectedRows((prev) => {
        const newSet = new Set(prev);
        if (selected) {
          newSet.add(index);
        } else {
          newSet.delete(index);
        }
        return newSet;
      });
    };

    // Select all rows
    const handleSelectAll = (selected: boolean) => {
      if (selected) {
        setSelectedRows(new Set(paginatedData.map((_, index) => index)));
      } else {
        setSelectedRows(new Set());
      }
    };

    // Get all selected for pagination
    const isAllPageRowsSelected =
      selectedRows.size === paginatedData.length && paginatedData.length > 0;
    const isSomePageRowsSelected =
      selectedRows.size > 0 && selectedRows.size < paginatedData.length;

    // Focus search method
    const focusSearch = useCallback(() => {
      searchInputRef.current?.focus();
    }, []);

    // Expose focusSearch method via ref
    React.useImperativeHandle(ref, () => ({
      focusSearch,
    }));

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
      <div className={`space-y-2 ${className}`}>
        {/* Header */}
        {(title || enableGlobalSearch || enableColumnVisibility) && (
          <div className="flex items-center justify-between">
            <div>
              {title && <h2 className="text-lg font-semibold">{title}</h2>}
              {subtitle && <p className="text-sm text-gray-600">{subtitle}</p>}
            </div>
            <div className="flex items-center space-x-2">
              {enableRowSelection && selectedRows.size > 0 && (
                <div className="flex-1 text-sm text-muted-foreground">
                  {selectedRows.size} row(s) selected.
                </div>
              )}
              {enableColumnVisibility && (
                <ColumnVisibilityDropdown
                  columns={columns}
                  visibleColumns={visibleColumns}
                  onColumnVisibilityChange={handleColumnVisibility}
                />
              )}
              {(onExport || filteredAndSortedData.length > 0) && (
                <DropdownMenu>
                  <DropdownMenuTrigger asChild>
                    <Button variant="outline" size="sm">
                      <Download className="h-4 w-4 mr-2" />
                      Export
                    </Button>
                  </DropdownMenuTrigger>
                  <DropdownMenuContent align="end">
                    <DropdownMenuItem onClick={() => handleExport("csv")}>
                      Export as CSV
                    </DropdownMenuItem>
                    <DropdownMenuItem onClick={() => handleExport("json")}>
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
          {enableColumnFilters && (
            <DropdownMenu>
              <DropdownMenuTrigger asChild>
                <Button variant="outline" size="sm">
                  <Filter className="h-4 w-4 mr-2" />
                  Filters
                </Button>
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end" className="w-[200px]">
                <DropdownMenuLabel>Clear all filters</DropdownMenuLabel>
                <DropdownMenuSeparator />
                <DropdownMenuItem onClick={() => setColumnFilters({})}>
                  Clear column filters
                </DropdownMenuItem>
                <DropdownMenuItem onClick={() => setGlobalFilter("")}>
                  Clear search
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
          )}
        </div>

        {/* Table */}
        <div className="rounded-md border flex-1 min-h-0">
          <div
            className="overflow-auto h-full"
            style={{
              maxHeight:
                typeof maxHeight === "number" ? `${maxHeight}px` : maxHeight,
            }}
          >
            <Table>
              <TableHeader
                className={stickyHeader ? "sticky top-0 bg-background/50" : ""}
              >
                <TableRow>
                  {/* Row selection column */}
                  {enableRowSelection && (
                    <TableHead className="w-8 pl-2">
                      <Checkbox
                        checked={isAllPageRowsSelected}
                        onCheckedChange={handleSelectAll}
                      />
                    </TableHead>
                  )}

                  {/* Data columns */}
                  {columns
                    .filter((col) =>
                      visibleColumns.has(String(col.accessorKey))
                    )
                    .map((column) => (
                      <TableHead
                        key={String(column.accessorKey)}
                        className={
                          enableSorting && column.enableSorting !== false
                            ? "cursor-pointer select-none"
                            : ""
                        }
                        style={{ width: column.size }}
                        onClick={() => handleSort(String(column.accessorKey))}
                      >
                        <div className="flex items-center space-x-2">
                          <span>{column.header}</span>
                          {enableSorting && column.enableSorting !== false && (
                            <SortIndicator
                              sortDirection={
                                sorting?.id === column.accessorKey
                                  ? sorting.direction
                                  : null
                              }
                            />
                          )}
                        </div>
                        {enableColumnFilters &&
                          column.enableColumnFilter !== false && (
                            <div className="mt-2">
                              <ColumnFilter
                                filterValue={
                                  columnFilters[String(column.accessorKey)] ||
                                  ""
                                }
                                onFilterChange={(value) =>
                                  setColumnFilters((prev) => ({
                                    ...prev,
                                    [String(column.accessorKey)]: value,
                                  }))
                                }
                              />
                            </div>
                          )}
                      </TableHead>
                    ))}
                </TableRow>
              </TableHeader>
              <TableBody>
                {paginatedData.length ? (
                  paginatedData.map((row, rowIndex) => (
                    <TableRow
                      key={rowIndex}
                      className={
                        onRowClick ? "cursor-pointer hover:bg-muted/50" : ""
                      }
                      onClick={() => onRowClick?.(row)}
                    >
                      {/* Row selection cell */}
                      {enableRowSelection && (
                        <TableCell className="pl-2">
                          <Checkbox
                            checked={selectedRows.has(rowIndex)}
                            onCheckedChange={(checked) =>
                              handleRowSelection(rowIndex, checked)
                            }
                          />
                        </TableCell>
                      )}

                      {/* Data cells */}
                      {columns
                        .filter((col) =>
                          visibleColumns.has(String(col.accessorKey))
                        )
                        .map((column) => (
                          <TableCell
                            key={String(column.accessorKey)}
                            style={{ width: column.size }}
                          >
                            {column.cell
                              ? column.cell({ row, index: rowIndex })
                              : formatCellValue(
                                  getNestedValue(
                                    row,
                                    String(column.accessorKey)
                                  ),
                                  column.getVisibleValue
                                )}
                          </TableCell>
                        ))}
                    </TableRow>
                  ))
                ) : (
                  <TableRow>
                    <TableCell
                      colSpan={columns.length + (enableRowSelection ? 1 : 0)}
                      className="h-24 text-center"
                    >
                      {emptyMessage}
                    </TableCell>
                  </TableRow>
                )}
              </TableBody>
            </Table>
          </div>
        </div>

        {/* Pagination */}
        {enablePagination && (
          <div className="flex items-center text-sm justify-between space-x-2">
            <div className="flex-1 text-sm text-muted-foreground">
              {selectedRows.size > 0 && (
                <>
                  {selectedRows.size} of {filteredAndSortedData.length} row(s)
                  selected.
                </>
              )}
              {selectedRows.size === 0 && (
                <>{filteredAndSortedData.length} total row(s).</>
              )}
            </div>
            <div className="flex items-center space-x-2">
              <p className="font-medium text-muted-foreground">Rows per page</p>
              <Select
                value={String(pageSize)}
                onValueChange={(value) => {
                  setPageSize(Number(value));
                  setCurrentPage(0);
                }}
              >
                <SelectTrigger className="h-10 w-[70px]">
                  <SelectValue placeholder={`${pageSize}`} />
                </SelectTrigger>
                <SelectContent>
                  {pageSizeOptions.map((size) => (
                    <SelectItem key={size} value={String(size)}>
                      {size}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
            {totalPages > 1 && (
              <div className="flex items-center space-x-6 lg:space-x-8">
                <div className="flex w-[100px] items-center justify-center font-medium text-muted-foreground">
                  Page {currentPage + 1} of {totalPages}
                </div>
                <div className="flex items-center space-x-2">
                  <Button
                    variant="outline"
                    className="hidden h-8 w-8 p-0 lg:flex"
                    onClick={() => setCurrentPage(0)}
                    disabled={currentPage === 0}
                  >
                    <span className="sr-only">Go to first page</span>
                    <ChevronsLeft className="h-4 w-4" />
                  </Button>
                  <Button
                    variant="outline"
                    className="h-8 w-8 p-0"
                    onClick={() =>
                      setCurrentPage((prev) => Math.max(0, prev - 1))
                    }
                    disabled={currentPage === 0}
                  >
                    <span className="sr-only">Go to previous page</span>
                    <ChevronLeft className="h-4 w-4" />
                  </Button>
                  <Button
                    variant="outline"
                    className="h-8 w-8 p-0"
                    onClick={() =>
                      setCurrentPage((prev) =>
                        Math.min(totalPages - 1, prev + 1)
                      )
                    }
                    disabled={currentPage >= totalPages - 1}
                  >
                    <span className="sr-only">Go to next page</span>
                    <ChevronRight className="h-4 w-4" />
                  </Button>
                  <Button
                    variant="outline"
                    className="hidden h-8 w-8 p-0 lg:flex"
                    onClick={() => setCurrentPage(totalPages - 1)}
                    disabled={currentPage >= totalPages - 1}
                  >
                    <span className="sr-only">Go to last page</span>
                    <ChevronsRight className="h-4 w-4" />
                  </Button>
                </div>
              </div>
            )}
          </div>
        ) || (
          <>
            <div className="flex items-center text-sm justify-between space-x-2">
              <div className="flex-1 text-sm text-muted-foreground">
                {selectedRows.size > 0 && (
                  <>
                    {selectedRows.size} of {filteredAndSortedData.length} row(s)
                    selected.
                  </>
                )}
                {selectedRows.size === 0 && (
                  <>{filteredAndSortedData.length} total row(s).</>
                )}
              </div>
            </div>
          </>
        )}

        {/* Custom footer */}
        {footer && (
          <div className={stickyFooter ? "sticky bottom-0 bg-background" : ""}>
            {footer}
          </div>
        )}
      </div>
    );
  }
);

DataTable.displayName = "DataTable";

// Export utility function for getting nested object values
export { getNestedValue };
