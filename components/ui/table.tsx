// Basic exports for compatibility
export const Table = ({ children, className }: { children: React.ReactNode; className?: string }) => {
  return <div className={`border rounded-lg ${className || ''}`}>{children}</div>;
};

export interface Column<T = any> {
  key: string;
  header: string;
  render?: (item: T, index: number) => React.ReactNode;
  className?: string;
  sortable?: boolean;
  filterable?: boolean;
}

export interface TableProps<T extends { [key: string]: any }> {
  data: T[];
  columns: Column<T>[];
  loading?: boolean;
  emptyMessage?: string;
  className?: string;
  virtualized?: boolean;
  height?: number;
}