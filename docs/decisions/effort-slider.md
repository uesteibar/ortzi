# Decisions · effort-slider

The owner approved a working prototype on 2026-12-31: the desktop composer's drop-down is one small
card with the effort as a stepped slider, and the models and the approvals are pages of it. It takes
the place of the drop-down with the three parts one under the other. The phone keeps its sheet. What
was chosen while building it:

- **A level belongs to the chat and the model that it was chosen for.** The keys wait 400 ms before
  they send, and in that time he can change the page, the model or the chat. Closing and a change of
  page send at once, to the model that was on screen. If the model changes under him, from another
  device, the level that waits is dropped.
- **A draft that he left keeps its late level.** `pickForDraft` takes the place that a choice is for,
  as the draft on screen may be another one by then.
- **What he sent stays on the slider until the core shows it or refuses it.** The next change is
  compared with that, so a quick way back to the old level is sent too.
- **The keys stay in the drop-down.** When what had them goes away (the slider of a model without
  levels, "Use it" once it is pressed) the part on screen takes them, and a slider that comes after a
  pick takes them from the model's name. A press on the slider gives it the keys.
- **The side is chosen once, when it opens**, and the height is limited against the window, so that a
  line that appears in the composer or a lower window does not move it to the other side.
- **Every change of height is a movement of 200 ms**, also when a line appears at its top.
- **The approvals page gives way to the card** when the settings are forgotten with the connection.
- **⇥ also stops at the header of the approvals**, as it does at the chevron of the models.
- **The dots of the slider have no tooltips.** The level is over them in large type.
- **A level that the model does not have shows its name and no knob**, as on the phone. The first press or
  key takes one that it has.
