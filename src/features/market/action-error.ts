import { errorMessage } from "../../lib/error-message.ts";

/** Failed market action, with the HTTP status so rejected bids can be told apart. */
export function marketActionError(error: unknown) {
  const message = errorMessage(error, "Kickbase hat die Aktion abgelehnt.");
  const status = typeof error === "object" && error !== null && "status" in error ? error.status : null;
  return typeof status === "number" ? `${message} (HTTP ${status})` : message;
}
