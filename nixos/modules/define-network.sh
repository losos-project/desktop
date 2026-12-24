# Defines the network in the file $1, for a unit's script to start with.
# libvirt refuses a definition without a uuid for a network that already
# exists ("already exists with uuid"), so every definition after the first
# failed. Hand it the uuid the network already has.
define_network() {
  local name uuid tmp
  name=$(sed -n 's|.*<name>\(.*\)</name>.*|\1|p' "$1")
  uuid=$(virsh -q net-uuid "$name" 2>/dev/null) || uuid=
  if [ -z "$uuid" ]; then
    virsh -q net-define "$1" >/dev/null
    return
  fi
  tmp=$(mktemp)
  sed "s|<name>|<uuid>$uuid</uuid><name>|" "$1" > "$tmp"
  virsh -q net-define "$tmp" >/dev/null
  rm -f "$tmp"
}
