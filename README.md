# M.I.G.A. — Automated Genshin Impact Team Ranker & Build Optimizer

Unlike manual simulators or single-character optimizers where you have to pick a team, write rotation scripts, and configure buffs by hand, **M.I.G.A. automates the entire process across your whole account**. Drop your **GOOD JSON** export (from [teyvat.me](https://teyvat.me) / Leyline, Inventory Kamera, Irminsul, or Genshin Optimizer), and M.I.G.A. automatically matches your roster against thousands of [KQM Sim Database](https://db.kqm.gg) rotations, simulates **hundreds of playable teams at once** locally with [gcsim](https://github.com/genshinsim/gcsim), ranks them, and finds your best weapon, artifact, set, and talent upgrades — 100% locally on **Windows, macOS & Linux**, with no account data ever leaving your machine.

<sub>*M.I.G.A. stands for **Make Itto Great Again** — just a fun name; the app works for every character on your account.*</sub>

The interface is available in **English** (default) and **French** (`EN | FR` toggle in the top bar). Need help or want to share feedback? Join the **[M.I.G.A. Discord](https://discord.gg/rYJdeyntsY)**.

> **Unofficial fan project, not affiliated with HoYoverse.** Game names, icons, and assets belong to their respective owners.

## Preview

| Team Ranking & `gcsim` Breakdown | Measured Upgrade Progression (`gcsim`) |
| :---: | :---: |
| ![M.I.G.A. Team Ranking and Breakdown](assets/screenshot-teams.png) | ![M.I.G.A. Measured Upgrade Progression](assets/screenshot-progression.png) |
| *Every KQM rotation you can run, ranked by your real DPS with resonances, reactions, and aura uptime.* | *Exact DPS gain and statistical margin (`±`) for each talent/level upgrade — no guesswork.* |

## Installation (Windows, macOS & Linux)

1. Download the installer for your OS from the [GitHub Releases](https://github.com/hugodavion/miga/releases/latest) page:
   - **Windows (x64)**: `MIGA_x.x.x_x64-setup.exe`
   - **macOS (Apple Silicon / Intel)**: `.dmg`
   - **Linux (x64)**: `.AppImage` or `.deb`
2. Export your Genshin account as **GOOD JSON** (recommended: [teyvat.me](https://teyvat.me) / Leyline) and drop the file anywhere into M.I.G.A.
3. With your consent, the app downloads the official `gcsim` binary for your OS and CPU architecture (verified by SHA-256) and syncs community rotations from `db.kqm.gg`, then offers one-click `gcsim` updates whenever a new release ships.

> [!NOTE]
> **Unsigned open-source builds (Windows SmartScreen / macOS Gatekeeper):** M.I.G.A. is a free, independent open-source project and does not currently have a paid code-signing certificate.
> - On **Windows**, SmartScreen will show *"Windows protected your PC"* — click **More info → Run anyway**.
> - On **macOS**, Gatekeeper may block the unsigned `.app` — right-click → **Open** (or run `xattr -cr /Applications/MIGA.app`).
> - You can also inspect the full source code and build the app yourself using the instructions below.

> **Known limitation**: M.I.G.A. relies on `gcsim` and `db.kqm.gg`. Brand-new characters and weapons may not be simulable until they are implemented upstream in `gcsim`.

## Screens & Features

- **Home**: account HUD (inventory overview, real-time estimated resin, stale-export reminder after 14 days), unified Top 5 `gcsim` showcase with `Current | Potential` switcher, **My favorite teams ★**, saved in-game parties (with portraits, `C0R1` / `C0R0` signature badges, and `gcsim` ranks), actionable **Teams to unlock** cards, and characters not yet supported by `gcsim`.
- **Current teams**: every published rotation you can field with your current gear, ranked by your real `gcsim` DPS (top teams confirmed at 1,000 fights), with text search, reaction filter, multi-exclude character chips, *"Find a 2nd team without these 4"* button, *1 team per carry*, *No ER stall*, *Favorites ★*, elemental resonances, `Current vs Potential` comparison, full coupled **Build solver** (weapon × sets × 5★ artifacts × ER threshold, with substats and copyable in-game action plan), **Which set to farm?**, side-by-side **Compare**, and **Custom rotations**.
- **Potential teams**: simulates your account's full potential (characters & weapons lvl 90, talents ≥ 9/9/9, keeping your real constellations and refinements, KQM-aware 4pc auto-equip from your own bag, ER rescue, and Top-5 full-solver refinement). Clicking any member opens their sheet with their exact simulated potential build.
- **My characters**: full roster with portraits, automatic `C0R1` / `C0R0` signature weapon badges, filters (element, `5★ / 4★` rarity, weapon type, incomplete / not in `gcsim`, search by character, weapon, or artifact set), sorts (*Best team DPS*, *A → Z*, *Level*, *Constellation*, *Needs gear*), **Crit Value (CV)** on every artifact, a 4× faster single-character optimization hub (*Full build*, *Weapons*, *Artifacts*, *Sets & Farm*, *Progression*) with reference-team picker, cached final `gcsim` stats, and one-click `gcsim` character-block copy.
- **Quality of life**: global JSON drag-and-drop re-import, live progress pill and stale-ranking indicators in the top bar, atomic JSON persistence, automatic `gcsim` process cleanup on exit, and simulation cache management in **About**.

## Credits & Sources

- Combat simulation: [genshinsim/gcsim](https://github.com/genshinsim/gcsim) (official binary downloaded locally; never copied or redistributed).
- Community rotations: [KQM Sim Database](https://db.kqm.gg).
- Portraits & icons: [frzyc/genshin-optimizer](https://github.com/frzyc/genshin-optimizer).

## Development

- Rust tests: `cargo test --workspace`
- Rust lint: `cargo clippy --workspace --all-targets -- -D warnings`
- Frontend tests: `cd app && npm test`
- Dev mode: `cd app && npx tauri dev`
- Release build (native installer for your OS): `cd app && npx tauri build`

## License

Copyright (C) 2026 **Hugo Davion**.

M.I.G.A. is free software licensed under the **GNU General Public License v3.0 (GPL-3.0)**. You are free to use, modify, and redistribute it under the terms of [LICENSE](LICENSE), provided you keep this copyright notice and share any distributed modifications under the same license.
