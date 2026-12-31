"""Made-up AI providers with a quota. ``made-up-plans.json`` in the rig's home says what each has left,
and is read on each ask; ``made-up-plans.log`` beside it gets a line for each ask: bot and provider."""

import json
from datetime import UTC, datetime, timedelta

from agent.account_usage import AccountUsageSnapshot, AccountUsageWindow
from hermes_constants import get_default_hermes_root, get_hermes_home
from providers import register_provider
from providers.base import ProviderProfile

NOWHERE = "http://127.0.0.1:9/v1"


class Plan(ProviderProfile):
    def fetch_account_usage(self, *, base_url=None, api_key=None):
        home = get_default_hermes_root()
        with open(home / "made-up-plans.log", "a") as log:
            log.write(f"{get_hermes_home().name} {self.name}\n")
        limits = json.loads((home / "made-up-plans.json").read_text())[self.name]
        if limits is None:
            raise RuntimeError("a made-up failure")
        now = datetime.now(UTC)
        return AccountUsageSnapshot(provider=self.name, source="rig", fetched_at=now, windows=tuple(
            AccountUsageWindow(label=label, used_percent=used, reset_at=now + timedelta(minutes=minutes), scope=scope)
            for label, used, minutes, scope in limits))


for name in ("aster", "birch", "cedar"):
    register_provider(Plan(name=f"made-up-{name}", display_name=name.title(), env_vars=(f"MADE_UP_{name.upper()}_API_KEY",),
                           base_url=NOWHERE, fallback_models=(f"{name}-large",)))
