<div align="center">

# Speedrace

**The side desktop client for Speedrace.run**

[![version](https://img.shields.io/github/v/release/Weyrd/speedrace-app?sort=semver&label=version&color=orange)](https://github.com/Weyrd/speedrace-app/releases/latest)
![platform](https://img.shields.io/badge/platform-Windows%20%C2%B7%20macOS%20%C2%B7%20Linux-blue)
![built with](https://img.shields.io/badge/built%20with-Tauri%202%20%C2%B7%20React%20%C2%B7%20Rust-555)

</div>

## What is it?

Speedrace is a speedrun racing platform (in RTA). This app is the client a runner installs on their
own machine. It pairs with the [web version](https://github.com/Weyrd) (where you browse and
join lobbies)..

Once you're in a lobby, the app:

- capture your games windows or screen
- if an autosplitter is linked it will handle the timer for youw

(see [How it works](#how-it-works) below).

## Download & install

Grab the latest build for your OS from the **[Releases page](https://github.com/Weyrd/speedrace-app/releases/latest)**.

The app **auto-updates** itself once installed, so you only need to download it once.

> ### ⚠️ "Windows protected your PC" (SmartScreen)
>
> The Windows installer is **not code-signed** (signing certificates are expensive), so Windows
> SmartScreen will warn you the first time you run it:
>
> <img src="docs/screenshots/smartscreen.png" alt="Windows SmartScreen warning" width="420" />
>
> click **More info -> Run anyway**.
>
> If you'd rather not trust a pre-built binary, you can **clone the repo and compile it yourself**  
> see [Build & run from source](#build--run-from-source) below.

---

<details>
<summary><b>Build &amp; run from source</b></summary>

### Prerequisites

- **[Node.js](https://nodejs.org/)** (26) and [pnpm](https://pnpm.io/) (the exact version is in `package.json`)
- **[Rust](https://rustup.rs/)** (the exact version is in `rust-toolchain.toml`, rustup installs it by itself)
- The Tauri 2 platform dependencies for your OS see the
  [Tauri prerequisites guide](https://v2.tauri.app/start/prerequisites/).

### Run in development

```bash
git clone https://github.com/Weyrd/speedrace-app.git
cd speedrace-app

pnpm install
pnpm tauri dev
```

Other useful scripts:

```bash
pnpm dev      # frontend only
pnpm build
pnpm lint
pnpm format:check
```

### Build a production bundle

```bash
pnpm tauri build  # produces installers/bundles in src-tauri/target/release/bundle/
```

On **macOS** you can build and launch an unsigned debug bundle directly:

```bash
cargo tauri build --debug --bundles app
open src-tauri/target/debug/bundle/macos/Speedrace.app
```

> The Rust side is in `src-tauri/` run `cargo build` / `cargo clippy` / `cargo check`.

</details>

## How it works

The Rust side holds the state and sends the whole view to React, which only shows it.

### 1. Log in

Launch the app and sign in. **Connect to the web** opens your browser, you authenticate there, and
you're redirected straight back into the app. You need to create an account on the main website first.

<img src="docs/screenshots/01-login.png" alt="Login screen" width="320" />

### 2. Wait for a lobby

Once logged in you land in the lobby. Head to the **web version** to join a race  
the app open it automatically.

<img src="docs/screenshots/02-idle.png" alt="Idle / waiting for a lobby" width="320" />

### 3. Set up your stream

When you join a lobby, pick the window or screen you want to broadcast and the app connects
your stream to the race.

<img src="docs/screenshots/03-stream-setup.png" alt="Lobby & stream setup" width="320" />

### 4. Race

When the race starts you go **LIVE**, your stream is active, the timer runs, and you race.
Hit **Finish** the moment you're done or **Forfeit** to drop out.

<img src="docs/screenshots/04-racing.png" alt="Racing  live stream and timer" width="320" />

### 5. Results

When you finish, the app shows your **position** and **final time**.

<img src="docs/screenshots/05-finished.png" alt="Finish  position and time" width="320" />

## Tech stack

| Layer       | Stack                                                                        |
| ----------- | ---------------------------------------------------------------------------- |
| Shell       | **Tauri 2** (single 400×600 window)                                          |
| Frontend    | **React 18** + Vite + Tailwind v4, shows the view sent by Rust               |
| Native side | **Rust** (`src-tauri/`) state, login, WebSocket, HTTP, splits, video, replay |
| Streaming   | WebRTC **WHIP**                                                              |
| Auto-update | `tauri-plugin-updater` (GitHub Releases)                                     |

---

<details>
<summary><b>Releasing (maintainers)</b></summary>

Releases are driven entirely by git tags **never edit the version files by hand.**
Pushing a version tag triggers CI, which extracts the version from the tag, updates
`tauri.conf.json` / `package.json` / `Cargo.toml`, builds for Windows + Linux + macOS
(Intel + ARM) in parallel, and publishes a **GitHub Release**.

```bash
git tag v0.3.8
git push origin v0.3.8
```

| Tag                 | Résultat       |
| ------------------- | -------------- |
| `v0.3.8`            | release stable |
| `git push` sans tag | rien           |

### git-cliff

Generate automatically git diff
[Conventional Commits](https://www.conventionalcommits.org/) (`feat:`, `fix:`, `chore:`...).
for each release it creating a Cahngelog.md automatically

</details>

## AI

Trying to keep a list of where AI was used in the project.

I am using `Copilot inline suggestions` (tab-tab) in VSCode. 

### My take on AI :
I started this project aroudn the same time i was forced to use AI at work to code almost everything, its like my litte escape.
Using AI to generate anything like text, images, ideas, vidéos, support, anything related to creativity is a big NO. Why would you even do that. I consider coding as a creative process, why this over that, how to structure this is something that i am looking for and AI is taking it away.

In this projet I am just enjoying coding by hand and messing around. I can happen that i use it punctually to help me learn new things as coding is always learning new stuff :
For instance i used it in the beginning to make myself a tutorial on how to implement route adapted to a proper Rust architecture step by step (handler, service etc). It is usefull to adapt generic tutorial to your own project to learn.

For non-creative part i can use it punctually like generating tests and bruno route api (its a postman like tool to test API routes). Writting tests is repetitve and boring to me even if some peoples can enjoy that. It is still a side-project and i do want to enjoy it.

Another points on how AI is shit: 
I tried once to use it to generate some mockups but it was a disaster: 
<details>
<summary>Generated pages and mockups</summary>

![Generated admin stats page](docs/screenshots/admin_stats.png)
*Admin stats page, generated*

![Lobby creation mockup](docs/screenshots/lobby_creation_mockup.png)
*Lobby creation mockup, based on the cat picker and time selector screens*

![Lobby waiting mockup](docs/screenshots/lobby_waiting_mockup.png)
*Lobby waiting mockup*

![Result page mockup](docs/screenshots/result_page_mockup.png)
*Result page mockup*

</details>


> "yOu jUst dOnt kNow hOw tO uSe iT, iTs wAy BetTeR tHan yOu" _jean-michel random AI bro_

I dont care its not somehting i want to learn anyway.

As i am a very bad designer, when i have no idea how to do something, i am taking (heavy) inspiration from others website like speedrun.com or other game websites (satifactory), others games (bingo result are heavily inspired by Age of Empire 3), HL2 etc. If some pages are unclear or confusing or if you want to propose idea you are welcome!

Now it still can happen that i use it to help me on some debug sessions or precise point and here i'm trying to keep a exhaustive list of where it was used precisely to be as much transparent as possible. If some content was AI generated in a commit i am adding a (AI) in the commit message.
### List where AI was used and for what purpose :
#### **App:**

- FFMPEG recompile to build it smaller (pull + build script 100% generated, `src-tauri/scripts/build-ffmpeg.ps1`) and help to understand some ffmpeg flags (_wth is that description_) :
  <img src="docs/screenshots/fmpeg.png" alt="" width="320" />
  
- Logs in app (I dont have a passion for writting logs as well)
- CI/CD: build dev version of the app
- Help on some architecture to inject the autopslitter/livesplit and listen to counter (5 bug fixed/+150 new bugs)

##### Debug session :
  - AMD encoder (black screen)
  - Clock resync (web vs app) there was a drift between the two clock i coulndt find.
  - Matching keycode physical vs layout (azerty, qwerty, mac keyboard...)

#### **API:**

- Questions about general architecture for Rust & test (I came from .NET/Nest/Next)
- Stats triggered events are generated (I dont have passion for stats either)
- Help sor a similarity algorithm for Bingo Goals (see `src/services/bingo/similarity.rs`)

##### Debug sessions:
  -  the typed helper for MongoDB (lookup) array filters when updating several bingo players in one query (PlayerSlot)
  - The import route from speedrun.com to import a game/category (Only I can call this route, its to importe merge, replace game in database. Lots of problemes linked in the point below as it is the same logic for both)
  - The batch update route for category editor (As its meddling with temporaries id, moves, renames, delete in precise order, there was a lot of edges cases or some weird behavior i coulndt understand)

##### Tests generated:
  - All tests are generated
  - Bruno routes/script
  - Seeding test data (races, bingo...)
  - Generator Schema from openApi for automatic test via bruno in CI
  - Stats rebuild tool (migrate data to stocked counters)

  #### **Web:**

- Translation (i18n) in French are generated (Even though im french. I am doing the english one and generate the french one, its a big json file with all the keys.)
  
- Algorithm to sort Bingo Teams players in collums (left/right) depending of: number of players, number of teams, size of teams etc. First time I showed it: "NGL its confusing.. its working but its not clear" _a friend_. As i am thinkng of a new design for Bingo teams, there will be a rework
- Analysis lobby domain separation refactor when adding Bingo mode
- Category picker: I made two version on the first design lobby creation page and list had two design. AI merged them.
- SEO: Search Engine Optimization: How to make google bot crawler happy, modify some settings like not having to meta tag title, adapt cloudlfare etc. It's basically lots of keywords and meta tags.


##### Components generated:
  - roadmap & leaderboard placeholders
  - egg y=-64 particule effect (As its related to MC, its not even looking ok, it was pure laziness from me and i am sorry for that)
  - panel effects workshop (Only admin and only on DEV build) Its a helper to create and test effects like fireworks, confettis, particles etc.


##### Debug sessions:
  - ~~RaceTimeline result (scale-to-time button/limit/readable and bezier lines)~~ I redoed the component with a new design.
  - Debug category editor batch (cf API section above)

##### Helpers:
  - Lint ratchet: help to configure eslint to fail on some pattern
  - Find all missing aria-label for accessibility
  - CI check DTOs drift with the OpenAPI generated by the backend (cf API section)

##### Remade by hands later:
 - ~~Tier coverage picker for bingo goal~~ Redo by hand since then.
 - ~~Almost all the Admin Stats components (heatmap, graphs, ect) Ill redo it one day by hand, but im not passionate enough about stats to do it for now its low priority.~~ Remade during the pass of stats on /games/ and users/profile/
  <details>
  <summary>Before</summary>

  <img src="docs/screenshots/stats_before_platform.png" alt="Generated platform dashboard" width="320" />
  <img src="docs/screenshots/stats_before_platform_2.png" alt="Generated platform dashboard, runs and community" width="320" />
  <img src="docs/screenshots/stats_before_game.png" alt="Generated game dashboard" width="320" />
  <img src="docs/screenshots/stats_before_game_2.png" alt="Generated game dashboard, bingo" width="320" />

  </details>
  <details>
  <summary>After</summary>

  <img src="docs/screenshots/stats_after_platform_overview.png" alt="Platform dashboard, overview" width="320" />
  <img src="docs/screenshots/stats_after_platform_lobbies.png" alt="Platform dashboard, lobbies" width="320" />
  <img src="docs/screenshots/stats_after_platform_players.png" alt="Platform dashboard, players" width="320" />
  <img src="docs/screenshots/stats_after_game_bingo.png" alt="Game dashboard, bingo" width="320" />
  <img src="docs/screenshots/stats_after_game_players.png" alt="Game dashboard, players" width="320" />
  <img src="docs/screenshots/stats_after_moderator_user.png" alt="Moderator user page" width="320" />

  </details>

  - ~~Admin panel user to chose the role (Generated for an evening to be able to test some features with a friend i never took time to redo it but i will as its really crumped/yerk)~~
  Remade :
  <details>
  <summary>Before</summary>

  <img src="docs/screenshots/admin_user_before.png" alt="Admin user page, before" width="320" />

  </details>
  <details>
  <summary>After</summary>

  <img src="docs/screenshots/admin_user_after.png" alt="Admin user page, after" width="320" />

  </details>


### Setup
No AI was used to setup the project Web scaffolding was fully automated by the x2pip CLI (vite, tailwind, i18n, react router/query, shadcn primitives, table primitives, zod, navbar...). Its a helper i made for myself to start quickly small projects.

### TLDR AI;
Peoples who use AI generative over creative process are just lazy idiots or incompetent peoples not in love with what they are doing.

I do not pay for any openai/claude/gemini/whatever subscription.

Copilote Inline suggestions was used, some AI was used to generate one-off scripts (ffmpeg), help and debug session, tests and logs and some components that you can count with one hand (stats, 1 effects, 1 logic team compoenent)
Every single use of AI is documented in this readme and in the commit message (AI) when it was used.

I consider coding as a creative process, and this project is like my little escape from work mindset in 2026.

