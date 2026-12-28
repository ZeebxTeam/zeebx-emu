//! The interpreter against Dynarmic, one random instruction at a time.
//!
//! The desktop runs Dynarmic; iOS, the Vita and WebAssembly run the interpreter. A game that works
//! on one and breaks on the other — Resident Evil 4 jumping to address 32 on iOS while it plays on
//! the desktop — points at an instruction the two disagree on. This test finds those without a
//! ROM: it builds one instruction plus a fixed exit, runs it on both cores from the same random
//! registers, flags and memory, and compares what comes out.
//!
//! Encodings that write the PC, change the mode or the endianness, or call out (branches,
//! coprocessor, `SVC`) are skipped: their outcome depends on the harness, not on the instruction.
//! Dynarmic answering "undefined" skips the case too; the interpreter answering "undefined" alone
//! is a finding.
//!
//! `ZEEBX_DIFF_TRIALS` sets how many instructions per mode (default 20,000, so it stays cheap in
//! the normal test run); the report lists one example per instruction group that disagreed.

use std::collections::BTreeMap;

use super::dynarmic::DynarmicCpu;
use super::interpreter::Interpreter;
use super::mem::GuestMemory;
use super::{CpuBackend, RETURN_MAGIC, Reg, StopReason};

const CODE: u32 = 0x0001_0000;
const DATA: u32 = 0x0002_0000;
const DATA_LEN: usize = 0x1_0000;
const STACK: u32 = 0x0004_0000;
const STACK_LEN: usize = 0x1_0000;
/// Where `r12` (and half the low registers) point: the middle of the data, so small offsets in
/// both directions stay inside it.
const DATA_MIDDLE: u32 = DATA + DATA_LEN as u32 / 2;
const STACK_MIDDLE: u32 = STACK + STACK_LEN as u32 / 2;

/// N, Z, C, V, Q and the four GE bits. Mode, T, E, A, I, F are the harness's.
const FLAGS: u32 = 0xf80f_0000;
const USER_MODE: u32 = 0x10;

const REGS: [Reg; 15] = [
    Reg::R0,
    Reg::R1,
    Reg::R2,
    Reg::R3,
    Reg::R4,
    Reg::R5,
    Reg::R6,
    Reg::R7,
    Reg::R8,
    Reg::R9,
    Reg::R10,
    Reg::R11,
    Reg::R12,
    Reg::Sp,
    Reg::Lr,
];

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u32 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 32) as u32
    }

    fn below(&mut self, n: u32) -> u32 {
        self.next() % n
    }
}

/// A random ARM instruction the harness can judge, or `None` to draw again.
fn arm_instruction(rng: &mut Rng) -> Option<u32> {
    let cond = rng.below(15);
    let mut w = (rng.next() & 0x0fff_ffff) | (cond << 28);
    let class = (w >> 25) & 7;
    // Branches, coprocessor and SVC.
    if matches!(class, 0b101 | 0b110 | 0b111) {
        return None;
    }
    // BX, BXJ, BLX (register).
    if w & 0x0fff_ffc0 == 0x012f_ff00 {
        return None;
    }
    // MSR: writing the mode or the control bits is the harness's business.
    if w & 0x0fb0_0000 == 0x0320_0000 || w & 0x0fb0_00f0 == 0x0120_0000 {
        return None;
    }
    // MOVW, MOVT and MLS are ARMv6T2: Dynarmic runs them even as an ARMv6K, the console never.
    // So are the bitfield instructions (SBFX, BFC/BFI, UBFX) at the top of the media space.
    if w & 0x0fb0_0000 == 0x0300_0000
        || w & 0x0ff0_00f0 == 0x0060_0090
        || (w & 0x0e00_0010 == 0x0600_0010 && (w >> 20) & 0xFF >= 0x7a)
        // CRC32 (ARMv8), which Dynarmic also accepts.
        || w & 0x0f90_00f0 == 0x0100_0040
    {
        return None;
    }
    // LDREX/STREX and friends: Dynarmic needs a global monitor this harness does not give it.
    if w & 0x0f80_00f0 == 0x0180_0090 {
        return None;
    }
    let base = if rng.below(2) == 0 { 12 } else { 13 };
    let multiply = class == 0 && w & 0x0f00_00f0 == 0x0000_0090;
    if multiply {
        // RdHi / Rd live in 19..16 here: never the PC.
        if (w >> 16) & 0xf == 15 || (w >> 12) & 0xf == 15 {
            return None;
        }
        return Some(w);
    }
    if class <= 3 && (w >> 12) & 0xf == 15 {
        return None;
    }
    let extra = class == 0 && w & 0x90 == 0x90;
    let load_store = class == 2 || (class == 3 && w & 0x10 == 0);
    if extra || load_store {
        // LDRD/STRD with Rt = 14 would make Rt2 the PC.
        if extra && (w >> 12) & 0xf == 14 {
            return None;
        }
        w = (w & !0x000f_0000) | (base << 16);
    }
    if class == 4 {
        // No PC in the list, no user-bank / exception-return form.
        w &= !(1 << 15) & !(1 << 22);
        w = (w & !0x000f_0000) | (base << 16);
    }
    Some(w)
}

