import type { PlayerTransfer } from "./types";

export const KICKBASE = "Kickbase";

export type TransferStep = PlayerTransfer & {
  /** Previous owner; null when the history does not reveal it. */
  from: string | null;
  to: string;
};

/**
 * Kickbase only names the new owner of each transfer, and none when the player
 * went back to Kickbase. The previous owner is whoever received the player in
 * the transfer before. Expects the newest transfer first.
 */
export function buildTransferChain(transfers: PlayerTransfer[]): TransferStep[] {
  return transfers.map((transfer, index) => {
    const previous = transfers[index + 1];
    // The same owner twice in a row means that a transfer in between is missing.
    const known = previous && ownerKey(previous) !== ownerKey(transfer);
    return { ...transfer, from: known ? ownerName(previous) : null, to: ownerName(transfer) };
  });
}

function ownerKey(transfer: PlayerTransfer) {
  return transfer.managerId ?? transfer.managerName ?? "";
}

function ownerName(transfer: PlayerTransfer) {
  if (transfer.managerName) return transfer.managerName;
  return transfer.managerId ? "Unbekannter Manager" : KICKBASE;
}
