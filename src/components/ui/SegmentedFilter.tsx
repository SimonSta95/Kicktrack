import type { ReactNode } from "react";
import "./page-layout.css";

export type FilterOption<T> = {
  value: T;
  label: string;
  icon?: ReactNode;
  count?: number;
  title?: string;
};

/** Group of buttons of which exactly one is active. */
export function SegmentedFilter<T extends string | number>({ label, options, value, onChange }: {
  label: string;
  options: ReadonlyArray<FilterOption<T>>;
  value: T;
  onChange: (value: T) => void;
}) {
  return (
    <div className="segmented-filter" role="group" aria-label={label}>
      {options.map((option) => (
        <button
          type="button"
          key={option.value}
          title={option.title}
          aria-pressed={option.value === value}
          onClick={() => onChange(option.value)}
        >
          {option.icon}{option.label}{option.count == null ? null : <> <b>{option.count}</b></>}
        </button>
      ))}
    </div>
  );
}