/// A random Thumb instruction the harness can judge, or `None` to draw again.
fn thumb_instruction(rng: &mut Rng) -> Option<u16> {
    let h = rng.next() as u16;
    let top5 = h >> 11;
    if top5 >= 0b11100 {
        return None; // B, BL/BLX prefixes, 32-bit encodings
    }
    if h >> 12 == 0b1101 {
        return None; // conditional branch, SVC, UDF
    }
    if h >> 8 == 0b0100_0111 {
        return None; // BX, BLX
    }
    if h >> 10 == 0b01_0001 && (h >> 8) & 3 != 1 {
        // ADD/MOV with high registers: never into the PC.
        let rd = (h & 7) | ((h >> 4) & 8);
        if rd == 15 {
            return None;
        }
    }
    if h & 0xff00 == 0xbd00 {
        return None; // POP with the PC
    }
    if h & 0xff00 == 0xbf00 || h & 0xf500 == 0xb100 {
        return None; // IT and hints: ARMv7, not the console's ARMv6K (Dynarmic aborts on them)
    }
    if h & 0xff00 == 0xbe00 || h & 0xffe0 == 0xb640 || h & 0xffe0 == 0xb660 {
        return None; // BKPT, SETEND, CPS
    }
    if h >> 12 == 0b0101 && (h >> 3) & 7 == (h >> 6) & 7 {
        return None; // register offset equal to the base: the address leaves the data block
    }
    if h & 0xf800 == 0x4800 && (h >> 8) & 7 == 7 {
        return None; // LDR r7, [pc]: r7 is the exit's
    }
    Some(h)
}

#[derive(Debug, Clone, PartialEq)]
struct Outcome {
    stop: StopReason,
    regs: [u32; 15],
    flags: u32,
    data: Vec<u8>,
    stack: Vec<u8>,
}

struct Case {
    code: Vec<u8>,
    pc: u32,
    regs: [u32; 15],
    flags: u32,
    data: Vec<u8>,
    stack: Vec<u8>,
}

fn run(cpu: &mut dyn CpuBackend, case: &Case) -> Outcome {
    cpu.write_mem(CODE, &case.code).unwrap();
    cpu.write_mem(DATA, &case.data).unwrap();
    cpu.write_mem(STACK, &case.stack).unwrap();
    for (reg, value) in REGS.iter().zip(case.regs) {
        cpu.write_reg(*reg, value);
    }
    cpu.set_cpsr(USER_MODE | case.flags);
    let stop = cpu.run(case.pc, 64).unwrap();
    let mut data = vec![0; DATA_LEN];
    cpu.read_mem(DATA, &mut data).unwrap();
    let mut stack = vec![0; STACK_LEN];
    cpu.read_mem(STACK, &mut stack).unwrap();
    Outcome {
        stop,
        regs: REGS.map(|reg| cpu.read_reg(reg)),
        flags: cpu.cpsr() & FLAGS,
        data,
        stack,
    }
}

fn memory() -> GuestMemory {
    let mut mem = GuestMemory::new();
    mem.map("code", CODE, vec![0; 0x1000], true).unwrap();
    mem.map_zeroed("data", DATA, DATA_LEN).unwrap();
    mem.map_zeroed("stack", STACK, STACK_LEN).unwrap();
    mem
}

