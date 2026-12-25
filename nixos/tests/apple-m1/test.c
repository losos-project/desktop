/*
 * Checks the apple-m1 CPU and Apple's paravirtual pointer authentication
 * on the vmapple machine under TCG, with no Apple software involved.
 *
 * It makes the hypercalls XNU's VMAPPLE kernel makes (osfmk/arm64/hv_hvc.h)
 * and checks what a kernel relies on: keys set through them sign and
 * authenticate, EL0's pointers do not authenticate at EL1 unless the kernel
 * borrows EL0's keys, and changing a key breaks every pointer signed with
 * the old one.  It prints TAP-style lines on the PL011 and powers off.
 */
#include "pac.h"

static unsigned field(uint64_t reg, int shift)
{
    return (reg >> shift) & 0xf;
}

static void check_cpu(void)
{
    uint64_t pfr0 = READ_SYSREG(id_aa64pfr0_el1);
    uint64_t pfr1 = READ_SYSREG(id_aa64pfr1_el1);
    uint64_t isar0 = READ_SYSREG(id_aa64isar0_el1);
    uint64_t isar1 = READ_SYSREG(id_aa64isar1_el1);
    uint64_t mmfr0 = READ_SYSREG(id_aa64mmfr0_el1);

    check(READ_SYSREG(midr_el1) == 0x611f0231, "MIDR is an M1 Firestorm");
    check(field(pfr0, 32) == 0, "no SVE");
    check(field(pfr1, 24) == 0, "no SME");
    check(field(pfr1, 8) == 0, "no MTE");
    check(field(pfr1, 0) == 0, "no BTI");
    check(field(pfr1, 4) == 2, "SSBS2");
    check(field(isar0, 56) == 2, "TLBI by range");
    check(field(isar0, 60) == 0, "no RNDR");
    check(field(isar1, 4) == 0 && field(isar1, 8) == 1,
          "Apple's PAuth (IMPDEF, no PAuth2 or FPAC)");
    check(field(isar1, 44) == 0 && field(isar1, 52) == 0, "no BF16, no I8MM");
    check(field(mmfr0, 24) == 0xf && field(mmfr0, 20) == 1,
          "16K pages, no 64K");
    check(field(mmfr0, 60) == 1, "ECV");
}

void unexpected_exception(uint64_t esr, uint64_t elr, uint64_t far)
{
    puts_("not ok - unexpected exception, ESR ");
    puthex(esr);
    puts_(" ELR ");
    puthex(elr);
    puts_(" FAR ");
    puthex(far);
    puts_("\nAPPLE_M1_FAIL\n");
    hvc(PSCI_SYSTEM_OFF, 0, 0);
}

int main(void)
{
    struct hvc_result keys;
    uint64_t sctlr;

    console_init();
    puts_(SEPARATE_EL0_KEYS ? "# apple-m1 on vmapple under TCG\n"
                            : "# vmapple under KVM on a host that is not a Mac\n");

    if (SEPARATE_EL0_KEYS) {
        check_cpu();
    } else {
        puts_("# the CPU is the host's under KVM, MIDR ");
        puthex(READ_SYSREG(midr_el1));
        putc_('\n');
    }

    check(call(PAC_NOP, 0, 0) == 0, "PAC_NOP answers like a current host");
    check(call(PAC_SET_INITIAL_STATE, 0, 0) == 0, "SET_INITIAL_STATE");
    keys = hvc(PAC_GET_DEFAULT_KEYS, 0, 0);
    check(keys.x0 == 0 && keys.x1 == KEY_BASE + 6 && keys.x2 == KEY_BASE &&
          keys.x3 == KEY_BASE + 4 && keys.x4 == KEY_BASE + 10,
          "GET_DEFAULT_KEYS gives A, B, EL0 and G");
    check(call(0xc1000007UL, 0, 0) == (uint64_t)-1,
          "an unknown PAC call is NOT_SUPPORTED");

    /* A 39-bit address space, so the code sits in bits 54:39. */
    asm volatile("msr tcr_el1, %0; isb" : : "r"(25UL));
    sctlr = READ_SYSREG(sctlr_el1) | SCTLR_PAC_KEYS;
    asm volatile("msr sctlr_el1, %0; isb" : : "r"(sctlr));

    if (check_el1_keys()) {
        check_el0_keys();
    }

    puts_("1..");
    putc_('0' + tests / 10);
    putc_('0' + tests % 10);
    puts_(failures ? "\nAPPLE_M1_FAIL\n" : "\nAPPLE_M1_PASS\n");
    hvc(PSCI_SYSTEM_OFF, 0, 0);
    return 0;
}
