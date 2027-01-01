# Cinder

Cinder is a **narrative game engine** built on top of
[Neuron](https://github.com/9-Trinkets/neuron), a Synapse-first workflow runtime.
The engine is separate from authored content — each game is a *content pack*
(a `content/<pack>/` directory of JSON authored data) selected per game session.

Cinder runs as a backend service (`cinder-srv`) with a React frontend (`cinder-web-ui`)
and a core engine library (`cinder-core`). Everything is authored in JSON, executed
by the Rust engine, and rendered through a responsive, themeable web UI.

## Games

| Content Pack | Title | Description |
|---|---|---|
| `ella` | Ella | The last night home before everything changes. In a small apartment with her Taiwanese immigrant parents, love gets said through food and small gestures more than words — see what finally gets spoken before she walks out the door. |
| `isla` | Isla | Stories first. Toys are sleeping. You are Isla, a child psychologist at Willow House, a children's counseling center in an old brick rowhouse in Philadelphia. Prepare for each session, choose a picture book from the attic shelves, and notice what the child tells you with their hands before their words. |
| `layla` | Layla | Wake lost. Learn the rules. Choose who you become. Layla wakes with no memory in a goblin cave, beside a golem that does not move. To win her way out she must capture the cave from the shaman and its chalk-marked servants — claiming territory one room at a time. Below it waits an elf army that refuses to be bound, and beyond them, old fire held prisoner until it is released. Every rule she learns was built on purpose, for a purpose she cannot remember — and each one is training her to become something she will have to decide for herself. |

Each pack carries its own locales, stats, movement rules, beat objectives, menus,
items/levels (where combat applies), and presentation/theme settings.

## Architecture

```
Cargo.toml            Workspace root (members: cinder-core, cinder-srv)
cinder-core/          Engine library — runtime, state, turn & NPC flows, dialogue, content loading
cinder-srv/           Backend HTTP server: auth, DB, session management, API + WebSocket
cinder-web-ui/        React + Vite frontend
config/workflows/     Synapse workflow TOML files (turn, NPC tick, per-game overrides)
content/<pack>/       Authored content packs (JSON)
scripts/              Dev guardrails and utilities
docs/                 Concept and design docs
```

The engine is organized by responsibility:

- `cinder-core/src/engine/state/` — mutable world state (clock, rooms, stats,
  inventory, relationships, conversation memory, story vars, act cast, seeding).
- `cinder-core/src/engine/runtime/` — session orchestration, actor ticks, queries,
  menus (driven by a generic data-driven panel system), stage assignment.
- `cinder-core/src/engine/turn_runner/` — the player-turn pipeline, including the
  `planning/` domain modules and the shared `plan_dialogue_command` dispatcher.
- `cinder-core/src/engine/actor_turn/` — autonomous NPC turns: builder, movement,
  affordances, targeting, symbolic planner, realization, and policy filters.
- `cinder-core/src/engine/dialogue/` — the `DialogueGenerator` trait and prompt
  builders; the Synapse/Neuron-backed generators live in `synapse.rs`.
- `cinder-core/src/engine/events.rs` — the world-event vocabulary shared by both
  player and NPC flows.
- `cinder-core/src/content/` — content loading (`loader/` with validation) and the
  typed content definitions (`types/`, `text_defs/`).

### Web UI

The frontend is a React + Vite app (`cinder-web-ui/`). Routes:

- `/login` — sign in (JWT auth, backed by `bcrypt` passwords).
- `/games` — pick a content pack to start or resume a playthrough.
- `/games/pack/:packId` — pack detail.
- `/games/:id` — the live game (transcript, status panels, menus, quick actions,
  act/movie modals, NPC ticks, relationship chart).

The backend exposes a REST API under `/api` plus a WebSocket endpoint
(`/api/games/{id}/ws`) for real-time NPC ticks. Playthroughs persist to Postgres.

## Run

Dialogue and NPC roles are executed through Neuron using `neuron.toml` for LLM
provider/backend configuration and `config/workflows/<game>.toml` for per-role
model, profile, and prompt overrides.

```bash
# 1. Start a Postgres instance (Docker Compose brings up postgres + the whole stack)
docker compose up -d postgres

# 2. Run the backend server
OPENAI_API_KEY=<key> cargo run -p cinder-srv

# 3. Run the frontend dev server (proxies /api to the backend)
cd cinder-web-ui && npm install && npm run dev
```

By default the server listens on `127.0.0.1:3000`. Configuration is read from
environment variables (`CINDER_DATABASE_URL`, `CINDER_JWT_SECRET`,
`CINDER_CORS_ORIGIN`, `CINDER_STRICT_CONFIG`, `CINDER_HOST`, `CINDER_PORT`);
`cinder-srv/src/config.rs` is the single source of truth for those.

To run the whole stack containerized (Postgres + server + web):

```bash
OPENAI_API_KEY=<key> docker compose up --build
```

The web UI is served on `8081` by default (`WEB_PORT`), with nginx proxying `/api`
to the server.

Display language can be switched in-game from the menu.

### Observatory: user directory

Create an account through normal signup. An operator with deployment access can
grant or revoke administrator access for that existing username:

```bash
docker compose exec server cinder-srv admin grant "<username>"
docker compose exec server cinder-srv admin revoke "<username>"
```

For a native deployment, run `cargo run -p cinder-srv --bin cinder-srv -- admin
grant "<username>"` (or `revoke`) with the same `CINDER_DATABASE_URL` as the server.
After granting access, visit `/admin` directly on your Cinder site, sign in
if prompted, and open **Users**. Revocation takes effect on subsequent API
requests, including for already-issued tokens. The read-only user detail page lists current plays
and bookmark metadata in separate tables, including bookmarks whose original
play was deleted. The directory's pack filter and play counts still reflect
current plays.

### Observatory: saved play inspector

The directory grant alone does not expose save contents. After granting
administrator access, grant inspection separately:

```bash
docker compose exec server cinder-srv admin grant-inspection "<username>"
docker compose exec server cinder-srv admin revoke-inspection "<username>"
```

From `/admin`, open **Users → a user**, then select a saved play or a bookmark.
The inspector shows the recorded transcript, completed quests, the accepted
campaign charter when applicable, and world and actor state. A bookmark shows
its own snapshot, even if the original play was deleted; inspection never
restores it. Rejected drafts and unrecorded history are not shown. Authored
quest notes are labeled separately from recorded outcomes.

**Memory & knowledge** shows persisted conversation entries and rolling
summaries, private NPC memories, public rumors, world facts (public or GM-only),
and the GM's deed ledger. It shows only what the selected save or bookmark
retains, not a reconstruction from the transcript.

**Player choices** groups saves and bookmarks by the selected pack's recorded
choice categories. Packs can define headings, empty states, and option labels
in `settings.json` under `choice_sections`; unlisted categories appear when
recorded. Quest rows count offered and completed commissions by type from
current saves and bookmark snapshots. A quest counts once across a play and
its linked bookmarks, and counts as completed if any of those saves records
completion. Bookmarks without a linked play count as separate sessions.
Posted but unassigned commissions do not count.

Skill and NPC job rows show offers, matched choices, and the observed
selection rate. For each skill or recruit in a play, the dashboard uses the
highest saved value for each counter across the current save and its linked
bookmarks, rather than adding overlapping counts. Distinct choices made on
divergent branches cannot always be recovered from cumulative counters.
Skills count once per displayed player turn and recruitable
NPCs count once per play. Valid choices without a recorded offer count toward
the total, not the rate. Automatic joins and autonomous NPC skills do not
count. Offers are reported by the client and validated against the saved
play; interrupted reports can be missed and earlier offers are not backfilled.
These observations do not affect generation.

Player Choices is separate from the user, save, and bookmark inspectors.
Previously recorded individual milestones remain in saved data.

Successful requests for inspection sections (including transcript pages) add
an entry to `observatory_inspection_audit` before returning data. Each entry
records the inspector, owner, play or bookmark ID, section, and timestamp, not the
contents. Restrict access to this table to operators. Schedule a daily
database maintenance job to purge audit rows older than 90 days, or apply
your deployment's stricter policy:

```sql
DELETE FROM observatory_inspection_audit WHERE viewed_at < now() - interval '90 days';
```

The inspector does not change the retention of saves or transcripts. Removing
administrator access also revokes inspection access.

### Observatory: generation health

Open **Generation health** at `/admin/generation` with the administrator
grant. The dashboard shows the last 30 days of recorded attempts, with
filters for pack, operation, outcome, and reason code. Open **Related
attempts** to follow retries of the same operation. A successful campaign
start links to its saved play; opening that save still requires the separate
inspection grant.

Initial coverage is campaign openings, new dungeon floors, and shared AI
actor dialogue. Existing floor visits and scripted dialogue do not count.
A floor attempt represents the overall result, not retries or optional
skips inside the Design Desk. Failure rows show bounded categories, reason
codes, and stages, never prompts, responses, draft text, or provider messages.
Latency measures generation rather than the whole request. Cancelled rows
represent successful generation superseded by a concurrent save and are
excluded from the success rate and success latency.

Attempts are recorded on a best-effort basis after the save outcome is known.
They do not survive every interrupted request or database outage, and this
release does not backfill past attempts or track in-progress work. Restrict
access to the telemetry table because rows contain account and save IDs.
Schedule a daily database maintenance job to purge rows outside the
dashboard window, or use your deployment's stricter policy:

```sql
DELETE FROM observatory_generation_attempts WHERE recorded_at < now() - interval '30 days';
```

## API

`CINDER_HOST`/`CINDER_PORT` configure the server. Endpoints:

- `POST /api/auth/signup`, `POST /api/auth/login` — JWT auth.
- `GET  /api/packs` — list available content packs.
- `GET  /api/games`, `POST /api/games` — list or create a playthrough.
- `POST /api/games/{id}/command` — submit a player command.
- `POST /api/games/{id}/tick` — advance an NPC tick.
- `GET  /api/games/{id}/ui`, `GET /api/games/{id}/transcript` — play snapshot.
- `POST /api/games/{id}/room`, `POST /api/games/{id}/follow`,
  `POST /api/games/{id}/locale`, `POST /api/games/{id}/continue` — play actions.
- `DELETE /api/games/{id}` — delete a playthrough.
- `GET  /api/games/{id}/ws` — WebSocket for live NPC ticks.

## Debug utilities

Server-side debug binaries live under `cinder-srv/src/bin/debug/`.

Inspect the latest persisted playthrough, including transcript and `beat_objective:*`
story vars:

```bash
cargo run -p cinder-srv --bin debug_playthrough -- --pack layla --transcript-limit 20
```

Print actor-turn prompt data from a saved playthrough, including system prompt,
request JSON, and rendered prompt text:

```bash
cargo run -p cinder-srv --bin debug_prompts -- --pack layla --actor sakhra
```

When Postgres is only reachable on the Docker Compose network, run the utilities
inside that network:

```bash
docker run --rm --network cinder_default \
  -v "$PWD":/work -w /work \
  -e CINDER_DATABASE_URL='postgres://cinder:cinder@postgres:5432/cinder' \
  rust:1-bookworm \
  cargo run -p cinder-srv --bin debug_playthrough -- --pack layla --transcript-limit 20

docker run --rm --network cinder_default \
  -v "$PWD":/work -w /work \
  -e CINDER_DATABASE_URL='postgres://cinder:cinder@postgres:5432/cinder' \
  rust:1-bookworm \
  cargo run -p cinder-srv --bin debug_prompts -- --pack layla --actor sakhra
```

## Workflow

`config/workflows/cinder_turn.toml` describes the player-turn graph (read by Neuron):

```
turn_dispatch -> command_parser
command_parser -> turn_merge
state_reader -> turn_merge
turn_merge -> turn_planner
turn_planner -> menu_intent_clarifier
menu_intent_clarifier -> dialogue_grounder
menu_intent_clarifier -> turn_reducer
turn_planner -> turn_reducer
dialogue_grounder -> actor_dialogue
actor_dialogue -> turn_reducer
turn_reducer -> turn_narrator
turn_narrator -> complete
```

Roles process the command in sequence: the parser normalizes raw input into a
`PlayerCommand`, the planner emits planned `WorldEvent` values (with optional
LLM-driven paths for menu intent, dialogue grounding, actor dialogue, hostility
planning, and stage assignment), the reducer applies events to world state, and
the narrator joins the result into a `TurnOutcome`.

## Development

Guide rails and developer tooling are provided by the `cinder-tools` crate and enforced as a warning-only git pre-commit hook (see `scripts/pre-commit` and `scripts/install_hooks.sh`):

- `cargo run -p cinder-tools -- hygiene` — flags source files over 500 lines,
  source tests not gated by `#[cfg(test)]`, and crate-level test entrypoints
  without an explicit `integration`, `content-contract`, or `smoke` tier. It
  also rejects shipped pack identity and authored item ids embedded in
  production engine code.
- `cargo run -p cinder-tools -- lint` — validates pack references, rooms, exits, actors, drops, and hooks.
- `cargo run -p cinder-tools -- floor build` — procedural room and dungeon zone grid builder.
- `cargo run -p cinder-tools -- new-pack <name>` — scaffolds a new content pack.
- `cargo run -p cinder-tools -- transcript <file>` — renders NDJSON session traces into human-readable transcripts.

Test tiers are semantic boundaries, not filename conventions:

- **Unit tests** live under `src/`, are gated by `#[cfg(test)]`, and may exercise
  private implementation details.
- **Integration tests** live under a crate's `tests/` directory, use public APIs,
  and declare `//! Test tier: integration` in the entrypoint.
- **Content contracts** validate schemas and authored packs and declare
  `//! Test tier: content-contract`.
- **Smoke tests** execute shipped critical paths and declare
  `//! Test tier: smoke`.

Before committing:

```bash
cargo test --workspace
cargo clippy --workspace --all-targets
cargo run -p cinder-tools -- hygiene
cargo run -p cinder-tools -- lint
# web UI
cd cinder-web-ui && npx tsc -b && npm run build
```

## Neuron

[Neuron](https://github.com/9-Trinkets/neuron) is Cinder's underlying workflow
runtime. It orchestrates every turn through a directed graph of *roles* — each
role is either an LLM prompt, a symbolic planner (decision table), or a Rust
handler. Cinder authors the game logic as a graph of these roles, and Neuron
routes inputs through the graph, collects outputs, and handles retries,
scheduling, and event traces.

- **Repository**: [github.com/9-Trinkets/neuron](https://github.com/9-Trinkets/neuron)
- **Cinder**: [github.com/9-Trinkets/cinder](https://github.com/9-Trinkets/cinder)
