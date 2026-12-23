import type { ReactNode } from "react";
import type { CellContext, HeaderContext, Row, SortDirection, Table } from "@tanstack/react-table";
import { ArrowDown, ArrowUp, ArrowUpDown } from "lucide-react";
import "./data-table.css";

type Props<T> = {
  table: Table<T>;
  className: string;
  rowClassName: (item: T) => string;
  rowLabel: (item: T) => string;
  onRowClick: (item: T) => void;
  /** Extra body rows after the data, e.g. placeholders or an empty hint. */
  children?: ReactNode;
};

/** Sortable table whose rows open something by click, Enter or Space. */
export function DataTable<T>({ table, className, rowClassName, rowLabel, onRowClick, children }: Props<T>) {
  return (
    <table className={className}>
      <thead>
        {table.getHeaderGroups().map((group) => (
          <tr key={group.id}>
            {group.headers.map(({ id, column, getContext }) => {
              const direction = column.getIsSorted();
              const label = renderTemplate(column.columnDef.header, getContext());
              return (
                <th key={id} className={`col-${column.id}`} aria-sort={ariaSort(direction)}>
                  <button type="button" className="table-sort" disabled={!column.getCanSort()} onClick={column.getToggleSortingHandler()}>
                    {label}
                    {column.getCanSort() ? <SortIcon direction={direction} /> : null}
                  </button>
                </th>
              );
            })}
          </tr>
        ))}
      </thead>
      <tbody>
        {table.getRowModel().rows.map((row) => <DataRow key={row.id} row={row} className={rowClassName(row.original)} label={rowLabel(row.original)} onOpen={onRowClick} />)}
        {children}
      </tbody>
    </table>
  );
}

function DataRow<T>({ row, className, label, onOpen }: { row: Row<T>; className: string; label: string; onOpen: (item: T) => void }) {
  return (
    <tr
      className={className}
      tabIndex={0}
      aria-label={label}
      onClick={() => onOpen(row.original)}
      onKeyDown={(event) => {
        // Keys pressed on a button inside the row belong to that button.
        if (event.target !== event.currentTarget) return;
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          onOpen(row.original);
        }
      }}
    >
      {row.getVisibleCells().map((cell) => (
        <td key={cell.id} className={`col-${cell.column.id}`}>{renderTemplate(cell.column.columnDef.cell, cell.getContext())}</td>
      ))}
    </tr>
  );
}

/**
 * Calls the template instead of mounting it as a component. Column definitions
 * are rebuilt when data arrives; as components, every cell would be mounted
 * anew, which closes open popovers and drops the keyboard focus.
 */
function renderTemplate<C extends CellContext<any, unknown> | HeaderContext<any, unknown>>(template: unknown, context: C): ReactNode {
  return typeof template === "function" ? template(context) : template as ReactNode;
}

function SortIcon({ direction }: { direction: false | SortDirection }) {
  if (direction === "asc") return <ArrowUp size={13} aria-hidden />;
  if (direction === "desc") return <ArrowDown size={13} aria-hidden />;
  return <ArrowUpDown size={13} className="table-sort__idle" aria-hidden />;
}

function ariaSort(direction: false | SortDirection) {
  return direction === "asc" ? "ascending" : direction === "desc" ? "descending" : undefined;
}
