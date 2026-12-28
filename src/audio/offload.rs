//! Persistent workers for the long part of MIDI synthesis.
//!
//! Both MIDI backends have the same shape: the caller keeps the short work (parsing the score,
//! opening the sequencer, allocating the window), and the worker does the loop that used to
//! freeze the frame — the wavetable fill in [`super::midi`] and the sample-bank render in
//! [`super::soundfont`].
//!
//! **One queue per priority, not a thread per song.** A game that hands two tracks in the same
//! turn (Double Dragon does) would otherwise multiply the CPU contention on the handheld, and a
//! detached thread kept its buffer and score alive until the end even after the music was
//! replaced. Every job carries a [`Weak`] handle on its [`LiveBuffer`]: a job whose sound was
//! dropped is discarded from the queue, and the job itself checks the handle between blocks and
//! stops instead of finishing a track nobody will hear.
//!
//! **Why two workers and not one worker that changes priority per job.** On the H700 the
//! wavetable job (measured at 2.35–2.42 s for 48 s, about 20x real time) ran fine at nice 10,
//! but the bank render did not: an early paired run at nice 10 took 14.55 s for one 47.5 s track
//! and left the second unfinished (conservative governor), against 3.87 s on the frame thread.
//! Lowering a thread's priority is permitted without privilege; raising it back from nice 10 to
//! 0 is not. So the wavetable keeps its low-priority worker (nice 10 on Linux, priority 191 on
//! the Vita), and the bank has a second persistent worker that inherits the process priority —
//! the same priority the bank render had when it blocked the frame, and the same it has on
//! Android and iOS where no priority hook exists.
//!
//! Measured on the H700 at `performance` (1800 MHz), three alternating runs of 600 frames of
//! Double Dragon with `0-Brew_4.0.sf2`: the blocking baseline took 13.37–13.49 s with a
//! 4496–4515 ms max frame gap and two 2218–2250 / 2219–2250 ms bank renders; the separate
//! normal-priority worker (`zeebx-soundfont`) took 10.16 s in all three runs, max gap 238–243 ms,
//! both renders finished in 2438–2468 ms each (caller 11–13 ms, worker 2427–2456 ms), and the
//! worker thread used 4.49–4.52 s of CPU. The FIFO queue keeps a cached `Sound` alive after
//! `Stop` for replay, so cancellation happens when the cache drops it or the session ends.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, OnceLock, Weak};

use crate::audio::wav::LiveBuffer;

/// Which persistent worker owns a job. Fixed per worker at creation: see the module comment for
/// why a single worker cannot switch between them on an unprivileged Linux process.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Priority {
    Low,
    Normal,
}

/// One piece of synthesis work, already prepared on the caller's thread.
pub(crate) struct Job {
    live: Weak<LiveBuffer>,
    run: Box<dyn FnOnce(&Weak<LiveBuffer>) + Send + 'static>,
    priority: Priority,
}

impl Job {
    /// A low-priority job (the wavetable): nice 10 on Linux, priority 191 on the Vita.
    pub(crate) fn new(
        live: Weak<LiveBuffer>,
        run: impl FnOnce(&Weak<LiveBuffer>) + Send + 'static,
    ) -> Self {
        Self::with_priority(live, run, Priority::Low)
    }

    /// A job at the process's inherited priority (the sample bank). On Linux the worker has to be
    /// created before the process raises its own nice, or it inherits that nice; that is the
    /// process's choice, not one this module overrides.
    pub(crate) fn normal(
        live: Weak<LiveBuffer>,
        run: impl FnOnce(&Weak<LiveBuffer>) + Send + 'static,
    ) -> Self {
        Self::with_priority(live, run, Priority::Normal)
    }

    fn with_priority(
        live: Weak<LiveBuffer>,
        run: impl FnOnce(&Weak<LiveBuffer>) + Send + 'static,
        priority: Priority,
    ) -> Self {
        Self {
            live,
            run: Box::new(run),
            priority,
        }
    }

    fn alive(&self) -> bool {
        self.live.upgrade().is_some()
    }
}

struct Worker {
    jobs: Mutex<VecDeque<Job>>,
    wake: Condvar,
    priority: Priority,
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

/// Hands the job to the persistent worker of its priority, or runs it on this thread if no worker
/// could be created — the caller still returns `Sound` either way.
pub(crate) fn submit(job: Job) {
    let priority = job.priority;
    match worker(priority) {
        Some(worker) => worker.submit(job),
        None => run_now(job),
    }
}

fn worker(priority: Priority) -> Option<&'static Worker> {
    match priority {
        Priority::Low => low_worker(),
        Priority::Normal => normal_worker(),
    }
}

