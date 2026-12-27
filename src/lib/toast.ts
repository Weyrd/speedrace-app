import { toast as sonner } from "sonner";

const ERROR_TOAST_DURATION_MS = 5000;

export const toast = {
  error(message: string, description?: string) {
    sonner.error(message, { description, duration: ERROR_TOAST_DURATION_MS });
  },
  warning(message: string, description?: string) {
    sonner.warning(message, { description });
  },
};
