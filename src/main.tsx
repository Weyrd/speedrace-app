import React from "react";
import ReactDOM from "react-dom/client";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { Tooltip } from "radix-ui";
import App from "./App";
import { followView } from "./core/appView";
import { logError } from "./core/commands";
import { playScreenSound } from "./modules/race/soundBetween";
import { showScreenToast } from "./modules/race/toastBetween";
import "./i18n";
import "./index.css";

const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      retry: false,
      refetchOnWindowFocus: false,
    },
  },
});

const logFailure = (failure: unknown) =>
  void logError(
    failure instanceof Error
      ? (failure.stack ?? failure.message)
      : JSON.stringify(failure),
  ).catch(() => undefined);

window.addEventListener("error", ({ error, message }) =>
  logFailure(error ?? message),
);
window.addEventListener("unhandledrejection", ({ reason }) =>
  logFailure(reason),
);

void followView(queryClient, (before, after) => {
  playScreenSound(before, after);
  showScreenToast(before, after);
});

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <QueryClientProvider client={queryClient}>
      <Tooltip.Provider delayDuration={200}>
        <App />
      </Tooltip.Provider>
    </QueryClientProvider>
  </React.StrictMode>,
);
