//! Traps: exceptions through the interrupt descriptor table, and system
//! calls through `syscall`. Both save the interrupted registers as a
//! `Frame` on the kernel stack, call `handle_trap` and resume from the
//! frame with `iretq`, which also enters user mode the first time.

use super::gdt::{KERNEL_CODE, USER_CODE, USER_DATA};
use super::paging::VirtAddr;
use crate::global::Global;
use crate::{println, process, syscall};
use core::arch::{asm, global_asm};

/// Registers of an interrupted context, in the order the stubs push
/// them, followed by what the processor pushes.
#[repr(C)]
#[derive(Default)]
pub struct Frame {
    r15: u64,
    r14: u64,
    r13: u64,
    r12: u64,
    r11: u64,
    r10: u64,
    r9: u64,
    r8: u64,
    rbp: u64,
    rdi: u64,
    rsi: u64,
    rdx: u64,
    rcx: u64,
    rbx: u64,
    rax: u64,
    vector: u64,
    error: u64,
    rip: u64,
    cs: u64,
    rflags: u64,
    rsp: u64,
    ss: u64,
}

const EXCEPTIONS: usize = 32;
const STUB_SIZE: usize = 16;
const PAGE_FAULT: u64 = 14;
/// The vector system calls record in their frames; not an IDT entry.
const SYSCALL: u64 = 0x80;
const INTERRUPT_GATE: u64 = 0x8e;
/// Bit 1 of RFLAGS is always set; interrupts stay off.
const USER_RFLAGS: u64 = 0x2;

const EFER: u32 = 0xc000_0080;
const STAR: u32 = 0xc000_0081;
const LSTAR: u32 = 0xc000_0082;
const FMASK: u32 = 0xc000_0084;
const EFER_SYSCALL: u64 = 1;
/// Trap, interrupt and direction flags are cleared on `syscall`.
const SYSCALL_CLEARED_FLAGS: u64 = 0x700;

static KERNEL_STACK: Global<u64> = Global::new(0);
static USER_STACK: Global<u64> = Global::new(0);
static TABLE: Global<[[u64; 2]; EXCEPTIONS]> = Global::new([[0; 2]; EXCEPTIONS]);

global_asm!(
    r#"
// One stub per exception, STUB_SIZE apart. The processor pushes an error
// code for some; the others push a zero in its place.
.macro stub vector, pushes_error
.balign {stub_size}
.if \pushes_error == 0
    push 0
.endif
    push \vector
    jmp trap_common
.endm

.balign {stub_size}
trap_stubs:
stub 0, 0
stub 1, 0
stub 2, 0
stub 3, 0
stub 4, 0
stub 5, 0
stub 6, 0
stub 7, 0
stub 8, 1
stub 9, 0
stub 10, 1
stub 11, 1
stub 12, 1
stub 13, 1
stub 14, 1
stub 15, 0
stub 16, 0
stub 17, 1
stub 18, 0
stub 19, 0
stub 20, 0
stub 21, 1
stub 22, 0
stub 23, 0
stub 24, 0
stub 25, 0
stub 26, 0
stub 27, 0
stub 28, 0
stub 29, 1
stub 30, 1
stub 31, 0

.global syscall_entry
syscall_entry:
    mov [rip + {user_stack}], rsp
    mov rsp, [rip + {kernel_stack}]
    push {user_data}
    push qword ptr [rip + {user_stack}]
    push r11
    push {user_code}
    push rcx
    push 0
    push {syscall}
    jmp trap_common

trap_common:
    push rax
    push rbx
    push rcx
    push rdx
    push rsi
    push rdi
    push rbp
    push r8
    push r9
    push r10
    push r11
    push r12
    push r13
    push r14
    push r15
    mov rdi, rsp
    cld
    call {handle_trap}

// Global, since enter_user jumps here from wherever it is inlined.
.global trap_return
trap_return:
    pop r15
    pop r14
    pop r13
    pop r12
    pop r11
    pop r10
    pop r9
    pop r8
    pop rbp
    pop rdi
    pop rsi
    pop rdx
    pop rcx
    pop rbx
    pop rax
    add rsp, 16
    iretq
"#,
    stub_size = const STUB_SIZE,
    user_stack = sym USER_STACK,
    kernel_stack = sym KERNEL_STACK,
    user_data = const USER_DATA,
    user_code = const USER_CODE,
    syscall = const SYSCALL,
    handle_trap = sym handle_trap,
);

