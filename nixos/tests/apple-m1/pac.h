/*
 * Pointer authentication as the checks use it: the hypercalls XNU's VMAPPLE
 * kernel makes, the instructions themselves, and start.S's trips to EL0.
 */
#ifndef PAC_H
#define PAC_H

#include "console.h"

#define PSCI_SYSTEM_OFF 0x84000008UL

#define PAC_SET_INITIAL_STATE          0xc1000000UL
#define PAC_GET_DEFAULT_KEYS           0xc1000001UL
#define PAC_SET_A_KEYS                 0xc1000002UL
#define PAC_SET_B_KEYS                 0xc1000003UL
#define PAC_SET_EL0_DIVERSIFIER        0xc1000004UL
#define PAC_SET_EL0_DIVERSIFIER_AT_EL1 0xc1000005UL
#define PAC_SET_G_KEY                  0xc1000006UL
#define PAC_NOP                        0xc10000f0UL

#define KEY_BASE 0xfeedfacefeedfacfUL

/* SCTLR_EL1.EnIA, EnIB, EnDA, EnDB */
#define SCTLR_PAC_KEYS ((1UL << 31) | (1UL << 30) | (1UL << 27) | (1UL << 13))

/* A pointer in RAM, and the modifier every signature here uses */
#define PTR 0x70001230UL
#define MOD 0x42UL

uint64_t run_el0(void (*fn)(void), uint64_t x0, uint64_t x1);
void el0_pacia(void);
void el0_autia(void);
void el0_pacib(void);
void el0_autib(void);
void el0_pacga(void);

/*
 * Built with -DGENERIC_KVM_HOST for KVM on an arm64 host that is not a Mac:
 * the CPU is the host's, and without Apple's KERNKEY register EL0 shares
 * EL1's keys, so the checks that need separate EL0 keys are skipped.
 */
#ifdef GENERIC_KVM_HOST
#define SEPARATE_EL0_KEYS false
#else
#define SEPARATE_EL0_KEYS true
#endif

struct hvc_result {
    uint64_t x0, x1, x2, x3, x4;
};

static inline struct hvc_result hvc(uint64_t fn, uint64_t a1, uint64_t a2)
{
    register uint64_t x0 asm("x0") = fn;
    register uint64_t x1 asm("x1") = a1;
    register uint64_t x2 asm("x2") = a2;
    register uint64_t x3 asm("x3") = 0;
    register uint64_t x4 asm("x4") = 0;

    asm volatile("hvc #0"
                 : "+r"(x0), "+r"(x1), "+r"(x2), "+r"(x3), "+r"(x4)
                 :
                 : "memory");
    return (struct hvc_result){ x0, x1, x2, x3, x4 };
}

static inline uint64_t call(uint64_t fn, uint64_t a1, uint64_t a2)
{
    return hvc(fn, a1, a2).x0;
}

#define PAC_OP(name, insn)                                            \
    static inline uint64_t name(uint64_t p)                           \
    {                                                                 \
        asm volatile(insn " %0, %1" : "+r"(p) : "r"(MOD));            \
        return p;                                                     \
    }

PAC_OP(pacia, "pacia")
PAC_OP(autia, "autia")
PAC_OP(pacib, "pacib")
PAC_OP(autib, "autib")

static inline uint64_t pacga(uint64_t p)
{
    uint64_t r;

    asm volatile("pacga %0, %1, %2" : "=r"(r) : "r"(p), "r"(MOD));
    return r;
}

#define READ_SYSREG(name)                                             \
    ({                                                                \
        uint64_t v_;                                                  \
        asm volatile("mrs %0, " #name : "=r"(v_));                    \
        v_;                                                           \
    })

/* keys.c.  check_el1_keys returns whether authentication is enforced. */
bool check_el1_keys(void);
void check_el0_keys(void);

#endif
