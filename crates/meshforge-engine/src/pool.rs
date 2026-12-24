use std::any::Any;
use std::cell::Cell;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::thread;

thread_local! {
    static IN_POOL_WORKER: Cell<bool> = const { Cell::new(false) };
}

struct WorkerFlagGuard;

impl WorkerFlagGuard {
    #[inline]
    fn enter() -> Self {
        IN_POOL_WORKER.with(|c| c.set(true));
        Self
    }
}

impl Drop for WorkerFlagGuard {
    #[inline]
    fn drop(&mut self) {
        IN_POOL_WORKER.with(|c| c.set(false));
    }
}

#[derive(Clone, Copy)]
struct JobDesc {
    trampoline: fn(*const (), usize),
    data: *const (),
    count: usize,
}

// SAFETY: `data` points to an `F: Sync` closure on the caller stack that stays
// alive until every worker thread finishes the job and signals completion.
unsafe impl Send for JobDesc {}

struct PoolState {
    generation: u64,
    job: Option<JobDesc>,
    workers_done: usize,
    panic_payload: Option<Box<dyn Any + Send + 'static>>,
}

struct ThreadPool {
    num_workers: usize,
    dispatch_lock: Mutex<()>,
    next: AtomicUsize,
    state: Mutex<PoolState>,
    wake_workers: Condvar,
    wake_caller: Condvar,
}

fn call_trampoline<F: Fn(usize) + Sync>(data: *const (), idx: usize) {
    // SAFETY: Caller keeps `f: F` alive until all workers complete this generation.
    let f = unsafe { &*data.cast::<F>() };
    f(idx);
}

fn global_pool() -> &'static ThreadPool {
    static POOL: OnceLock<ThreadPool> = OnceLock::new();
    POOL.get_or_init(|| {
        let num_workers = pool_threads().saturating_sub(1);
        let pool = ThreadPool {
            num_workers,
            dispatch_lock: Mutex::new(()),
            next: AtomicUsize::new(0),
            state: Mutex::new(PoolState {
                generation: 0,
                job: None,
                workers_done: num_workers,
                panic_payload: None,
            }),
            wake_workers: Condvar::new(),
            wake_caller: Condvar::new(),
        };
        pool
    })
}

static REQUESTED_THREADS: AtomicUsize = AtomicUsize::new(0);

/// Set an explicit thread count override before the global pool initializes (e.g. CLI `--threads N`).
pub fn set_thread_limit(n: usize) {
    REQUESTED_THREADS.store(n.clamp(1, 24), Ordering::Relaxed);
}

#[cfg(windows)]
fn apply_worker_priority() {
    if std::env::var("MESHFORGE_PRIORITY")
        .map(|v| v.eq_ignore_ascii_case("normal") || v.eq_ignore_ascii_case("high"))
        .unwrap_or(false)
    {
        return;
    }
    extern "system" {
        fn GetCurrentThread() -> *mut core::ffi::c_void;
        fn SetThreadPriority(h_thread: *mut core::ffi::c_void, n_priority: i32) -> i32;
    }
    // THREAD_PRIORITY_BELOW_NORMAL (-1): keeps desktop, browser, IDE & Roblox Studio silky smooth while rendering.
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), -1);
    }
}

#[cfg(not(windows))]
fn apply_worker_priority() {}

fn ensure_workers_started(pool: &'static ThreadPool) {
    static STARTED: OnceLock<()> = OnceLock::new();
    STARTED.get_or_init(|| {
        for wi in 0..pool.num_workers {
            let _ = thread::Builder::new()
                .name(format!("mf-pool-{}", wi))
                .spawn(move || {
                    apply_worker_priority();
                    IN_POOL_WORKER.with(|c| c.set(true));
                    let mut last_gen = 0u64;
                    loop {
                        let job = {
                            let mut st = pool.state.lock().unwrap_or_else(|e| e.into_inner());
                            while st.generation == last_gen || st.job.is_none() {
                                st = pool.wake_workers.wait(st).unwrap_or_else(|e| e.into_inner());
                            }
                            last_gen = st.generation;
                            st.job.unwrap()
                        };
                        let res = catch_unwind(AssertUnwindSafe(|| loop {
                            let i = pool.next.fetch_add(1, Ordering::Relaxed);
                            if i >= job.count {
                                break;
                            }
                            (job.trampoline)(job.data, i);
                        }));
                        let mut st = pool.state.lock().unwrap_or_else(|e| e.into_inner());
                        if let Err(payload) = res {
                            if st.panic_payload.is_none() {
                                st.panic_payload = Some(payload);
                            }
                        }
                        st.workers_done += 1;
                        if st.workers_done == pool.num_workers {
                            st.job = None;
                            pool.wake_caller.notify_one();
                        }
                    }
                });
        }
    });
}

