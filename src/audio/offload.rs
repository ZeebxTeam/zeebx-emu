//! One persistent worker for the long part of MIDI synthesis.
//!
//! Both MIDI backends have the same shape: the caller keeps the short work (parsing the score,
//! opening the sequencer, allocating the window), and the worker does the loop that used to
//! freeze the frame — the wavetable fill in [`super::midi`] and the sample-bank render in
//! [`super::soundfont`]. Measured on the RG40XX-H, a 48 s wavetable track cost 2.8–5.5 s on the
//! frame thread; on the desktop the bank costs ~360 ms against ~190 ms for the table.
//!
//! **One worker and a queue, not a thread per song.** A game that hands two tracks in the same
//! turn (Double Dragon does) would otherwise double the CPU contention on the handheld, and a
//! detached thread kept its buffer and score alive until the end even after the music was
//! replaced. Every job carries a [`Weak`] handle on its [`LiveBuffer`]: a job whose sound was
//! dropped is discarded from the queue, and the job itself checks the handle between blocks and
//! stops instead of finishing a track nobody will hear.
//!
//! The worker runs at low priority so the emulator and the rasterizer get the core first: nice
//! 10 on Linux (the H700 synthesized 48 s in 2.35–2.42 s, about 20x real time, in the paired run)
//! and priority 191 on the Vita, which is the bottom of the user range.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, OnceLock, Weak};

use crate::audio::wav::LiveBuffer;

/// One piece of synthesis work, already prepared on the caller's thread.
pub(crate) struct Job {
    live: Weak<LiveBuffer>,
    run: Box<dyn FnOnce(&Weak<LiveBuffer>) + Send + 'static>,
}

impl Job {
    pub(crate) fn new(
        live: Weak<LiveBuffer>,
        run: impl FnOnce(&Weak<LiveBuffer>) + Send + 'static,
    ) -> Self {
        Self {
            live,
            run: Box::new(run),
        }
    }

    fn alive(&self) -> bool {
        self.live.upgrade().is_some()
    }
}

struct Worker {
    jobs: Mutex<VecDeque<Job>>,
    wake: Condvar,
}

impl Worker {
    pub(crate) fn submit(&self, job: Job) {
        let mut jobs = match self.jobs.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        // A game that switches tracks quickly can leave dead work in the queue; its score or
        // sequencer is megabytes, and the worker is still busy with the current song. Drop the
        // dead ones before pushing so the queue does not hold material that can no longer play.
        jobs.retain(Job::alive);
        jobs.push_back(job);
        self.wake.notify_one();
    }
}

/// Hands the job to the persistent worker, or runs it on this thread if no worker could be
/// created — the caller still returns `Sound` either way.
pub(crate) fn submit(job: Job) {
    match worker() {
        Some(worker) => worker.submit(job),
        None => run_now(job),
    }
}

/// The persistent worker, created on first long synthesis.
fn worker() -> Option<&'static Worker> {
    static WORKER: OnceLock<Option<Arc<Worker>>> = OnceLock::new();
    WORKER
        .get_or_init(|| {
            let worker = Arc::new(Worker {
                jobs: Mutex::new(VecDeque::new()),
                wake: Condvar::new(),
            });
            let for_thread = Arc::clone(&worker);
            match std::thread::Builder::new()
                .name("zeebx-midi".into())
                .stack_size(128 * 1024)
                .spawn(move || worker_loop(&for_thread))
            {
                Ok(_) => Some(worker),
                Err(_) => None,
            }
        })
        .as_ref()
        .map(|worker| worker.as_ref())
}

/// Runs a job on the caller's thread when no worker could be created.
fn run_now(job: Job) {
    if job.alive() {
        (job.run)(&job.live);
    }
}

fn worker_loop(worker: &Worker) {
    low_priority();
    loop {
        let job = {
            let mut jobs = match worker.jobs.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            loop {
                if let Some(job) = jobs.pop_front() {
                    if job.alive() {
                        break job;
                    }
                    continue;
                }
                jobs = match worker.wake.wait(jobs) {
                    Ok(guard) => guard,
                    Err(poisoned) => poisoned.into_inner(),
                };
            }
        };
        (job.run)(&job.live);
    }
}

/// Lowers the synthesis worker's share of the CPU so the emulator and the rasterizer get the core
/// first. See the module comment for the measured numbers behind the Linux nice value.
fn low_priority() {
    #[cfg(target_os = "vita")]
    vita_low_priority();
    #[cfg(target_os = "linux")]
    unsafe {
        let _ = libc::setpriority(libc::PRIO_PROCESS, 0, 10);
    }
}

/// The Vita's user range goes from 64 (the most urgent) to 191. The game and the painting stay
/// at the top; the music waits for the leftovers.
#[cfg(target_os = "vita")]
fn vita_low_priority() {
    unsafe extern "C" {
        fn sceKernelGetThreadId() -> i32;
        fn sceKernelChangeThreadPriority(thid: i32, priority: i32) -> i32;
    }
    unsafe {
        let id = sceKernelGetThreadId();
        if id > 0 {
            let _ = sceKernelChangeThreadPriority(id, 191);
        }
    }
}
