import type { PropsWithChildren } from "react";
import { MutationCache, QueryCache, QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { isSessionExpiredError } from "@/lib/session-error";

// Re-check the session once a request reports it as expired. ProtectedRoute then
// either continues with a renewed token or redirects to the login page.
function recheckExpiredSession(error: unknown) {
  if (isSessionExpiredError(error)) {
    void queryClient.invalidateQueries({ queryKey: ["auth", "session"] });
  }
}

const queryClient: QueryClient = new QueryClient({
  queryCache: new QueryCache({ onError: recheckExpiredSession }),
  mutationCache: new MutationCache({ onError: recheckExpiredSession }),
  defaultOptions: {
    queries: {
      retry: 1,
      staleTime: 30_000,
      refetchOnWindowFocus: false,
    },
  },
});

export function AppProviders({ children }: PropsWithChildren) {
  return <QueryClientProvider client={queryClient}>{children}</QueryClientProvider>;
}
