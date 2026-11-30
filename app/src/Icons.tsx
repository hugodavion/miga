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
