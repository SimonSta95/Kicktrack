/** True for the backend error that means the Kickbase session is no longer usable. */
export function isSessionExpiredError(error: unknown): boolean {
  return typeof error === "object" && error !== null
    && (error as { code?: unknown }).code === "SESSION_EXPIRED";
}
