use compiler::{CompileOpts, Phantom};
use std::env;
use std::ptr;

fn to_u8_slice<T>(v: &T) -> &[u8] {
    unsafe { core::slice::from_raw_parts((v as *const T) as *const u8, core::mem::size_of::<T>()) }
}

fn from_u8_slice<T>(v: &[u8]) -> T {
    unsafe { ptr::read(v.as_ptr() as *const T) }.into()
}

/////////////////////////////////////////////////
/////////////////////////////////////////////////
// Repeat the input and output structs here.
const N_OUT: usize = 28;

#[repr(C)]
struct Output {
    values: [u32; N_OUT],
}

#[repr(C)]
struct Input {
    words: [u32; 2],
    idx: u32,
}

/////////////////////////////////////////////////
/////////////////////////////////////////////////

/// RISC-V results of the guest's loads, computed from the bytes of the input
/// words in little-endian order.
fn expected_output(input: &Input) -> [u32; N_OUT] {
    let mut mem: Vec<u8> = input
        .words
        .iter()
        .flat_map(|w| w.to_le_bytes())
        .collect();
    let lbu = |m: &[u8], a: usize| m[a] as u32;
    let lb = |m: &[u8], a: usize| m[a] as i8 as i32 as u32;
    let lhu = |m: &[u8], a: usize| u16::from_le_bytes([m[a], m[a + 1]]) as u32;
    let lh = |m: &[u8], a: usize| u16::from_le_bytes([m[a], m[a + 1]]) as i16 as i32 as u32;
    let lw = |m: &[u8], a: usize| u32::from_le_bytes([m[a], m[a + 1], m[a + 2], m[a + 3]]);

    let idx: usize = (input.idx & 3) as usize;
    let mut v: Vec<u32> = vec![
        lbu(&mem, 1),
        lb(&mem, 1),
        lbu(&mem, 2),
        lb(&mem, 2),
        lbu(&mem, 3),
        lb(&mem, 3),
        lbu(&mem, 5),
        lb(&mem, 5),
        lbu(&mem, 6),
        lb(&mem, 6),
        lbu(&mem, 7),
        lb(&mem, 7),
        lhu(&mem, 2),
        lh(&mem, 2),
        lhu(&mem, 6),
        lh(&mem, 6),
        lbu(&mem, idx),
        lb(&mem, idx),
    ];

    // The guest's store buffer starts as a copy of the second word.
    let mut buf: Vec<u8> = mem.split_off(4);
    for (offset, byte) in [(1, 0xA5u8), (2, 0x5A), (3, 0x80)] {
        buf[offset] = byte;
        v.push(lbu(&buf, offset));
        v.push(lb(&buf, offset));
    }
    v.push(lw(&buf, 0));
    buf[2..4].copy_from_slice(&0x8001u16.to_le_bytes());
    v.push(lhu(&buf, 2));
    v.push(lh(&buf, 2));
    v.push(lw(&buf, 0));

    v.try_into().expect("one value per load")
}

fn main() {
    let compiler = CompileOpts::new("guest");
    let elf_bytes = compiler.build("subword");
    let pz = Phantom::from_elf(elf_bytes);

    // Set the number of cycles you want to run
    // Allow enough cycles for the guest program to reach the point where it
    // writes the output buffer before hitting the busy loop at the end.
    let max_cycles = env::var("MAX_CYCLES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(260);

    // Both signs of every byte and of every halfword, and a byte index of 3.
    let input = Input {
        words: [0x84F3_62C1, 0x7B0C_9D3E],
        idx: 3,
    };

    // Running the encrypted VM
    let input_tape = to_u8_slice(&input);
    println!("Initializing Phantom...");
    let mut enc_vm = pz.encrypted_vm(input_tape, max_cycles);
    println!("Phantom initialized!");

    println!("Executing Encrypted Cycles...");
    enc_vm.execute();
    println!("Finished Executing Encrypted Cycles!");

    let encrypted_vm_output_tape = enc_vm.output_tape();

    // Running the cleartext VM for comparison and testing purposes
    let mut vm = pz.test_vm(max_cycles);

    vm.read_input_tape(input_tape);
    vm.execute();
    let output_tape = vm.output_tape();

    assert_eq!(output_tape, encrypted_vm_output_tape);
    println!("Encrypted Tape and Test VM Tape are equal");

    let have: [u32; N_OUT] = from_u8_slice::<Output>(&output_tape).values;
    let want: [u32; N_OUT] = expected_output(&input);
    for (i, (h, w)) in have.iter().zip(want.iter()).enumerate() {
        println!("value[{i:2}]: have {h:#010x} want {w:#010x}");
    }
    assert_eq!(have, want);
    println!("All sub-word loads match");
}
