import React from "react";
import ReactDOM from "react-dom/client";
import { MutationCache, QueryClient, QueryClientProvider } from "@tanstack/react-query";
import App from "./App";
import "./index.css";

const mutationCache = new MutationCache({
  onError(error) {
    window.dispatchEvent(
      new CustomEvent("sqx-operation-error", {
        detail: error instanceof Error ? error.message : String(error),
      }),
    );
  },
});

const queryClient = new QueryClient({
  mutationCache,
  defaultOptions: {
    queries: { retry: 1, staleTime: 30_000 },
  },
});

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <QueryClientProvider client={queryClient}>
      <App />
    </QueryClientProvider>
  </React.StrictMode>,
);
