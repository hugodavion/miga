// Original line icons (no emoji, no game asset). 24×24, stroke = currentColor.
const base = { width: 22, height: 22, viewBox: "0 0 24 24", fill: "none", stroke: "currentColor", strokeWidth: 1.6, strokeLinecap: "round" as const, strokeLinejoin: "round" as const };

export const IconHome = () => (
  <svg {...base}><path d="M12 3l8 7v10a1 1 0 0 1-1 1h-5v-6h-4v6H5a1 1 0 0 1-1-1V10z" /></svg>
);
export const IconRoster = () => (
  <svg {...base}><circle cx="9" cy="8" r="3.2" /><path d="M3.5 19c.6-3.2 2.8-5 5.5-5s4.9 1.8 5.5 5" /><circle cx="17" cy="9" r="2.4" /><path d="M15.8 14.2c2.3.2 4 1.8 4.6 4.6" /></svg>
);
export const IconTeams = () => (
  <svg {...base}><circle cx="6" cy="9" r="2.4" /><circle cx="12" cy="7" r="2.4" /><circle cx="18" cy="9" r="2.4" /><path d="M2.5 18c.5-2.6 1.9-4 3.5-4M12 12c2.4 0 4.2 1.8 4.6 5H7.4c.4-3.2 2.2-5 4.6-5zM21.5 18c-.5-2.6-1.9-4-3.5-4" /></svg>
);
export const IconClose = () => (
  <svg {...base} width={18} height={18}><path d="M6 6l12 12M18 6L6 18" /></svg>
);

/** Original geometric oni mask emblem (no third-party or game art). */
export const OniMark = ({ className }: { className?: string }) => (
  <svg className={className} viewBox="0 0 64 64" fill="none" aria-hidden="true">
    {/* Horns */}
    <path d="M16 24 C10 14, 13 6, 20 8 C19 14, 21 18, 25 20 Z" fill="#bb4334" stroke="#070305" strokeWidth="3" strokeLinejoin="round" />
    <path d="M48 24 C54 14, 51 6, 44 8 C45 14, 43 18, 39 20 Z" fill="#bb4334" stroke="#070305" strokeWidth="3" strokeLinejoin="round" />
    {/* Mask silhouette */}
    <path d="M14 26 C14 17, 50 17, 50 26 L52 40 C52 51, 42 58, 32 58 C22 58, 12 51, 12 40 Z" fill="#2a1420" stroke="#856039" strokeWidth="3" strokeLinejoin="round" />
    {/* Brow accent */}
    <path d="M19 28 L29 33 M45 28 L35 33" stroke="#e9be62" strokeWidth="3" strokeLinecap="round" />
    {/* Eyes */}
    <path d="M20 35 L28 37 L23 41 Z" fill="#e9be62" />
    <path d="M44 35 L36 37 L41 41 Z" fill="#e9be62" />
    {/* Fanged grin */}
    <path d="M22 46 Q32 51 42 46" stroke="#bb4334" strokeWidth="3" strokeLinecap="round" />
    <path d="M25 47 L27 43 L29 48 M35 48 L37 43 L39 47" fill="#f8f7f6" />
  </svg>
);
