import { BadgeEuro, BarChart3, CalendarRange, ClipboardList, Radio, ShoppingBag, Star, Trophy, UsersRound, type LucideIcon } from "lucide-react";

export type SectionId = "overview" | "squad" | "planner" | "league" | "live" | "market" | "watchlist" | "fair-value" | "fixtures";

/** Main navigation. The router creates one route per entry. */
export const SECTIONS: Array<{ id: SectionId; path: string; label: string; Icon: LucideIcon }> = [
  { id: "overview", path: "/", label: "Übersicht", Icon: BarChart3 },
  { id: "squad", path: "/squad", label: "Kader", Icon: UsersRound },
  { id: "planner", path: "/planner", label: "Planer", Icon: ClipboardList },
  { id: "league", path: "/league", label: "Liga", Icon: Trophy },
  { id: "live", path: "/live", label: "Live", Icon: Radio },
  { id: "market", path: "/market", label: "Markt", Icon: ShoppingBag },
  { id: "watchlist", path: "/watchlist", label: "Merkliste", Icon: Star },
  { id: "fair-value", path: "/fair-value", label: "Fair Value", Icon: BadgeEuro },
  { id: "fixtures", path: "/fixtures", label: "Gegnerstärke", Icon: CalendarRange },
];
