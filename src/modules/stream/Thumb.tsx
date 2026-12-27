import { useQuery } from "@tanstack/react-query";

export function Thumb({
  queryKey,
  fetcher,
}: {
  queryKey: readonly unknown[];
  fetcher: () => Promise<string>;
}) {
  const { data, isError } = useQuery({
    queryKey,
    queryFn: fetcher,
    staleTime: 30_000,
    retry: false,
  });
  if (isError) {
    return (
      <div className="flex size-full items-center justify-center">
        <span className="text-sm text-sdr-text-subtle">-</span>
      </div>
    );
  }
  if (!data) {
    return <div className="size-full animate-pulse bg-sdr-edge" />;
  }
  return (
    <img
      src={`data:image/jpeg;base64,${data}`}
      alt=""
      className="size-full object-contain"
    />
  );
}
