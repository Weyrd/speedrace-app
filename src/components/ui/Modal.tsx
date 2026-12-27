import type { ComponentProps, ReactNode } from "react";
import { Dialog } from "radix-ui";
import { cn } from "../../lib/utils";

interface ModalProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  className?: string;
  layerClassName?: string;
  children: ReactNode;
}

export function Modal({
  open,
  onOpenChange,
  className,
  layerClassName = "z-modal",
  children,
}: ModalProps) {
  return (
    <Dialog.Root open={open} onOpenChange={onOpenChange}>
      <Dialog.Portal>
        <Dialog.Overlay
          className={cn("fixed inset-0 bg-black/70", layerClassName)}
        />
        <Dialog.Content
          className={cn(
            "fixed inset-0 flex items-center justify-center outline-none",
            layerClassName,
          )}
        >
          <div
            className={cn(
              "bg-sdr-surface-card border border-sdr-edge rounded-sm shadow-lg mx-3 p-5 w-full max-w-xs",
              className,
            )}
          >
            {children}
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

function ModalTitle({
  className,
  ...props
}: ComponentProps<typeof Dialog.Title>) {
  return (
    <Dialog.Title
      {...props}
      className={cn(
        "font-display! text-lg! font-bold tracking-normal! text-sdr-text-primary uppercase",
        className,
      )}
    />
  );
}

function ModalDescription({
  className,
  ...props
}: ComponentProps<typeof Dialog.Description>) {
  return (
    <Dialog.Description
      {...props}
      className={cn("text-sm! tracking-normal! text-sdr-text-muted", className)}
    />
  );
}

Modal.Title = ModalTitle;
Modal.Description = ModalDescription;