/// The wavetable worker: created with low priority so the emulator and the rasterizer get the
/// core first.
fn low_worker() -> Option<&'static Worker> {
    static WORKER: OnceLock<Option<Arc<Worker>>> = OnceLock::new();
    WORKER
        .get_or_init(|| spawn_worker(Priority::Low, "zeebx-midi"))
        .as_ref()
        .map(|worker| worker.as_ref())
}

/// The sample-bank worker: runs at the process's inherited priority (no nice change). On Linux a
/// thread created at nice 10 cannot be raised back to nice 0 without privilege, so the bank needs
/// its own thread instead of reusing the wavetable's.
fn normal_worker() -> Option<&'static Worker> {
    static WORKER: OnceLock<Option<Arc<Worker>>> = OnceLock::new();
    WORKER
        .get_or_init(|| spawn_worker(Priority::Normal, "zeebx-soundfont"))
        .as_ref()
        .map(|worker| worker.as_ref())
}

fn spawn_worker(priority: Priority, name: &'static str) -> Option<Arc<Worker>> {
    let worker = Arc::new(Worker {
        jobs: Mutex::new(VecDeque::new()),
        wake: Condvar::new(),
        priority,
    });
    let for_thread = Arc::clone(&worker);
    match std::thread::Builder::new()
        .name(name.into())
        .stack_size(128 * 1024)
        .spawn(move || worker_loop(&for_thread))
    {
        Ok(_) => Some(worker),
        Err(_) => None,
    }
}

/// Runs a job on the caller's thread when no worker could be created.
fn run_now(job: Job) {
    if job.alive() {
        (job.run)(&job.live);
    }
}

fn worker_loop(worker: &Worker) {
    apply_priority(worker.priority);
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
        let Job { live, run, .. } = job;
        // A panic in one job used to kill the persistent worker and mute every later song.
        // Catch it here so the next job still runs.
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&live)));
    }
}

/// Applies the priority of that worker's class. Only the low-priority worker changes anything;
/// the normal worker keeps the priority it inherited from the caller.
fn apply_priority(priority: Priority) {
    if priority != Priority::Low {
        return;
    }
    #[cfg(target_os = "vita")]
    vita_low_priority();
    #[cfg(all(target_os = "linux", not(zeebx_switch)))]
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    fn live() -> Arc<LiveBuffer> {
        Arc::new(LiveBuffer::from_f32(vec![0.0; 4]))
    }

    /// A job whose `Sound` was dropped before running never reaches its closure, and a live job
    /// queued after it still runs.
    #[test]
    fn dead_jobs_are_skipped_and_live_ones_run() {
        let (dead_tx, dead_rx) = mpsc::channel();
        let dead = live();
        let dead_weak = Arc::downgrade(&dead);
        drop(dead);
        submit(Job::new(dead_weak, move |_| {
            let _ = dead_tx.send(());
        }));
        let (alive_tx, alive_rx) = mpsc::channel();
        let alive = live();
        submit(Job::normal(Arc::downgrade(&alive), move |_| {
            let _ = alive_tx.send(());
        }));
        alive_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("the live job runs");
        assert!(
            dead_rx.recv_timeout(Duration::from_millis(200)).is_err(),
            "a job with no Sound must not run"
        );
        drop(alive);
    }

    /// A panic in one job must not kill the persistent worker: the next song still plays.
    #[test]
    fn a_panicking_job_does_not_kill_the_worker() {
        let boom = live();
        submit(Job::normal(Arc::downgrade(&boom), |_| panic!("boom")));
        let (tx, rx) = mpsc::channel();
        let after = live();
        submit(Job::normal(Arc::downgrade(&after), move |_| {
            let _ = tx.send(());
        }));
        rx.recv_timeout(Duration::from_secs(5))
            .expect("the worker survived the panic");
        drop((boom, after));
    }

    /// The wavetable and the sample bank have separate persistent threads, so the bank is not
    /// stuck at the wavetable's nice 10. The name is the observable: `zeebx-midi` vs
    /// `zeebx-soundfont`.
    #[test]
    fn low_and_normal_jobs_use_distinct_workers() {
        let (tx, rx) = mpsc::channel();
        let low = live();
        let low_tx = tx.clone();
        submit(Job::new(Arc::downgrade(&low), move |_| {
            let _ = low_tx.send(std::thread::current().name().map(str::to_string));
        }));
        let normal = live();
        submit(Job::normal(Arc::downgrade(&normal), move |_| {
            let _ = tx.send(std::thread::current().name().map(str::to_string));
        }));
        let mut names = Vec::new();
        for _ in 0..2 {
            names.push(
                rx.recv_timeout(Duration::from_secs(5))
                    .expect("both workers report back")
                    .unwrap_or_default(),
            );
        }
        names.sort();
        assert_eq!(names, ["zeebx-midi", "zeebx-soundfont"]);
        drop((low, normal));
    }
}
