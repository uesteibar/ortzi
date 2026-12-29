# Recipes for throwaway Hermes gateways. The root justfile imports this file.
# See docs/rig.md.

# Start a rig: its own Hermes checkout, home, fake model and seed. Prints one JSON line.
rig-up name ref="" sign_in="":
    @/usr/bin/python3 "{{ source_directory() }}/rig.py" up {{ name }} "{{ ref }}" "{{ sign_in }}"

# Stop what rig-up started.
rig-down name:
    @/usr/bin/python3 "{{ source_directory() }}/rig.py" down {{ name }}

# One line per rig.
rig-status:
    @/usr/bin/python3 "{{ source_directory() }}/rig.py" status

# Run the smoke scenarios (all, or the letters given) against a running rig.
rig-smoke name *letters:
    @/usr/bin/python3 "{{ source_directory() }}/smoke.py" {{ name }} {{ letters }}

# Start two rigs side by side, show they share nothing, stop both.
rig-prove:
    @"{{ source_directory() }}/prove-isolation.sh"
