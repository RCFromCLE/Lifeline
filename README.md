# Lifeline

<p align="center">
  <a href="docs/media/lifeline-showcase.mp4"><img src="docs/media/lifeline-preview.gif" width="900" alt="Lifeline in action: searching the build list, a build's act-by-act plan, optional early skills, and the numbered passive tree"></a>
  <br>
  <b><a href="docs/media/lifeline-showcase.mp4">▶ Watch the full tour (about a minute)</a></b>
</p>

<p align="center">
  <a href="https://github.com/RCFromCLE/Lifeline/releases/latest"><img alt="Download the latest release" src="https://img.shields.io/github/v/release/RCFromCLE/Lifeline?label=Download%20latest&amp;style=for-the-badge&amp;color=d9a957"></a>
  <br>
  <a href="https://github.com/RCFromCLE/Lifeline/releases/latest"><b>Download the latest release</b></a> · Windows 10/11 · free, forever
</p>

**A companion app for Path of Exile 2, built for hardcore.** Pick a build, follow it from Act 1 to maps, and always know the next passive to take and the skills to socket. It's made to get you started in a new league faster, and to make the playthrough easier and more fun.

- **189 builds for 1.0** across every class with ascendancies, Shadow and Duelist included. Each one is credited to the guides, videos and planners it comes from, rated for hardcore, and checked name by name against Path of Exile 2 1.0 game data.
- **Follow a build in game.** Lifeline reads the game's log, so it knows which passives you've taken. It shows the next ones in order, on a numbered tree and in a small overlay over the game.
- **Send it to the game's own Build Planner.** One click writes every stage of the build into Path of Exile 2's Build Planner.
- **Skills for where you are.** The skills and supports to socket at each stage, with only supports you can cut at that point. In Acts 1 and 2 it also suggests optional early skills, so you're never stuck with just two buttons.

## Safe by design (and how you can check)

- **It never touches the game.** No memory reading, no injection, no input sent to the game, no automation. It reads two things Path of Exile 2 writes for you, the log file (`logs/Client.txt`) and the Build Planner folder. It writes only build planner files and, if you ask, the item filter.
- **Open source.** Every line is in this repository under the MIT License. Read it, or build it yourself (see *For developers*).
- **Installers come from GitHub, not from a PC.** Each release's installer is built by GitHub Actions from the tagged source, with checksums (`SHA256SUMS.txt`) and signed build provenance. To check the file you downloaded came from this repository's build:

  ```powershell
  gh attestation verify Lifeline_<version>_x64-setup.exe -R RCFromCLE/Lifeline
  ```

- **No account, no tracking.** It doesn't ask for your Path of Exile login and sends nothing about you anywhere. It goes online only to download public data: game data and gem icons (RePoE), GGG's passive tree with its class art and passive icons, a Path of Building link you import, unique item stats from the poe2wiki, this repository's latest version number, and NeverSink's filter when you click Install.
- **Free, always.** No price, no premium tier, no ads. Builds are credited to their authors, with links to every source on each build's page.

## What's in it

**Builds**
- Search as you type: class, ascendancy, skill, damage type or traits ("tanky", "cheap", "hardcore safe"). "no minions" hides builds that use them.
- Or pick step by step: class, ascendancy, then what matters to you (damage or tanky, style, budget, complexity), with a % fit for each build.
- Every build is rated for damage, tankiness, clear speed, bossing, hardcore safety, budget and complexity, graded for one life.
- Every build shows which patch its guide is for and when it was published. Guides from before 1.0 are marked, and their names are checked against 1.0.
- Featured builds have an act-by-act plan: skills and supports with the level to start each, passives, ascendancy order, gear and boss tips, and a boss rotation.
- Every build lists 2 to 4 optional early skills for Acts 1 and 2, from 1.0 leveling guides.
- **Import** a Path of Building code or link, or follow a build already in the game's planner.

