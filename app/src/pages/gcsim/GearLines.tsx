// Gear lines of an optimised team in the Potential list: each member's weapon and
// set bonuses, as gcsim's optimiser kept them from the export (nothing guessed).
import { useId, type ReactElement } from "react";
import type { MemberGear } from "../../api";
import { GameIcon, iconUrl, useIcons } from "../../icons_media";

/** One line per member: face, weapon with refinement, set bonuses ("S 4", "A 2 + B 2").
 *  `title` says the same piece can serve two teams. A title alone only shows on mouse
 *  hover, so the block takes keyboard focus and the note is real text, read by screen
 *  readers and shown on focus. Nothing when empty. */
export function GearLines({ gear, name, title }: {
  gear: MemberGear[];
  name: (k: string) => string;
  title: string;
}): ReactElement | null {
  const icons = useIcons();
  // One id per block: the list shows several optimised teams at once.
  const noteId = useId();
  if (gear.length === 0) return null;
  return (
    <div className="tm-gear small" title={title} tabIndex={0} aria-describedby={noteId}>
      {gear.map((g) => {
        const weapon = `${name(g.weapon)} R${g.refinement}`;
        const sets = g.sets.map((s) => `${name(s.set)} ${s.pieces}`).join(" + ");
        return (
          <div key={g.character} className="tm-gear-row">
            <GameIcon src={iconUrl(icons, g.character)} className="gm-avatar" />
            {/* Weapon then sets, wrapping to a second line rather than cutting a long name. */}
            <div className="tm-gear-items">
              <span><GameIcon src={iconUrl(icons, g.weapon)} /> {weapon}</span>
              <span>{g.sets.map((s) => <GameIcon key={s.set} src={iconUrl(icons, s.set)} />)} {sets}</span>
            </div>
          </div>
        );
      })}
      {/* Hidden until the block has focus (or the mouse is over it), so it never crowds the list. */}
      <div id={noteId} className="tm-gear-note">{title}</div>
    </div>
  );
}
