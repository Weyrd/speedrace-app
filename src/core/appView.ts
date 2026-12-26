import {
  queryOptions,
  useQuery,
  type QueryClient,
} from "@tanstack/react-query";

import type { AppView, Screen } from "../models/AppView";
import { getView } from "./commands";
import { onView } from "./events";

export const VIEW_KEY = ["app-view"] as const;

const viewQuery = queryOptions({
  queryKey: VIEW_KEY,
  queryFn: () => Promise.reject<AppView>(new Error("followView is not called")),
  enabled: false,
  staleTime: Infinity,
  gcTime: Infinity,
});

export async function followView(
  client: QueryClient,
  onScreen: (before: Screen | undefined, after: Screen) => void,
): Promise<void> {
  const received = () => client.getQueryData(viewQuery.queryKey);
  const show = (view: AppView) => {
    const before = received()?.screen;
    client.setQueryData(viewQuery.queryKey, view);
    onScreen(before, view.screen);
  };
  await onView(show).listening;
  const view = await getView();
  if (!received()) show(view);
}

export function useAppView(): AppView | undefined {
  return useQuery(viewQuery).data;
}
