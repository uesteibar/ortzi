# Decisions · steer-other-device

He steers on one device and looks at another while the turn runs. That one showed no steer, and
after a redirect that ended a reply it showed nothing of what followed either: the gateway stores
such a redirect as a plain user row, and the rows of the running turn were read only up to it.

- **A turn takes rows up to the message that begins the next one.** A message that starts a turn
  says who sent it (`gateway_input_owner`). A plain row without that, inside a turn whose own row
  has it, is a steer. A history already told the two apart in this way.
- **Every device draws a steer from the rows**, as the steer bubble that the sender has. Which rows
  were sent from here it knows by the submission id the gateway gave for its steer, else by the
  text, and it draws those once.
- **It goes where the stored order has it**: after the last streamed message that was stored before
  it. A reply that the gateway goes on with in the same segment is split there.
- **The rows are read when the chat is taken up**, as before, **and when the model is asked again**
  (`agent.step`). No event names a steer, but this one comes after the row is stored, with every
  request to the model. Nothing polls. A paused app reads when it is back.
- **After lost events the rows lead** in a turn that another device steers, also if it was heard
  from its start: what was said after the steer is only there.
- **A subagent started after such a steer stands below it**, by the row that its call is stored
  after.

Cost: a device that has a running turn in view reads the newest rows (40) once for each request to
the model.

Limits.

- A device that stays connected shows the steer when the model is next asked. For a redirect that
  ends a reply that is at once. For one during a command it can be after the command.
- A device that opens the chat after the turn ended draws a redirect that ended a reply as an
  ordinary message of his, in the same place: nothing stored says that it was a steer. A device
  that saw it as one keeps it so while the
  app runs.
