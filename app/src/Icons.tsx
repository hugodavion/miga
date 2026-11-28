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
export const IconSimulator = () => (
  <svg {...base}><path d="M4 20V10M10 20V4M16 20v-7M22 20H2" /></svg>
);
export const IconWishes = () => (
  <svg {...base}><path d="M12 3l2.6 5.6 6 .7-4.5 4.1 1.2 6L12 16.5 6.7 19.4l1.2-6L3.4 9.3l6-.7z" /></svg>
);
export const IconLibrary = () => (
  <svg {...base}><path d="M5 4h5a2 2 0 0 1 2 2v14a2 2 0 0 0-2-2H5zM19 4h-5a2 2 0 0 0-2 2v14a2 2 0 0 1 2-2h5z" /></svg>
);
export const IconChevron = ({ up }: { up?: boolean }) => (
  <svg {...base} width={16} height={16} style={{ transform: up ? "rotate(180deg)" : undefined }}><path d="M6 9l6 6 6-6" /></svg>
);
export const IconClose = () => (
  <svg {...base} width={18} height={18}><path d="M6 6l12 12M18 6L6 18" /></svg>
);
