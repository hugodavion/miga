// Gear lines of an optimised team in the Potential list: each member's weapon and
// set bonuses, as gcsim's optimiser kept them from the export (nothing guessed).
import type { ReactElement } from "react";
import type { MemberGear } from "../../api";
import { GameIcon, iconUrl, useIcons } from "../../icons_media";

/** One line per member: face, weapon with refinement, set bonuses ("S 4", "A 2 + B 2").
 *  `title` is shown on hover (the same piece can serve two teams), after the full name
 *  on the weapon and set cells since a long name may be cut. Nothing when empty. */
export function GearLines({ gear, name, title }: {
  gear: MemberGear[];
  name: (k: string) => string;
  title: string;
}): ReactElement | null {
  const icons = useIcons();
  if (gear.length === 0) return null;
  return (
    <div className="tm-gear small" title={title}>
      {gear.map((g) => {
        const weapon = `${name(g.weapon)} R${g.refinement}`;
        const sets = g.sets.map((s) => `${name(s.set)} ${s.pieces}`).join(" + ");
        return (
          <div key={g.character} className="tm-gear-row">
            <GameIcon src={iconUrl(icons, g.character)} className="gm-avatar" />
            <span title={`${weapon}\n${title}`}><GameIcon src={iconUrl(icons, g.weapon)} /> {weapon}</span>
            <span title={`${sets}\n${title}`}>
              {g.sets.map((s) => <GameIcon key={s.set} src={iconUrl(icons, s.set)} />)} {sets}
            </span>
          </div>
        );
      })}
    </div>
  );
}
