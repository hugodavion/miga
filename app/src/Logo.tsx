// Original "oni" mark for M.I.G.A.: horned mask, black ink, red and gold.
// Not derived from any game character art.
export function Logo({ className }: { className?: string }) {
  return (
    <svg className={className} viewBox="0 0 64 64" aria-hidden>
      <path d="M21 23 C14 17 11 9 12 2 C18 8 23 13 27 20 Z" fill="#e3263e" stroke="#0b0a0c" strokeWidth="2.5" strokeLinejoin="round" />
      <path d="M43 23 C50 17 53 9 52 2 C46 8 41 13 37 20 Z" fill="#e3263e" stroke="#0b0a0c" strokeWidth="2.5" strokeLinejoin="round" />
      <path d="M12 28 L20 18 H44 L52 28 L49 50 L32 61 L15 50 Z" fill="#151114" stroke="#0b0a0c" strokeWidth="3" strokeLinejoin="round" />
      <path d="M14.5 28.5 L21 20.5 H43 L49.5 28.5 L47 48.5 L32 58 L17 48.5 Z" fill="none" stroke="#e3263e" strokeWidth="1.6" />
      <path d="M19 33 L29 36 L27 40 L20 38 Z" fill="#f2b33d" stroke="#0b0a0c" strokeWidth="1.5" strokeLinejoin="round" />
      <path d="M45 33 L35 36 L37 40 L44 38 Z" fill="#f2b33d" stroke="#0b0a0c" strokeWidth="1.5" strokeLinejoin="round" />
      <path d="M22 46 Q32 52 42 46" fill="none" stroke="#f6efe4" strokeWidth="2.2" strokeLinecap="round" />
      <path d="M25 46.6 L27 52 L29 47.8 Z M39 46.6 L37 52 L35 47.8 Z" fill="#f6efe4" stroke="#0b0a0c" strokeWidth="1" />
      <path d="M30 24 L34 24 L32 30 Z" fill="#e3263e" />
    </svg>
  );
}
