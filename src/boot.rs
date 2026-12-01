//! Entry point: enable FP/SIMD, set up the stack, zero .bss, jump to kmain.

// CPACR_EL1.FPEN = 0b11, otherwise the SIMD code rustc emits traps.
core::arch::global_asm!(
    r#"
.section .text.boot
.global _start
_start:
    mov x0, #(3 << 20)
    msr cpacr_el1, x0
    isb
    ldr x0, =__stack_top
    mov sp, x0
    ldr x0, =__bss_start
    ldr x1, =__bss_end
1:  cmp x0, x1
    b.hs 2f
    str xzr, [x0], #8
    b 1b
2:  bl kmain
"#
);
