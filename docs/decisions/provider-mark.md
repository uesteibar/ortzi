# The provider's mark in the composer

Decided by the owner on 2027-01-01.

## The mark takes the shield's place

The composer of both apps shows a mono grey mark of the provider: on the phone at rest in a button before the microphone, open before the model's name, and on the Mac in the chip. The crossed shield of approvals Off (decided on 2026-12-31) leaves the composer. Off shows in the phone's sheet and the Mac's drop-down only, and a screen reader still hears it at the composer. A drawing with both signs side by side was turned down: at rest it left the phone's field much less room.

On the phone the mark at rest opens the same sheet as the model's name.

## Which mark

- The mark is of who **serves** the model, not who made it. The core takes the provider slug that the gateway names and gives the shells a name, a drawing's name or none, and a letter. The shells only draw.
- The table of slugs is in `core/src/marks.rs`. `openai-codex` is Codex, `openai-api` is OpenAI, `anthropic` is Claude, and any slug that starts with `claude` is Claude, so that a plugin provider of Claude under a name of its own has the mark.
- A provider that the package has no drawing for, or one of his own, shows the first letter of its name in a thin ring.
- After a fallback the gateway may name the model and not the provider. If several providers offer a model by that name, there is no mark until the gateway says which: no mark is better than a wrong one.

## The drawings

`assets/provider-marks/` holds the mono SVGs of `@lobehub/icons-static-svg` 1.107.0 (MIT, its licence text beside them), as the package has them. Both apps read that one folder. Compose's path parser cannot read an arc whose flags stand against each other, which SVG allows, so the phone sets the parts of a path apart before it parses it.

A new provider with a drawing needs its SVG in the folder and its line in the table. Without them it shows its letter.

## A narrow Mac row

The mark takes its room also where the shield did not stand before, so in the narrowest window, with the bots as names and a turn running, the model's name can be cut. The mark and the chevron stay whole.
