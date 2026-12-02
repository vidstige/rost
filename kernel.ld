/* QEMU virt: RAM starts at 0x40000000, the DTB is placed at its start. */
STACK_SIZE = 0x10000;
HEAP_SIZE = 0x2000000;
FRAMES_SIZE = 0x4000000;

ENTRY(_start)
SECTIONS
{
    . = 0x40080000;
    .text : { KEEP(*(.text.boot)) *(.text .text.*) }
    .rodata : { *(.rodata .rodata.*) }
    .data : { *(.data .data.*) }
    .bss (NOLOAD) : ALIGN(16) {
        __bss_start = .;
        *(.bss .bss.*) *(COMMON)
        . = ALIGN(16);
        __bss_end = .;
    }
    .stack (NOLOAD) : ALIGN(16) {
        . += STACK_SIZE;
        __stack_top = .;
    }
    .heap (NOLOAD) : ALIGN(16) {
        __heap_start = .;
        . += HEAP_SIZE;
        __heap_end = .;
    }
    .frames (NOLOAD) : ALIGN(4096) {
        __frames_start = .;
        . += FRAMES_SIZE;
        __frames_end = .;
    }
}
