//! Segments: flat code and data for the kernel and for processes, and the
//! task state segment, which names the stack traps from user mode run on.

use crate::global::Global;
use core::arch::asm;

pub const KERNEL_CODE: u16 = 0x08;
pub const KERNEL_DATA: u16 = 0x10;
pub const USER_DATA: u16 = 0x18 | 3;
pub const USER_CODE: u16 = 0x20 | 3;
const TASK_STATE: u16 = 0x28;

const KERNEL_CODE_DESCRIPTOR: u64 = 0x00af_9a00_0000_ffff;
const KERNEL_DATA_DESCRIPTOR: u64 = 0x00cf_9200_0000_ffff;
const USER_DATA_DESCRIPTOR: u64 = 0x00cf_f200_0000_ffff;
const USER_CODE_DESCRIPTOR: u64 = 0x00af_fa00_0000_ffff;
/// Present, available 64-bit task state segment.
const TASK_STATE_TYPE: u64 = 0x89;

#[repr(C, packed)]
struct TaskState {
    reserved0: u32,
    /// Stacks for traps into each privilege level; only level 0 is used.
    stacks: [u64; 3],
    reserved1: u64,
    interrupt_stacks: [u64; 7],
    reserved2: u64,
    reserved3: u16,
    io_map: u16,
}

#[repr(C, packed)]
pub struct TablePointer {
    pub limit: u16,
    pub base: u64,
}

static TASK: Global<TaskState> = Global::new(TaskState {
    reserved0: 0,
    stacks: [0; 3],
    reserved1: 0,
    interrupt_stacks: [0; 7],
    reserved2: 0,
    reserved3: 0,
    io_map: size_of::<TaskState>() as u16,
});

static TABLE: Global<[u64; 7]> = Global::new([0; 7]);

/// The two entries describing the task state segment.
fn task_state_descriptor() -> [u64; 2] {
    let base = TASK.get() as *const TaskState as u64;
    let limit = size_of::<TaskState>() as u64 - 1;
    let low = limit & 0xffff
        | (base & 0xff_ffff) << 16
        | TASK_STATE_TYPE << 40
        | (limit >> 16 & 0xf) << 48
        | (base >> 24 & 0xff) << 56;
    [low, base >> 32]
}

/// Loads the table and segments; traps from user mode use `trap_stack`.
pub fn init(trap_stack: u64) {
    TASK.get().stacks = [trap_stack, 0, 0];
    let [task_low, task_high] = task_state_descriptor();
    *TABLE.get() = [
        0,
        KERNEL_CODE_DESCRIPTOR,
        KERNEL_DATA_DESCRIPTOR,
        USER_DATA_DESCRIPTOR,
        USER_CODE_DESCRIPTOR,
        task_low,
        task_high,
    ];
    let pointer = TablePointer {
        limit: size_of::<[u64; 7]>() as u16 - 1,
        base: TABLE.get().as_ptr() as u64,
    };
    unsafe {
        asm!(
            "lgdt [{pointer}]",
            // A far return is the way to load the code segment.
            "push {code}",
            "lea {tmp}, [rip + 2f]",
            "push {tmp}",
            "retfq",
            "2:",
            "mov ds, {data:x}",
            "mov es, {data:x}",
            "mov ss, {data:x}",
            "ltr {task:x}",
            pointer = in(reg) &raw const pointer,
            code = in(reg) KERNEL_CODE as u64,
            data = in(reg) KERNEL_DATA as u64,
            task = in(reg) TASK_STATE as u64,
            tmp = out(reg) _,
        );
    }
}
