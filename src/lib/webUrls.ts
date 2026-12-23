const base = import.meta.env.DEV
  ? "http://localhost:3001"
  : (import.meta.env.WEB_BASE_URL as string);

export const webUrls = {
  lobby: (code: string) => `${base}/${code}`,
  history: (code: string) => `${base}/history/${code}`,
  training: (sessionId: string) => `${base}/training/${sessionId}`,
  createLobby: `${base}/live`,
} as const;
