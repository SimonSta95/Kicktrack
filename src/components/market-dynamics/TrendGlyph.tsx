import type { MarketDynamicsCode } from "@/features/analytics/player-analytics";

type Shape = {
  /** Drawn for a rising value; falling values mirror it. */
  path: string;
  /** Second, faded stroke: the movement is losing strength. */
  faded?: string;
  strokeWidth?: number;
};

/*
 * Built from the shapes of the Kickbase logo: heavy strokes with straight ends,
 * 30° slopes and corners that are rounded on the outside.
 */
const FRONT = "M3 11 12 5.8 21 11";
const BACK = "M3 19 12 13.8 21 19";
const DOUBLE: Shape = { path: `${FRONT} ${BACK}` };
const SINGLE: Shape = { path: "M3 14.8 12 9.6 21 14.8", strokeWidth: 4.6 };
const FADING: Shape = { path: BACK, faded: FRONT };
const TURN: Shape = { path: "M2.6 6.6 8 15.8 Q9.2 17.8 11.2 16.6 L19.5 5.4 M12.2 5 H20.2 V13", strokeWidth: 3.9 };
const LEVEL: Shape = { path: "M3 8 H21 M3 16 H21" };
const DOTS: Shape = { path: "M2.6 12 H6.8 M9.9 12 H14.1 M17.2 12 H21.4" };

const GLYPHS: Record<MarketDynamicsCode, { shape: Shape; falling?: boolean }> = {
  ACCELERATING_UP: { shape: DOUBLE },
  STABLE_UP: { shape: SINGLE },
  SLOWING_UP: { shape: FADING },
  TURNING_UP: { shape: TURN },
  SIDEWAYS: { shape: LEVEL },
  TURNING_DOWN: { shape: TURN, falling: true },
  RECOVERING: { shape: FADING, falling: true },
  STABLE_DOWN: { shape: SINGLE, falling: true },
  ACCELERATING_DOWN: { shape: DOUBLE, falling: true },
  UNKNOWN: { shape: DOTS },
};

export function TrendGlyph({ code, size = 18 }: { code: MarketDynamicsCode; size?: number }) {
  const { shape, falling } = GLYPHS[code];
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={shape.strokeWidth ?? 4.2} strokeLinejoin="round" aria-hidden>
      <g transform={falling ? "matrix(1 0 0 -1 0 24)" : undefined}>
        <path d={shape.path} />
        {shape.faded ? <path d={shape.faded} opacity={0.38} /> : null}
      </g>
    </svg>
  );
}
