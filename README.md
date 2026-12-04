# M.I.G.A. — Genshin Impact Team Ranker & Build Optimizer

A 100% local Windows desktop app that ranks **all** of your Genshin Impact teams and optimizes weapons, artifact sets, and full builds for your **entire roster**, powered by [gcsim](https://github.com/genshinsim/gcsim) and community rotations from the [KQM Sim Database](https://db.kqm.gg). Import your **GOOD JSON** export (from [teyvat.me](https://teyvat.me) / Leyline, Inventory Kamera, Irminsul, or Genshin Optimizer) and simulate everything locally on your PC — no account data ever leaves your machine.

<sub>*M.I.G.A. stands for **Make Itto Great Again** — just a fun name; the app works for every character on your account.*</sub>

The interface is available in **English** (default) and **French** (`EN | FR` toggle in the top bar).

> **Unofficial fan project, not affiliated with HoYoverse.** Game names, icons, and assets belong to their respective owners.

## Installation (Windows)

1. Download `MIGA_x.x.x_x64-setup.exe` from the GitHub **Releases** tab.
2. **Windows SmartScreen note**: because M.I.G.A. is an independent open-source project without a paid EV code-signing certificate, Windows may show *"Windows protected your PC"* — click **More info → Run anyway** (or build it yourself from source below).
3. Export your Genshin account as **GOOD JSON** (recommended: [teyvat.me](https://teyvat.me) / Leyline) and drop the file anywhere into M.I.G.A.
4. With your consent, the app downloads the official `gcsim` binary (verified by SHA-256) and syncs community rotations from `db.kqm.gg`, then offers one-click `gcsim` updates whenever a new release ships.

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
- Windows release build (`.exe` + NSIS installer): `cd app && npx tauri build`

Additional documentation (project design, sources, and release notes): `docs/GUIDE.md`, `docs/PLAN.md`, `docs/TODO.md`, `docs/SOURCES.md`, `docs/DECISIONS.md`, `docs/RELEASING.md`.
