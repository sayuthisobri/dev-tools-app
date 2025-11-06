import React, { useMemo, useCallback, useRef } from 'react';
import ReactDataGrid from 'react-data-grid';
import type { Column } from 'react-data-grid';
import { cn } from '@/lib/utils';

interface CustomColumn<T> {
  key: string;
  header: string;
  render?: (item: T, index: number) => React.ReactNode;
  className?: string;
  sortable?: boolean;
  filterable?: boolean;
}

interface TableProps<T extends { [key: string]: any }> {
  data: T[];
  columns: CustomColumn<T>[];
  loading?: boolean;
  emptyMessage?: string;
  className?: string;
  virtualized?: boolean;
  height?: number;
}

// Helper function to get nested property value
const getNestedValue = (obj: any, path: string) => {
  return path.split('.').reduce((current: any, key: string) => {
    return current && current[key] !== undefined ? current[key] : null;
  }, obj);
};

// Custom formatter component for rendering cells
const CustomCellFormatter = ({ value, row, rowIdx }: { value: any; row: any; rowIdx: number }) => {
  return value || '-';
};

function Table<T extends { [key: string]: any }>({
  data,
  columns,
  loading = false,
  emptyMessage = "No data available",
  className,
  virtualized = false,
  height = 400,
}: TableProps<T>) {
  const gridRef = useRef<any>(null);

  // Convert our custom column format to react-data-grid format
  const gridColumns = useMemo<Column<T>[]>(() => {
    return columns.map((col): Column<T> => ({
      key: col.key as keyof T,
      name: col.header,
      width: 120, // Default width
      sortable: col.sortable !== false,
      cellClass: col.className || '',
      formatter: (props) => {
        if (col.render) {
          return col.render(props.row, props.rowIdx);
        }
        const value = getNestedValue(props.row, col.key);
        return value || '-';
      }
    }));
  }, [columns]);

  // Process data for react-data-grid - ensure all rows have unique IDs
  const gridData = useMemo(() => {
    if (!data || data.length === 0) return [];
    return data.map((row, index) => ({
      ...row,
      id: row.id || index, // Ensure each row has an id
    }));
  }, [data]);

  if (loading) {
    return (
      <div className={cn("flex items-center justify-center p-8", className)}>
        <div className="text-gray-500">Loading...</div>
      </div>
    );
  }

  if (!data || data.length === 0) {
    return (
      <div className={cn("flex items-center justify-center p-8", className)}>
        <div className="text-gray-500">{emptyMessage}</div>
      </div>
    );
  }

  return (
    <div className={cn("border rounded-lg", className)}>
      <ReactDataGrid
        ref={gridRef}
        columns={gridColumns}
        rows={gridData}
        rowHeight={40}
        headerRowHeight={40}
        minHeight={virtualized ? height : undefined}
        minColumnWidth={80}
        enableCellSelect={false}
        enableCellAutoFocus={false}
      />
    </div>
  );
}

export { Table, type CustomColumn as Column, type TableProps };