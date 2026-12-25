/* The checks on the keys: EL1's own, then EL0's beside them. */
#include "pac.h"

/* Returns whether authentication is enforced (pac-auth=on). */
bool check_el1_keys(void)
{
    uint64_t p, q;
    bool enforced;

    p = pacia(PTR);
    check(p != PTR, "pacia inserts a code");
    check(autia(p) == PTR, "autia accepts its own signature");
    enforced = autia(p ^ (1UL << 45)) != PTR;
    puts_(enforced ? "# authentication enforced\n"
                   : "# authentication accepts every pointer\n");
    if (!enforced) {
        return false;
    }
    check(autia(pacib(PTR)) != PTR, "an IB signature fails IA");

    check(call(PAC_SET_A_KEYS, 0x1111222233334444UL, 0) == 0, "SET_A_KEYS");
    check(autia(p) != PTR, "a new A key breaks old A signatures");
    q = pacia(PTR);
    check(q != p && autia(q) == PTR, "the new A key signs and authenticates");

    p = pacib(PTR);
    check(call(PAC_SET_B_KEYS, 0x5555666677778888UL, 0) == 0, "SET_B_KEYS");
    check(autib(p) != PTR, "a new B key breaks old B signatures");
    check(autib(pacib(PTR)) == PTR, "the new B key signs and authenticates");
    return true;
}

/* A check that holds only where EL0 has keys of its own. */
static void check_el0(bool ok, const char *what)
{
    if (SEPARATE_EL0_KEYS) {
        check(ok, what);
        return;
    }
    tests++;
    puts_("ok - ");
    puts_(what);
    puts_(" # SKIP EL0 shares EL1's keys on this host\n");
}

void check_el0_keys(void)
{
    uint64_t el0_key = KEY_BASE + 4;
    uint64_t q, r;

    q = run_el0(el0_pacia, PTR, MOD);
    check(run_el0(el0_autia, q, MOD) == PTR, "EL0 authenticates its own IA");
    check_el0(q != pacia(PTR), "EL0 signs with other keys than EL1");
    check_el0(autia(q) != PTR, "EL1 rejects an EL0 signature");
    check_el0(run_el0(el0_autia, pacia(PTR), MOD) != PTR,
          "EL0 rejects an EL1 signature");
    r = run_el0(el0_pacib, PTR, MOD);
    check_el0(autib(r) != PTR && run_el0(el0_autib, r, MOD) == PTR,
          "the diversifier covers the B keys too");

    check(call(PAC_SET_EL0_DIVERSIFIER_AT_EL1, 1, el0_key) == 0,
          "SET_EL0_DIVERSIFIER_AT_EL1 on");
    check(autia(q) == PTR, "EL1 with EL0's keys accepts EL0's signature");
    check(run_el0(el0_autia, pacia(PTR), MOD) == PTR,
          "EL0 accepts what EL1 signed with EL0's keys");
    check(call(PAC_SET_EL0_DIVERSIFIER_AT_EL1, 0, el0_key) == 0,
          "SET_EL0_DIVERSIFIER_AT_EL1 off");
    check_el0(autia(q) != PTR, "EL1 is back on its own keys");

    check(call(PAC_SET_EL0_DIVERSIFIER, 0x9999aaaabbbbccccUL, 0) == 0,
          "SET_EL0_DIVERSIFIER");
    check_el0(run_el0(el0_autia, q, MOD) != PTR,
          "another process's EL0 key rejects the first one's pointers");

    r = pacga(PTR);
    check(run_el0(el0_pacga, PTR, MOD) == r,
          "the G key is the same at EL0 and EL1");
    check(call(PAC_SET_G_KEY, 0xddddeeeeffff0000UL, 0) == 0, "SET_G_KEY");
    check(pacga(PTR) != r, "a new G key changes PACGA");
}