unsafe extern "C" {
    static trap_stubs: u8;
    static syscall_entry: u8;
}

fn cr2() -> u64 {
    let cr2;
    unsafe { asm!("mov {}, cr2", out(reg) cr2, options(nomem, nostack)) };
    cr2
}

fn read_msr(msr: u32) -> u64 {
    let (low, high): (u32, u32);
    unsafe { asm!("rdmsr", in("ecx") msr, out("eax") low, out("edx") high, options(nostack)) };
    (high as u64) << 32 | low as u64
}

fn write_msr(msr: u32, value: u64) {
    let (low, high) = (value as u32, (value >> 32) as u32);
    unsafe { asm!("wrmsr", in("ecx") msr, in("eax") low, in("edx") high, options(nostack)) };
}

/// A fault in user mode, or in the kernel reaching user memory through a
/// pointer the process passed to a system call.
fn is_process_fault(frame: &Frame) -> bool {
    frame.cs & 3 == 3 || frame.vector == PAGE_FAULT && process::is_user(cr2() as usize)
}

extern "sysv64" fn handle_trap(frame: &mut Frame) {
    match frame.vector {
        SYSCALL => {
            let args = [frame.rdi, frame.rsi, frame.rdx];
            frame.rax = syscall::dispatch(frame.rax, args) as u64;
        }
        vector if is_process_fault(frame) => {
            let (error, rip) = (frame.error, frame.rip);
            println!("process fault: vector {vector} error {error:#x} rip {rip:#x} address {:#x}", cr2());
            process::exit(-1)
        }
        vector => panic!(
            "trap {vector}: error {:#x} rip {:#x} address {:#x}",
            frame.error,
            frame.rip,
            cr2()
        ),
    }
}

fn gate(handler: u64) -> [u64; 2] {
    let low = handler & 0xffff
        | (KERNEL_CODE as u64) << 16
        | INTERRUPT_GATE << 40
        | (handler >> 16 & 0xffff) << 48;
    [low, handler >> 32]
}

/// Sets up exception and system call entry, onto `stack`.
pub fn init(stack: u64) {
    *KERNEL_STACK.get() = stack;
    let stubs = &raw const trap_stubs as u64;
    *TABLE.get() = core::array::from_fn(|v| gate(stubs + (v * STUB_SIZE) as u64));
    let pointer = super::gdt::TablePointer {
        limit: size_of::<[[u64; 2]; EXCEPTIONS]>() as u16 - 1,
        base: TABLE.get().as_ptr() as u64,
    };
    unsafe { asm!("lidt [{}]", in(reg) &raw const pointer, options(nostack)) };
    write_msr(EFER, read_msr(EFER) | EFER_SYSCALL);
    write_msr(STAR, (KERNEL_CODE as u64) << 32);
    write_msr(LSTAR, &raw const syscall_entry as u64);
    write_msr(FMASK, SYSCALL_CLEARED_FLAGS);
}

/// Starts running at `entry` in user mode.
pub fn enter_user(entry: VirtAddr, stack: VirtAddr) -> ! {
    // Programs start as if called, with a return address pushed.
    let frame = Frame {
        rip: entry as u64,
        cs: USER_CODE as u64,
        rflags: USER_RFLAGS,
        rsp: stack as u64 - 8,
        ss: USER_DATA as u64,
        ..Frame::default()
    };
    unsafe {
        asm!(
            "mov rsp, {}",
            "jmp trap_return",
            in(reg) &raw const frame,
            options(noreturn),
        );
    }
}
