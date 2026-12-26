import type { ReactNode } from "react";

export function MessageScreen({
  icon,
  title,
  description,
  children,
}: {
  icon: ReactNode;
  title: string;
  description: string;
  children: ReactNode;
}) {
  return (
    <div className="flex h-full flex-col items-center justify-center gap-3 px-6 py-10 text-center">
      {icon}
      <p className="text-2xl text-text font-mono tracking-wide font-bold">
        {title}
      </p>
      <p className="text-xs text-dim font-mono tracking-wide leading-relaxed whitespace-pre-line">
        {description}
      </p>
      {children}
    </div>
  );
}
