//! The table itself: its sets and maps, and the rules in its chains.

use super::{BRIDGE, LABELS, OTHER_SETS, TABLE};

/// Where a red machine may not send: everything that is not the internet.
/// The host's addresses, the LAN, the other machines on any network and
/// the service machines' links, multicast and broadcast.
const PRIVATE4: &str = "0.0.0.0/8, 10.0.0.0/8, 100.64.0.0/10, 127.0.0.0/8, 169.254.0.0/16, \
     172.16.0.0/12, 192.0.0.0/24, 192.168.0.0/16, 198.18.0.0/15, 224.0.0.0/3";
const PRIVATE6: &str = "::/127, ::ffff:0:0/96, fc00::/7, fe80::/10, ff00::/8";

/// Ports whose routed packets carry `mark`, and the sets they may go out to.
struct Marked {
    set: &'static str,
    mark: String,
    reaches: Vec<&'static str>,
}

impl Marked {
    /// Every set of ports with a mark: a label's reach their own label's and
    /// the boxes, except red's, which reach none.
    fn all() -> Vec<Self> {
        let labels = LABELS.iter().enumerate().map(|(index, set)| Self {
            set,
            mark: format!("0x4c{:02x}0000", index + 1),
            reaches: if *set == "red" {
                Vec::new()
            } else {
                vec![set, "boxes"]
            },
        });
        let others = [
            Self {
                set: "boxes",
                mark: "0x4c090000".to_owned(),
                reaches: vec!["trusted"],
            },
            Self {
                set: "unlabelled",
                mark: "0x4c0a0000".to_owned(),
                reaches: vec!["unlabelled", "boxes"],
            },
        ];
        labels.chain(others).collect()
    }

    /// Marks what comes in on the ports.
    fn mark_rule(&self) -> String {
        let Self { set, mark, .. } = self;
        format!("    iifname @{set} meta mark set (meta mark & 0x0000ffff) | {mark}\n")
    }

    /// Lets what carries the mark out to the sets it reaches, and no further.
    fn output_rules(&self) -> String {
        let marked = format!("    meta mark & 0xffff0000 == {}", self.mark);
        let accepts = self.reaches.iter();
        let accepts = accepts.map(|set| format!("{marked} oifname @{set} accept\n"));
        let drop = format!("{marked} drop\n");
        accepts.chain([drop]).collect::<Vec<_>>().concat()
    }
}

/// The whole table, replacing the one loaded before, so its sets start
/// empty.
pub fn table() -> String {
    let sets: Vec<String> = LABELS
        .iter()
        .chain(OTHER_SETS.iter())
        .map(|set| format!("  set {set} {{ type ifname; }}\n"))
        .collect();
    let marked = Marked::all();
    let sets = sets.concat();
    let prerouting = prerouting(&marked);
    let forward = forward();
    let output = output(&marked);
    format!(
        "table bridge {TABLE}
delete table bridge {TABLE}
table bridge {TABLE} {{
{sets}  set gateway4 {{ type ipv4_addr; }}
  set gateway6 {{ type ipv6_addr; }}
map macs {{ type ifname . ether_addr : verdict; }}
map arp4 {{ type ifname . ether_addr . ipv4_addr : verdict; }}

{prerouting}
{forward}
{output}}}
"
    )
}

/// What machines send into the bridge, marked with where it came from.
fn prerouting(marked: &[Marked]) -> String {
    let marks: Vec<String> = marked.iter().map(Marked::mark_rule).collect();
    let marks = marks.concat();
    format!(
        "  # What a machine sends into the bridge, to the host, past it or to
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
"
    )
}

/// From one machine's port to another's.
fn forward() -> String {
    // A labelled machine reaches its own label's, and so does a machine
    // without one reach the others without one.
    let same: Vec<String> = LABELS
        .iter()
        .filter(|l| **l != "red")
        .chain(["unlabelled"].iter())
        .map(|set| format!("    iifname @{set} oifname @{set} accept\n"))
        .collect();
    let same = same.concat();
    format!(
        "  # From one machine's port to another's, which the host never routes.
  # The LosOS boxes machine takes and sends to anyone trusted; otherwise
  # only machines with the same label.
  chain forward {{
    type filter hook forward priority filter; policy drop;
    meta ibrname != \"{BRIDGE}\" accept
    iifname @boxes oifname @trusted accept
    iifname @trusted oifname @boxes accept
{same}  }}
"
    )
}

/// What the host routes back to the machines' ports, by its mark.
fn output(marked: &[Marked]) -> String {
    let rules: Vec<String> = marked.iter().map(Marked::output_rules).collect();
    let rules = rules.concat();
    format!(
        "  # Routed traffic takes the host's output path, not the bridge's forward
  # path. Carry its source label through routing and check the destination.
  chain output {{
    type filter hook output priority filter; policy accept;
    meta obrname != \"{BRIDGE}\" accept
{rules}    oifname @red udp sport 67 udp dport 68 accept
    oifname @red ip saddr @gateway4 udp sport 53 accept
    oifname @red ip saddr @gateway4 tcp sport 53 accept
    oifname @red ip6 saddr @gateway6 udp sport 53 accept
    oifname @red ip6 saddr @gateway6 tcp sport 53 accept
  }}
"
    )
}

#[cfg(test)]
mod tests;
