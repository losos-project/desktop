use super::*;

#[test]
fn a_system_fits_with_room_to_spare() {
    let free = Swap::free("MemFree: 12 kB\nSwapTotal: 9 kB\nSwapFree:        8388608 kB\n");
    assert_eq!(free, 8 << 30);
    let swap = Swap { free, turns: false };
    assert!(swap.takes(6 << 30));
    assert!(!swap.takes(8 << 30));
    assert!(!swap.takes(u64::MAX));
    assert!(!Swap { free, turns: true }.takes(1));
}

#[test]
fn a_pc_without_swap_takes_nothing() {
    let free = Swap::free("SwapFree: 0 kB\n");
    assert!(!Swap { free, turns: false }.takes(1));
    let header = "Filename\t\t\t\tType\t\tSize\t\tUsed\t\tPriority\n";
    assert_eq!(Swap::disks(header).count(), 0);
    let one = format!("{header}/dev/dm-1   partition\t16777212\t0\t-2\n");
    assert_eq!(Swap::disks(&one).collect::<Vec<_>>(), ["/dev/dm-1"]);
}
