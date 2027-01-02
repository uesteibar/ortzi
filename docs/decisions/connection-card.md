# Decisions · connection-card

When a bot adds, updates, rotates credentials for, enables, disables or removes an MCP tool server
(`manage_connections`), the gateway opens a connection card (`connection.request`,
`connection.update`, `connection.respond`, and `pending_connection` on `session.resume`).

## Scope

- **MCP steps only:** `kind: "mcp"` rows with no `connect_url` (`install`, `install` with
  `update: true`, `authorize` with `required_env`, `enable`, `disable`, `remove`).
- **Out-of-scope operations stay `Unsupported`:** hosted connectors (`connector`), catalog rows
  (`plugin`, `skill`), OAuth rows (`connect_url` or `authorize` without `required_env`), `display`
  operations, and any operation that mixes in-scope and out-of-scope rows. Ortzi does not answer
  those, so the official Hermes app still can.

## Core and protocol

- **Full snapshot by `seq`:** `connection.update` carries the whole operation snapshot. Any frame
  whose `seq` is not strictly higher than the one held is ignored.
- **`owner` envelope, never top-level `session_id`:** `connection.respond` sends
  `{profile, owner: {type: "session", session_id}, op_id, result: {targets: [...]}}`.
- **Restored from `pending_connection` and kept while `working`:** `session.active_list` reports
  `status: "working"` (not `"waiting"`) while a connection operation is open. `session.resume`
  brings back `pending_connection`, and roster listings do not clear an open connection operation
  while the session is busy.
- **No secret ever leaves the field to a view model, draft, log or stored file:** `answerConnection`
  takes values as `Secret` on the JSON bridge, validates required fields without echoing values, and
  emits receipts that never include a typed value.
- **Multi-row operations:** an operation with several in-scope MCP rows shows one row at a time with
  its place (`1 of 2`), matching multi-question sets.
- **Update diff and deadline receipt (design gaps filled with smallest fit):**
  - An `install` with `update: true` and a differing `launch.previous_target` shows
    `<previous>\n→ <current>` in the mono target block.
  - A card settled by `settled_by: "deadline"` leaves a quiet `"Timed out"` receipt in the
    transcript (matching `"Skipped"`).

## Shells

- **Same value rules as `request-cards.md`:** focus moves into the first empty field while the
  composer is empty (and returns on failure via `attempt` increment), Enter submits only the card
  and never sends the composer, composer messages queue instead of answering the card, and Android
  opts masked fields out of autofill (`ContentDataType.None`).
- **Frame-idle spinner on Android:** `WorkingSpinner` uses `withInfiniteAnimationFrameNanos` gated
  on `MotionDurationScale`, so it stands still with reduced motion and asks for no frames when
  folded or dismissed.
