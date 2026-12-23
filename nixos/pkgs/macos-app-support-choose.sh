# macos-app-support-choose [forget]: prints which system macOS app support
# runs on this computer, `macos` or `puredarwin` (docs/macos-apps.md).
#
# A Mac runs macOS. Apple's licence allows macOS nowhere else, so on any
# other computer the person decides, once, on a card that waits for them;
# closing it is a no, and this then fails. `forget` only drops the answer,
# so that the next time asks again.

state=${XDG_STATE_HOME:-$HOME/.local/state}/macos-app-support
macos=$state/not-a-mac-accepted
puredarwin=$state/puredarwin-chosen

if [ "${1:-}" = forget ]; then
  rm -f "$macos" "$puredarwin"
  exit
fi

vendor=$(cat /sys/class/dmi/id/sys_vendor 2>/dev/null || true)
if [ "$vendor" = "Apple Inc." ] || [ -e "$macos" ]; then
  echo macos
  exit
elif [ -e "$puredarwin" ]; then
  echo puredarwin
  exit
fi

# macOS runs under KVM only. PureDarwin can be emulated, slowly. /dev/kvm is
# there without KVM too, and only opening it tells.
actions=(--action=puredarwin="Use PureDarwin")
if { [ -e /dev/kvm ] && true <>/dev/kvm; } 2>/dev/null; then
  actions+=(--action=macos="Set up macOS anyway")
  why="Apple's licence allows macOS only on Apple hardware, so running it here breaks that licence. PureDarwin is free to run anywhere and opens some Mac apps."
else
  why="macOS can't run here: Apple's licence allows it only on Apple hardware, and hardware virtualisation (KVM) is off. PureDarwin opens some Mac apps, but will be slow."
fi
answer=$(notify-send --app-name="macOS app support" --icon=computer --expire-time=0 \
  "${actions[@]}" --action=cancel="Cancel" "This PC is not a Mac" "$why" || true)

case "$answer" in
  macos) chosen=$macos ;;
  puredarwin) chosen=$puredarwin ;;
  *) exit 1 ;;
esac
mkdir -p "$state"
touch "$chosen"
echo "$answer"
