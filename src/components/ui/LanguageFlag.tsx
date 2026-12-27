import { Language } from "../../lib/language";

// todo maybe change when more languahes
export function LanguageFlag({ language }: { language: Language }) {
  return (
    <svg viewBox="0 0 20 14" aria-hidden className="h-3.5 w-5 shrink-0">
      {language === Language.Fr ? (
        <>
          <path fill="#fff" d="M0 0h20v14H0z" />
          <path fill="#002654" d="M0 0h6.67v14H0z" />
          <path fill="#ce1126" d="M13.33 0H20v14h-6.67z" />
        </>
      ) : (
        <>
          <path fill="#012169" d="M0 0h20v14H0z" />
          <path stroke="#fff" strokeWidth="2.8" d="m0 0 20 14M20 0 0 14" />
          <path stroke="#c8102e" strokeWidth="1.2" d="m0 0 20 14M20 0 0 14" />
          <path stroke="#fff" strokeWidth="4.6" d="M10 0v14M0 7h20" />
          <path stroke="#c8102e" strokeWidth="2.8" d="M10 0v14M0 7h20" />
        </>
      )}
    </svg>
  );
}
