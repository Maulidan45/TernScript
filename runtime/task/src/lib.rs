//! Structured cooperative timer/channel scheduler, native only.
//! One event-loop thread. A generated step returns immediately on await.
//! All frames and bounded queues are owned and dropped by the group.
use std::{
    cell::Cell,
    cmp::Reverse,
    collections::{BinaryHeap, VecDeque},
    time::{Duration, Instant},
};
thread_local! {static RUNNING:Cell<bool>=const{Cell::new(false)};}
struct Running;
impl Drop for Running {
    fn drop(&mut self) {
        RUNNING.with(|r| r.set(false));
    }
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct TaskSpec {
    pub step: extern "C" fn(*mut u64) -> i64,
    pub slots: i64,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct TaskSpecInt {
    pub step: Option<extern "C" fn(*mut u64) -> i64>,
    pub slots: i64,
    pub context: i64,
}
// Separate descriptors retain the original public step-only layout.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct TaskSpecOwned {
    pub step: Option<extern "C" fn(*mut u64) -> i64>,
    pub cleanup: Option<extern "C" fn(*mut u64)>,
    pub slots: i64,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct TaskSpecOwnedInt {
    pub step: Option<extern "C" fn(*mut u64) -> i64>,
    pub cleanup: Option<extern "C" fn(*mut u64)>,
    pub slots: i64,
    pub context: i64,
}
struct Task {
    spec: TaskSpec,
    frame: Vec<u64>,
    cleanup: Option<extern "C" fn(*mut u64)>,
}
impl Drop for Task {
    fn drop(&mut self) {
        // Callback is compiler-generated, only ever inspects the declared
        // slots. The zero-initialized frame remains live through cleanup.
        if let Some(cleanup) = self.cleanup.take() {
            cleanup(self.frame.as_mut_ptr());
        }
    }
}
#[derive(Default)]
struct Channel {
    queue: VecDeque<u64>,
    senders: VecDeque<usize>,
    receivers: VecDeque<usize>,
}
const CAP: usize = 8;
type Ready = BinaryHeap<Reverse<(Instant, usize)>>;
#[derive(Clone, Copy, PartialEq, Eq)]
enum WaitKind {
    Receive,
    Send,
}
#[derive(Clone, Copy)]
struct TimedWait {
    at: Instant,
    channel: usize,
    kind: WaitKind,
}
// Every task can wait on at most one channel operation. Fixed slots avoid
// accumulation of cancelled timer events after successful operations.
struct Timers {
    pending: [Option<TimedWait>; 64],
    count: usize,
}
impl Timers {
    fn new() -> Self {
        Self {
            pending: [None; 64],
            count: 0,
        }
    }
    fn start(&mut self, i: usize, at: Instant, channel: usize, kind: WaitKind) {
        assert!(self.pending[i].is_none());
        self.pending[i] = Some(TimedWait { at, channel, kind });
        self.count += 1;
    }
    fn clear(&mut self, i: usize) -> Option<WaitKind> {
        let wait = self.pending[i].take()?;
        self.count -= 1;
        Some(wait.kind)
    }
    fn next(&self) -> Option<Instant> {
        if self.count == 0 {
            return None;
        }
        self.pending.iter().flatten().map(|t| t.at).min()
    }
    fn expire(
        &mut self,
        now: Instant,
        tasks: &mut [Option<Task>],
        channels: &mut [Channel; 16],
        ready: &mut Ready,
    ) {
        if self.count == 0 {
            return;
        }
        for (i, task) in tasks.iter_mut().enumerate() {
            let Some(t) = self.pending[i] else {
                continue;
            };
            if t.at > now {
                continue;
            }
            let waiters = match t.kind {
                WaitKind::Receive => &mut channels[t.channel].receivers,
                WaitKind::Send => &mut channels[t.channel].senders,
            };
            let pos = waiters
                .iter()
                .position(|&r| r == i)
                .expect("pending channel waiter in FIFO");
            waiters.remove(pos);
            self.clear(i);
            let frame = &mut task.as_mut().expect("timed channel waiter live").frame;
            frame[1] = 0;
            frame[2] = 0;
            ready.push(Reverse((now, i)));
        }
    }
}
enum Specs<'a> {
    Plain(&'a [TaskSpec]),
    Context(&'a [TaskSpecInt]),
    Owned(&'a [TaskSpecOwned]),
    OwnedContext(&'a [TaskSpecOwnedInt]),
}
impl Specs<'_> {
    fn len(&self) -> usize {
        match self {
            Self::Plain(s) => s.len(),
            Self::Context(s) => s.len(),
            Self::Owned(s) => s.len(),
            Self::OwnedContext(s) => s.len(),
        }
    }
    fn valid(&self) -> bool {
        match self {
            Self::Plain(s) => s.iter().all(|s| (3..=259).contains(&s.slots)),
            Self::Context(s) => s
                .iter()
                .all(|s| s.step.is_some() && (4..=260).contains(&s.slots)),
            Self::Owned(s) => s
                .iter()
                .all(|s| s.step.is_some() && (3..=259).contains(&s.slots)),
            Self::OwnedContext(s) => s
                .iter()
                .all(|s| s.step.is_some() && (4..=260).contains(&s.slots)),
        }
    }
    fn task(&self, index: usize) -> Task {
        match self {
            Self::Plain(s) => Task {
                spec: s[index],
                frame: vec![0; s[index].slots as usize],
                cleanup: None,
            },
            Self::Context(s) => {
                let s = s[index];
                let mut frame = vec![0; s.slots as usize];
                frame[3] = s.context as u64;
                Task {
                    spec: TaskSpec {
                        step: s.step.expect("validated callback"),
                        slots: s.slots,
                    },
                    frame,
                    cleanup: None,
                }
            }
            Self::Owned(s) => {
                let s = s[index];
                Task {
                    spec: TaskSpec {
                        step: s.step.expect("validated callback"),
                        slots: s.slots,
                    },
                    frame: vec![0; s.slots as usize],
                    cleanup: s.cleanup,
                }
            }
            Self::OwnedContext(s) => {
                let s = s[index];
                let mut frame = vec![0; s.slots as usize];
                frame[3] = s.context as u64;
                Task {
                    spec: TaskSpec {
                        step: s.step.expect("validated callback"),
                        slots: s.slots,
                    },
                    frame,
                    cleanup: s.cleanup,
                }
            }
        }
    }
}
// Share the event loop across both ABIs, rather than monomorphizing two copies.
#[inline(never)]
fn run(specs: Specs<'_>, millis: i64) -> i64 {
    if !(1..=64).contains(&specs.len()) || !(1..=60000).contains(&millis) || !specs.valid() {
        eprintln!("TERN-R0401: invalid task group limits");
        return 64;
    }
    if RUNNING.with(|r| r.replace(true)) {
        eprintln!("TERN-R0402: nested task group denied");
        return 70;
    }
    let _guard = Running;
    let start = Instant::now();
    let deadline = start + Duration::from_millis(millis as u64);
    let mut tasks: Vec<Option<Task>> = (0..specs.len()).map(|i| Some(specs.task(i))).collect();
    let mut channels: [Channel; 16] = std::array::from_fn(|_| Channel::default());
    let mut queue = BinaryHeap::new();
    let mut timers = Timers::new();
    for i in 0..tasks.len() {
        queue.push(Reverse((start, i)));
    }
    let mut steps = 0usize;
    loop {
        if timers.count != 0 {
            let now = Instant::now();
            if now >= deadline {
                eprintln!("TERN-R0403: task group deadline; pending frames cancelled");
                return 75;
            }
            timers.expire(now, &mut tasks, &mut channels, &mut queue);
            if let Some(timer_at) = timers.next() {
                if queue
                    .peek()
                    .is_none_or(|Reverse((ready_at, _))| timer_at <= *ready_at)
                {
                    let at = timer_at.min(deadline);
                    if at > now {
                        std::thread::sleep(at - now);
                    }
                    continue;
                }
            }
        }
        let Some(Reverse((at, i))) = queue.pop() else {
            break;
        };
        let now = Instant::now();
        if now >= deadline || at >= deadline {
            if now < deadline {
                std::thread::sleep(deadline - now);
            }
            eprintln!("TERN-R0403: task group deadline; pending frames cancelled");
            return 75;
        }
        if at > now {
            std::thread::sleep(at - now);
        }
        if Instant::now() >= deadline {
            eprintln!("TERN-R0403: task group deadline; pending frames cancelled");
            return 75;
        }
        if timers.count != 0 {
            timers.expire(Instant::now(), &mut tasks, &mut channels, &mut queue);
        }
        steps += 1;
        if steps > 65536 {
            eprintln!("TERN-R0404: task group step budget exceeded");
            return 70;
        }
        let task = tasks[i].as_mut().expect("scheduled task exists");
        let status = (task.spec.step)(task.frame.as_mut_ptr());
        let ch = task.frame[1];
        let value = task.frame[2];
        let now = Instant::now();
        if now >= deadline {
            eprintln!("TERN-R0403: task group deadline; pending frames cancelled");
            return 75;
        }
        // A callback may have taken time: expire waiters before admitting
        // a producer or handing a receiver data after its own deadline.
        timers.expire(now, &mut tasks, &mut channels, &mut queue);
        match status {
            -1 => {
                tasks[i] = None;
            }
            0..=60000 => queue.push(Reverse((now + Duration::from_millis(status as u64), i))),
            -160000..=-100000 | -5..=-3 => {
                let timed_recv = status == -5;
                // A timed sender already uses both header words for channel
                // and payload. Encode the validated timeout in its status.
                let timed_send = (-160000..=-100000).contains(&status);
                let timeout = if timed_send {
                    (-100000 - status) as u64
                } else if timed_recv {
                    value
                } else {
                    0
                };
                if timed_recv && timeout > 60000 {
                    eprintln!("TERN-R0405: invalid await duration or state");
                    return 64;
                }
                let Some(channel) = usize::try_from(ch).ok().and_then(|n| channels.get_mut(n))
                else {
                    eprintln!("TERN-R0406: channel must be 0..15");
                    return 64;
                };
                if status == -3 || timed_send {
                    // Deliver directly to oldest waiter; otherwise buffer or suspend sender.
                    if let Some(receiver) = channel.receivers.pop_front() {
                        let frame = &mut tasks[receiver].as_mut().unwrap().frame;
                        if timers.clear(receiver) == Some(WaitKind::Receive) {
                            frame[1] = 1;
                        }
                        frame[2] = value;
                        if timed_send {
                            tasks[i].as_mut().unwrap().frame[1] = 1;
                        }
                        queue.push(Reverse((now, receiver)));
                        queue.push(Reverse((now, i)));
                    } else if channel.queue.len() < CAP {
                        channel.queue.push_back(value);
                        if timed_send {
                            tasks[i].as_mut().unwrap().frame[1] = 1;
                        }
                        queue.push(Reverse((now, i)));
                    } else if timed_send && timeout == 0 {
                        let frame = &mut tasks[i].as_mut().unwrap().frame;
                        frame[1] = 0;
                        frame[2] = 0;
                        queue.push(Reverse((now, i)));
                    } else {
                        channel.senders.push_back(i);
                        if timed_send {
                            timers.start(
                                i,
                                now + Duration::from_millis(timeout),
                                ch as usize,
                                WaitKind::Send,
                            );
                        }
                    }
                } else if let Some(value) = channel.queue.pop_front() {
                    let frame = &mut tasks[i].as_mut().unwrap().frame;
                    if timed_recv {
                        frame[1] = 1;
                    }
                    frame[2] = value;
                    // A freed buffer slot admits the oldest suspended producer.
                    if let Some(sender) = channel.senders.pop_front() {
                        channel
                            .queue
                            .push_back(tasks[sender].as_ref().unwrap().frame[2]);
                        if timers.clear(sender) == Some(WaitKind::Send) {
                            tasks[sender].as_mut().unwrap().frame[1] = 1;
                        }
                        queue.push(Reverse((now, sender)));
                    }
                    queue.push(Reverse((now, i)));
                } else if let Some(sender) = channel.senders.pop_front() {
                    let value = tasks[sender].as_ref().unwrap().frame[2];
                    let frame = &mut tasks[i].as_mut().unwrap().frame;
                    if timed_recv {
                        frame[1] = 1;
                    }
                    frame[2] = value;
                    if timers.clear(sender) == Some(WaitKind::Send) {
                        tasks[sender].as_mut().unwrap().frame[1] = 1;
                    }
                    queue.push(Reverse((now, sender)));
                    queue.push(Reverse((now, i)));
                } else if timed_recv && timeout == 0 {
                    let frame = &mut tasks[i].as_mut().unwrap().frame;
                    frame[1] = 0;
                    frame[2] = 0;
                    queue.push(Reverse((now, i)));
                } else {
                    channel.receivers.push_back(i);
                    if timed_recv {
                        timers.start(
                            i,
                            now + Duration::from_millis(timeout),
                            ch as usize,
                            WaitKind::Receive,
                        );
                    }
                }
            }
            _ => {
                eprintln!("TERN-R0405: invalid await duration or state");
                return 64;
            }
        }
    }
    if tasks.iter().any(Option::is_some) {
        eprintln!("TERN-R0407: task group channel deadlock; blocked frames cancelled");
        76
    } else {
        0
    }
}
/// # Safety
/// specs points to an immutable compiler-generated array of count descriptors;
/// each callback follows the step ABI and accesses at most its declared u64 slots.
#[no_mangle]
pub unsafe extern "C" fn tern_task_run(specs: *const TaskSpec, count: i64, deadline: i64) -> i64 {
    if specs.is_null() || !(1..=64).contains(&count) {
        return 64;
    }
    std::panic::catch_unwind(|| {
        run(
            Specs::Plain(std::slice::from_raw_parts(specs, count as usize)),
            deadline,
        )
    })
    .unwrap_or(70)
}

/// # Safety
/// specs points to an immutable compiler-generated array of count descriptors;
/// each callback follows the step ABI and accesses at most its declared u64
/// slots. Slot 3 is initialized with the exact signed Int context.
#[no_mangle]
pub unsafe extern "C" fn tern_task_run_int(
    specs: *const TaskSpecInt,
    count: i64,
    deadline: i64,
) -> i64 {
    if specs.is_null() || !(1..=64).contains(&count) {
        return 64;
    }
    std::panic::catch_unwind(|| {
        run(
            Specs::Context(std::slice::from_raw_parts(specs, count as usize)),
            deadline,
        )
    })
    .unwrap_or(70)
}

/// # Safety
/// Immutable compiler-owned descriptors with valid read-only callbacks and
/// cleanup that accesses at most `slots` live, zero-initialized frame words.
#[no_mangle]
pub unsafe extern "C" fn tern_task_run_owned(
    specs: *const TaskSpecOwned,
    count: i64,
    deadline: i64,
) -> i64 {
    if specs.is_null() || !(1..=64).contains(&count) {
        return 64;
    }
    std::panic::catch_unwind(|| {
        run(
            Specs::Owned(std::slice::from_raw_parts(specs, count as usize)),
            deadline,
        )
    })
    .unwrap_or(70)
}
/// # Safety
/// As `tern_task_run_owned` with an additional signed context in word three.
#[no_mangle]
pub unsafe extern "C" fn tern_task_run_owned_int(
    specs: *const TaskSpecOwnedInt,
    count: i64,
    deadline: i64,
) -> i64 {
    if specs.is_null() || !(1..=64).contains(&count) {
        return 64;
    }
    std::panic::catch_unwind(|| {
        run(
            Specs::OwnedContext(std::slice::from_raw_parts(specs, count as usize)),
            deadline,
        )
    })
    .unwrap_or(70)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    extern "C" fn callback(frame: *mut u64) -> i64 {
        // Called only with the four-word test descriptor below.
        let f = unsafe { std::slice::from_raw_parts_mut(frame, 4) };
        if f[0] == 0 {
            f[0] = 1;
            f[1] = f[3];
            return 0;
        }
        if f[1] != f[3] {
            return -2;
        }
        COUNT.fetch_add(1, Ordering::SeqCst);
        -1
    }
    // Prototype test callbacks deliberately return -2 on mismatch instead of
    // panicking across the C ABI. All descriptors below have four u64 words.
    extern "C" fn timed_none(frame: *mut u64) -> i64 {
        let f = unsafe { std::slice::from_raw_parts_mut(frame, 4) };
        if f[0] == 0 {
            f[0] = 1;
            f[1] = 0;
            f[2] = f[3];
            return -5;
        }
        if f[1] == 0 && f[2] == 0 {
            -1
        } else {
            -2
        }
    }
    extern "C" fn sender(frame: *mut u64) -> i64 {
        let f = unsafe { std::slice::from_raw_parts_mut(frame, 4) };
        if f[0] == 0 {
            f[0] = 1;
            f[1] = 0;
            f[2] = f[3];
            -3
        } else {
            -1
        }
    }
    extern "C" fn immediate_some(frame: *mut u64) -> i64 {
        let f = unsafe { std::slice::from_raw_parts_mut(frame, 4) };
        if f[0] == 0 {
            f[0] = 1;
            f[1] = 0;
            f[2] = 0;
            return -5;
        }
        if f[1] == 1 && f[2] == f[3] {
            -1
        } else {
            -2
        }
    }
    extern "C" fn delayed_sender(frame: *mut u64) -> i64 {
        let f = unsafe { std::slice::from_raw_parts_mut(frame, 4) };
        match f[0] {
            0 => {
                f[0] = 1;
                100
            }
            1 => {
                f[0] = 2;
                f[1] = 0;
                f[2] = f[3];
                -3
            }
            _ => -1,
        }
    }
    extern "C" fn timeout_then_receive(frame: *mut u64) -> i64 {
        let f = unsafe { std::slice::from_raw_parts_mut(frame, 4) };
        match f[0] {
            0 => {
                f[0] = 1;
                f[1] = 0;
                f[2] = 10;
                -5
            }
            1 if f[1] == 0 && f[2] == 0 => {
                f[0] = 2;
                f[1] = 0;
                f[2] = 2000;
                -5
            }
            2 if f[1] == 1 && f[2] == f[3] => -1,
            _ => -2,
        }
    }
    extern "C" fn plain_receive(frame: *mut u64) -> i64 {
        let f = unsafe { std::slice::from_raw_parts_mut(frame, 4) };
        if f[0] == 0 {
            f[0] = 1;
            f[1] = 0;
            return -4;
        }
        if f[2] == f[3] {
            -1
        } else {
            -2
        }
    }
    extern "C" fn timed_receive(frame: *mut u64) -> i64 {
        let f = unsafe { std::slice::from_raw_parts_mut(frame, 4) };
        if f[0] == 0 {
            f[0] = 1;
            f[1] = 0;
            f[2] = 2000;
            return -5;
        }
        if f[1] == 1 && f[2] == f[3] {
            -1
        } else {
            -2
        }
    }
    extern "C" fn sequential_sender(frame: *mut u64) -> i64 {
        let f = unsafe { std::slice::from_raw_parts_mut(frame, 4) };
        if f[0] < 2 {
            f[0] += 1;
            f[1] = 0;
            f[2] = f[0];
            -3
        } else {
            -1
        }
    }
    fn spec(step: extern "C" fn(*mut u64) -> i64, context: i64) -> TaskSpecInt {
        TaskSpecInt {
            step: Some(step),
            slots: 4,
            context,
        }
    }
    fn group(items: &[TaskSpecInt], duration: i64) -> i64 {
        unsafe { tern_task_run_int(items.as_ptr(), items.len() as i64, duration) }
    }
    #[test]
    fn timed_receive_zero_deadline_and_context_extremes() {
        assert_eq!(group(&[spec(timed_none, 0)], 1000), 0);
        assert_eq!(group(&[spec(timed_none, 1)], 1000), 0);
        assert_eq!(group(&[spec(timed_none, 1000)], 5), 75);
        assert_eq!(group(&[spec(timed_none, -1)], 1000), 64);
        assert_eq!(group(&[spec(timed_none, 60001)], 1000), 64);
        for v in [i64::MIN, 0, i64::MAX] {
            assert_eq!(group(&[spec(sender, v), spec(immediate_some, v)], 1000), 0);
        }
    }
    #[test]
    fn timed_receive_fifo_cancellation_and_reuse() {
        assert_eq!(
            group(
                &[
                    spec(plain_receive, 1),
                    spec(timed_receive, 2),
                    spec(sequential_sender, 0)
                ],
                1000
            ),
            0
        );
        assert_eq!(
            group(
                &[
                    spec(timeout_then_receive, i64::MIN),
                    spec(delayed_sender, i64::MIN)
                ],
                3000
            ),
            0
        );
        // With no producer, 64 waiters time out rather than deadlock.
        assert_eq!(group(&[spec(timed_none, 1); 64], 1000), 0);
        // Repeated groups should not retain a successful receiver's timer.
        for i in 0..100 {
            assert_eq!(group(&[spec(timed_receive, i), spec(sender, i)], 1000), 0);
        }
    }
    static CLEANED: AtomicUsize = AtomicUsize::new(0);
    extern "C" fn owned_step(frame: *mut u64) -> i64 {
        let f = unsafe { std::slice::from_raw_parts_mut(frame, 5) };
        if f[0] == 0 {
            f[0] = 1;
            f[4] = 42;
        }
        match f[3] {
            0 => -1,
            1 => 1000,
            2 => {
                f[1] = 0;
                -4
            }
            3 => -2,
            _ => 0,
        }
    }
    extern "C" fn owned_cleanup(frame: *mut u64) {
        let f = unsafe { std::slice::from_raw_parts_mut(frame, 5) };
        if f[4] == 42 {
            f[4] = 0;
            CLEANED.fetch_add(1, Ordering::SeqCst);
        }
    }
    #[test]
    fn owned_descriptor_cleanup_once_on_every_exit() {
        let base = TaskSpecOwnedInt {
            step: Some(owned_step),
            cleanup: Some(owned_cleanup),
            slots: 5,
            context: 0,
        };
        for (context, deadline, status) in [
            (0, 1000, 0),
            (1, 10, 75),
            (2, 1000, 76),
            (3, 1000, 64),
            (4, 1000, 70),
        ] {
            let spec = TaskSpecOwnedInt { context, ..base };
            assert_eq!(
                unsafe { tern_task_run_owned_int(&spec, 1, deadline) },
                status
            );
        }
        assert_eq!(CLEANED.load(Ordering::SeqCst), 5);
        let bad = TaskSpecOwnedInt { slots: 3, ..base };
        assert_eq!(unsafe { tern_task_run_owned_int(&bad, 1, 10) }, 64);
        assert_eq!(CLEANED.load(Ordering::SeqCst), 5);
        let group = [base; 64];
        assert_eq!(
            unsafe { tern_task_run_owned_int(group.as_ptr(), 64, 1000) },
            0
        );
        assert_eq!(CLEANED.load(Ordering::SeqCst), 69);
    }
    #[test]
    fn contextual_descriptor_limits_and_independent_frames() {
        let valid = TaskSpecInt {
            step: Some(callback),
            slots: 4,
            context: i64::MIN,
        };
        let invalid = [
            TaskSpecInt {
                step: None,
                ..valid
            },
            TaskSpecInt { slots: 3, ..valid },
            TaskSpecInt {
                slots: 261,
                ..valid
            },
        ];
        unsafe {
            assert_eq!(tern_task_run_int(std::ptr::null(), 1, 10), 64);
            assert_eq!(tern_task_run_int(&valid, 0, 10), 64);
            assert_eq!(tern_task_run_int(&valid, 65, 10), 64);
            assert_eq!(tern_task_run_int(&valid, 1, 0), 64);
            assert_eq!(tern_task_run_int(&valid, 1, 60001), 64);
            for item in invalid {
                assert_eq!(tern_task_run_int([valid, item].as_ptr(), 2, 100), 64);
            }
            assert_eq!(COUNT.load(Ordering::SeqCst), 0);
            let mut group = [valid; 64];
            for (i, v) in group.iter_mut().enumerate() {
                v.context = i64::MAX - i as i64;
            }
            assert_eq!(tern_task_run_int(group.as_ptr(), 64, 1000), 0);
            assert_eq!(COUNT.load(Ordering::SeqCst), 64);
            assert_eq!(tern_task_run_int(&valid, 1, 1000), 0);
            assert_eq!(COUNT.load(Ordering::SeqCst), 65);
        }
    }
}
