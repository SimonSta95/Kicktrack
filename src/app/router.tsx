import { Navigate, createHashRouter } from "react-router-dom";
import { AppShell } from "@/components/layout/AppShell";
import { LoginPage } from "@/features/auth/LoginPage";
import { ProtectedRoute } from "@/features/auth/ProtectedRoute";
import { PlayerDetailProvider } from "@/features/player-detail/PlayerDetailProvider";
import { AppRouteError } from "./AppRouteError";
import { SECTIONS } from "./sections";

const protectedShell = (
  <PlayerDetailProvider>
    <ProtectedRoute>
      <AppShell />
    </ProtectedRoute>
  </PlayerDetailProvider>
);

export const router = createHashRouter([
  ...[...SECTIONS.map((section) => section.path), "/players/:playerId"].map((path) => ({
    path,
    element: protectedShell,
    errorElement: <AppRouteError />,
  })),
  { path: "/login", element: <LoginPage />, errorElement: <AppRouteError /> },
  { path: "*", element: <Navigate to="/" replace /> },
]);