/// Effective worker thread count.
/// By default targets physical-core headroom so the OS/desktop/IDE never freezes at 100% CPU
/// (`cores/2` capped 4..12 on SMT CPUs >=8 logical threads; `2` under `cargo test` to avoid `N*M` oversubscription).
/// Override anytime via `--threads N` or `MESHFORGE_THREADS=N` (or `max`).
#[inline]
pub fn pool_threads() -> usize {
    static THREADS: OnceLock<usize> = OnceLock::new();
    *THREADS.get_or_init(|| {
        let cores = thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4)
            .clamp(1, 24);
        let cli_req = REQUESTED_THREADS.load(Ordering::Relaxed);
        if cli_req > 0 {
            return cli_req.clamp(1, 24);
        }
        if let Ok(env_val) = std::env::var("MESHFORGE_THREADS") {
            let t = env_val.trim().to_ascii_lowercase();
            if t == "max" || t == "all" || t == "0" {
                return cores;
            }
            if let Ok(n) = t.parse::<usize>() {
                if n > 0 {
                    return n.clamp(1, 24);
                }
            }
        }
        #[cfg(test)]
        let balanced = cores.min(2);
        #[cfg(not(test))]
        let balanced = if cores <= 2 {
            cores
        } else if cores <= 4 {
            cores - 1
        } else if cores <= 7 {
            cores - 2
        } else {
            (cores / 2).clamp(4, 12)
        };
        balanced.clamp(1, 24)
    })
}

pub fn parallel_for<F: Fn(usize) + Sync>(count: usize, f: F) {
    if count == 0 {
        return;
    }
    if count == 1 || pool_threads() <= 1 || IN_POOL_WORKER.with(|c| c.get()) {
        for i in 0..count {
            f(i);
        }
        return;
    }
    let pool = global_pool();
    if pool.num_workers == 0 {
        for i in 0..count {
            f(i);
        }
        return;
    }
    let Ok(_dispatch) = pool.dispatch_lock.try_lock() else {
        for i in 0..count {
            f(i);
        }
        return;
    };
    ensure_workers_started(pool);

    {
        let mut st = pool.state.lock().unwrap_or_else(|e| e.into_inner());
        pool.next.store(0, Ordering::Relaxed);
        st.generation = st.generation.wrapping_add(1);
        st.workers_done = 0;
        st.panic_payload = None;
        st.job = Some(JobDesc {
            trampoline: call_trampoline::<F>,
            data: (&f as *const F).cast(),
            count,
        });
        pool.wake_workers.notify_all();
    }

    let caller_res = catch_unwind(AssertUnwindSafe(|| {
        let _flag = WorkerFlagGuard::enter();
        loop {
            let i = pool.next.fetch_add(1, Ordering::Relaxed);
            if i >= count {
                break;
            }
            f(i);
        }
    }));

    let worker_panic = {
        let mut st = pool.state.lock().unwrap_or_else(|e| e.into_inner());
        while st.workers_done < pool.num_workers {
            st = pool.wake_caller.wait(st).unwrap_or_else(|e| e.into_inner());
        }
        st.job = None;
        st.panic_payload.take()
    };

    if let Err(payload) = caller_res {
        resume_unwind(payload);
    }
    if let Some(payload) = worker_panic {
        resume_unwind(payload);
    }
}

pub fn parallel_chunks<F: Fn(usize, usize) + Sync>(total: usize, chunk_size: usize, f: F) {
    if total == 0 {
        return;
    }
    let cs = chunk_size.max(1);
    let num_chunks = (total + cs - 1) / cs;
    parallel_for(num_chunks, |ci| {
        let start = ci * cs;
        let end = (start + cs).min(total);
        f(start, end);
    });
}

struct SendMutPtr<T>(*mut T);

impl<T> Clone for SendMutPtr<T> {
    #[inline]
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for SendMutPtr<T> {}

// SAFETY: Used strictly to index disjoint chunks across `parallel_for`.
unsafe impl<T: Send> Send for SendMutPtr<T> {}
unsafe impl<T: Send> Sync for SendMutPtr<T> {}

pub fn parallel_for_chunks_mut<T: Send, F: Fn(usize, &mut [T]) + Sync>(
    slice: &mut [T],
    chunk_len: usize,
    f: F,
) {
    if slice.is_empty() {
        return;
    }
    let cl = chunk_len.max(1);
    let len = slice.len();
    let num_chunks = (len + cl - 1) / cl;
    let ptr = SendMutPtr(slice.as_mut_ptr());
    parallel_for(num_chunks, |ci| {
        let ptr = ptr;
        let start = ci * cl;
        let count = (len - start).min(cl);
        // SAFETY: `ci` is unique per invocation in `0..num_chunks`, so every
        // chunk `[start..start+count]` is disjoint and within `slice`.
        let chunk = unsafe { std::slice::from_raw_parts_mut(ptr.0.add(start), count) };
        f(ci, chunk);
    });
}
