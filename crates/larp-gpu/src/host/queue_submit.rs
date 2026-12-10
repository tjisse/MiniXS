//! Submission groups and the foreign work interposed between title lists.

use std::collections::VecDeque;
use std::sync::atomic::Ordering;

use windows::Win32::Graphics::Direct3D12::ID3D12CommandList;

use super::{Host, HostList, Named};

pub(super) type QueueHooks = VecDeque<(usize, crate::neural::QueueHook)>;

/// Send one group in order, cutting at hooks that belong to this range.
/// A hook at the end runs before the caller signals the group's fence.
fn send_with_hooks<T, Hook>(
    lists: &[T],
    offset: usize,
    hooks: &mut VecDeque<(usize, Hook)>,
    mut send: impl FnMut(&[T]),
    mut run_hook: impl FnMut(Hook),
) {
    let mut start = 0;
    while hooks.front().is_some_and(|(at, _)| *at <= offset + lists.len()) {
        let (at, hook) = hooks.pop_front().unwrap();
        let at = at - offset;
        if at != start {
            send(&lists[start..at]);
        }
        run_hook(hook);
        start = at;
    }
    if start < lists.len() {
        send(&lists[start..]);
    }
}

#[test]
fn command_list_hooks_run_before_consumers_and_group_signals() {
    let mut hooks = VecDeque::from([(1, "nr1"), (3, "nr2"), (5, "nr3")]);
    let events = std::cell::RefCell::new(Vec::new());
    send_with_hooks(
        &["produce", "consume", "before fence"],
        0,
        &mut hooks,
        |lists| events.borrow_mut().extend_from_slice(lists),
        |hook| events.borrow_mut().push(hook),
    );
    events.borrow_mut().push("signal");
    send_with_hooks(
        &["next", "before nr3", "last"],
        3,
        &mut hooks,
        |lists| events.borrow_mut().extend_from_slice(lists),
        |hook| events.borrow_mut().push(hook),
    );
    assert!(hooks.is_empty());
    assert_eq!(
        events.into_inner(),
        ["produce", "nr1", "consume", "before fence", "nr2", "signal", "next", "before nr3", "nr3", "last"],
    );
}

impl Host {
    /// Execute a range of closed lists, giving each interposed hook the
    /// same queue. The caller still holds the submission lock.
    fn send_commands(
        &self,
        queue: usize,
        lists: &[Option<ID3D12CommandList>],
        offset: usize,
        hooks: &mut QueueHooks,
    ) {
        let queue_ref = &self.queues[queue];
        send_with_hooks(
            lists, offset, hooks,
            |commands| {
                crate::cardzones::sending(self, queue);
                // SAFETY: closed lists and our queue.
                unsafe { queue_ref.ExecuteCommandLists(commands) };
            },
            |hook| hook(queue_ref),
        );
    }

    /// Sends a submission's `lists` to host queue `queue` and signals its
    /// fence behind them: the value. Counted as sent beside the other
    /// queue's work where that queue has work the card may still run that
    /// this one was not told to wait for (diagnostics).
    pub(super) fn send_lists(
        &self,
        submitted: &mut [u64; 2],
        queue: usize,
        lists: &[Option<ID3D12CommandList>],
        offset: usize,
        hooks: &mut QueueHooks,
    ) -> windows::core::Result<u64> {
        self.send_commands(queue, lists, offset, hooks);
        #[cfg(feature = "diagnostics")]
        {
            let other = crate::queues::other(queue);
            let waited = self.waited.lock().unwrap_or_else(|e| e.into_inner())[queue];
            // SAFETY: a plain query.
            let done = unsafe { self.fences[other].GetCompletedValue() };
            crate::queues::sent(queue, self.signalled[other].load(Ordering::Acquire) > waited.max(done));
        }
        #[cfg(not(feature = "diagnostics"))]
        crate::queues::sent(queue, false);
        self.signal(submitted, queue)
    }

    /// [`Host::send_lists`] in groups: `lists` up to each of `ends` (places
    /// in `lists`, rising, each below its length) go to the queue with the
    /// fence signalled behind them, then the rest as `send_lists` sends
    /// them. The fence values behind the groups that `ends` closes, in
    /// order, and the value behind the last. A group's signal is reached
    /// once the card has run everything sent to the queue up to it: the
    /// mark from which a bottom-of-pipe write at the end of its last list
    /// counts ([`super::late_met`]).
    pub(super) fn send_groups(
        &self,
        submitted: &mut [u64; 2],
        queue: usize,
        lists: &[Option<ID3D12CommandList>],
        ends: &[usize],
        hooks: &mut QueueHooks,
    ) -> windows::core::Result<(Vec<u64>, u64)> {
        let mut marks = Vec::with_capacity(ends.len());
        let mut start = 0;
        for &end in ends {
            self.send_commands(queue, &lists[start..end], start, hooks);
            marks.push(self.signal(submitted, queue)?);
            crate::queues::marked(queue);
            start = end;
        }
        let last = self.send_lists(submitted, queue, &lists[start..], start, hooks)?;
        Ok((marks, last))
    }
}

impl HostList {
    /// Track the layer's temporary access/layout change while foreign work
    /// runs between two title list parts.
    pub(crate) fn external_texture_barrier(
        &self,
        resource: crate::object::This,
        copy: &std::sync::Arc<crate::resource::HostTexture>,
        written: bool,
    ) {
        self.named
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(std::sync::Arc::as_ptr(copy) as usize)
            .or_insert_with(|| Named::of(copy))
            .external_barrier = true;
        if written {
            self.deferred().wrote.entry(resource as usize).or_insert_with(|| copy.clone());
        }
    }

    /// Run one foreign submission between this list and its successor.
    pub(crate) fn after_on_queue(&self, hook: crate::neural::QueueHook) {
        *self.queue_hook_after.lock().unwrap_or_else(|e| e.into_inner()) = Some(hook);
        self.has_queue_hook.store(true, Ordering::Release);
    }

    pub(super) fn take_queue_hook(&self) -> Option<crate::neural::QueueHook> {
        if !self.has_queue_hook.load(Ordering::Acquire) {
            return None;
        }
        let hook = self.queue_hook_after.lock().unwrap_or_else(|e| e.into_inner()).take();
        self.has_queue_hook.store(false, Ordering::Release);
        hook
    }
}
