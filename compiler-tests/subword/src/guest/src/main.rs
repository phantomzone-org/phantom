#![cfg_attr(target_arch = "riscv32", no_std, no_main)]
use core::hint::black_box;
use core::panic::PanicInfo;
use core::ptr::{read_volatile, write_volatile};
use macros::entry;
extern crate alloc;
extern crate runtime;

/////////////////////////////////////////////////
/////////////////////////////////////////////////
// Define input and output structs here.

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

/// Number of loaded values written to the output.
const N_OUT: usize = 28;

#[repr(C)]
struct Output {
    values: [u32; N_OUT],
}

#[repr(C)]
struct Input {
    /// Words whose bytes and halfwords are loaded at every offset.
    words: [u32; 2],
    /// Byte index of the load whose address depends on the input.
    idx: u32,
}

// End of input and output structs.
/////////////////////////////////////////////////
/////////////////////////////////////////////////

// Loading the input data on the tape. No need to change this.
#[no_mangle]
#[link_section = ".inpdata"]
static INPUT: [u8; core::mem::size_of::<Input>()] = [0u8; core::mem::size_of::<Input>()];

// Loading the output data from the tape. No need to change this.
#[no_mangle]
#[link_section = ".outdata"]
// Use SyncUnsafeCell when `static mut` gets decpreated: https://github.com/rust-lang/rust/issues/95439
static mut OUTPUT: [u8; core::mem::size_of::<Output>()] = [0u8; core::mem::size_of::<Output>()];

// Byte and halfword loads through raw pointers. The reads are volatile so that
// rustc emits lb, lbu, lh and lhu instead of merging them into lw and shifts.
unsafe fn lbu(p: *const u8) -> u32 {
    read_volatile(p) as u32
}

unsafe fn lb(p: *const u8) -> u32 {
    read_volatile(p as *const i8) as i32 as u32
}

unsafe fn lhu(p: *const u8) -> u32 {
    read_volatile(p as *const u16) as u32
}

unsafe fn lh(p: *const u8) -> u32 {
    read_volatile(p as *const i16) as i32 as u32
}

#[entry]
fn main() {
    // READ INPUT. No need to change this.
    let input: Input =
        unsafe { core::ptr::read_volatile(((&INPUT) as *const u8) as *const Input) };

    // The words live in RAM: every load below reads memory.
    let mut words: [u32; 2] = input.words;
    let w: *const u8 = black_box(&mut words) as *mut [u32; 2] as *const u8;

    // Stored to, then loaded from, starting from the second input word.
    let mut buf: [u32; 1] = [input.words[1]];
    let b: *mut u8 = black_box(&mut buf) as *mut [u32; 1] as *mut u8;

    let idx: usize = (input.idx & 3) as usize;

    let values: [u32; N_OUT] = unsafe {
        [
            // Bytes at offsets 1, 2 and 3 of both words, unsigned and signed.
            lbu(w.add(1)),
            lb(w.add(1)),
            lbu(w.add(2)),
            lb(w.add(2)),
            lbu(w.add(3)),
            lb(w.add(3)),
            lbu(w.add(5)),
            lb(w.add(5)),
            lbu(w.add(6)),
            lb(w.add(6)),
            lbu(w.add(7)),
            lb(w.add(7)),
            // Halfwords at offset 2 of both words, unsigned and signed.
            lhu(w.add(2)),
            lh(w.add(2)),
            lhu(w.add(6)),
            lh(w.add(6)),
            // A byte whose offset comes from the input.
            lbu(w.add(idx)),
            lb(w.add(idx)),
            // Bytes stored at offsets 1, 2 and 3, read back unsigned and signed.
            {
                write_volatile(b.add(1), 0xA5u8);
                lbu(b.add(1))
            },
            lb(b.add(1)),
            {
                write_volatile(b.add(2), 0x5Au8);
                lbu(b.add(2))
            },
            lb(b.add(2)),
            {
                write_volatile(b.add(3), 0x80u8);
                lbu(b.add(3))
            },
            lb(b.add(3)),
            read_volatile(b as *const u32),
            // A halfword stored at offset 2, read back unsigned and signed.
            {
                write_volatile(b.add(2) as *mut u16, 0x8001u16);
                lhu(b.add(2))
            },
            lh(b.add(2)),
            read_volatile(b as *const u32),
        ]
    };

    // Write output to Output struct.
    let output_str = Output { values };

    // write output to tape. No need to change this.
    unsafe {
        core::ptr::copy_nonoverlapping(
            (&output_str as *const Output) as *const u8,
            OUTPUT.as_mut_ptr(),
            core::mem::size_of::<Output>(),
        )
    };

    loop {}
}
