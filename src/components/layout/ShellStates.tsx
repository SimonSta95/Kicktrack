import { BrandLogo } from "@/components/branding/BrandLogo";
import { Button } from "@/components/ui/button";

export function ShellLoading({ label }: { label: string }) {
  return (
    <div className="shell-state">
      <BrandLogo />
      <div className="shell-state__loader" />
      <p>{label}</p>
    </div>
  );
}

export function ShellError({ title, message, retry, logout }: {
  title: string;
  message: string;
  retry: () => void;
  logout: () => void;
}) {
  return (
    <div className="shell-error-screen">
      <BrandLogo />
      <p className="eyebrow">Verbindung fehlgeschlagen</p>
      <h1>{title}</h1>
      <p>{message}</p>
      <div>
        <Button onClick={retry}>Erneut versuchen</Button>
        <Button variant="ghost" onClick={logout}>Abmelden</Button>
      </div>
    </div>
  );
}

export function ContentLoading() {
  return (
    <div className="content-loading">
      <div className="skeleton skeleton-title" />
      <div className="skeleton-grid">
        {Array.from({ length: 3 }, (_, index) => (
          <div key={index} className="skeleton skeleton-card" />
        ))}
      </div>
    </div>
  );
}

export function TableLoading() {
  return (
    <div className="content-loading">
      <div className="skeleton skeleton-title" />
      <div className="skeleton skeleton-toolbar" />
      <div className="skeleton skeleton-table" />
    </div>
  );
}

export function InlineError({ message, retry }: { message: string; retry: () => void }) {
  return (
    <div className="inline-error">
      <strong>Daten konnten nicht geladen werden.</strong>
      <p>{message}</p>
      <Button onClick={retry}>Erneut versuchen</Button>
    </div>
  );
}
