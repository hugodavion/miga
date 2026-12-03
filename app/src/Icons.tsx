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

/** Original comic-style oni gang crest emblem (no third-party or game art). */
export const OniMark = ({ className }: { className?: string }) => (
  <svg className={className} viewBox="0 0 64 64" fill="none" aria-hidden="true">
    {/* Back crimson badge diamond */}
    <path d="M32 4 L60 32 L32 60 L4 32 Z" fill="#e02d3c" stroke="#060609" strokeWidth="3.5" strokeLinejoin="round" />
    {/* Horns */}
    <path d="M16 25 C8 14, 11 4, 21 7 C19 14, 22 18, 26 21 Z" fill="#f5c443" stroke="#060609" strokeWidth="3" strokeLinejoin="round" />
    <path d="M48 25 C56 14, 53 4, 43 7 C45 14, 42 18, 38 21 Z" fill="#f5c443" stroke="#060609" strokeWidth="3" strokeLinejoin="round" />
    {/* Mask silhouette */}
    <path d="M13 26 C13 17, 51 17, 51 26 L53 39 C53 50, 43 57, 32 57 C21 57, 11 50, 11 39 Z" fill="#16141c" stroke="#060609" strokeWidth="3.5" strokeLinejoin="round" />
    {/* War-paint crimson stripes */}
    <path d="M17 31 L24 35 M47 31 L40 35" stroke="#e02d3c" strokeWidth="3.5" strokeLinecap="round" />
    {/* Fierce golden eyes */}
    <path d="M18 35 L29 38 L22 43 Z" fill="#f5c443" stroke="#060609" strokeWidth="1.5" strokeLinejoin="round" />
    <path d="M46 35 L35 38 L42 43 Z" fill="#f5c443" stroke="#060609" strokeWidth="1.5" strokeLinejoin="round" />
    {/* Forehead gold stud */}
    <path d="M32 22 L35 27 L32 31 L29 27 Z" fill="#ffe07d" stroke="#060609" strokeWidth="1.5" strokeLinejoin="round" />
    {/* Fanged cartoon grin */}
    <path d="M20 46 Q32 53 44 46" stroke="#e02d3c" strokeWidth="3.5" strokeLinecap="round" />
    <path d="M23 47 L26 42 L29 49 M35 49 L38 42 L41 47" fill="#faf8f5" stroke="#060609" strokeWidth="1.5" strokeLinejoin="round" />
  </svg>
);
