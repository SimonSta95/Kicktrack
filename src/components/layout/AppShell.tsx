import { lazy, Suspense, useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { ChevronDown, LogOut, type LucideIcon } from "lucide-react";
import { matchPath, useLocation, useNavigate } from "react-router-dom";
import { SECTIONS } from "@/app/sections";
import { BrandLogo } from "@/components/branding/BrandLogo";
import { Button } from "@/components/ui/button";
import { getAccountBootstrap } from "@/features/account/api";
import type { AccountUser, LeagueSummary } from "@/features/account/types";
import { logout } from "@/features/auth/api";
import type { PlayerDetailContext } from "@/features/player-detail/types";
import { useWatchlist } from "@/features/watchlist/use-watchlist";
import { errorMessage } from "@/lib/error-message";
import { SectionContent } from "./SectionContent";
import { ContentLoading, InlineError, ShellError, ShellLoading } from "./ShellStates";
import "./app-shell.css";

const PlayerDetailPage = lazy(() => import("@/features/player-detail/PlayerDetailPage").then((module) => ({ default: module.PlayerDetailPage })));

const ACTIVE_LEAGUE_KEY = "kicktrack.activeLeagueId";

type PlayerRouteState = { playerDetailContext?: PlayerDetailContext; playerDetailReturnTo?: string } | null;

export function AppShell() {
  const navigate = useNavigate();
  const location = useLocation();
  const queryClient = useQueryClient();
  const [chosenLeagueId, setChosenLeagueId] = useState<string | null>(null);
  const [logoutError, setLogoutError] = useState<string | null>(null);
  const playerId = matchPath("/players/:playerId", location.pathname)?.params.playerId ?? null;
  const playerLeagueId = playerId ? new URLSearchParams(location.search).get("leagueId") : null;
  const section = playerId ? null : SECTIONS.find((item) => item.path === location.pathname) ?? SECTIONS[0];

  const bootstrapQuery = useQuery({ queryKey: ["account", "bootstrap"], queryFn: getAccountBootstrap });
  const leagues = bootstrapQuery.data?.leagues ?? [];
  const leagueId = [chosenLeagueId, playerLeagueId, localStorage.getItem(ACTIVE_LEAGUE_KEY)]
    .find((id) => leagues.some((league) => league.id === id)) ?? leagues[0]?.id ?? null;
  // Pin the first resolved league so that opening a player cannot change it.
  useEffect(() => {
    if (leagueId && !chosenLeagueId) setChosenLeagueId(leagueId);
  }, [chosenLeagueId, leagueId]);

  // Mounted here so that hints also arrive while another page is open.
  const watchlistQuery = useWatchlist(leagueId);
  const unreadHints = watchlistQuery.data?.alerts.filter((alert) => !alert.read).length ?? 0;

  function changeLeague(nextLeagueId: string) {
    localStorage.setItem(ACTIVE_LEAGUE_KEY, nextLeagueId);
    setChosenLeagueId(nextLeagueId);
    if (playerId) {
      const query = new URLSearchParams({ leagueId: nextLeagueId });
      navigate(`/players/${encodeURIComponent(playerId)}?${query.toString()}`, { replace: true, state: location.state });
    }
  }

  async function handleLogout() {
    setLogoutError(null);
    try {
      await logout();
    } catch (error) {
      setLogoutError(errorMessage(error, "Die Abmeldung ist fehlgeschlagen."));
      return;
    }
    localStorage.removeItem(ACTIVE_LEAGUE_KEY);
    queryClient.clear();
    queryClient.setQueryData(["auth", "session"], { authenticated: false, tokenExpiresAt: null, remembered: false });
    navigate("/login", { replace: true });
  }

  if (bootstrapQuery.isError && !bootstrapQuery.data) {
    return (
      <ShellError
        title="Account konnte nicht geladen werden"
        message={logoutError ?? errorMessage(bootstrapQuery.error, "Kickbase hat die Anfrage nicht wie erwartet beantwortet.")}
        retry={() => bootstrapQuery.refetch()}
        logout={handleLogout}
      />
    );
  }
  if (!bootstrapQuery.data) return <ShellLoading label="Account und Ligen werden geladen …" />;

  const routeState = location.state as PlayerRouteState;
  return (
    <div className="app-shell">
      <aside className="app-sidebar">
        <div className="app-sidebar__brand">
          <BrandLogo />
          <span className="app-sidebar__product">KICKTRACK</span>
        </div>
        <nav className="app-nav" aria-label="Hauptnavigation">
          {SECTIONS.map((item) => (
            <NavItem
              key={item.id}
              Icon={item.Icon}
              label={item.label}
              active={item === section}
              badge={item.id === "watchlist" ? unreadHints : 0}
              onClick={() => navigate(item.path)}
            />
          ))}
        </nav>
        <SidebarFooter user={bootstrapQuery.data.user} logoutError={logoutError} onLogout={handleLogout} />
      </aside>

      <div className="app-workspace">
        <header className="app-topbar">
          <LeagueSwitcher leagues={leagues} value={leagueId} onChange={changeLeague} />
        </header>
        <main className="app-content">
          <Suspense fallback={<ContentLoading />}>
            {!leagueId ? (
              <InlineError message="Für diesen Account wurde keine Liga gefunden. Tritt zuerst in Kickbase einer Liga bei." retry={() => bootstrapQuery.refetch()} />
            ) : section ? (
              <SectionContent section={section.id} leagueId={leagueId} />
            ) : (
              <PlayerDetailPage
                request={{ playerId: playerId!, leagueId: playerLeagueId ?? leagueId, context: routeState?.playerDetailContext }}
                onClose={() => navigate(routeState?.playerDetailReturnTo ?? "/")}
              />
            )}
          </Suspense>
        </main>
      </div>
    </div>
  );
}

function NavItem({ Icon, label, active, badge, onClick }: {
  Icon: LucideIcon;
  label: string;
  active: boolean;
  badge: number;
  onClick: () => void;
}) {
  return (
    <button type="button" className={`app-nav__item${active ? " is-active" : ""}`} aria-current={active ? "page" : undefined} onClick={onClick}>
      <span className="app-nav__icon"><Icon size={18} /></span>
      <span>{label}</span>
      {badge ? <span className="app-nav__badge" aria-label={`${badge} neue Hinweise`}>{badge > 99 ? "99+" : badge}</span> : null}
    </button>
  );
}

function LeagueSwitcher({ leagues, value, onChange }: { leagues: LeagueSummary[]; value: string | null; onChange: (leagueId: string) => void }) {
  return (
    <div className="league-switcher-wrap">
      <span className="league-switcher-label">Aktive Liga</span>
      <div className="league-switcher">
        <select aria-label="Aktive Liga auswählen" value={value ?? ""} onChange={(event) => onChange(event.target.value)}>
          {leagues.map((league) => <option key={league.id} value={league.id}>{league.name}</option>)}
        </select>
        <ChevronDown size={15} aria-hidden />
      </div>
    </div>
  );
}

function SidebarFooter({ user, logoutError, onLogout }: { user: AccountUser; logoutError: string | null; onLogout: () => void }) {
  const version = useAppVersion();
  return (
    <div className="app-sidebar__footer">
      <div className="account-mini">
        <span className="account-mini__avatar">{(user.username ?? user.email ?? "K").slice(0, 1).toUpperCase()}</span>
        <div className="account-mini__text">
          <strong>{user.username ?? "Kickbase"}</strong>
          <span>{user.email ?? "Account verbunden"}</span>
        </div>
      </div>
      <Button variant="ghost" className="app-sidebar__logout" onClick={onLogout}>
        <LogOut size={16} /> Abmelden
      </Button>
      {logoutError ? <p className="app-sidebar__error" role="alert">{logoutError}</p> : null}
      <span className="app-sidebar__version" aria-label={version ? `KickTrack Version ${version}` : "KickTrack Version wird geladen"}>
        Version {version ?? "…"}
      </span>
    </div>
  );
}

function useAppVersion() {
  const [version, setVersion] = useState<string | null>(null);
  useEffect(() => {
    let active = true;
    getVersion()
      .then((current) => { if (active) setVersion(current); })
      .catch(() => { if (active && import.meta.env.DEV) setVersion("dev"); });
    return () => { active = false; };
  }, []);
  return version;
}