| Class | Ascendancies (builds) |
|---|---|
| Warrior | Titan 9 · Warbringer 6 · Smith of Kitava 8 |
| Duelist | Knight 3 · Master at Arms 5 |
| Shadow | Assassin 3 · Infiltrator 4 |
| Ranger | Deadeye 9 · Pathfinder 11 |
| Huntress | Amazon 6 · Spirit Walker 8 · Ritualist 8 |
| Mercenary | Witchhunter 7 · Tactician 8 · Gemling Legionnaire 10 |
| Sorceress | Stormweaver 7 · Chronomancer 8 · Disciple of Varashta 5 |
| Witch | Infernalist 8 · Lich 6 · Blood Mage 6 · Abyssal Lich 3 |
| Monk | Martial Artist 8 · Invoker 6 · Acolyte of Chayula 9 |
| Druid | Oracle 9 · Shaman 9 |

**Passives**
- How much of the plan you've taken, the next passives in order (each with its icon from the tree), and anything off-plan.
- The passive tree with the plan numbered in the order to take it, stage by stage.
- The stat to pick on each "+5 to any Attribute" node, worked out from the build's gems and gear.

**Skills**
- The skills and supports to socket for your stage, with only supports you can cut by then and that fit your weapon.
- Optional early skills while you're in Acts 1 and 2.
- Every gem shows the game's own art: an active's skill icon, a support's gem. Hover one to see what it does.
- **Suggest skills & rotations**: which button each skill goes on (PlayStation, Xbox or keyboard), and rotations for clearing, bossing and emergencies.

**In game** (optional, Settings → In game)
- A small overlay shows the next passive while Path of Exile 2 is in front, with its kind (minor, notable, keystone) and the stat to pick on attribute nodes.
- Click it to see the next 5 passives after that one, and the notable the path heads for, so you know which way you're going on the tree.
- Its **Skills** button opens the skills and supports for your stage.
- A chime plays when you take a passive on your plan.
- Unlock it to drag it anywhere, then lock it. It stays there, and it never takes focus from the game.

**Dashboard**
- A second-screen view of your skills, supports and next passives, with the game's icons and a line on what each support does.
- How to play, act by act: the guide's notes for the act, then short rotations for packs, bosses, what to keep on and what to do in trouble. Featured builds use the guide's own boss rotation (steps that need a later skill say when it arrives). Otherwise the rotations come from the skill coach, or are worked out from each skill's game data. Each skill shows its job and the guide's note on it.
- Gear for every act with its levels: what to wear now, which slots to change this act, the guide's gear notes, and the act where you switch into the final setup. Named bases and uniques show the game's item art.
- What to scale on your gear, in order: life or energy shield first (energy shield for Chaos Inoculation builds), then resistances, then armour, evasion or energy shield, then damage, with the armour bases to wear. Each slot lists its stats in that order, colour-coded. The order also shows on the Current tab.

**Item filter** (Settings → Item filter)
- Installs NeverSink's item filter (default style, all seven strictness levels) into the game's folder, straight from NeverSink's GitHub, and offers updates when a new version is out. Nothing is downloaded until you click Install.

## Install

You need **Windows 10 or 11** and **Path of Exile 2** (Steam on any drive, or the standalone client).

1. Go to **https://github.com/RCFromCLE/Lifeline/releases/latest**. Under **Assets**, download **`Lifeline_<version>_x64-setup.exe`**.
2. Double-click it. If Windows shows **"Windows protected your PC"**, click **More info → Run anyway**. The installer isn't code-signed yet; the provenance check above shows where it was built.
3. Click through the installer. It installs for your user only, so it doesn't need admin rights.
4. Start **Lifeline** from the Start menu, pick a build, and press **Send to game planner**.

On first start, a short welcome asks how you play (PlayStation controller, Xbox controller, or mouse and keyboard).

### Do I need anything else?

No. Two optional buttons, **Create full build** and **Suggest skills & rotations**, use AI and run on your own Claude Pro or Max plan through Claude Code (no API key, no extra bill). Everything else works without them: the build list, search, build pages and plans, optional early skills, Path of Building import, the game planner, passive tracking, the tree, the overlay and the dashboard.

<details><summary>Set up Claude Code by hand</summary>

```powershell
winget install --id Git.Git -e           # Git for Windows (Claude Code uses it)
irm https://claude.ai/install.ps1 | iex  # Claude Code
claude auth login --claudeai             # sign in with your Claude account (opens the browser)
```
</details>

