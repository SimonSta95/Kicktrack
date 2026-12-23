import { useState, type PointerEvent as ReactPointerEvent } from "react";
import { useElementSize } from "@/hooks/use-element-size";
import { dateOnlyToUtcMs } from "@/lib/date-only";
import { formatCurrency, formatShortDate } from "@/lib/format";
import type { MarketValuePoint } from "./types";

/** Space around the curve in pixels; the value labels sit in the left one. */
const PADDING = { top: 20, right: 16, bottom: 20, left: 92 };

export function MarketValueChart({ points }: { points: MarketValuePoint[] }) {
  // Drawn in real pixels, so the curve fills every window width and the pointer
  // position needs no conversion.
  const { ref, width, height } = useElementSize<HTMLDivElement>();
  const [hoveredIndex, setHoveredIndex] = useState<number | null>(null);

  const values = points.map((point) => point.value);
  const min = Math.min(...values);
  const max = Math.max(...values);
  const firstDay = dateOnlyToUtcMs(points[0].date);
  const days = Math.max(dateOnlyToUtcMs(points[points.length - 1].date) - firstDay, 1);
  const right = width - PADDING.right;
  const bottom = height - PADDING.bottom;

  const xOf = (date: string) => PADDING.left + ((dateOnlyToUtcMs(date) - firstDay) / days) * (right - PADDING.left);
  const yOf = (value: number) => max === min
    ? (PADDING.top + bottom) / 2
    : bottom - ((value - min) / (max - min)) * (bottom - PADDING.top);

  const coords = points.map((point) => ({ ...point, x: xOf(point.date), y: yOf(point.value) }));
  const path = coords.map((point, index) => `${index ? "L" : "M"}${point.x.toFixed(1)},${point.y.toFixed(1)}`).join(" ");
  const area = `${path} L${coords[coords.length - 1].x.toFixed(1)},${bottom} L${coords[0].x.toFixed(1)},${bottom} Z`;
  // The range can shrink while a day is still marked.
  const hovered = hoveredIndex == null ? undefined : coords[hoveredIndex];

  function handlePointerMove(event: ReactPointerEvent<SVGSVGElement>) {
    const pointerX = event.clientX - event.currentTarget.getBoundingClientRect().left;
    setHoveredIndex(coords.reduce((best, point, index) => (
      Math.abs(point.x - pointerX) < Math.abs(coords[best].x - pointerX) ? index : best
    ), 0));
  }

  return (
    <div className="mv-chart" ref={ref}>
      {width > 0 ? (
        <svg
          width={width}
          height={height}
          role="img"
          aria-label={`Marktwertverlauf, niedrigster Wert ${formatCurrency(min)}, höchster Wert ${formatCurrency(max)}`}
          onPointerMove={handlePointerMove}
          onPointerLeave={() => setHoveredIndex(null)}
        >
          <defs>
            <linearGradient id="mv-fill" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0" stopColor="currentColor" stopOpacity=".24" />
              <stop offset="1" stopColor="currentColor" stopOpacity="0" />
            </linearGradient>
          </defs>
          {(max === min ? [max] : [max, min]).map((value) => (
            <g key={value} className="mv-chart__level">
              <line x1={PADDING.left} x2={right} y1={yOf(value)} y2={yOf(value)} />
              <text x={PADDING.left - 10} y={yOf(value)} dy=".35em">{formatCurrency(value)}</text>
            </g>
          ))}
          <path className="mv-chart__area" d={area} />
          <path className="mv-chart__line" d={path} />
          {hovered ? (
            <>
              <line className="mv-chart__crosshair" x1={hovered.x} x2={hovered.x} y1={PADDING.top} y2={bottom} />
              <circle className="mv-chart__hover-point" cx={hovered.x} cy={hovered.y} r="5" />
            </>
          ) : null}
        </svg>
      ) : null}
      {hovered ? (
        <div
          className={`mv-chart__tooltip ${hovered.x > width * 0.72 ? "is-left" : ""}`}
          style={{ left: hovered.x, top: hovered.y }}
        >
          <span>{formatShortDate(hovered.date)} · nach 22 Uhr</span>
          <strong>{formatCurrency(hovered.value)}</strong>
        </div>
      ) : null}
    </div>
  );
}
