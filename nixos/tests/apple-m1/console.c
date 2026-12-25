#include "console.h"

#define UART_BASE 0x20010000UL
#define UART_DR   0x00
#define UART_FR   0x18
#define UART_CR   0x30
#define UART_FR_TXFF (1u << 5)

static volatile uint32_t *const uart = (volatile uint32_t *)UART_BASE;
int tests, failures;

void putc_(char c)
{
    while (uart[UART_FR / 4] & UART_FR_TXFF) {
    }
    uart[UART_DR / 4] = c;
}

void puts_(const char *s)
{
    while (*s) {
        putc_(*s++);
    }
}

void puthex(uint64_t v)
{
    puts_("0x");
    for (int i = 60; i >= 0; i -= 4) {
        putc_("0123456789abcdef"[(v >> i) & 0xf]);
    }
}

void console_init(void)
{
    uart[UART_CR / 4] = 0x301;
}

void check(bool ok, const char *what)
{
    tests++;
    if (!ok) {
        failures++;
        puts_("not ");
    }
    puts_("ok - ");
    puts_(what);
    putc_('\n');
}
