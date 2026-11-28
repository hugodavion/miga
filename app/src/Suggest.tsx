// "And next?" strip: every screen proposes the next useful actions.
export interface Suggestion {
  label: string;
  hot?: boolean;
  onClick: () => void;
}

export function Suggest({ title, items }: { title: string; items: Suggestion[] }) {
  if (!items.length) return null;
  return (
    <div className="suggest">
      <span className="suggest-label">{title}</span>
      {items.map((s, i) => (
        <button key={i} className={`suggest-chip ${s.hot ? "hot" : ""}`} onClick={s.onClick}>{s.label}</button>
      ))}
    </div>
  );
}
