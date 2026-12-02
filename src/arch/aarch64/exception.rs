//! Exception vectors. Every exception saves the interrupted registers as
//! a `Frame` on the kernel stack, calls `handle_exception` and resumes
//! from the frame, which the handler may have changed.

use super::mmu::VirtAddr;
use crate::{println, process, syscall};
use core::arch::{asm, global_asm};

/// Vector slots: sync, irq, fiq and serror, for the current level with
/// SP0, with SPx, then lower level AArch64 and AArch32.
const CURRENT_SYNC: u64 = 4;
const LOWER_SYNC: u64 = 8;
/// Exception classes: `svc` from AArch64, and a data abort without a
/// change of level.
const EC_SVC: u64 = 0x15;
const EC_DATA_ABORT: u64 = 0x25;
/// EL0 with its own stack pointer.
const SPSR_EL0: u64 = 0;

/// Registers of an interrupted context, in the order the vectors save them.
#[repr(C)]
pub struct Frame {
    pub x: [u64; 31],
    pub sp: u64,
    pub elr: u64,
    pub spsr: u64,
}

global_asm!(
    r#"
.macro vector kind
.balign 0x80
    sub sp, sp, #{frame}
    stp x0, x1, [sp]
    mov x1, #\kind
    b exception_entry
.endm

.section .text
.balign 0x800
.global exception_vectors
exception_vectors:
.irp kind, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15
    vector \kind
.endr

exception_entry:
    stp x2, x3, [sp, #16]
    stp x4, x5, [sp, #32]
    stp x6, x7, [sp, #48]
    stp x8, x9, [sp, #64]
    stp x10, x11, [sp, #80]
    stp x12, x13, [sp, #96]
    stp x14, x15, [sp, #112]
    stp x16, x17, [sp, #128]
    stp x18, x19, [sp, #144]
    stp x20, x21, [sp, #160]
    stp x22, x23, [sp, #176]
    stp x24, x25, [sp, #192]
    stp x26, x27, [sp, #208]
    stp x28, x29, [sp, #224]
    mrs x2, sp_el0
    stp x30, x2, [sp, #240]
    mrs x2, elr_el1
    mrs x3, spsr_el1
    stp x2, x3, [sp, #256]
    mov x0, sp
    bl handle_exception

.global exception_return
exception_return:
    ldp x2, x3, [sp, #256]
    msr elr_el1, x2
    msr spsr_el1, x3
    ldp x30, x2, [sp, #240]
    msr sp_el0, x2
    ldp x28, x29, [sp, #224]
    ldp x26, x27, [sp, #208]
    ldp x24, x25, [sp, #192]
    ldp x22, x23, [sp, #176]
    ldp x20, x21, [sp, #160]
    ldp x18, x19, [sp, #144]
    ldp x16, x17, [sp, #128]
    ldp x14, x15, [sp, #112]
    ldp x12, x13, [sp, #96]
    ldp x10, x11, [sp, #80]
    ldp x8, x9, [sp, #64]
    ldp x6, x7, [sp, #48]
    ldp x4, x5, [sp, #32]
    ldp x2, x3, [sp, #16]
    ldp x0, x1, [sp]
    add sp, sp, #{frame}
    eret
"#,
    frame = const size_of::<Frame>(),
);

fn esr() -> u64 {
    let esr;
    unsafe { asm!("mrs {}, esr_el1", out(reg) esr) };
    esr
}

fn far() -> u64 {
    let far;
    unsafe { asm!("mrs {}, far_el1", out(reg) far) };
    far
}

/// A fault in EL0, or in the kernel reaching user memory through a
/// pointer the process passed to a system call.
fn is_process_fault(kind: u64, ec: u64) -> bool {
    kind == LOWER_SYNC
        || kind == CURRENT_SYNC && ec == EC_DATA_ABORT && process::is_user(far() as usize)
}

#[unsafe(no_mangle)]
extern "C" fn handle_exception(frame: &mut Frame, kind: u64) {
    let esr = esr();
    match (kind, esr >> 26) {
        (LOWER_SYNC, EC_SVC) => {
            let args = [frame.x[0], frame.x[1], frame.x[2]];
            frame.x[0] = syscall::dispatch(frame.x[8], args) as u64;
        }
        (_, ec) if is_process_fault(kind, ec) => {
            println!("process fault: esr {esr:#x} elr {:#x} far {:#x}", frame.elr, far());
            process::exit(-1)
        }
        _ => panic!("exception {kind}: esr {esr:#x} elr {:#x} far {:#x}", frame.elr, far()),
    }
}

/// Starts running at `entry` in EL0. Later exceptions build their frames
/// on the kernel stack from where this one was.
pub fn enter_user(entry: VirtAddr, stack: VirtAddr) -> ! {
    let frame = Frame { x: [0; 31], sp: stack as u64, elr: entry as u64, spsr: SPSR_EL0 };
    unsafe {
        asm!(
            "mov sp, {}",
            "b exception_return",
            in(reg) &raw const frame,
            options(noreturn),
        );
    }
}

pub fn init() {
    unsafe {
        asm!(
            "adrp {0}, exception_vectors",
            "add {0}, {0}, :lo12:exception_vectors",
            "msr vbar_el1, {0}",
            "isb",
            out(reg) _,
        );
    }
}
