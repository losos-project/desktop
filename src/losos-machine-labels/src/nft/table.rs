//! The table itself: its sets and maps, and the rules in its chains.

use super::{BRIDGE, LABELS, OTHER_SETS, TABLE};

/// Where a red machine may not send: everything that is not the internet.
/// The host's addresses, the LAN, the other machines on any network and
/// the service machines' links, multicast and broadcast.
const PRIVATE4: &str = "0.0.0.0/8, 10.0.0.0/8, 100.64.0.0/10, 127.0.0.0/8, 169.254.0.0/16, \
     172.16.0.0/12, 192.0.0.0/24, 192.168.0.0/16, 198.18.0.0/15, 224.0.0.0/3";
const PRIVATE6: &str = "::/127, ::ffff:0:0/96, fc00::/7, fe80::/10, ff00::/8";

/// The whole table, replacing the one loaded before, so its sets start
/// empty.
pub fn table() -> String {
    let mut sets = String::new();
    for set in LABELS.iter().chain(OTHER_SETS.iter()) {
        sets.push_str(&format!("  set {set} {{ type ifname; }}\n"));
    }
    // A labelled machine reaches its own label's, and so does a machine
    // without one reach the others without one.
    let mut same = String::new();
    for set in LABELS
        .iter()
        .filter(|l| **l != "red")
        .chain(["unlabelled"].iter())
    {
        same.push_str(&format!("    iifname @{set} oifname @{set} accept\n"));
    }
    let mut marks = String::new();
    let mut output_rules = String::new();
    for (index, set) in LABELS.iter().enumerate() {
        let mark = format!("0x4c{:02x}0000", index + 1);
        marks.push_str(&format!(
            "    iifname @{set} meta mark set (meta mark & 0x0000ffff) | {mark}\n"
        ));
        if *set != "red" {
            output_rules.push_str(&format!(
                "    meta mark & 0xffff0000 == {mark} oifname @{set} accept\n"
            ));
            output_rules.push_str(&format!(
                "    meta mark & 0xffff0000 == {mark} oifname @boxes accept\n"
            ));
        }
        output_rules.push_str(&format!("    meta mark & 0xffff0000 == {mark} drop\n"));
    }
    let boxes_mark = "0x4c090000";
    let unlabelled_mark = "0x4c0a0000";
    marks.push_str(&format!(
        "    iifname @boxes meta mark set (meta mark & 0x0000ffff) | {boxes_mark}\n    iifname @unlabelled meta mark set (meta mark & 0x0000ffff) | {unlabelled_mark}\n"
    ));
    output_rules.push_str(&format!(
        "    meta mark & 0xffff0000 == {boxes_mark} oifname @trusted accept\n    meta mark & 0xffff0000 == {boxes_mark} drop\n    meta mark & 0xffff0000 == {unlabelled_mark} oifname @unlabelled accept\n    meta mark & 0xffff0000 == {unlabelled_mark} oifname @boxes accept\n    meta mark & 0xffff0000 == {unlabelled_mark} drop\n"
    ));
    format!(
        "table bridge {TABLE}
delete table bridge {TABLE}
table bridge {TABLE} {{
{sets}  set gateway4 {{ type ipv4_addr; }}
  set gateway6 {{ type ipv6_addr; }}
map macs {{ type ifname . ether_addr : verdict; }}
map arp4 {{ type ifname . ether_addr . ipv4_addr : verdict; }}

  # What a machine sends into the bridge, to the host, past it or to
  # another machine. A trusted card's is left to libvirt and the host;
  # the rest is red's or unknown, and gets the host's DHCP and DNS and
  # the internet, and nothing else. The maps carry a port's registered
  # MAC, and its current lease's address, and their verdict-typed
  # elements let a rule look a packet's sender up in them: only a
  # sender whose pair is the one registered for its port goes through,
  # wherever else the rule would have let it.
  chain prerouting {{
    type filter hook prerouting priority filter; policy accept;
    meta ibrname != \"{BRIDGE}\" accept
    iifname != @mac_bound drop
    icmpv6 type nd-neighbor-advert drop
    icmpv6 type nd-neighbor-solicit ip6 saddr :: iifname . ether saddr vmap @macs accept
    icmpv6 type nd-neighbor-solicit drop
{marks}    # ARP answers only for the sender its lease gave the port; a
    # sender still without an address carries the port's MAC anyway.
    iifname . ether saddr . arp saddr ip vmap @arp4 accept
    arp saddr ip != 0.0.0.0 drop
    arp saddr ip 0.0.0.0 iifname . ether saddr vmap @macs accept
    ether type arp drop
    iifname @trusted accept
    ip daddr @gateway4 udp dport 53 iifname . ether saddr vmap @macs accept
    ip daddr @gateway4 tcp dport 53 iifname . ether saddr vmap @macs accept
    icmpv6 type nd-router-solicit iifname . ether saddr vmap @macs accept
    ip6 daddr @gateway6 udp dport 53 iifname . ether saddr vmap @macs accept
    ip6 daddr @gateway6 tcp dport 53 iifname . ether saddr vmap @macs accept
    udp sport 68 udp dport 67 ip daddr @gateway4 iifname . ether saddr vmap @macs accept
    udp sport 68 udp dport 67 ip daddr 255.255.255.255 iifname . ether saddr vmap @macs accept
    ip daddr {{ {PRIVATE4} }} drop
    ip6 daddr {{ {PRIVATE6} }} drop
    ether type {{ ip, ip6 }} iifname . ether saddr vmap @macs accept
    drop
  }}

  # From one machine's port to another's, which the host never routes.
  # The LosOS boxes machine takes and sends to anyone trusted; otherwise
  # only machines with the same label.
  chain forward {{
    type filter hook forward priority filter; policy drop;
    meta ibrname != \"{BRIDGE}\" accept
    iifname @boxes oifname @trusted accept
    iifname @trusted oifname @boxes accept
{same}  }}

  # Routed traffic takes the host's output path, not the bridge's forward
  # path. Carry its source label through routing and check the destination.
  chain output {{
    type filter hook output priority filter; policy accept;
    meta obrname != \"{BRIDGE}\" accept
{output_rules}    oifname @red udp sport 67 udp dport 68 accept
    oifname @red ip saddr @gateway4 udp sport 53 accept
    oifname @red ip saddr @gateway4 tcp sport 53 accept
    oifname @red ip6 saddr @gateway6 udp sport 53 accept
    oifname @red ip6 saddr @gateway6 tcp sport 53 accept
  }}
}}
"
    )
}

#[cfg(test)]
mod tests;
