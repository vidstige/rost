## General Guidelines
Write succint, to the point code
Avoid unnecessary early outs (checking for empty collections before iteration, zeros before adding, ones before multipltying and similar situations)
Prefer simple clear code over micro-optimized code.
After a refactor, recursively follow up with cleanup to avoid code structure we would not create from scratch.
Callee come before callers in a file.
Test must be useful and test something meaningful. Tests content and names describe the current state of the code.
When asked to optimize performance, always measure before/after to make sure changes really speed things up.

### unsafe
This is an operating system, so `unsafe` is allowed here, overriding any
general "no `unsafe`" rule. It is needed wherever we touch the machine:
MMIO, system registers and inline assembly, page tables, raw physical
memory, user memory reached from system calls, the allocators and the
std port.
- Confine it to small functions next to the hardware or memory they
  touch, and give callers a safe API.
- Logic stays safe: ext2, freelist bookkeeping, file tables and system
  call dispatch should not need `unsafe` beyond what they call.
- When soundness rests on something not visible locally (one core, no
  interrupts, an address range being mapped), say so in a comment.

### Committing
Split separable work into separate commits, with one step or concern per commit.
Each commit should pass: `cargo check`
Prefix refactoring commit messages with `refactor: `
