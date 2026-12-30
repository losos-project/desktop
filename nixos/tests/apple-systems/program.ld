ENTRY(_start)
SECTIONS
{
  . = 0;
  .text : { *(.text.start) *(.text*) *(.rodata*) *(.data*) *(.bss*) }
  /DISCARD/ : { *(.dynamic) *(.dynsym) *(.dynstr) *(.hash) *(.gnu*) *(.rela*) *(.interp) *(.eh_frame*) *(.note*) *(.comment) }
}
