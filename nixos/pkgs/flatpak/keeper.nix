# What an app that shows or runs machines is let at: org.losos.Machines, which
# keeps them and asks polkit about each caller, and what every account may read
# of which machines there are and run.
[
  "--system-talk-name=org.losos.Machines"
  "--filesystem=/var/lib/losos-machine-definitions:ro"
  "--filesystem=/run/losos-machines:ro"
  "--filesystem=/run/losos-machine-screens"
]
