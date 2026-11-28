import type { Strings } from "../i18n";

export function Soon({ t, title }: { t: Strings; title: string }) {
  return (
    <section className="panel soon">
      <h2>{title}</h2>
      <p className="badge">{t.soon}</p>
      <p className="muted">{t.soonText}</p>
    </section>
  );
}