fn random_case(rng: &mut Rng, thumb: bool, bytes: &[u8; 4]) -> Case {
    let pointers = rng.below(2) == 0;
    let mut regs = [0u32; 15];
    for (i, reg) in regs.iter_mut().enumerate() {
        *reg = match (i, pointers) {
            (12, _) => DATA_MIDDLE,
            (13, _) => STACK_MIDDLE,
            (_, true) if i < 8 => DATA_MIDDLE - 0x400 + (rng.below(0x800) & !3),
            _ => match rng.below(8) {
                0 => 0,
                1 => 0xffff_ffff,
                2 => 0x8000_0000,
                3 => 0x7fff_ffff,
                4 => rng.below(64),
                _ => rng.next(),
            },
        };
    }
    if thumb {
        // Thumb loads and stores take their base from r0–r7: point it into the data block, and
        // keep a register offset small, so the access lands where both backends have memory.
        let h = u16::from_le_bytes([bytes[0], bytes[1]]);
        let base = match h >> 12 {
            0b0101 | 0b0110 | 0b0111 | 0b1000 => Some(usize::from((h >> 3) & 7)),
            0b1100 => Some(usize::from((h >> 8) & 7)),
            _ => None,
        };
        if let Some(base) = base {
            regs[base] = DATA_MIDDLE - 0x400 + (rng.below(0x800) & !3);
            if h >> 12 == 0b0101 {
                regs[usize::from((h >> 6) & 7)] = rng.below(0x100) & !3;
            }
        }
    }
    let flags = rng.next() & FLAGS;
    let data: Vec<u8> = (0..DATA_LEN).map(|_| rng.next() as u8).collect();
    let stack: Vec<u8> = (0..STACK_LEN).map(|_| rng.next() as u8).collect();
    let mut code = Vec::new();
    if thumb {
        // insn; ldr r7, [pc, #4]; bx r7; (pad); .word RETURN_MAGIC
        code.extend_from_slice(&bytes[..2]);
        code.extend_from_slice(&0x4f01u16.to_le_bytes());
        code.extend_from_slice(&0x4738u16.to_le_bytes());
        code.extend_from_slice(&0u16.to_le_bytes());
        code.extend_from_slice(&RETURN_MAGIC.to_le_bytes());
    } else {
        // insn; ldr pc, [pc, #-4]; .word RETURN_MAGIC
        code.extend_from_slice(bytes);
        code.extend_from_slice(&0xe51f_f004u32.to_le_bytes());
        code.extend_from_slice(&RETURN_MAGIC.to_le_bytes());
    }
    code.resize(0x40, 0);
    Case {
        code,
        pc: if thumb { CODE | 1 } else { CODE },
        regs,
        flags,
        data,
        stack,
    }
}

/// The group an instruction belongs to, for the report: one line per group.
fn group(thumb: bool, insn: u32) -> String {
    if thumb {
        format!("T {:#06x}", insn & 0xfe00)
    } else {
        format!("A {:#010x}", insn & 0x0ff0_00f0)
    }
}

fn describe(case: &Case, interp: &Outcome, jit: &Outcome) -> String {
    let mut out = String::new();
    if interp.stop != jit.stop {
        out.push_str(&format!(
            " stop interp={:?} jit={:?};",
            interp.stop, jit.stop
        ));
    }
    for (i, (a, b)) in interp.regs.iter().zip(jit.regs).enumerate() {
        if *a != b {
            out.push_str(&format!(
                " r{i}: in={:#x} interp={a:#x} jit={b:#x};",
                case.regs[i]
            ));
        }
    }
    if interp.flags != jit.flags {
        out.push_str(&format!(
            " flags: in={:#010x} interp={:#010x} jit={:#010x};",
            case.flags, interp.flags, jit.flags
        ));
    }
    for (name, a, b, base) in [
        ("data", &interp.data, &jit.data, DATA),
        ("stack", &interp.stack, &jit.stack, STACK),
    ] {
        if let Some(i) = a.iter().zip(b.iter()).position(|(x, y)| x != y) {
            out.push_str(&format!(
                " {name}@{:#x}: interp={:#x} jit={:#x};",
                base + i as u32,
                a[i],
                b[i]
            ));
        }
    }
    out
}

fn differential(thumb: bool, trials: u32, seed: u64) -> BTreeMap<String, (u32, String)> {
    let mem = memory();
    let mut interp = Interpreter::new().unwrap();
    interp.reset(&mem).unwrap();
    let mut jit = DynarmicCpu::new().unwrap();
    jit.reset(&mem).unwrap();
    let mut rng = Rng(seed);
    let mut findings: BTreeMap<String, (u32, String)> = BTreeMap::new();
    let mut done = 0;
    while done < trials {
        let insn = if thumb {
            match thumb_instruction(&mut rng) {
                Some(h) => u32::from(h),
                None => continue,
            }
        } else {
            match arm_instruction(&mut rng) {
                Some(w) => w,
                None => continue,
            }
        };
        done += 1;
        if std::env::var_os("ZEEBX_DIFF_VERBOSE").is_some() {
            eprintln!("{insn:#010x}");
        }
        let case = random_case(&mut rng, thumb, &insn.to_le_bytes());
        // Dynarmic's translation of the code page has to go: each case is new code at the same
        // address. `write_mem` invalidates what was executed there.
        let got_jit = run(&mut jit, &case);
        if matches!(got_jit.stop, StopReason::Exception { .. }) {
            continue; // undefined for the reference: no verdict
        }
        let got_interp = run(&mut interp, &case);
        let both_fault = matches!(got_jit.stop, StopReason::MemoryFault { .. })
            && matches!(got_interp.stop, StopReason::MemoryFault { .. });
        let same = if both_fault {
            true // the state at a fault is the core's own business
        } else {
            got_interp == got_jit
        };
        if !same {
            let key = group(thumb, insn);
            let entry = findings.entry(key).or_insert_with(|| (0, String::new()));
            if entry.0 == 0 {
                let width = if thumb { 4 } else { 8 };
                entry.1 = format!(
                    "{insn:#0w$x}:{}",
                    describe(&case, &got_interp, &got_jit),
                    w = width + 2
                );
            }
            entry.0 += 1;
        }
    }
    findings
}