### Good to know

- **Game log:** found automatically in any Steam library or the standalone folder. If Lifeline says it wasn't found, start the game once; the app keeps checking.
- **Passives come from the log.** Lifeline sees a passive when you allocate it while the log is being written, so it knows the passives taken since you started that character on this PC.
- **Died in hardcore?** When your character is slain and you start again on the beach, Lifeline starts the plan over for the new one (the game's log names it at level 2). The **New character** button does the same by hand, and the ☠ counter beside it keeps your deaths (press + when you die).
- **Gems aren't in the log.** The skills shown are the plan to socket, not what you have socketed.
- **The overlay** shows only while the game is the window in front. Play in Windowed Fullscreen; exclusive fullscreen hides it.
- **New game data** (after a patch) is picked up within 12 hours. Lifeline then asks you to follow your build again and send it to the game planner, so the planner files get the new skills.
- **Your data** lives in `%APPDATA%\com.rudyc.lifeline` and stays on your PC.

### Updating and uninstalling

- **Update:** the app tells you when a new release is out. Download the newest `…_x64-setup.exe` and run it; your saved builds and settings are kept.
- **Uninstall:** Windows Settings → Apps → Installed apps → **Lifeline** → Uninstall.

### Troubleshooting

- **Lifeline froze ("Not Responding")** on 0.7.4 or 0.7.5: update to 0.7.6 or newer, which fixes it.
- **Create full build or Suggest skills fails, or says Claude Code isn't found:** open a new PowerShell and run `claude --version`. If that fails, install Claude Code (Settings → Welcome tour). If it works, run `claude` once to make sure you're still logged in.
- **Anything else:** the app writes a diagnostics log to `%APPDATA%\com.rudyc.lifeline\debug.log`.

## For developers

```
Cargo.toml                 Rust workspace
crates/
  lifeline-gamefiles/      files the PoE2 client reads and writes: BuildPlanner/*.build, logs/Client.txt events, item filter
  lifeline-pob/            Path of Building codes and share links, build XML, stage classification
  lifeline-data/           GGG's passive-tree export and RePoE game data (gems, supports, bases, mods)
  lifeline-model/          the build catalog (data/builds.json), PoB build → stages → in-game .build files, attribute picks, support rules
  lifeline-ai/             runs your own Claude Code CLI for the two optional AI jobs
app/
  src-tauri/               the desktop app (Tauri 2): log watcher, build import and export, overlay
  ui/                      main window, dashboard and overlay (HTML/CSS/JS)
```

Building needs Rust (stable, via rustup), the Visual Studio 2022 Build Tools ("Desktop development with C++") and the WebView2 runtime (already on Windows 11).

```powershell
cargo test --workspace                          # offline tests
cargo build --release -p lifeline-app           # dev build: .\target\release\Lifeline.exe
cargo install tauri-cli --version "^2" --locked
cd app\src-tauri; cargo tauri build             # installer: target\release\bundle\nsis\*-setup.exe
cargo run -p lifeline-model --example catalog_check -- <repoe dir> <tree.json> crates/lifeline-model/data/builds.json
```

**Publishing a version:** bump `version` in `app/src-tauri/tauri.conf.json` and in `[workspace.package]` of the root `Cargo.toml`, commit, then tag `vX.Y.Z` and push the tag. GitHub Actions builds the installer and attaches it to that tag's release, with checksums and signed build provenance.

## License and disclaimer

Lifeline is free software under the [MIT License](LICENSE). It is provided **as is, without warranty of any kind**, and you use it **at your own risk**. Its author isn't liable for any loss or damage from using it, including (but not limited to) dead hardcore characters, problems with your computer or data, or action taken against your account by Grinding Gear Games. Build data and suggestions can be wrong: check before you act on them. Using it within Path of Exile 2's terms of service is your responsibility.

Builds belong to their authors; each build page links to its sources. Found a security problem? See [SECURITY.md](SECURITY.md).

*This product isn't affiliated with or endorsed by Grinding Gear Games in any way.*
