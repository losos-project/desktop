/* What the firmware prints: TAP-style lines on the vmapple machine's PL011. */
#ifndef CONSOLE_H
#define CONSOLE_H

/* Built with -nostdinc: a freestanding firmware needs no C library. */
typedef unsigned int uint32_t;
typedef unsigned long uint64_t;
typedef _Bool bool;
#define true 1
#define false 0

/* The checks so far, and how many of them failed */
extern int tests, failures;

void console_init(void);
void putc_(char c);
void puts_(const char *s);
void puthex(uint64_t v);
void check(bool ok, const char *what);

#endif