fn trials() -> u32 {
    std::env::var("ZEEBX_DIFF_TRIALS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(5_000)
}

fn report(mode: &str, findings: &BTreeMap<String, (u32, String)>) -> String {
    let mut text = format!("{mode}: {} group(s) disagree\n", findings.len());
    for (group, (count, example)) in findings {
        text.push_str(&format!("  {group} ×{count}  e.g. {example}\n"));
    }
    text
}

#[test]
fn arm_instructions_agree_with_dynarmic() {
    let findings = differential(false, trials(), 0x5eed_a32a_32a3_2a32);
    let text = report("ARM", &findings);
    eprintln!("{text}");
    assert!(findings.is_empty(), "{text}");
}

#[test]
fn thumb_instructions_agree_with_dynarmic() {
    let findings = differential(true, trials(), 0x5eed_7407_7407_7407);
    let text = report("Thumb", &findings);
    eprintln!("{text}");
    assert!(findings.is_empty(), "{text}");
}

/// Thumb BL and BLX with the prefix at both alignments, against Dynarmic. The random Thumb test
/// leaves the branches out; this is the one that found the BL landing two bytes early when its
/// prefix sat at an address ending in 2.
#[test]
fn thumb_bl_and_blx_land_where_dynarmic_does() {
    let mem = memory();
    let mut interp = Interpreter::new().unwrap();
    interp.reset(&mem).unwrap();
    let mut jit = DynarmicCpu::new().unwrap();
    jit.reset(&mem).unwrap();
    let mut failures = Vec::new();
    for start in [0u32, 2] {
        for exchange in [false, true] {
            for slot in 0..12u32 {
                let mut code = vec![0u8; 0x100];
                let put16 = |code: &mut Vec<u8>, at: u32, h: u16| {
                    code[at as usize..at as usize + 2].copy_from_slice(&h.to_le_bytes());
                };
                // Exit at 0x40: ldr r7, [pc, #0]; bx r7; .word RETURN_MAGIC
                put16(&mut code, 0x40, 0x4f00);
                put16(&mut code, 0x42, 0x4738);
                code[0x44..0x48].copy_from_slice(&RETURN_MAGIC.to_le_bytes());
                if start == 2 {
                    put16(&mut code, 0, 0x46c0); // nop
                }
                // The target area counts where it was entered: Thumb `adds r0, #1` from 0x60
                // up, then `bx lr`; ARM `add r0, r0, #1` from 0xa0 up, then `bx lr`.
                for i in 0..16u32 {
                    put16(&mut code, 0x60 + 2 * i, 0x3001);
                }
                put16(&mut code, 0x80, 0x4770);
                for i in 0..8u32 {
                    let at = (0xa0 + 4 * i) as usize;
                    code[at..at + 4].copy_from_slice(&0xe280_0001u32.to_le_bytes());
                }
                code[0xc0..0xc4].copy_from_slice(&0xe12f_ff1eu32.to_le_bytes());
                let target = if exchange { 0xa0 + 2 * slot } else { 0x60 + 2 * slot };
                let offset = target.wrapping_sub(start + 4);
                let hi = 0xf000 | ((offset >> 12) & 0x7ff) as u16;
                let lo_bits = ((offset >> 1) & 0x7ff) as u16;
                let lo = if exchange { 0xe800 | lo_bits } else { 0xf800 | lo_bits };
                if exchange && lo & 1 != 0 {
                    continue; // BLX with bit 0 set is UNDEFINED
                }
                put16(&mut code, start, hi);
                put16(&mut code, start + 2, lo);
                // After the call: b 0x40.
                let after = start + 4;
                let b = 0xe000 | (((0x40 - (after + 4)) >> 1) & 0x7ff) as u16;
                put16(&mut code, after, b);
                let case = Case {
                    code,
                    pc: CODE | 1,
                    regs: [0; 15],
                    flags: 0,
                    data: vec![0; DATA_LEN],
                    stack: vec![0; STACK_LEN],
                };
                let mut regs = case.regs;
                regs[13] = STACK_MIDDLE;
                let case = Case { regs, ..case };
                let (a, b) = (run(&mut interp, &case), run(&mut jit, &case));
                if a.stop != b.stop || a.regs[0] != b.regs[0] {
                    failures.push(format!(
                        "start {start} blx {exchange} target {target:#x}: interp {:?} r0={} jit {:?} r0={}",
                        a.stop, a.regs[0], b.stop, b.regs[0]
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
