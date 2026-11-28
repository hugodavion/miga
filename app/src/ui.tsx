import type { ReactNode } from "react";

export const Stars = ({ n }: { n: number | null }) =>
  n ? <span className={`stars r${n}`}>{"★".repeat(n)}</span> : <span className="muted">?</span>;

export const Dot = ({ element }: { element: string | null }) => <span className={`ele ele-${element ?? "none"}`} />;

export function Card({ label, value }: { label: string; value: ReactNode }) {
  return (
    <div className="card">
      <div className="muted small">{label}</div>
      <div className="value">{value}</div>
    </div>
  );
}
