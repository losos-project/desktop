# Takes the disc, and the mark of a machine of the system's, from the definition
# of the machine that Danube was in (danube-flatpak.nix), once.
file=${1:-/var/lib/losos-machine-definitions/danube/machine.xml}
before=$(cat "$file")
case $before in *-losos-danube-cd.iso*) ;; *) exit 0 ;; esac
after=$(sed -E \
  -e "s|<disk type='file' device='cdrom'><driver[^>]*><source file='[^']*-losos-danube-cd\.iso'/><target[^>]*><readonly/></disk>||" \
  -e "s|<service xmlns='[^']*'>true</service>||" <<< "$before")
busctl call --quiet org.losos.Machines /org/losos/Machines org.losos.Machines Define s "$after"
