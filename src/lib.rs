//! Native point-and-click mouse cursor mod for PengVIn (ABI v1.4).
//!
//! Hooks `fwuiPage::OnAttachToTree`, `fwuiPage::OnDetachFromTree`, the `fwui` main-thread
//! update entry point, `SettingsVM::SelectTab` (to read the active tab index), and
//! `Scaleform::Advance` (read-only animation-rate telemetry) via pre-boot `stage_entry` hooks.
//! When a navigable menu is open, unlocks the OS cursor, hit-tests focusable `fwui` nodes
//! (adjusting for layout-pos hooks like Exit Game), updates `FocusController`, supports
//! slider/stepper click zones & horizontal drag, top tab bar clicking, and right-click back.

mod coords;
mod fwui;
mod viui;

use std::cell::Cell;
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, RwLock, RwLockReadGuard};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicU32, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use pengvin_mod::actions::{ActionId, KeyChord};
use pengvin_mod::config::ConfigId;
use pengvin_mod::hooks::Regs;
use pengvin_mod::input::{VK_BACK, VK_DOWN, VK_E, VK_F8, VK_LEFT, VK_Q, VK_RETURN, VK_RIGHT, VK_UP};
use pengvin_mod::overlay::Overlay;
use pengvin_mod::{Host, LogLevel, NativeMod, Utf8, declare_mod};
use pengvin_mod::events::EVENT_EXCLUDE_SELF;

use coords::{Rect, resolve_stage, stage_rect_to_window, window_to_stage};
use fwui::{
    DT_GAME_RVA, DT_PAUSE_RVA, FN_FADE300_UPDATE_RVA,
    FN_FWUI_ANIM_UPDATE_RVA, FN_FWUI_MGR_UPDATE_RVA, FN_FWUI_UPDATE_RVA, FN_PAGE_ON_ATTACH_RVA,
    FN_PAGE_ON_DETACH_RVA, FN_RECYCLER_APPLY_SHIFT_RVA, FN_SCALEFORM_ADVANCE_RVA,
    FN_SCREEN_FADE_CORE_RVA, FN_SELECT_TAB_RVA, FN_STREAM_GROUP_DTOR_RVA,
    FN_STREAM_GROUP_RELEASE_RVA, FN_TRACK_GET_DURATION_RVA, FN_UI_FADE_START_RVA,
    FN_UIAPP_UPDATE_STREAMING_RVA, FN_UIFLOW_FADE_DUR_MS_RVA, FN_UIFLOW_UPDATE_TRANS_RVA,
    HitCandidate, LANDING_PAGE_ID, MAP_PAGE_ID, MAX_RECYCLER_SHIFT_STEP, PAUSE_PAGE_ID,
    PROLOGUE_FADE300_UPDATE, PROLOGUE_FWUI_ANIM_UPDATE, PROLOGUE_FWUI_MGR_UPDATE,
    PROLOGUE_FWUI_UPDATE, PROLOGUE_PAGE_ON_ATTACH, PROLOGUE_PAGE_ON_DETACH,
    PROLOGUE_RECYCLER_APPLY_SHIFT, PROLOGUE_SCALEFORM_ADVANCE, PROLOGUE_SCREEN_FADE_CORE,
    PROLOGUE_SELECT_TAB, PROLOGUE_STREAM_GROUP_DTOR, PROLOGUE_STREAM_GROUP_RELEASE,
    PROLOGUE_TRACK_GET_DURATION, PROLOGUE_UI_FADE_START, PROLOGUE_UIAPP_UPDATE_STREAMING,
    PROLOGUE_UIFLOW_FADE_DUR_MS, PROLOGUE_UIFLOW_UPDATE_TRANS, RowKind, SETTINGS_PAGE_ID,
    SETTINGS_VM_TAB_IDX_OFF, ScrollInfo, ScrollbarGeom, TabHit, VT_TRACK_DELAY_RVA,
    VT_TRACK_SCRFADE_RVA, VT_TRACK_UIFADE_RVA, VT_TRACK_VALUE_RVA, VT_TRACK_WAIT_RVA,
    VT_UIFLOW_STREAM_GROUP_RVA, advance_scaleform_movie, clamp_scroll_to_recycler_pool,
    compute_recycler_window_target_with_lookahead, compute_safe_recycler_delta,
    compute_scrollbar_geom, find_active_scroll_container, find_tab_bar_hit, focus_chain_and_node,
    get_focused_node, get_global_rect, hit_test_pages, read_f32, read_fc_types, read_menu_flags,
    read_u16, read_u32, read_ui_size, read_usize, scrollbar_drag_to_scroll_y, select_settings_tab,
    set_scroll_y, shift_virtual_recycler, step_capped_scroll, step_fwui_anim_update,
    step_smooth_scroll, write_u16, write_u32,
};

const HOVER_POLL_INTERVAL: Duration = Duration::from_millis(6);
const MOVE_EPSILON_PX: f32 = 1.0;
const DRAG_STEP_PX: f32 = 16.0;
const MAX_QUEUED_KEYS: usize = 16;
const MAX_QUEUED_DRAG_STEPS: usize = 2;
const DEFAULT_ANIM_SPEED: f32 = 2.5;
const MAX_ANIM_SPEED: f32 = 8.0;
const INSTANT_FWUI_DT: f32 = 0.25;
const INSTANT_ANIM_SCALE: f32 = 1.0;
const INSTANT_ANIM_DT: f32 = 0.16;
const INSTANT_TRACK_DUR: f32 = 0.01;
const MAX_ANIM_DRAIN_ITERS: usize = 4;
const MENU_TRANSITION_GRACE: Duration = Duration::from_millis(1200);
const DEFAULT_SCROLL_STEP: u32 = 2;
const SCROLL_PX_PER_STEP: f32 = 95.0;
const SCROLL_HOVER_LOCK_MS: u64 = 380;
const SCROLL_HOVER_UNLOCK_PX: f32 = 14.0;
const SCROLL_STEP_MIN_INTERVAL: Duration = Duration::from_millis(8);
// Allow both async hops several frames before retrying an unacknowledged no-op.
const RECYCLER_SHIFT_RETRY: Duration = Duration::from_millis(150);
const RECYCLER_OWNERSHIP_TAIL: Duration = Duration::from_millis(400);

thread_local! {
    static ANIM_CALL_STATE: Cell<(usize, u32, usize, f32)> = const { Cell::new((0, 0, 0, 0.0)) };
    static IN_ANIM_DRAIN: Cell<bool> = const { Cell::new(false) };
    static TRACK_DUR_VT: Cell<usize> = const { Cell::new(0) };
}

fn is_menu_page_id(id: u64) -> bool {
    id == PAUSE_PAGE_ID || id == SETTINGS_PAGE_ID || id == LANDING_PAGE_ID
}

/// Decides whether menu animation/fade acceleration should stay active on this tick.
/// Map always disables boost so pulsing blips/zoom stay stock; attached menu pages take
/// precedence over `play_on` during the on-foot Pause -> Settings handoff; cutscenes and
/// loading screens (`!active && !has_menu_page && !in_grace`) stay unboosted so fades stay stock.
fn compute_anim_boost(
    active: bool,
    has_menu_page: bool,
    play_on: bool,
    in_grace: bool,
    map_open: bool,
) -> (bool, bool) {
    if map_open {
        (false, true)
    } else if active || has_menu_page {
        (true, false)
    } else if play_on {
        (false, true)
    } else {
        (in_grace, false)
    }
}

fn compute_instant_anim_override_dt(anim_speed_mult: f32) -> f32 {
    let abs_mult = if anim_speed_mult.is_finite() {
        anim_speed_mult.abs().max(1.0)
    } else {
        1.0
    };
    (INSTANT_ANIM_DT / abs_mult).clamp(0.02, INSTANT_ANIM_DT)
}

fn handle_wheel(enabled: bool, pending: &AtomicI32, wheel: i32) -> bool {
    if !enabled || wheel == 0 {
        return false;
    }
    pending.fetch_add(wheel_to_notches(wheel), Ordering::AcqRel);
    true
}

fn wheel_to_notches(wheel: i32) -> i32 {
    if wheel == 0 {
        0
    } else if wheel > 0 {
        (wheel / 120).max(1)
    } else {
        (wheel / 120).min(-1)
    }
}

fn compute_fwui_dt(raw_dt: f32, speed: f32, instant: bool) -> Option<f32> {
    if !raw_dt.is_finite() || raw_dt <= 0.0 || raw_dt >= 0.5 {
        return None;
    }
    if instant {
        Some(INSTANT_FWUI_DT)
    } else if speed > 1.01 {
        Some((raw_dt * speed).min(0.40))
    } else {
        None
    }
}

fn compute_anim_scale(orig_scale: f32, speed: f32, instant: bool) -> Option<f32> {
    if !orig_scale.is_finite() {
        return None;
    }
    if instant {
        // Keep unit magnitude (±1.0) so `override_dt * scale` stays strictly bounded at
        // `<= INSTANT_ANIM_DT` (preventing f32 ULP stalls on cyclic track carryover `0xa22d70`),
        // while still turning Frame-0 `orig_scale == 0.0` into `1.0` for instant start eval.
        if orig_scale < 0.0 {
            Some(-INSTANT_ANIM_SCALE)
        } else {
            Some(INSTANT_ANIM_SCALE)
        }
    } else if orig_scale > 0.0 && speed > 1.01 {
        Some((orig_scale * speed).min(MAX_ANIM_SPEED))
    } else {
        None
    }
}

fn compute_track_duration(
    orig_dur: f32,
    is_value_track: bool,
    speed: f32,
    instant: bool,
) -> Option<f32> {
    if !orig_dur.is_finite() || orig_dur <= INSTANT_TRACK_DUR {
        return None;
    }
    if instant {
        // Keep a strict 10 ms floor (> Track::IsDone's 1e-6 epsilon at 0x5fc6f00) so cyclic
        // animations can never satisfy IsDone at elapsed==0 or stall in f32 carryover subtraction
        // (`0xa22d70`: new_elapsed = old_elapsed - dur). Dedicated fade hooks still trim fades to 0-1ms.
        Some(INSTANT_TRACK_DUR)
    } else if !is_value_track && speed > 1.01 {
        let scaled = (orig_dur / speed).max(INSTANT_TRACK_DUR);
        (scaled < orig_dur).then_some(scaled)
    } else {
        None
    }
}

fn compute_fade_ms(orig_ms: u32, min_ms: u32, speed: f32, instant: bool) -> Option<u32> {
    if orig_ms <= min_ms {
        return None;
    }
    if instant {
        Some(min_ms)
    } else if speed > 1.01 {
        let scaled = ((orig_ms as f32 / speed).round() as u32).max(min_ms.max(1));
        (scaled < orig_ms).then_some(scaled)
    } else {
        None
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct QueuedKey {
    vk: u8,
    hold: Duration,
    gap: Duration,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct KeyPulse {
    vk: u8,
    release_at: Instant,
    gap: Duration,
}

fn is_drag_vk(vk: u8) -> bool {
    vk == VK_LEFT || vk == VK_RIGHT
}

fn frame_ms_from_dt(pause_dt: Option<f32>) -> f32 {
    pause_dt
        .filter(|d| d.is_finite() && *d > 0.0)
        .unwrap_or(0.020)
        .clamp(0.014, 0.040)
        * 1000.0
}

fn normal_pulse_timing(pause_dt: Option<f32>) -> (Duration, Duration) {
    let fm = frame_ms_from_dt(pause_dt);
    let hold_ms = (fm * 1.50).clamp(28.0, 55.0);
    let gap_ms = (fm * 1.40).clamp(26.0, 50.0);
    (
        Duration::from_secs_f32(hold_ms / 1000.0),
        Duration::from_secs_f32(gap_ms / 1000.0),
    )
}

fn adaptive_drag_timing(pause_dt: Option<f32>) -> (Duration, Duration) {
    let fm = frame_ms_from_dt(pause_dt);
    let hold_ms = (fm * 1.25).clamp(22.0, 38.0);
    let gap_ms = (fm * 1.25).clamp(22.0, 38.0);
    (
        Duration::from_secs_f32(hold_ms / 1000.0),
        Duration::from_secs_f32(gap_ms / 1000.0),
    )
}

fn focus_settle_delay(pause_dt: Option<f32>) -> Duration {
    let fm = frame_ms_from_dt(pause_dt);
    Duration::from_secs_f32((fm * 1.15).clamp(18.0, 35.0) / 1000.0)
}

#[derive(Clone, Copy, Debug)]
struct DragState {
    #[allow(dead_code)]
    node: usize,
    anchor_x: f32,
    did_drag: bool,
    rel_x: f32,
}

#[derive(Clone, Copy, Debug)]
struct SmoothScrollState {
    state: usize,
    target_y: f32,
    current_y: f32,
    last_step: Instant,
}

#[derive(Clone, Copy, Debug)]
struct ScrollbarDragState {
    state: usize,
    grab_offset_y: f32,
    last_step: Instant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PendingRecyclerShift {
    recycler: usize,
    orig_first: u32,
    expires_at: Instant,
}

impl PendingRecyclerShift {
    fn blocks(self, recycler: usize, first: u32, now: Instant) -> bool {
        self.recycler == recycler && self.orig_first == first && now < self.expires_at
    }
}

struct AtomicFlagGuard<'a>(&'a AtomicBool);
impl Drop for AtomicFlagGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

#[derive(Clone, Copy, Debug)]
struct ScrollHoverLock {
    until: Instant,
    anchor_ptr: (f32, f32),
}

#[derive(Clone, Copy, Debug)]
struct ScrollbarOverlay {
    geom: ScrollbarGeom,
    hovered: bool,
    dragging: bool,
}

#[derive(Default)]
struct ScrollInteraction {
    smooth: Mutex<Option<SmoothScrollState>>,
    drag: Mutex<Option<ScrollbarDragState>>,
    hover_lock: Mutex<Option<ScrollHoverLock>>,
}

impl ScrollInteraction {
    fn clear(&self) {
        *self.smooth.lock().unwrap_or_else(|e| e.into_inner()) = None;
        *self.drag.lock().unwrap_or_else(|e| e.into_inner()) = None;
        *self.hover_lock.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    fn press(&self, geom: ScrollbarGeom, info: ScrollInfo, px: f32, py: f32, now: Instant) {
        let state = info.state;
        let last_step = now - SCROLL_STEP_MIN_INTERVAL;
        let (smooth, drag) = if geom.thumb.contains(px, py) {
            (None, Some(ScrollbarDragState {
                state,
                grab_offset_y: py - geom.thumb.y,
                last_step,
            }))
        } else {
            let target_y = scrollbar_drag_to_scroll_y(geom, py, geom.thumb.h * 0.5, info.max_scroll);
            (Some(SmoothScrollState {
                state,
                target_y,
                current_y: info.scroll_y,
                last_step,
            }), None)
        };
        *self.smooth.lock().unwrap_or_else(|e| e.into_inner()) = smooth;
        *self.drag.lock().unwrap_or_else(|e| e.into_inner()) = drag;
    }
}

fn should_suppress_hover_focus(
    now: Instant,
    ptr: (f32, f32),
    lock: &mut Option<ScrollHoverLock>,
    dragging_bar: bool,
    hovering_bar: bool,
    smooth_scrolling: bool,
) -> bool {
    if dragging_bar || hovering_bar || smooth_scrolling {
        return true;
    }
    if let Some(l) = *lock {
        if now < l.until {
            return true;
        }
        let moved = (ptr.0 - l.anchor_ptr.0).hypot(ptr.1 - l.anchor_ptr.1);
        if moved < SCROLL_HOVER_UNLOCK_PX {
            return true;
        }
        *lock = None;
    }
    false
}

#[derive(Clone, Copy, Debug)]
struct DebugSnapshot {
    active: bool,
    ptr: (f32, f32),
    stage: Rect,
    stage_pt: (f32, f32),
    hit_node: usize,
    hit_page_id: u64,
    hit_win_rect: Option<Rect>,
    scrollbar: Option<ScrollbarOverlay>,
    pages: usize,
}

impl Default for DebugSnapshot {
    fn default() -> Self {
        Self {
            active: false,
            ptr: (0.0, 0.0),
            stage: Rect { x: 0.0, y: 0.0, w: 3840.0, h: 2160.0 },
            stage_pt: (0.0, 0.0),
            hit_node: 0,
            hit_page_id: 0,
            hit_win_rect: None,
            scrollbar: None,
            pages: 0,
        }
    }
}

#[derive(Default)]
struct PulseState {
    left_down_edge: bool,
    left_up_edge: bool,
    right_down_edge: bool,
    pending_accept: Option<(Instant, u8)>,
    key_queue: VecDeque<QueuedKey>,
    active_key: Option<KeyPulse>,
    cooldown_until: Option<Instant>,
}

impl PulseState {
    fn enqueue_key_timed(&mut self, vk: u8, hold: Duration, gap: Duration) {
        if self.key_queue.len() < MAX_QUEUED_KEYS {
            self.key_queue.push_back(QueuedKey { vk, hold, gap });
        }
    }

    fn enqueue_wheel(&mut self, notches: i32, hold: Duration, gap: Duration) {
        let vk = if notches > 0 { VK_UP } else { VK_DOWN };
        for _ in 0..notches.unsigned_abs().clamp(1, 4) {
            self.enqueue_key_timed(vk, hold, gap);
        }
    }

    fn enqueue_tab_jump(&mut self, vk: u8, count: usize, hold: Duration, gap: Duration) {
        self.key_queue.retain(|q| q.vk != VK_Q && q.vk != VK_E);
        for _ in 0..count {
            self.enqueue_key_timed(vk, hold, gap);
        }
    }

    fn enqueue_drag_step(&mut self, vk: u8, hold: Duration, gap: Duration) {
        if is_drag_vk(vk) {
            let opposite = if vk == VK_LEFT { VK_RIGHT } else { VK_LEFT };
            self.key_queue.retain(|q| q.vk != opposite);
            let drag_count = self.key_queue.iter().filter(|q| is_drag_vk(q.vk)).count();
            if drag_count >= MAX_QUEUED_DRAG_STEPS {
                return;
            }
        }
        if self.key_queue.len() < MAX_QUEUED_KEYS {
            self.key_queue.push_back(QueuedKey { vk, hold, gap });
        }
    }

    fn clear_pending_drag(&mut self) {
        self.key_queue.retain(|q| !is_drag_vk(q.vk));
    }

    fn cancel_accept_on_page_change(&mut self) -> Option<u8> {
        self.pending_accept = None;
        self.key_queue.retain(|q| q.vk != VK_RETURN);
        if self.active_key.is_some_and(|k| k.vk == VK_RETURN) {
            self.cooldown_until = None;
            return self.active_key.take().map(|k| k.vk);
        }
        None
    }

    fn cancel_all(&mut self) -> Option<u8> {
        self.clear_pending();
        self.cooldown_until = None;
        self.active_key.take().map(|key| key.vk)
    }

    fn clear_pending(&mut self) {
        self.left_down_edge = false;
        self.left_up_edge = false;
        self.right_down_edge = false;
        self.pending_accept = None;
        self.key_queue.clear();
    }

    /// Advances the key pulse queue, returning `(release_vk, press_vk)` to inject outside the lock.
    fn step(&mut self, now: Instant) -> (Option<u8>, Option<u8>) {
        let mut release = None;
        if let Some(pulse) = self.active_key
            && now >= pulse.release_at
        {
            self.active_key = None;
            self.cooldown_until = Some(now + pulse.gap);
            release = Some(pulse.vk);
        }

        let mut press = None;
        if self.active_key.is_none()
            && self.cooldown_until.is_none_or(|t| now >= t)
            && let Some(q) = self.key_queue.pop_front()
        {
            self.active_key = Some(KeyPulse {
                vk: q.vk,
                release_at: now + q.hold,
                gap: q.gap,
            });
            self.cooldown_until = None;
            press = Some(q.vk);
        }
        (release, press)
    }
}

fn is_settings_control(h: HitCandidate) -> bool {
    !h.has_accept
        && h.page_id != PAUSE_PAGE_ID
        && h.page_id != LANDING_PAGE_ID
        && h.rect.w >= 650.0
        && h.rect.h >= 50.0
        && h.rect.h <= 250.0
}

/// Millisecond-precision transition tracer armed right after a Pause menu click to pinpoint
/// which `UIFlow` / `UIApp` / `UIFade` phase holds the grey screen open.
#[derive(Default)]
struct TransitionTrace {
    start: Option<Instant>,
    node_states: Vec<(usize, u32)>,
    stream_states: Vec<(usize, u32, bool)>,
    track_logs: u32,
    total_logs: u32,
}

impl TransitionTrace {
    const WINDOW: Duration = Duration::from_millis(2000);
    const MAX_LOGS: u32 = 90;

    fn arm(&mut self, now: Instant) -> bool {
        if self.total_logs >= Self::MAX_LOGS {
            return false;
        }
        self.start = Some(now);
        self.node_states.clear();
        self.stream_states.clear();
        self.track_logs = 0;
        true
    }

    fn elapsed_ms(&mut self) -> Option<u128> {
        if self.total_logs >= Self::MAX_LOGS {
            self.start = None;
            return None;
        }
        let t0 = self.start?;
        let dt = t0.elapsed();
        if dt > Self::WINDOW {
            self.start = None;
            return None;
        }
        Some(dt.as_millis())
    }
}

#[derive(Default)]
struct Focus {
    viui_has_focus: AtomicBool,
    // Drain in-flight input and drawing before handing off ownership.
    gate: RwLock<()>,
}

impl Focus {
    fn enter(&self) -> Option<RwLockReadGuard<'_, ()>> {
        if self.viui_has_focus.load(Ordering::Acquire) {
            return None;
        }
        let guard = self.gate.read().unwrap_or_else(|e| e.into_inner());
        (!self.viui_has_focus.load(Ordering::Acquire)).then_some(guard)
    }

    fn update(
        &self,
        captured: bool,
        scroll: &ScrollInteraction,
        wheel: &AtomicI32,
        reset: impl FnOnce(),
    ) {
        let _guard = self.gate.write().unwrap_or_else(|e| e.into_inner());
        if !self.viui_has_focus.swap(captured, Ordering::AcqRel) && captured {
            scroll.clear();
            wheel.store(0, Ordering::Release);
            reset();
        }
    }
}

// The SDK moves the result of init before register. Keep callback data stable
// even when the initial query produces a synchronous reply.
struct MenuMouse {
    state: Arc<MenuMouseMod>,
    subscriptions: Mutex<[Option<u64>; 2]>,
}

impl std::ops::Deref for MenuMouse {
    type Target = MenuMouseMod;

    fn deref(&self) -> &MenuMouseMod {
        &self.state
    }
}

impl MenuMouse {
    fn unsubscribe(&self) {
        let handles = std::mem::take(&mut *self.subscriptions.lock().unwrap_or_else(|e| e.into_inner()));
        for handle in handles.into_iter().flatten() {
            self.host.events().unsubscribe(handle);
        }
    }
}

impl Drop for MenuMouse {
    fn drop(&mut self) {
        // Registration failures skip shutdown.
        self.unsubscribe();
    }
}

struct MenuMouseMod {
    focus: Focus,
    host: Host,
    base: usize,
    enabled_cfg: AtomicU32,
    enabled: AtomicBool,
    hover_focus: AtomicBool,
    right_click_back: AtomicBool,
    wheel_scroll: AtomicBool,
    hover_highlight: AtomicBool,
    debug_overlay: AtomicBool,
    instant_anims: AtomicBool,
    scroll_step: AtomicU32,
    pending_wheel: AtomicI32,
    anim_speed_bits: AtomicU32,
    menu_active: AtomicBool,
    anim_boost_active: AtomicBool,
    pause_attached: AtomicBool,
    cursor_shown: AtomicBool,
    left_held: AtomicBool,
    prev_buttons: AtomicU8,
    last_settings_vm: AtomicUsize,
    in_sf_pre_advance: AtomicBool,
    in_fwui_update: AtomicBool,
    sf_adv_calls: AtomicU32,
    sf_boosted_calls: AtomicU32,
    fwui_anim_calls: AtomicU32,
    fwui_anim_drains: AtomicU32,
    track_dur_cuts: AtomicU32,
    ui_fade_cuts: AtomicU32,
    screen_fade_cuts: AtomicU32,
    fade300_cuts: AtomicU32,
    sf_last_dt_bits: AtomicU32,
    fwui_mgr_calls: AtomicU32,
    fwui_last_dt_bits: AtomicU32,
    fwui_max_dt_bits: AtomicU32,
    attaches_logged: AtomicU32,
    hits_logged: AtomicU32,
    misses_logged: AtomicU32,
    probes_logged: AtomicU32,
    clicks_logged: AtomicU32,
    tab_hits_logged: AtomicU32,
    row_clicks_logged: AtomicU32,
    wheel_jumps_logged: AtomicU32,
    anim_diag_logged: AtomicU32,
    attached_pages: Mutex<Vec<usize>>,
    menu_grace_until: Mutex<Option<Instant>>,
    last_ptr: Mutex<(f32, f32)>,
    last_hit_test: Mutex<Option<Instant>>,
    last_hovered: Mutex<Option<HitCandidate>>,
    drag: Mutex<Option<DragState>>,
    scroll: ScrollInteraction,
    pending_recycler_shift: Mutex<Option<PendingRecyclerShift>>,
    scroll_owner: Mutex<Option<(usize, Instant)>>,
    recycler_syncs_logged: AtomicU32,
    apply_shifts_logged: AtomicU32,
    last_pause_click: Mutex<Option<Instant>>,
    timings_logged: AtomicU32,
    trace_active: AtomicBool,
    trans_trace: Mutex<TransitionTrace>,
    pinned_stream_groups: Mutex<Vec<usize>>,
    stream_pins_logged: AtomicU32,
    pulse: Mutex<PulseState>,
    anim_window: Mutex<Option<(Instant, u32, u32)>>,
    debug: Mutex<DebugSnapshot>,
}

fn set_cursor_with(cursor_shown: &AtomicBool, show: bool, apply: impl FnOnce(bool)) {
    if cursor_shown.swap(show, Ordering::AcqRel) != show {
        apply(show);
    }
}

impl MenuMouseMod {
    fn query_focus(&self) {
        self.host.events().emit(
            "viui:state_query",
            r#"{"schema":1,"client_id":"menu-mouse","request_id":"init"}"#,
            EVENT_EXCLUDE_SELF,
        );
    }

    fn change_focus(&self, captured: bool) {
        self.focus.update(captured, &self.scroll, &self.pending_wheel, || {
            // Release our per-mod cursor_visible_owners slot; PengVIn tracks
            // cursor visibility per mod so this never hides VIUI's cursor.
            self.set_cursor(false);
            self.menu_active.store(false, Ordering::Release);
            self.anim_boost_active.store(false, Ordering::Release);
            self.left_held.store(false, Ordering::Release);
            self.release_active_key();
            *self.drag.lock().unwrap_or_else(|e| e.into_inner()) = None;
            *self.pending_recycler_shift.lock().unwrap_or_else(|e| e.into_inner()) = None;
            *self.scroll_owner.lock().unwrap_or_else(|e| e.into_inner()) = None;
            *self.last_ptr.lock().unwrap_or_else(|e| e.into_inner()) = (-1.0, -1.0);
            *self.last_hit_test.lock().unwrap_or_else(|e| e.into_inner()) = None;
            *self.last_hovered.lock().unwrap_or_else(|e| e.into_inner()) = None;
            *self.debug.lock().unwrap_or_else(|e| e.into_inner()) = DebugSnapshot::default();
        });
    }

    fn hide_if_owned(&self) {
        self.set_cursor(false);
    }

    fn set_cursor(&self, show: bool) {
        set_cursor_with(&self.cursor_shown, show, |visible| {
            self.host.input().set_cursor_visible(visible);
        });
    }

    fn arm_transition_trace(&self, now: Instant) {
        let mut tr = self.trans_trace.lock().unwrap_or_else(|e| e.into_inner());
        let armed = tr.arm(now);
        drop(tr);
        self.trace_active.store(armed, Ordering::Release);
        if armed {
            self.host
                .log(LogLevel::Info, "trans +   0ms pause_click armed");
        }
    }

    fn trace_log(&self, msg: &str) {
        let mut tr = self.trans_trace.lock().unwrap_or_else(|e| e.into_inner());
        let Some(ms) = tr.elapsed_ms() else {
            drop(tr);
            self.trace_active.store(false, Ordering::Release);
            return;
        };
        tr.total_logs += 1;
        drop(tr);
        self.host
            .log(LogLevel::Info, &format!("trans +{ms:4}ms {msg}"));
    }

    fn apply_pulse_edges(&self, release: Option<u8>, press: Option<u8>) {
        if let Some(vk) = release {
            self.host.input_ext().inject_key(vk, false);
        }
        if let Some(vk) = press {
            self.host.input_ext().inject_key(vk, true);
        }
    }

    fn release_active_key(&self) {
        let vk = self.pulse.lock().unwrap_or_else(|e| e.into_inner()).cancel_all();
        if let Some(vk) = vk {
            self.host.input_ext().inject_key(vk, false);
        }
    }

    /// Serialize shifts for the mouse-owned recycler until apply, visible progress or timeout.
    fn sync_virtual_recycler(
        &self,
        mem: pengvin_mod::hooks::Memory,
        info: ScrollInfo,
        target_y_opt: Option<f32>,
        now: Instant,
    ) {
        let Some(r) = info.recycler else {
            return;
        };
        let owned = {
            let mut owner = self.scroll_owner.lock().unwrap_or_else(|e| e.into_inner());
            match *owner {
                Some((state, until)) if state == info.state && now < until => true,
                Some((_, until)) if now >= until => {
                    *owner = None;
                    false
                }
                _ => false,
            }
        };
        if !owned || !r.consistent {
            return;
        }
        {
            let mut pend = self
                .pending_recycler_shift
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            if pend.is_some_and(|p| p.blocks(r.recycler, r.actual_first, now)) {
                return;
            }
            *pend = None;
            // Re-read fresh `[state+0x18]` in case `set_scroll_y` just updated `PosToIndex(y)`.
            let top_idx = read_u32(mem, info.state + 0x18)
                .unwrap_or(r.top_idx)
                .min(r.total_items.saturating_sub(1));
            let target_top_idx = target_y_opt.and_then(|ty| {
                if !ty.is_finite() || info.content_h <= 0.0 || r.total_items == 0 {
                    return None;
                }
                let avg_h = (info.content_h / r.total_items as f32).clamp(40.0, 320.0);
                Some(
                    (ty.max(0.0) / avg_h)
                        .floor()
                        .clamp(0.0, r.total_items.saturating_sub(1) as f32) as u32,
                )
            });
            let want_first = compute_recycler_window_target_with_lookahead(
                top_idx,
                target_top_idx,
                info.view_h,
                info.content_h,
                r.total_items,
                r.pool_size,
            );
            let delta = compute_safe_recycler_delta(
                r.actual_first,
                want_first,
                r.total_items,
                r.pool_size,
                MAX_RECYCLER_SHIFT_STEP,
            );
            if delta == 0 {
                return;
            }
            // Arm pending state BEFORE posting the shift so no concurrent caller can double-post.
            let request = PendingRecyclerShift {
                recycler: r.recycler,
                orig_first: r.actual_first,
                expires_at: now + RECYCLER_SHIFT_RETRY,
            };
            *pend = Some(request);
            drop(pend);

            let next_first = (r.actual_first as i32 + delta) as u32;
            if shift_virtual_recycler(mem, self.base, r.recycler, delta) {
                let sc = self.recycler_syncs_logged.load(Ordering::Relaxed);
                if sc < 12
                    && self
                        .recycler_syncs_logged
                        .compare_exchange(sc, sc + 1, Ordering::Relaxed, Ordering::Relaxed)
                        .is_ok()
                {
                    self.host.log(
                        LogLevel::Info,
                        &format!(
                            "recycler_sync #{}: top_idx={} goal={:?} first={}->{} (delta={:+}, ws={}) total={} pool={} y={:.0}/{:.0} vh={:.0}",
                            sc + 1,
                            top_idx,
                            target_top_idx,
                            r.actual_first,
                            next_first,
                            delta,
                            r.win_start,
                            r.total_items,
                            r.pool_size,
                            info.scroll_y,
                            info.max_scroll,
                            info.view_h
                        ),
                    );
                }
            } else {
                let mut pending = self.pending_recycler_shift.lock().unwrap_or_else(|e| e.into_inner());
                pending.take_if(|p| *p == request);
            }
        }
    }

    fn on_page_attach(&self, page: usize) {
        if page < 0x10000 {
            return;
        }
        let total_pages = {
            let mut pages = self.attached_pages.lock().unwrap_or_else(|e| e.into_inner());
            pages.retain(|&p| p != page);
            pages.push(page);
            pages.len()
        };
        let rel_accept = self
            .pulse
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .cancel_accept_on_page_change();
        if let Some(vk) = rel_accept {
            self.host.input_ext().inject_key(vk, false);
        }
        self.scroll.clear();
        *self
            .pending_recycler_shift
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = None;
        *self.scroll_owner.lock().unwrap_or_else(|e| e.into_inner()) = None;
        let id = fwui::read_u64(self.host.memory(), page + 0x80).unwrap_or(0);
        if id == SETTINGS_PAGE_ID
            && let Some(t0) = self
                .last_pause_click
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take()
        {
            let tc = self.timings_logged.load(Ordering::Relaxed);
            if tc < 6
                && self
                    .timings_logged
                    .compare_exchange(tc, tc + 1, Ordering::Relaxed, Ordering::Relaxed)
                    .is_ok()
            {
                self.host.log(
                    LogLevel::Info,
                    &format!(
                        "menu_timing #{}: pause_click -> settings_attach = {} ms",
                        tc + 1,
                        t0.elapsed().as_millis()
                    ),
                );
            }
        }
        if self.trace_active.load(Ordering::Relaxed) {
            self.trace_log(&format!("page_attach page={page:#x} id={id:#x}"));
        }
        if id == PAUSE_PAGE_ID {
            self.pause_attached.store(true, Ordering::Release);
        }
        if id == MAP_PAGE_ID {
            self.anim_boost_active.store(false, Ordering::Release);
            *self
                .menu_grace_until
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = None;
        }
        if is_menu_page_id(id) && self.enabled.load(Ordering::Acquire) {
            self.anim_boost_active.store(true, Ordering::Release);
            *self
                .menu_grace_until
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = Some(Instant::now() + MENU_TRANSITION_GRACE);
            if id == PAUSE_PAGE_ID || id == SETTINGS_PAGE_ID {
                self.menu_active.store(true, Ordering::Release);
            }
        }
        let count = self.attaches_logged.load(Ordering::Relaxed);
        if count < 5
            && self
                .attaches_logged
                .compare_exchange(count, count + 1, Ordering::Relaxed, Ordering::Relaxed)
                .is_ok()
        {
            self.host.log(
                LogLevel::Info,
                &format!(
                    "attach #{}: page={:#x} id={:#x} total_pages={}",
                    count + 1,
                    page,
                    id,
                    total_pages
                ),
            );
        }
    }

    fn on_page_detach(&self, page: usize) {
        if page < 0x10000 {
            return;
        }
        let id = fwui::read_u64(self.host.memory(), page + 0x80).unwrap_or(0);
        if id == SETTINGS_PAGE_ID {
            self.last_settings_vm.store(0, Ordering::Release);
        }
        if id == PAUSE_PAGE_ID {
            self.pause_attached.store(false, Ordering::Release);
        }
        if self.trace_active.load(Ordering::Relaxed) {
            self.trace_log(&format!("page_detach page={page:#x} id={id:#x}"));
        }
        if id == PAUSE_PAGE_ID
            && let Some(t0) = *self
                .last_pause_click
                .lock()
                .unwrap_or_else(|e| e.into_inner())
        {
            let tc = self.timings_logged.load(Ordering::Relaxed);
            if tc < 6 {
                self.host.log(
                    LogLevel::Info,
                    &format!(
                        "menu_timing: pause_click -> pause_detach = {} ms",
                        t0.elapsed().as_millis()
                    ),
                );
            }
        }
        if is_menu_page_id(id) && self.enabled.load(Ordering::Acquire) {
            // Keep animation boost alive across the handoff frames between Pause detach and
            // Settings attach (cleared immediately if gameplay resumes).
            *self
                .menu_grace_until
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = Some(Instant::now() + MENU_TRANSITION_GRACE);
        }
        {
            let mut pages = self.attached_pages.lock().unwrap_or_else(|e| e.into_inner());
            pages.retain(|&p| p != page);
        }
        let mut hovered = self.last_hovered.lock().unwrap_or_else(|e| e.into_inner());
        if hovered.is_some_and(|h| h.page == page) {
            *hovered = None;
        }
        self.scroll.clear();
        *self
            .pending_recycler_shift
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = None;
        *self.scroll_owner.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    fn record_anim_telemetry(&self, now: Instant) {
        let diag_count = self.anim_diag_logged.load(Ordering::Relaxed);
        if diag_count >= 5 {
            return;
        }
        let sf_now = self.sf_adv_calls.load(Ordering::Relaxed);
        let log_line = {
            let mut win = self.anim_window.lock().unwrap_or_else(|e| e.into_inner());
            match *win {
                None => {
                    *win = Some((now, 1, sf_now));
                    None
                }
                Some((start, frames, sf_start)) => {
                    let next_frames = frames + 1;
                    let elapsed = now.duration_since(start).as_secs_f32();
                    if elapsed >= 1.0 {
                        let sf_delta = sf_now.wrapping_sub(sf_start);
                        let fwui_hz = next_frames as f32 / elapsed;
                        let sf_adv_hz = sf_delta as f32 / elapsed;
                        *win = Some((now, 0, sf_now));
                        Some((fwui_hz, sf_adv_hz))
                    } else {
                        *win = Some((start, next_frames, sf_start));
                        None
                    }
                }
            }
        };
        if let Some((fwui_hz, sf_adv_hz)) = log_line
            && self
                .anim_diag_logged
                .compare_exchange(diag_count, diag_count + 1, Ordering::Relaxed, Ordering::Relaxed)
                .is_ok()
        {
            let mem = self.host.memory();
            let sf_dt = f32::from_bits(self.sf_last_dt_bits.load(Ordering::Relaxed));
            let sf_boosted = self.sf_boosted_calls.swap(0, Ordering::Relaxed);
            let anim_calls = self.fwui_anim_calls.swap(0, Ordering::Relaxed);
            let anim_drains = self.fwui_anim_drains.swap(0, Ordering::Relaxed);
            let dur_cuts = self.track_dur_cuts.swap(0, Ordering::Relaxed);
            let ui_fades = self.ui_fade_cuts.swap(0, Ordering::Relaxed);
            let scr_fades = self.screen_fade_cuts.swap(0, Ordering::Relaxed);
            let f300 = self.fade300_cuts.swap(0, Ordering::Relaxed);
            let fwui_dt = f32::from_bits(self.fwui_last_dt_bits.load(Ordering::Relaxed));
            let fwui_max_dt = f32::from_bits(self.fwui_max_dt_bits.swap(0, Ordering::Relaxed));
            let instant = self.instant_anims.load(Ordering::Acquire);
            let pause_dt = read_f32(mem, self.base + DT_PAUSE_RVA);
            let game_dt = read_f32(mem, self.base + DT_GAME_RVA);
            self.host.log(
                LogLevel::Info,
                &format!(
                    "anim_diag #{}: fwui_hz={:.1} sf_adv_hz={:.1} sf_boosted={} fwui_anim={} drains={} dur_cuts={} ui_fades={} scr_fades={} f300={} fwui_dt={:.4} fwui_max_dt={:.4} instant={} sf_dt={:.4} pause_dt={:?} game_dt={:?}",
                    diag_count + 1,
                    fwui_hz,
                    sf_adv_hz,
                    sf_boosted,
                    anim_calls,
                    anim_drains,
                    dur_cuts,
                    ui_fades,
                    scr_fades,
                    f300,
                    fwui_dt,
                    fwui_max_dt,
                    instant,
                    sf_dt,
                    pause_dt,
                    game_dt
                ),
            );
        }
    }

    fn on_fwui_update(&self) {
        // `0x22b2b80` can run concurrently on multiple fwui worker threads; serialize so
        // scrolling, recycler shifts, and hit-testing can never double-fire in parallel.
        if self
            .in_fwui_update
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return;
        }
        let _guard = AtomicFlagGuard(&self.in_fwui_update);
        let Some(_focus) = self.focus.enter() else { return };
        let now = Instant::now();

        // Always advance the key pulse queue, even if menu closed mid-pulse.
        let (rel, press) = self
            .pulse
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .step(now);
        self.apply_pulse_edges(rel, press);

        if !self.enabled.load(Ordering::Acquire) || !self.host.input().window_focused() {
            self.menu_active.store(false, Ordering::Release);
            self.anim_boost_active.store(false, Ordering::Release);
            *self
                .menu_grace_until
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = None;
            self.pending_wheel.store(0, Ordering::Release);
            self.set_cursor(false);
            self.release_active_key();
            *self.last_hovered.lock().unwrap_or_else(|e| e.into_inner()) = None;
            *self.drag.lock().unwrap_or_else(|e| e.into_inner()) = None;
            self.scroll.clear();
            *self
                .pending_recycler_shift
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = None;
            *self.anim_window.lock().unwrap_or_else(|e| e.into_inner()) = None;
            let mut dbg = self.debug.lock().unwrap_or_else(|e| e.into_inner());
            dbg.active = false;
            dbg.scrollbar = None;
            return;
        }

        let pages_top_first: Vec<usize> = {
            let pages = self.attached_pages.lock().unwrap_or_else(|e| e.into_inner());
            pages.iter().rev().copied().collect()
        };

        let mem = self.host.memory();
        let mem_ext = self.host.memory_ext();
        let flags = read_menu_flags(mem, self.base);
        let other_mod_focus = self.host.input_ext().focus_held();
        let active = flags.is_cursor_menu() && !other_mod_focus && !pages_top_first.is_empty();
        let has_menu_page = pages_top_first
            .iter()
            .any(|&p| is_menu_page_id(fwui::read_u64(mem, p + 0x80).unwrap_or(0)));
        let in_grace = {
            let mut g = self
                .menu_grace_until
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            match *g {
                Some(until) if now < until => true,
                Some(_) => {
                    *g = None;
                    false
                }
                None => false,
            }
        };
        let map_open = flags.map_on
            || pages_top_first
                .iter()
                .any(|&p| fwui::read_u64(mem, p + 0x80) == Some(MAP_PAGE_ID));
        let (anim_boost, clear_grace) = compute_anim_boost(
            active,
            has_menu_page,
            flags.play_on,
            in_grace,
            map_open,
        );
        if clear_grace {
            *self
                .menu_grace_until
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = None;
        }
        self.anim_boost_active.store(anim_boost, Ordering::Release);

        self.menu_active.store(active, Ordering::Release);
        if !active {
            self.pending_wheel.store(0, Ordering::Release);
            self.set_cursor(false);
            *self.last_hovered.lock().unwrap_or_else(|e| e.into_inner()) = None;
            *self.drag.lock().unwrap_or_else(|e| e.into_inner()) = None;
            self.scroll.clear();
            *self
                .pending_recycler_shift
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = None;
            *self.anim_window.lock().unwrap_or_else(|e| e.into_inner()) = None;
            self.pulse
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clear_pending();
            let mut dbg = self.debug.lock().unwrap_or_else(|e| e.into_inner());
            dbg.active = false;
            dbg.scrollbar = None;
            return;
        }

        self.set_cursor(true);
        self.record_anim_telemetry(now);

        let pause_dt = read_f32(mem, self.base + DT_PAUSE_RVA);
        let (norm_hold, norm_gap) = normal_pulse_timing(pause_dt);

        let (mut left_down, left_up, right_down, fire_delayed_accept, accept_pending) = {
            let mut p = self.pulse.lock().unwrap_or_else(|e| e.into_inner());
            let ld = p.left_down_edge;
            let lu = p.left_up_edge;
            let rd = p.right_down_edge;
            let fa = match p.pending_accept {
                Some((due, vk)) if now >= due => {
                    p.pending_accept = None;
                    Some(vk)
                }
                _ => None,
            };
            let ap = p.pending_accept.is_some();
            p.left_down_edge = false;
            p.left_up_edge = false;
            p.right_down_edge = false;
            (ld, lu, rd, fa, ap)
        };

        if let Some(vk) = fire_delayed_accept {
            self.pulse
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .enqueue_key_timed(vk, norm_hold, norm_gap);
        }

        if right_down && self.right_click_back.load(Ordering::Acquire) {
            self.pulse
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .enqueue_key_timed(VK_BACK, norm_hold, norm_gap);
        }

        let ptr_opt = self.host.input().pointer_pos();
        let (out_w_u, out_h_u) = mem_ext.output_size();
        let (out_w, out_h) = (out_w_u as f32, out_h_u as f32);
        let u = (out_h / 1440.0).clamp(0.65, 1.5);

        // Resolve stage & active ScrollContainer up front (drives smooth wheel + draggable scrollbar).
        let ui_size = read_ui_size(mem, self.base);
        let mut best_page_rect: Option<Rect> = None;
        for &p in &pages_top_first {
            if fwui::read_u8(mem, p + 0x154) == Some(0) {
                continue;
            }
            if let Some(r) = get_global_rect(mem, self.base, p)
                && r.is_valid_stage()
                && best_page_rect.is_none_or(|b| r.area() > b.area())
            {
                best_page_rect = Some(r);
            }
        }
        let stage = resolve_stage(best_page_rect, ui_size);
        let stage_pt_opt = ptr_opt.and_then(|(px, py)| window_to_stage(px, py, out_w, out_h, stage));
        let mut scroll_info =
            find_active_scroll_container(mem, mem_ext, self.base, &pages_top_first, stage_pt_opt, stage);

        let wheel_notches = self.pending_wheel.swap(0, Ordering::AcqRel);
        if wheel_notches != 0 && self.wheel_scroll.load(Ordering::Acquire) {
            if let Some(info) = scroll_info {
                *self.scroll.drag.lock().unwrap_or_else(|e| e.into_inner()) = None;
                *self.scroll_owner.lock().unwrap_or_else(|e| e.into_inner()) =
                    Some((info.state, now + RECYCLER_OWNERSHIP_TAIL));
                let step = self.scroll_step.load(Ordering::Acquire).clamp(1, 8) as f32;
                let delta_y = (-wheel_notches as f32) * step * SCROLL_PX_PER_STEP;
                let new_target = {
                    let mut ss = self.scroll.smooth.lock().unwrap_or_else(|e| e.into_inner());
                    let (base_target, last_step) = match *ss {
                        Some(prev) if prev.state == info.state => (prev.target_y, prev.last_step),
                        _ => (info.scroll_y, now - SCROLL_STEP_MIN_INTERVAL),
                    };
                    let target_y = (base_target + delta_y).clamp(0.0, info.max_scroll);
                    *ss = Some(SmoothScrollState {
                        state: info.state,
                        target_y,
                        current_y: info.scroll_y,
                        last_step,
                    });
                    target_y
                };
                if let Some(ptr) = ptr_opt {
                    *self.scroll.hover_lock.lock().unwrap_or_else(|e| e.into_inner()) =
                        Some(ScrollHoverLock {
                            until: now + Duration::from_millis(SCROLL_HOVER_LOCK_MS),
                            anchor_ptr: ptr,
                        });
                }
                let wj = self.wheel_jumps_logged.load(Ordering::Relaxed);
                if wj < 5
                    && self
                        .wheel_jumps_logged
                        .compare_exchange(wj, wj + 1, Ordering::Relaxed, Ordering::Relaxed)
                        .is_ok()
                {
                    self.host.log(
                        LogLevel::Info,
                        &format!(
                            "smooth_scroll #{}: notches={} cur={:.0} target={:.0}/{:.0} pos={}",
                            wj + 1,
                            wheel_notches,
                            info.scroll_y,
                            new_target,
                            info.max_scroll,
                            info.positive_axis
                        ),
                    );
                }
            } else {
                self.pulse
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .enqueue_wheel(wheel_notches, norm_hold, norm_gap);
            }
        }

        // Advance smooth wheel scroll interpolation on the active ScrollContainer, paced to
        // rendered frames (>= 8 ms) and clamped inside the currently materialized recycler pool.
        let mut is_smooth_scrolling = false;
        let mut smooth_target_y: Option<f32> = None;
        if let Some(info) = scroll_info.as_mut() {
            let step_req = {
                let mut ss = self.scroll.smooth.lock().unwrap_or_else(|e| e.into_inner());
                match ss.as_mut() {
                    Some(s) if s.state == info.state => {
                        smooth_target_y = Some(s.target_y);
                        let elapsed = now.duration_since(s.last_step);
                        if elapsed < SCROLL_STEP_MIN_INTERVAL {
                            is_smooth_scrolling = true;
                            None
                        } else {
                            let dt = elapsed.as_secs_f32();
                            s.last_step = now;
                            let (raw_next, mut done) = step_smooth_scroll(s.current_y, s.target_y, dt);
                            let next_y = if let Some(r) = info.recycler {
                                clamp_scroll_to_recycler_pool(
                                    info.scroll_y,
                                    raw_next,
                                    info.view_h,
                                    info.content_h,
                                    info.max_scroll,
                                    r,
                                )
                            } else {
                                raw_next
                            };
                            if (s.target_y - next_y).abs() > 1.0 {
                                done = false;
                            }
                            s.current_y = next_y;
                            if done {
                                *ss = None;
                            } else {
                                is_smooth_scrolling = true;
                            }
                            Some(next_y)
                        }
                    }
                    Some(_) => {
                        *ss = None;
                        None
                    }
                    None => None,
                }
            };
            if is_smooth_scrolling || step_req.is_some() {
                *self.scroll_owner.lock().unwrap_or_else(|e| e.into_inner()) =
                    Some((info.state, now + RECYCLER_OWNERSHIP_TAIL));
            }
            if let Some(next_y) = step_req
                && (next_y - info.scroll_y).abs() >= 0.5
            {
                let _ = set_scroll_y(mem, self.base, *info, next_y);
                info.scroll_y = next_y;
            }
            self.sync_virtual_recycler(mem, *info, smooth_target_y, now);
        } else {
            *self.scroll.smooth.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }

        let Some((px, py)) = ptr_opt else {
            let count = self.probes_logged.load(Ordering::Relaxed);
            if count == 0
                && self
                    .probes_logged
                    .compare_exchange(0, 1, Ordering::Relaxed, Ordering::Relaxed)
                    .is_ok()
            {
                let top = pages_top_first[0];
                let top_id = fwui::read_u64(mem, top + 0x80).unwrap_or(0);
                let top_vis = fwui::read_u8(mem, top + 0x154);
                let top_rect = get_global_rect(mem, self.base, top);
                let fc = read_fc_types(mem, self.base);
                self.host.log(
                    LogLevel::Info,
                    &format!(
                        "probe #1: ptr=None out=({},{}) fc_types=({:#x},{:#x}) pages={} top=({:#x}, id={:#x}, vis={:?}, rect={:?})",
                        out_w_u, out_h_u, fc.0, fc.1, pages_top_first.len(), top, top_id, top_vis, top_rect
                    ),
                );
            }
            let (rel2, press2) = self
                .pulse
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .step(now);
            self.apply_pulse_edges(rel2, press2);
            return;
        };

        // Compute interactive right-edge scrollbar geometry & handle click/drag on it.
        let mut sb_geom = scroll_info.and_then(|info| {
            let vp_win = stage_rect_to_window(info.viewport_rect, out_w, out_h, stage)?;
            compute_scrollbar_geom(
                vp_win,
                info.scroll_y,
                info.max_scroll,
                info.view_h,
                info.content_h,
                u,
            )
        });
        let hovering_scrollbar = sb_geom.is_some_and(|g| g.hit.contains(px, py));

        if left_down
            && hovering_scrollbar
            && let (Some(info), Some(geom)) = (scroll_info.as_mut(), sb_geom)
        {
            self.scroll.press(geom, *info, px, py, now);
            *self.scroll_owner.lock().unwrap_or_else(|e| e.into_inner()) =
                Some((info.state, now + RECYCLER_OWNERSHIP_TAIL));
            *self.scroll.hover_lock.lock().unwrap_or_else(|e| e.into_inner()) =
                Some(ScrollHoverLock {
                    until: now + Duration::from_millis(SCROLL_HOVER_LOCK_MS),
                    anchor_ptr: (px, py),
                });
            left_down = false;
        }

        let mut dragging_scrollbar = false;
        if self.left_held.load(Ordering::Acquire) {
            let drag_due = {
                let mut guard = self.scroll.drag.lock().unwrap_or_else(|e| e.into_inner());
                match guard.as_mut() {
                    Some(bd) if scroll_info.is_some_and(|i| i.state == bd.state) => {
                        dragging_scrollbar = true;
                        let elapsed = now.duration_since(bd.last_step);
                        if elapsed >= SCROLL_STEP_MIN_INTERVAL {
                            bd.last_step = now;
                            Some((bd.grab_offset_y, elapsed.as_secs_f32()))
                        } else {
                            None
                        }
                    }
                    _ => None,
                }
            };
            if let (Some((grab_offset_y, dt)), Some(info), Some(geom)) =
                (drag_due, scroll_info.as_mut(), sb_geom)
            {
                *self.scroll.smooth.lock().unwrap_or_else(|e| e.into_inner()) = None;
                *self.scroll_owner.lock().unwrap_or_else(|e| e.into_inner()) =
                    Some((info.state, now + RECYCLER_OWNERSHIP_TAIL));
                let target_y =
                    scrollbar_drag_to_scroll_y(geom, py, grab_offset_y, info.max_scroll);
                let (raw_stepped, _) =
                    step_capped_scroll(info.scroll_y, target_y, dt);
                let stepped_y = if let Some(r) = info.recycler {
                    clamp_scroll_to_recycler_pool(
                        info.scroll_y,
                        raw_stepped,
                        info.view_h,
                        info.content_h,
                        info.max_scroll,
                        r,
                    )
                } else {
                    raw_stepped
                };
                if (stepped_y - info.scroll_y).abs() >= 0.5 {
                    let _ = set_scroll_y(mem, self.base, *info, stepped_y);
                    info.scroll_y = stepped_y;
                }
                self.sync_virtual_recycler(mem, *info, Some(target_y), now);
                if let Some(vp_win) = stage_rect_to_window(info.viewport_rect, out_w, out_h, stage) {
                    sb_geom = compute_scrollbar_geom(
                        vp_win,
                        info.scroll_y,
                        info.max_scroll,
                        info.view_h,
                        info.content_h,
                        u,
                    );
                }
                *self.scroll.hover_lock.lock().unwrap_or_else(|e| e.into_inner()) =
                    Some(ScrollHoverLock {
                        until: now + Duration::from_millis(SCROLL_HOVER_LOCK_MS),
                        anchor_ptr: (px, py),
                    });
            }
        }
        if left_up || !self.left_held.load(Ordering::Acquire) {
            let was_dragging = self.scroll
                .drag
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take()
                .is_some();
            if was_dragging {
                *self.scroll.hover_lock.lock().unwrap_or_else(|e| e.into_inner()) =
                    Some(ScrollHoverLock {
                        until: now + Duration::from_millis(280),
                        anchor_ptr: (px, py),
                    });
            }
        }

        let sb_overlay = sb_geom.map(|geom| ScrollbarOverlay {
            geom,
            hovered: hovering_scrollbar,
            dragging: dragging_scrollbar,
        });
        {
            let mut dbg = self.debug.lock().unwrap_or_else(|e| e.into_inner());
            dbg.active = true;
            dbg.scrollbar = sb_overlay;
        }

        // Handle active horizontal drag on Settings sliders / steppers.
        if !dragging_scrollbar && self.left_held.load(Ordering::Acquire) {
            let mut steps: i32 = 0;
            {
                let mut drag = self.drag.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(d) = drag.as_mut() {
                    let mut dx = px - d.anchor_x;
                    while dx >= DRAG_STEP_PX {
                        steps += 1;
                        d.anchor_x += DRAG_STEP_PX;
                        dx -= DRAG_STEP_PX;
                        d.did_drag = true;
                    }
                    while dx <= -DRAG_STEP_PX {
                        steps -= 1;
                        d.anchor_x -= DRAG_STEP_PX;
                        dx += DRAG_STEP_PX;
                        d.did_drag = true;
                    }
                }
            }
            if steps != 0 {
                let pause_dt = read_f32(mem, self.base + DT_PAUSE_RVA);
                let (hold, gap) = adaptive_drag_timing(pause_dt);
                let (vk, count) = if steps > 0 {
                    (VK_RIGHT, (steps as usize).min(MAX_QUEUED_DRAG_STEPS))
                } else {
                    (VK_LEFT, ((-steps) as usize).min(MAX_QUEUED_DRAG_STEPS))
                };
                let mut p = self.pulse.lock().unwrap_or_else(|e| e.into_inner());
                for _ in 0..count {
                    p.enqueue_drag_step(vk, hold, gap);
                }
            }
        }

        // Handle LMB release on Settings control rows (click zones when not dragged).
        if left_up {
            let finished = self.drag.lock().unwrap_or_else(|e| e.into_inner()).take();
            if let Some(d) = finished {
                if d.did_drag {
                    self.pulse
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .clear_pending_drag();
                } else {
                    let vk = if d.rel_x >= 0.45 && d.rel_x < 0.74 {
                        VK_LEFT
                    } else if d.rel_x >= 0.74 {
                        VK_RIGHT
                    } else {
                        VK_RETURN
                    };
                    self.pulse
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .enqueue_key_timed(vk, norm_hold, norm_gap);
                }
            }
        }

        let moved = {
            let mut last = self.last_ptr.lock().unwrap_or_else(|e| e.into_inner());
            let d = (px - last.0).abs() + (py - last.1).abs();
            if left_down {
                *last = (px, py);
                *self.last_hit_test.lock().unwrap_or_else(|e| e.into_inner()) = Some(now);
                true
            } else if d >= MOVE_EPSILON_PX {
                let mut last_ht = self.last_hit_test.lock().unwrap_or_else(|e| e.into_inner());
                let due = last_ht.is_none_or(|t| now.duration_since(t) >= HOVER_POLL_INTERVAL);
                if due {
                    *last = (px, py);
                    *last_ht = Some(now);
                    true
                } else {
                    false
                }
            } else {
                false
            }
        };

        let suppress_hover = {
            let mut lock = self.scroll.hover_lock.lock().unwrap_or_else(|e| e.into_inner());
            should_suppress_hover_focus(
                now,
                (px, py),
                &mut lock,
                dragging_scrollbar,
                hovering_scrollbar,
                is_smooth_scrolling,
            )
        };

        if moved && !dragging_scrollbar {
            let scroll_clip = scroll_info.map(|si| (si.scroll_node, si.viewport_rect));
            if let Some((sx, sy)) = stage_pt_opt {
                let (hit, stats) = if hovering_scrollbar {
                    (None, fwui::HitStats::default())
                } else {
                    hit_test_pages(mem, self.base, &pages_top_first, sx, sy, stage, scroll_clip)
                };
                let prev_hovered = *self.last_hovered.lock().unwrap_or_else(|e| e.into_inner());
                *self.last_hovered.lock().unwrap_or_else(|e| e.into_inner()) = hit;

                let pcount = self.probes_logged.load(Ordering::Relaxed);
                if pcount < 5
                    && self
                        .probes_logged
                        .compare_exchange(
                            pcount,
                            pcount + 1,
                            Ordering::Relaxed,
                            Ordering::Relaxed,
                        )
                        .is_ok()
                {
                    let top = pages_top_first[0];
                    let top_id = fwui::read_u64(mem, top + 0x80).unwrap_or(0);
                    let top_vis = fwui::read_u8(mem, top + 0x154);
                    let top_rect = get_global_rect(mem, self.base, top);
                    let fc = read_fc_types(mem, self.base);
                    self.host.log(
                        LogLevel::Info,
                        &format!(
                            "probe #{}: ptr=Some(({:.0},{:.0})) out=({},{}) ui_size={:?} stage={:?} stage_pt=({:.0},{:.0}) fc_types=({:#x},{:#x}) pages={} top=({:#x}, id={:#x}, vis={:?}, rect={:?}) visited={} fcs={} focusable={} rects_ok={} sample={:?} sample2={:?} hit={:?}",
                            pcount + 1,
                            px,
                            py,
                            out_w_u,
                            out_h_u,
                            ui_size,
                            stage,
                            sx,
                            sy,
                            fc.0,
                            fc.1,
                            pages_top_first.len(),
                            top,
                            top_id,
                            top_vis,
                            top_rect,
                            stats.visited,
                            stats.fcs_found,
                            stats.focusable,
                            stats.rects_ok,
                            stats.sample_raw,
                            stats.sample_raw2,
                            hit.map(|h| h.node),
                        ),
                    );
                }

                let mut highlight_rect =
                    hit.and_then(|h| stage_rect_to_window(h.rect, out_w, out_h, stage));
                let mut focus_ok = false;

                if let Some(h) = hit {
                    let focused_now = get_focused_node(mem, self.base, h.fc, h.kind);
                    let already_focused = focused_now == Some(h.node);

                    let click_in_flight = self.left_held.load(Ordering::Acquire) || accept_pending;
                    if !click_in_flight
                        && !suppress_hover
                        && self.hover_focus.load(Ordering::Acquire)
                        && !already_focused
                        && prev_hovered.map(|p| p.node) != Some(h.node)
                    {
                        focus_ok = focus_chain_and_node(mem, self.base, h);
                    }

                        if left_down {
                            if h.page_id == PAUSE_PAGE_ID {
                                *self
                                    .last_pause_click
                                    .lock()
                                    .unwrap_or_else(|e| e.into_inner()) = Some(now);
                                self.arm_transition_trace(now);
                            }
                            if !already_focused {
                            focus_ok = focus_chain_and_node(mem, self.base, h);
                        }
                        let is_wide_row = is_settings_control(h);
                        let rel_x = ((sx - h.rect.x) / h.rect.w.max(1.0)).clamp(0.0, 1.0);
                        if is_wide_row {
                            let rc = self.row_clicks_logged.load(Ordering::Relaxed);
                            if rc < 5
                                && self
                                    .row_clicks_logged
                                    .compare_exchange(
                                        rc,
                                        rc + 1,
                                        Ordering::Relaxed,
                                        Ordering::Relaxed,
                                    )
                                    .is_ok()
                            {
                                self.host.log(
                                    LogLevel::Info,
                                    &format!(
                                        "row_click #{}: node={:#x} id={:#x} kind={:?} rect=({:.0},{:.0},{:.0}x{:.0}) rel_x={:.2} has_accept={}",
                                        rc + 1,
                                        h.node,
                                        h.page_id,
                                        h.row_kind,
                                        h.rect.x,
                                        h.rect.y,
                                        h.rect.w,
                                        h.rect.h,
                                        rel_x,
                                        h.has_accept
                                    ),
                                );
                            }
                        }

                        if is_wide_row && h.row_kind == RowKind::SliderOrStepper {
                            *self.drag.lock().unwrap_or_else(|e| e.into_inner()) =
                                Some(DragState {
                                    node: h.node,
                                    anchor_x: px,
                                    did_drag: false,
                                    rel_x,
                                });
                        } else if already_focused {
                            self.pulse
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .enqueue_key_timed(VK_RETURN, norm_hold, norm_gap);
                        } else if focus_ok {
                            let due = now + focus_settle_delay(pause_dt);
                            self.pulse
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .pending_accept = Some((due, VK_RETURN));
                        }
                    }

                    let count = self.hits_logged.load(Ordering::Relaxed);
                    if count < 5
                        && prev_hovered.map(|p| p.node) != Some(h.node)
                        && self
                            .hits_logged
                            .compare_exchange(
                                count,
                                count + 1,
                                Ordering::Relaxed,
                                Ordering::Relaxed,
                            )
                            .is_ok()
                    {
                        self.host.log(
                            LogLevel::Info,
                            &format!(
                                "hit #{}: page={:#x} id={:#x} node={:#x} kind={:?} accept={} stage=({:.0}x{:.0}) ptr=({:.0},{:.0})->({:.0},{:.0}) rect=({:.0},{:.0},{:.0}x{:.0}) focus_ok={}",
                                count + 1,
                                h.page,
                                h.page_id,
                                h.node,
                                h.kind,
                                h.has_accept,
                                stage.w,
                                stage.h,
                                px,
                                py,
                                sx,
                                sy,
                                h.rect.x,
                                h.rect.y,
                                h.rect.w,
                                h.rect.h,
                                focus_ok
                            ),
                        );
                    }
                } else {
                    let want_tab = left_down
                        || (self.hover_highlight.load(Ordering::Acquire) && sy < stage.h * 0.25);
                    let tab_hit = if want_tab && sy < stage.h * 0.25 {
                        find_tab_bar_hit(mem, self.base, &pages_top_first, sx, sy, stage)
                    } else {
                        None
                    };
                    if let Some(th) = tab_hit {
                        highlight_rect = stage_rect_to_window(th.rect(), out_w, out_h, stage);
                    }
                    if left_down {
                        if let Some(th) = tab_hit {
                            let vm = self.last_settings_vm.load(Ordering::Acquire);
                            let settings_open = pages_top_first
                                .iter()
                                .any(|&p| fwui::read_u64(mem, p + 0x80) == Some(SETTINGS_PAGE_ID));
                            let cur = if vm >= 0x10000 {
                                read_u32(mem, vm + SETTINGS_VM_TAB_IDX_OFF)
                            } else {
                                None
                            };
                            let mut direct_ok = false;
                            match th {
                                TabHit::Prev { .. } => {
                                    if settings_open
                                        && vm >= 0x10000
                                        && let Some(c) = cur
                                        && c > 0
                                    {
                                        direct_ok = select_settings_tab(
                                            mem,
                                            self.base,
                                            vm,
                                            (c - 1) as usize,
                                        );
                                    }
                                    if !direct_ok {
                                        self.pulse
                                            .lock()
                                            .unwrap_or_else(|e| e.into_inner())
                                            .enqueue_tab_jump(VK_Q, 1, norm_hold, norm_gap);
                                    }
                                }
                                TabHit::Next { .. } => {
                                    if settings_open
                                        && vm >= 0x10000
                                        && let Some(c) = cur
                                    {
                                        direct_ok = select_settings_tab(
                                            mem,
                                            self.base,
                                            vm,
                                            (c + 1) as usize,
                                        );
                                    }
                                    if !direct_ok {
                                        self.pulse
                                            .lock()
                                            .unwrap_or_else(|e| e.into_inner())
                                            .enqueue_tab_jump(VK_E, 1, norm_hold, norm_gap);
                                    }
                                }
                                TabHit::Index { index, count, .. } => {
                                    if settings_open && vm >= 0x10000 {
                                        direct_ok = select_settings_tab(mem, self.base, vm, index);
                                    }
                                    if !direct_ok {
                                        let mut p =
                                            self.pulse.lock().unwrap_or_else(|e| e.into_inner());
                                        if let Some(c) = cur
                                            && (c as usize) < count
                                        {
                                            let ci = c as usize;
                                            if index > ci {
                                                p.enqueue_tab_jump(
                                                    VK_E,
                                                    (index - ci).min(12),
                                                    norm_hold,
                                                    norm_gap,
                                                );
                                            } else if index < ci {
                                                p.enqueue_tab_jump(
                                                    VK_Q,
                                                    (ci - index).min(12),
                                                    norm_hold,
                                                    norm_gap,
                                                );
                                            }
                                        } else if index * 2 < count {
                                            p.enqueue_tab_jump(VK_Q, 1, norm_hold, norm_gap);
                                        } else {
                                            p.enqueue_tab_jump(VK_E, 1, norm_hold, norm_gap);
                                        }
                                    }
                                }
                            }
                            if direct_ok {
                                *self.scroll.smooth.lock().unwrap_or_else(|e| e.into_inner()) = None;
                                *self.scroll.drag.lock().unwrap_or_else(|e| e.into_inner()) = None;
                                *self
                                    .pending_recycler_shift
                                    .lock()
                                    .unwrap_or_else(|e| e.into_inner()) = None;
                            }
                            let tc = self.tab_hits_logged.load(Ordering::Relaxed);
                            if tc < 5
                                && self
                                    .tab_hits_logged
                                    .compare_exchange(
                                        tc,
                                        tc + 1,
                                        Ordering::Relaxed,
                                        Ordering::Relaxed,
                                    )
                                    .is_ok()
                            {
                                self.host.log(
                                    LogLevel::Info,
                                    &format!(
                                        "tab_hit #{}: hit={:?} cur={:?} vm={:#x} direct={}",
                                        tc + 1,
                                        th,
                                        cur,
                                        vm,
                                        direct_ok
                                    ),
                                );
                            }
                        } else {
                            let count = self.misses_logged.load(Ordering::Relaxed);
                            if count < 3
                                && self
                                    .misses_logged
                                    .compare_exchange(
                                        count,
                                        count + 1,
                                        Ordering::Relaxed,
                                        Ordering::Relaxed,
                                    )
                                    .is_ok()
                            {
                                self.host.log(
                                    LogLevel::Info,
                                    &format!(
                                        "miss #{}: pages={} top_page={:#x} best_page_rect={:?} ui_size={:?} out=({:.0},{:.0}) stage=({:.0},{:.0},{:.0}x{:.0}) ptr=({:.0},{:.0}) stage_pt=({:.0},{:.0}) visited={} fcs={} focusable={} rects_ok={} sample={:?} sample2={:?}",
                                        count + 1,
                                        pages_top_first.len(),
                                        pages_top_first[0],
                                        best_page_rect,
                                        ui_size,
                                        out_w,
                                        out_h,
                                        stage.x,
                                        stage.y,
                                        stage.w,
                                        stage.h,
                                        px,
                                        py,
                                        sx,
                                        sy,
                                        stats.visited,
                                        stats.fcs_found,
                                        stats.focusable,
                                        stats.rects_ok,
                                        stats.sample_raw,
                                        stats.sample_raw2
                                    ),
                                );
                            }
                        }
                    }
                }

                *self.debug.lock().unwrap_or_else(|e| e.into_inner()) = DebugSnapshot {
                    active: true,
                    ptr: (px, py),
                    stage,
                    stage_pt: (sx, sy),
                    hit_node: hit.map_or(0, |h| h.node),
                    hit_page_id: hit.map_or(0, |h| h.page_id),
                    hit_win_rect: highlight_rect,
                    scrollbar: sb_overlay,
                    pages: pages_top_first.len(),
                };
            }
        }

        // Start any newly queued key immediately on the same frame.
        let (rel2, press2) = self
            .pulse
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .step(now);
        self.apply_pulse_edges(rel2, press2);
    }
}

unsafe extern "C" fn on_viui_ready(user: usize, _: Utf8, _: Utf8) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: the subscription is removed before the state is dropped.
        if let Some(state) = unsafe { (user as *const MenuMouseMod).as_ref() } {
            state.query_focus();
        }
    }));
}

unsafe extern "C" fn on_viui_focus(user: usize, _: Utf8, payload: Utf8) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: state outlives the subscription and the host lends the payload.
        if let Some(state) = unsafe { (user as *const MenuMouseMod).as_ref() }
            && let Some(captured) = unsafe { viui::captured(payload) }
        {
            state.change_focus(captured);
        }
    }));
}

impl NativeMod for MenuMouse {
    const HAS_OVERLAY: bool = true;
    const HAS_MOUSE_LISTENER: bool = true;

    fn init(host: Host) -> Result<Self, String> {
        let base = host.title_base();
        if base == 0 {
            return Err("title base address unavailable".to_owned());
        }
        host.log(
            LogLevel::Info,
            concat!(
                "menu-mouse v",
                env!("CARGO_PKG_VERSION"),
                " initialized (F8 toggles on/off)"
            ),
        );
        let state = Arc::new(MenuMouseMod {
            focus: Focus::default(),
            host,
            base,
            enabled_cfg: AtomicU32::new(0),
            enabled: AtomicBool::new(true),
            hover_focus: AtomicBool::new(true),
            right_click_back: AtomicBool::new(true),
            wheel_scroll: AtomicBool::new(true),
            hover_highlight: AtomicBool::new(false),
            debug_overlay: AtomicBool::new(false),
            instant_anims: AtomicBool::new(true),
            scroll_step: AtomicU32::new(DEFAULT_SCROLL_STEP),
            pending_wheel: AtomicI32::new(0),
            anim_speed_bits: AtomicU32::new(DEFAULT_ANIM_SPEED.to_bits()),
            menu_active: AtomicBool::new(false),
            anim_boost_active: AtomicBool::new(false),
            pause_attached: AtomicBool::new(false),
            cursor_shown: AtomicBool::new(false),
            left_held: AtomicBool::new(false),
            prev_buttons: AtomicU8::new(0),
            last_settings_vm: AtomicUsize::new(0),
            in_sf_pre_advance: AtomicBool::new(false),
            in_fwui_update: AtomicBool::new(false),
            sf_adv_calls: AtomicU32::new(0),
            sf_boosted_calls: AtomicU32::new(0),
            fwui_anim_calls: AtomicU32::new(0),
            fwui_anim_drains: AtomicU32::new(0),
            track_dur_cuts: AtomicU32::new(0),
            ui_fade_cuts: AtomicU32::new(0),
            screen_fade_cuts: AtomicU32::new(0),
            fade300_cuts: AtomicU32::new(0),
            sf_last_dt_bits: AtomicU32::new(0),
            fwui_mgr_calls: AtomicU32::new(0),
            fwui_last_dt_bits: AtomicU32::new(0),
            fwui_max_dt_bits: AtomicU32::new(0),
            attaches_logged: AtomicU32::new(0),
            hits_logged: AtomicU32::new(0),
            misses_logged: AtomicU32::new(0),
            probes_logged: AtomicU32::new(0),
            clicks_logged: AtomicU32::new(0),
            tab_hits_logged: AtomicU32::new(0),
            row_clicks_logged: AtomicU32::new(0),
            wheel_jumps_logged: AtomicU32::new(0),
            anim_diag_logged: AtomicU32::new(0),
            attached_pages: Mutex::new(Vec::with_capacity(8)),
            menu_grace_until: Mutex::new(None),
            last_ptr: Mutex::new((-1.0, -1.0)),
            last_hit_test: Mutex::new(None),
            last_hovered: Mutex::new(None),
            drag: Mutex::new(None),
            scroll: ScrollInteraction::default(),
            pending_recycler_shift: Mutex::new(None),
            scroll_owner: Mutex::new(None),
            recycler_syncs_logged: AtomicU32::new(0),
            apply_shifts_logged: AtomicU32::new(0),
            last_pause_click: Mutex::new(None),
            timings_logged: AtomicU32::new(0),
            trace_active: AtomicBool::new(false),
            trans_trace: Mutex::new(TransitionTrace::default()),
            pinned_stream_groups: Mutex::new(Vec::with_capacity(16)),
            stream_pins_logged: AtomicU32::new(0),
            pulse: Mutex::new(PulseState::default()),
            anim_window: Mutex::new(None),
            debug: Mutex::new(DebugSnapshot::default()),
        });
        let user = Arc::as_ptr(&state) as usize;
        let events = host.events();
        let subscriptions = Mutex::new([
            events.subscribe("viui:focus_changed", on_viui_focus, user),
            events.subscribe("viui:ready", on_viui_ready, user),
        ]);
        let instance = Self { state, subscriptions };
        instance.query_focus();
        Ok(instance)
    }

    fn register(&self, host: Host) -> Result<(), String> {
        let user = Arc::as_ptr(&self.state) as usize;
        let cfg = host.config();

        let en_id = cfg
            .register_bool(
                "enabled",
                "Enabled",
                "Enable native point-and-click cursor in menus.",
                true,
                Some(on_enabled_change),
                user,
            )
            .ok_or_else(|| "failed to register 'enabled'".to_owned())?;
        self.enabled_cfg.store(en_id, Ordering::Release);
        self.enabled.store(cfg.get_bool(en_id), Ordering::Release);

        let hf_id = cfg
            .register_bool(
                "hover_focus",
                "Hover focus",
                "Focus menu items automatically when hovering over them.",
                true,
                Some(on_hover_focus_change),
                user,
            )
            .ok_or_else(|| "failed to register 'hover_focus'".to_owned())?;
        self.hover_focus.store(cfg.get_bool(hf_id), Ordering::Release);

        let rcb_id = cfg
            .register_bool(
                "right_click_back",
                "Right click back",
                "Right click sends Backspace to go back in menus.",
                true,
                Some(on_right_click_back_change),
                user,
            )
            .ok_or_else(|| "failed to register 'right_click_back'".to_owned())?;
        self.right_click_back
            .store(cfg.get_bool(rcb_id), Ordering::Release);

        let ws_id = cfg
            .register_bool(
                "wheel_scroll",
                "Wheel scroll",
                "Allow scroll wheel to scroll lists inside menus.",
                true,
                Some(on_wheel_scroll_change),
                user,
            )
            .ok_or_else(|| "failed to register 'wheel_scroll'".to_owned())?;
        self.wheel_scroll.store(cfg.get_bool(ws_id), Ordering::Release);

        let hh_id = cfg
            .register_bool(
                "hover_highlight",
                "Hover highlight",
                "Draw a subtle outline around the hovered menu element.",
                false,
                Some(on_hover_highlight_change),
                user,
            )
            .ok_or_else(|| "failed to register 'hover_highlight'".to_owned())?;
        self.hover_highlight
            .store(cfg.get_bool(hh_id), Ordering::Release);

        let dbg_id = cfg
            .register_bool(
                "debug_overlay",
                "Debug overlay",
                "Show cursor, stage coordinates, and hit node info while a menu is open.",
                false,
                Some(on_debug_overlay_change),
                user,
            )
            .ok_or_else(|| "failed to register 'debug_overlay'".to_owned())?;
        self.debug_overlay
            .store(cfg.get_bool(dbg_id), Ordering::Release);

        let instant_id = cfg
            .register_bool(
                "instant_anims",
                "Instant menu animations",
                "Skips menu fade, slide, and page transitions (e.g. Pause -> Settings) in one frame.",
                true,
                Some(on_instant_anims_change),
                user,
            )
            .ok_or_else(|| "failed to register 'instant_anims'".to_owned())?;
        self.instant_anims
            .store(cfg.get_bool(instant_id), Ordering::Release);

        let step_id = cfg
            .register_int(
                "scroll_step",
                "Scroll wheel speed",
                "Smooth scroll distance per wheel notch (1 = gentle, 2 = balanced, 8 = fast).",
                i64::from(DEFAULT_SCROLL_STEP),
                1,
                8,
                1,
                Some(on_scroll_step_change),
                user,
            )
            .ok_or_else(|| "failed to register 'scroll_step'".to_owned())?;
        let step_val = cfg.get_int(step_id).clamp(1, 8) as u32;
        self.scroll_step.store(step_val, Ordering::Release);

        let speed_id = cfg
            .register_float(
                "anim_speed",
                "Menu animation speed",
                "Speeds up fwui & Scaleform transitions when Instant menu animations is Off (1.0 = stock).",
                f64::from(DEFAULT_ANIM_SPEED),
                1.0,
                f64::from(MAX_ANIM_SPEED),
                0.25,
                Some(on_anim_speed_change),
                user,
            )
            .ok_or_else(|| "failed to register 'anim_speed'".to_owned())?;
        let speed_val = (cfg.get_float(speed_id) as f32).clamp(1.0, MAX_ANIM_SPEED);
        self.anim_speed_bits
            .store(speed_val.to_bits(), Ordering::Release);

        host.actions()
            .action("toggle_menu_mouse", "Toggle Menu Mouse")
            .description("Turns the native menu mouse cursor on or off.")
            .default_key(KeyChord::new(VK_F8, 0))
            .on_trigger(on_toggle_action, user)
            .ok_or_else(|| "failed to register 'toggle_menu_mouse' action".to_owned())?;

        // Stage pre-boot entry hooks (coexists cleanly with pengvin_menu's hooks).
        let hooks = host.hooks();
        // SAFETY: verified RVAs and prologues for title build 1.0.2.1; `user` stays pinned until shutdown.
        unsafe {
            if !hooks.stage_entry(
                self.base + FN_PAGE_ON_ATTACH_RVA,
                PROLOGUE_PAGE_ON_ATTACH,
                Some(hk_page_on_attach_before),
                None,
                user,
                None,
            ) {
                return Err("failed to stage fwuiPage::OnAttachToTree hook".to_owned());
            }
            if !hooks.stage_entry(
                self.base + FN_PAGE_ON_DETACH_RVA,
                PROLOGUE_PAGE_ON_DETACH,
                Some(hk_page_on_detach_before),
                None,
                user,
                None,
            ) {
                return Err("failed to stage fwuiPage::OnDetachFromTree hook".to_owned());
            }
            if !hooks.stage_entry(
                self.base + FN_FWUI_UPDATE_RVA,
                PROLOGUE_FWUI_UPDATE,
                None,
                Some(hk_fwui_update_after),
                user,
                None,
            ) {
                return Err("failed to stage fwui update hook".to_owned());
            }
            let mut staged = 3usize;
            if hooks.stage_entry(
                self.base + FN_SELECT_TAB_RVA,
                PROLOGUE_SELECT_TAB,
                Some(hk_select_tab_before),
                None,
                user,
                None,
            ) {
                staged += 1;
            } else {
                host.log(
                    LogLevel::Warn,
                    "optional SettingsVM::SelectTab hook skipped (prologue mismatch or collision)",
                );
            }
            if hooks.stage_entry(
                self.base + FN_SCALEFORM_ADVANCE_RVA,
                PROLOGUE_SCALEFORM_ADVANCE,
                Some(hk_scaleform_advance_before),
                None,
                user,
                None,
            ) {
                staged += 1;
            } else {
                host.log(
                    LogLevel::Warn,
                    "optional Scaleform::Advance speed hook skipped (prologue mismatch or collision)",
                );
            }
            if hooks.stage_entry(
                self.base + FN_FWUI_MGR_UPDATE_RVA,
                PROLOGUE_FWUI_MGR_UPDATE,
                Some(hk_fwui_mgr_update_before),
                None,
                user,
                None,
            ) {
                staged += 1;
            } else {
                host.log(
                    LogLevel::Warn,
                    "optional fwuiManager::Update speed hook skipped (prologue mismatch or collision)",
                );
            }
            if hooks.stage_entry(
                self.base + FN_FWUI_ANIM_UPDATE_RVA,
                PROLOGUE_FWUI_ANIM_UPDATE,
                Some(hk_fwui_anim_update_before),
                Some(hk_fwui_anim_update_after),
                user,
                None,
            ) {
                staged += 1;
            } else {
                host.log(
                    LogLevel::Warn,
                    "optional fwui::Animation::Update speed hook skipped (prologue mismatch or collision)",
                );
            }
            if hooks.stage_entry(
                self.base + FN_TRACK_GET_DURATION_RVA,
                PROLOGUE_TRACK_GET_DURATION,
                Some(hk_track_get_duration_before),
                Some(hk_track_get_duration_after),
                user,
                None,
            ) {
                staged += 1;
            } else {
                host.log(
                    LogLevel::Warn,
                    "optional Track::GetDuration speed hook skipped (prologue mismatch or collision)",
                );
            }
            if hooks.stage_entry(
                self.base + FN_UI_FADE_START_RVA,
                PROLOGUE_UI_FADE_START,
                Some(hk_ui_fade_start_before),
                None,
                user,
                None,
            ) {
                staged += 1;
            } else {
                host.log(
                    LogLevel::Warn,
                    "optional UIFade::Start speed hook skipped (prologue mismatch or collision)",
                );
            }
            if hooks.stage_entry(
                self.base + FN_SCREEN_FADE_CORE_RVA,
                PROLOGUE_SCREEN_FADE_CORE,
                Some(hk_screen_fade_core_before),
                None,
                user,
                None,
            ) {
                staged += 1;
            } else {
                host.log(
                    LogLevel::Warn,
                    "optional ScreenFadeCore speed hook skipped (prologue mismatch or collision)",
                );
            }
            if hooks.stage_entry(
                self.base + FN_FADE300_UPDATE_RVA,
                PROLOGUE_FADE300_UPDATE,
                Some(hk_fade300_update_before),
                None,
                user,
                None,
            ) {
                staged += 1;
            } else {
                host.log(
                    LogLevel::Warn,
                    "optional UI300msFade speed hook skipped (prologue mismatch or collision)",
                );
            }
            if hooks.stage_entry(
                self.base + FN_UIFLOW_FADE_DUR_MS_RVA,
                PROLOGUE_UIFLOW_FADE_DUR_MS,
                None,
                Some(hk_uiflow_fade_dur_after),
                user,
                None,
            ) {
                staged += 1;
            } else {
                host.log(
                    LogLevel::Warn,
                    "optional UIFlowFadeNode::GetDurationMs speed hook skipped (prologue mismatch or collision)",
                );
            }
            if hooks.stage_entry(
                self.base + FN_UIFLOW_UPDATE_TRANS_RVA,
                PROLOGUE_UIFLOW_UPDATE_TRANS,
                Some(hk_uiflow_trans_before),
                Some(hk_uiflow_trans_after),
                user,
                None,
            ) {
                staged += 1;
            } else {
                host.log(
                    LogLevel::Warn,
                    "optional UIFlow::UpdateTransition trace hook skipped (prologue mismatch or collision)",
                );
            }
            if hooks.stage_entry(
                self.base + FN_UIAPP_UPDATE_STREAMING_RVA,
                PROLOGUE_UIAPP_UPDATE_STREAMING,
                Some(hk_uiapp_stream_before),
                Some(hk_uiapp_stream_after),
                user,
                None,
            ) {
                staged += 1;
            } else {
                host.log(
                    LogLevel::Warn,
                    "optional UIApp::UpdateStreaming trace hook skipped (prologue mismatch or collision)",
                );
            }
            if hooks.stage_entry(
                self.base + FN_STREAM_GROUP_RELEASE_RVA,
                PROLOGUE_STREAM_GROUP_RELEASE,
                Some(hk_stream_group_release_before),
                Some(hk_stream_group_release_after),
                user,
                None,
            ) {
                staged += 1;
            } else {
                host.log(
                    LogLevel::Warn,
                    "optional UIFlowStreamingGroup::Release keep-warm hook skipped (prologue mismatch or collision)",
                );
            }
            if hooks.stage_entry(
                self.base + FN_STREAM_GROUP_DTOR_RVA,
                PROLOGUE_STREAM_GROUP_DTOR,
                Some(hk_stream_group_dtor_before),
                None,
                user,
                None,
            ) {
                staged += 1;
            } else {
                host.log(
                    LogLevel::Warn,
                    "optional UIFlowStreamingGroup::dtor cleanup hook skipped (prologue mismatch or collision)",
                );
            }
            if hooks.stage_entry(
                self.base + FN_RECYCLER_APPLY_SHIFT_RVA,
                PROLOGUE_RECYCLER_APPLY_SHIFT,
                Some(hk_recycler_apply_shift_before),
                Some(hk_recycler_apply_shift_after),
                user,
                None,
            ) {
                staged += 1;
            } else {
                host.log(
                    LogLevel::Warn,
                    "optional Recycler::ApplyWindowShift sync hook skipped (prologue mismatch or collision)",
                );
            }
            host.log(
                LogLevel::Info,
                &format!("menu-mouse staged {staged} hooks cleanly"),
            );
        }

        Ok(())
    }

    fn on_mouse(&self, buttons: u8, _dx: i32, _dy: i32, wheel: i32) -> bool {
        let Some(_focus) = self.focus.enter() else {
            // Track the physical baseline so a held button cannot become a fresh click.
            self.prev_buttons.store(buttons, Ordering::Release);
            return false;
        };
        let prev = self.prev_buttons.swap(buttons, Ordering::AcqRel);
        let active = self.menu_active.load(Ordering::Acquire);
        self.left_held.store(buttons & 1 != 0, Ordering::Release);

        let left_down = (buttons & 1 != 0) && (prev & 1 == 0);
        let left_up = (buttons & 1 == 0) && (prev & 1 != 0);
        let right_down = (buttons & 2 != 0) && (prev & 2 == 0);

        if left_down || right_down {
            let count = self.clicks_logged.load(Ordering::Relaxed);
            if count < 5
                && self
                    .clicks_logged
                    .compare_exchange(count, count + 1, Ordering::Relaxed, Ordering::Relaxed)
                    .is_ok()
            {
                self.host.log(
                    LogLevel::Info,
                    &format!("click #{}: btn={:#x} active={}", count + 1, buttons, active),
                );
            }
        }

        if !self.enabled.load(Ordering::Acquire) || !active {
            return false;
        }

        let back = right_down && self.right_click_back.load(Ordering::Acquire);
        let button_edge = left_down || left_up || back;
        if button_edge {
            let mut p = self.pulse.lock().unwrap_or_else(|e| e.into_inner());
            if left_down {
                p.left_down_edge = true;
            }
            if left_up {
                p.left_up_edge = true;
            }
            if back {
                p.right_down_edge = true;
            }
        }
        if wheel != 0 {
            return handle_wheel(self.wheel_scroll.load(Ordering::Acquire), &self.pending_wheel, wheel);
        }
        button_edge || buttons & 3 != 0
    }

    fn overlay(&self, surface: &Overlay) {
        let Some(_focus) = self.focus.enter() else { return };
        let show_hl = self.hover_highlight.load(Ordering::Acquire);
        let show_dbg = self.debug_overlay.load(Ordering::Acquire);
        let snap = *self.debug.lock().unwrap_or_else(|e| e.into_inner());
        if !snap.active {
            return;
        }
        if !show_hl && !show_dbg && snap.scrollbar.is_none() {
            return;
        }

        let u = (surface.height / 1440.0).clamp(0.65, 1.5);
        if let Some(sb) = snap.scrollbar
            && (sb.hovered || sb.dragging)
        {
            let t = sb.geom.track;
            let th = sb.geom.thumb;
            let rad = (t.w * 0.5).max(2.0);
            surface.rect(t.x, t.y, t.w, t.h, [0.04, 0.05, 0.08, 0.36], rad);
            let thumb_col = if sb.dragging {
                [0.24, 0.80, 1.0, 0.96]
            } else {
                [0.92, 0.96, 1.0, 0.85]
            };
            surface.rect(th.x, th.y, th.w, th.h, thumb_col, rad);
        }
        if show_hl
            && let Some(r) = snap.hit_win_rect
        {
            surface.outline(
                r.x,
                r.y,
                r.w,
                r.h,
                [0.24, 0.78, 1.0, 0.72],
                4.0 * u,
                1.8 * u,
            );
        }

        if show_dbg {
            let line1 = format!(
                "MENU MOUSE  pages={}  ptr=({:.0},{:.0})  stage=({:.0},{:.0} / {:.0}x{:.0})",
                snap.pages,
                snap.ptr.0,
                snap.ptr.1,
                snap.stage_pt.0,
                snap.stage_pt.1,
                snap.stage.w,
                snap.stage.h
            );
            let line2 = format!(
                "hit_node={:#x}  page_id={:#x}",
                snap.hit_node, snap.hit_page_id
            );
            let x = 20.0 * u;
            let y = 20.0 * u;
            let w = 520.0 * u;
            let h = 50.0 * u;
            surface.rect(x, y, w, h, [0.05, 0.06, 0.09, 0.85], 6.0 * u);
            surface.outline(x, y, w, h, [0.24, 0.78, 1.0, 0.55], 6.0 * u, 1.0 * u);
            surface.text(
                x + 12.0 * u,
                y + 8.0 * u,
                &line1,
                0.72 * u,
                [0.95, 0.97, 1.0, 1.0],
                0,
            );
            surface.text(
                x + 12.0 * u,
                y + 26.0 * u,
                &line2,
                0.70 * u,
                [0.55, 0.85, 1.0, 1.0],
                0,
            );
        }
    }

    fn shutdown(&self) {
        self.unsubscribe();
        self.hide_if_owned();
        self.release_active_key();
        self.host.log(LogLevel::Info, "menu-mouse stopped");
    }
}

unsafe extern "C" fn hk_page_on_attach_before(user: usize, regs: *mut Regs) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if user == 0 || regs.is_null() {
            return;
        }
        // SAFETY: `user` is pinned until after shutdown; `regs` is provided by host trampoline.
        let m = unsafe { &*(user as *const MenuMouseMod) };
        let page = unsafe { (*regs).rcx as usize };
        m.on_page_attach(page);
    }));
}

unsafe extern "C" fn hk_page_on_detach_before(user: usize, regs: *mut Regs) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if user == 0 || regs.is_null() {
            return;
        }
        let m = unsafe { &*(user as *const MenuMouseMod) };
        let page = unsafe { (*regs).rcx as usize };
        m.on_page_detach(page);
    }));
}

unsafe extern "C" fn hk_fwui_update_after(user: usize, _regs: *mut Regs) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if user == 0 {
            return;
        }
        let m = unsafe { &*(user as *const MenuMouseMod) };
        m.on_fwui_update();
    }));
}

unsafe extern "C" fn hk_select_tab_before(user: usize, regs: *mut Regs) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if user == 0 || regs.is_null() {
            return;
        }
        let m = unsafe { &*(user as *const MenuMouseMod) };
        let vm = unsafe { (*regs).rcx as usize };
        if vm >= 0x10000 {
            m.last_settings_vm.store(vm, Ordering::Release);
        }
    }));
}

unsafe extern "C" fn hk_scaleform_advance_before(user: usize, regs: *mut Regs) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if user == 0 || regs.is_null() {
            return;
        }
        let m = unsafe { &*(user as *const MenuMouseMod) };
        m.sf_adv_calls.fetch_add(1, Ordering::Relaxed);
        let dt = unsafe { (*regs).xmm_f32(1) };
        m.sf_last_dt_bits.store(dt.to_bits(), Ordering::Relaxed);
        if m.enabled.load(Ordering::Acquire)
            && m.anim_boost_active.load(Ordering::Acquire)
            && dt > 0.0
            && dt.is_finite()
        {
            if m.in_sf_pre_advance.swap(true, Ordering::AcqRel) {
                return;
            }
            let wrapper = unsafe { (*regs).rcx as usize };
            let mem = m.host.memory();
            let mem_ext = m.host.memory_ext();
            let boosted = if m.instant_anims.load(Ordering::Acquire) {
                advance_scaleform_movie(mem, mem_ext, wrapper, 2.0_f32, 12)
            } else {
                let speed = f32::from_bits(m.anim_speed_bits.load(Ordering::Acquire));
                if speed > 1.01 {
                    let extra_dt = (dt.min(0.05) * (speed - 1.0)).min(0.45);
                    let catchup = (speed.ceil() as u32).clamp(2, 16);
                    advance_scaleform_movie(mem, mem_ext, wrapper, extra_dt, catchup)
                } else {
                    false
                }
            };
            if boosted {
                m.sf_boosted_calls.fetch_add(1, Ordering::Relaxed);
            }
            m.in_sf_pre_advance.store(false, Ordering::Release);
        }
    }));
}

unsafe extern "C" fn hk_fwui_mgr_update_before(user: usize, regs: *mut Regs) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if user == 0 || regs.is_null() {
            return;
        }
        let m = unsafe { &*(user as *const MenuMouseMod) };
        m.fwui_mgr_calls.fetch_add(1, Ordering::Relaxed);
        let dt = unsafe { (*regs).xmm_f32(1) };
        m.fwui_last_dt_bits.store(dt.to_bits(), Ordering::Relaxed);
        if dt > 0.0 && dt.is_finite() {
            let mut cur = m.fwui_max_dt_bits.load(Ordering::Relaxed);
            while dt > f32::from_bits(cur) {
                match m.fwui_max_dt_bits.compare_exchange_weak(
                    cur,
                    dt.to_bits(),
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                ) {
                    Ok(_) => break,
                    Err(actual) => cur = actual,
                }
            }
        }
        if m.enabled.load(Ordering::Acquire) && m.anim_boost_active.load(Ordering::Acquire) {
            let instant = m.instant_anims.load(Ordering::Acquire);
            let speed = f32::from_bits(m.anim_speed_bits.load(Ordering::Acquire));
            if let Some(new_dt) = compute_fwui_dt(dt, speed, instant) {
                unsafe { (*regs).set_xmm_f32(1, new_dt) };
            }
        }
    }));
}

unsafe extern "C" fn hk_fwui_anim_update_before(user: usize, regs: *mut Regs) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if user == 0 || regs.is_null() {
            return;
        }
        let m = unsafe { &*(user as *const MenuMouseMod) };
        if m.enabled.load(Ordering::Acquire) && m.anim_boost_active.load(Ordering::Acquire) {
            m.fwui_anim_calls.fetch_add(1, Ordering::Relaxed);
            let anim = unsafe { (*regs).rcx as usize };
            let orig_scale = unsafe { (*regs).xmm_f32(1) };
            let instant = m.instant_anims.load(Ordering::Acquire);
            let speed = f32::from_bits(m.anim_speed_bits.load(Ordering::Acquire));
            if let Some(new_scale) = compute_anim_scale(orig_scale, speed, instant) {
                unsafe { (*regs).set_xmm_f32(1, new_scale) };
            }
            if instant {
                let mem = m.host.memory();
                let anim_mult = if anim >= 0x10000 {
                    read_f32(mem, anim + 0x23c).unwrap_or(1.0)
                } else {
                    1.0
                };
                let override_dt = compute_instant_anim_override_dt(anim_mult);
                unsafe { (*regs).set_xmm_f32(2, override_dt) };
                if !IN_ANIM_DRAIN.with(Cell::get) && anim >= 0x10000 {
                    let prev_cnt = read_u32(mem, anim + 0x200).unwrap_or(0);
                    let prev_t0 = read_usize(mem, anim).unwrap_or(0);
                    ANIM_CALL_STATE.with(|c| c.set((anim, prev_cnt, prev_t0, override_dt)));
                } else {
                    ANIM_CALL_STATE.with(|c| c.set((0, 0, 0, 0.0)));
                }
            } else {
                ANIM_CALL_STATE.with(|c| c.set((0, 0, 0, 0.0)));
            }
        } else {
            ANIM_CALL_STATE.with(|c| c.set((0, 0, 0, 0.0)));
        }
    }));
}

unsafe extern "C" fn hk_fwui_anim_update_after(user: usize, _regs: *mut Regs) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let (anim, orig_cnt, orig_t0, override_dt) =
            ANIM_CALL_STATE.with(|c| c.replace((0, 0, 0, 0.0)));
        if user == 0 || anim < 0x10000 || override_dt <= 0.0 || IN_ANIM_DRAIN.with(Cell::get) {
            return;
        }
        let m = unsafe { &*(user as *const MenuMouseMod) };
        if !m.enabled.load(Ordering::Acquire)
            || !m.anim_boost_active.load(Ordering::Acquire)
            || !m.instant_anims.load(Ordering::Acquire)
        {
            return;
        }
        let mem = m.host.memory();
        let mem_ext = m.host.memory_ext();
        let mut prev_cnt = orig_cnt;
        let mut prev_t0 = orig_t0;
        let mut seen_step = false;
        IN_ANIM_DRAIN.with(|c| c.set(true));
        for _ in 0..MAX_ANIM_DRAIN_ITERS {
            let new_cnt = read_u32(mem, anim + 0x200).unwrap_or(0);
            let new_t0 = read_usize(mem, anim).unwrap_or(0);
            if new_cnt == 0
                || (new_cnt == prev_cnt && new_t0 == prev_t0)
                || (seen_step && new_cnt == orig_cnt && new_t0 == orig_t0)
            {
                break;
            }
            seen_step = true;
            prev_cnt = new_cnt;
            prev_t0 = new_t0;
            m.fwui_anim_drains.fetch_add(1, Ordering::Relaxed);
            if !step_fwui_anim_update(mem_ext, m.base, anim, INSTANT_ANIM_SCALE, override_dt) {
                break;
            }
        }
        IN_ANIM_DRAIN.with(|c| c.set(false));
    }));
}

unsafe extern "C" fn hk_track_get_duration_before(user: usize, regs: *mut Regs) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if user == 0 || regs.is_null() {
            TRACK_DUR_VT.with(|c| c.set(0));
            return;
        }
        let m = unsafe { &*(user as *const MenuMouseMod) };
        if m.enabled.load(Ordering::Acquire) && m.anim_boost_active.load(Ordering::Acquire) {
            let track = unsafe { (*regs).rcx as usize };
            let vt = read_usize(m.host.memory(), track).unwrap_or(0);
            TRACK_DUR_VT.with(|c| c.set(vt));
        } else {
            TRACK_DUR_VT.with(|c| c.set(0));
        }
    }));
}

unsafe extern "C" fn hk_track_get_duration_after(user: usize, regs: *mut Regs) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let vt = TRACK_DUR_VT.with(|c| c.replace(0));
        if user == 0 || regs.is_null() || vt == 0 {
            return;
        }
        let m = unsafe { &*(user as *const MenuMouseMod) };
        if !m.enabled.load(Ordering::Acquire) || !m.anim_boost_active.load(Ordering::Acquire) {
            return;
        }
        let orig_dur = unsafe { (*regs).xmm_f32(0) };
        let instant = m.instant_anims.load(Ordering::Acquire);
        let speed = f32::from_bits(m.anim_speed_bits.load(Ordering::Acquire));
        let is_wait = vt == m.base + VT_TRACK_WAIT_RVA
            || vt == m.base + VT_TRACK_DELAY_RVA
            || vt == m.base + VT_TRACK_UIFADE_RVA
            || vt == m.base + VT_TRACK_SCRFADE_RVA;
        let is_value = vt == m.base + VT_TRACK_VALUE_RVA;
        let new_opt = compute_track_duration(orig_dur, is_value, speed, instant);
        if let Some(new_dur) = new_opt {
            m.track_dur_cuts.fetch_add(1, Ordering::Relaxed);
            unsafe { (*regs).set_xmm_f32(0, new_dur) };
        }
        if m.trace_active.load(Ordering::Relaxed) {
            let mut tr = m.trans_trace.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(ms) = tr.elapsed_ms() {
                if tr.track_logs < 12 {
                    tr.track_logs += 1;
                    tr.total_logs += 1;
                    drop(tr);
                    let vt_rva = vt.saturating_sub(m.base);
                    m.host.log(
                        LogLevel::Info,
                        &format!(
                            "trans +{ms:4}ms track_dur vt={vt_rva:#x} orig={orig_dur:.3}s new={:?} wait={is_wait}",
                            new_opt
                        ),
                    );
                }
            } else {
                m.trace_active.store(false, Ordering::Release);
            }
        }
    }));
}

unsafe extern "C" fn hk_ui_fade_start_before(user: usize, regs: *mut Regs) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if user == 0 || regs.is_null() {
            return;
        }
        let m = unsafe { &*(user as *const MenuMouseMod) };
        if !m.enabled.load(Ordering::Acquire) || !m.anim_boost_active.load(Ordering::Acquire) {
            return;
        }
        let orig_ms = unsafe { (*regs).rdx as u32 };
        let color = unsafe { (*regs).r8 as u32 };
        let instant = m.instant_anims.load(Ordering::Acquire);
        let speed = f32::from_bits(m.anim_speed_bits.load(Ordering::Acquire));
        // Floor at 1ms so any downstream divisor on [mgr+0x4] can never divide by zero
        // (even if Track::GetDuration / UIFlowFadeNode returned 0 and caller passed orig_ms == 0).
        let final_ms = if orig_ms == 0 {
            unsafe { (*regs).rdx = 1 };
            1
        } else if let Some(new_ms) = compute_fade_ms(orig_ms, 1, speed, instant) {
            m.ui_fade_cuts.fetch_add(1, Ordering::Relaxed);
            unsafe { (*regs).rdx = u64::from(new_ms) };
            new_ms
        } else {
            orig_ms
        };
        // In instant mode, also strip the alpha byte from the fullscreen fade curtain
        // (e.g. 0xff2c2020 -> 0x002c2020) so no grey/dark flash covers the menu during handoff.
        if instant && (color >> 24) != 0 {
            unsafe { (*regs).r8 = u64::from(color & 0x00ff_ffff) };
        }
        if m.trace_active.load(Ordering::Relaxed) {
            let rsp = unsafe { (*regs).rsp as usize };
            let fade_in = fwui::read_u8(m.host.memory(), rsp + 0x28).unwrap_or(255);
            m.trace_log(&format!(
                "uifade_start orig_ms={orig_ms} final_ms={final_ms} fade_in={fade_in} color={color:#x}"
            ));
        }
    }));
}

unsafe extern "C" fn hk_uiflow_fade_dur_after(user: usize, regs: *mut Regs) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if user == 0 || regs.is_null() {
            return;
        }
        let m = unsafe { &*(user as *const MenuMouseMod) };
        if !m.enabled.load(Ordering::Acquire) || !m.anim_boost_active.load(Ordering::Acquire) {
            return;
        }
        let orig_ms = unsafe { (*regs).rax as u32 };
        let instant = m.instant_anims.load(Ordering::Acquire);
        let speed = f32::from_bits(m.anim_speed_bits.load(Ordering::Acquire));
        if let Some(new_ms) = compute_fade_ms(orig_ms, 0, speed, instant) {
            m.ui_fade_cuts.fetch_add(1, Ordering::Relaxed);
            unsafe { (*regs).rax = u64::from(new_ms) };
            if m.trace_active.load(Ordering::Relaxed) {
                m.trace_log(&format!(
                    "uiflow_fade_dur orig_ms={orig_ms} -> {new_ms}ms"
                ));
            }
        }
    }));
}

unsafe extern "C" fn hk_screen_fade_core_before(user: usize, regs: *mut Regs) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if user == 0 || regs.is_null() {
            return;
        }
        let m = unsafe { &*(user as *const MenuMouseMod) };
        if !m.enabled.load(Ordering::Acquire) || !m.anim_boost_active.load(Ordering::Acquire) {
            return;
        }
        let orig_ms = unsafe { (*regs).rcx as u32 };
        let instant = m.instant_anims.load(Ordering::Acquire);
        let speed = f32::from_bits(m.anim_speed_bits.load(Ordering::Acquire));
        if let Some(new_ms) = compute_fade_ms(orig_ms, 0, speed, instant) {
            m.screen_fade_cuts.fetch_add(1, Ordering::Relaxed);
            unsafe { (*regs).rcx = u64::from(new_ms) };
        }
    }));
}

unsafe extern "C" fn hk_fade300_update_before(user: usize, regs: *mut Regs) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if user == 0 || regs.is_null() {
            return;
        }
        let m = unsafe { &*(user as *const MenuMouseMod) };
        if !m.enabled.load(Ordering::Acquire)
            || !m.anim_boost_active.load(Ordering::Acquire)
            || !m.instant_anims.load(Ordering::Acquire)
        {
            return;
        }
        let obj = unsafe { (*regs).rcx as usize };
        if obj < 0x10000 {
            return;
        }
        let mem = m.host.memory();
        if let Some(start_ms) = read_u32(mem, obj + 0x458)
            && start_ms != 0
            && write_u32(mem, obj + 0x458, start_ms.wrapping_sub(500))
        {
            m.fade300_cuts.fetch_add(1, Ordering::Relaxed);
        }
    }));
}

thread_local! {
    static UIFLOW_CALL_NODE: Cell<(usize, u32)> = const { Cell::new((0, 0)) };
    static UIAPP_STREAM_CALL: Cell<(usize, u32, bool)> = const { Cell::new((0, 0, false)) };
    static SAVED_STREAM_RELEASE_COUNT: Cell<(usize, u16)> = const { Cell::new((0, 0)) };
    static APPLY_SHIFT_RECYCLER: Cell<usize> = const { Cell::new(0) };
}

unsafe extern "C" fn hk_uiflow_trans_before(user: usize, regs: *mut Regs) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if user == 0 || regs.is_null() {
            UIFLOW_CALL_NODE.with(|c| c.set((0, 0)));
            return;
        }
        let m = unsafe { &*(user as *const MenuMouseMod) };
        let need_pin = m.pause_attached.load(Ordering::Relaxed)
            && m.enabled.load(Ordering::Relaxed)
            && m.instant_anims.load(Ordering::Relaxed);
        if !m.trace_active.load(Ordering::Relaxed) && !need_pin {
            UIFLOW_CALL_NODE.with(|c| c.set((0, 0)));
            return;
        }
        let node = unsafe { (*regs).rcx as usize };
        if node < 0x10000 {
            UIFLOW_CALL_NODE.with(|c| c.set((0, 0)));
            return;
        }
        let state = read_u32(m.host.memory(), node + 0x58).unwrap_or(99);
        UIFLOW_CALL_NODE.with(|c| c.set((node, state)));
    }));
}

unsafe extern "C" fn hk_uiflow_trans_after(user: usize, _regs: *mut Regs) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let (node, before_state) = UIFLOW_CALL_NODE.with(|c| c.replace((0, 0)));
        if user == 0 || node < 0x10000 {
            return;
        }
        let m = unsafe { &*(user as *const MenuMouseMod) };
        let mem = m.host.memory();
        let after_state = read_u32(mem, node + 0x58).unwrap_or(99);

        // Pin Pause -> Settings UIFlowStreamingGroup (0x658f0c0) items once they finish streaming
        // so exiting Settings back to Pause doesn't evict them and re-opening is near-instant.
        // Strictly bounded (1..=48 reqs, <= 8 groups, Pause mounted & Map not mounted) so we never
        // pin Pause itself, Map, or large gameplay streaming groups.
        if before_state == 1
            && after_state == 2
            && m.pause_attached.load(Ordering::Acquire)
            && m.enabled.load(Ordering::Acquire)
            && m.instant_anims.load(Ordering::Acquire)
        {
            let map_mounted = {
                let pages = m.attached_pages.lock().unwrap_or_else(|e| e.into_inner());
                pages
                    .iter()
                    .any(|&p| fwui::read_u64(mem, p + 0x80) == Some(MAP_PAGE_ID))
            };
            if !map_mounted {
                let item = read_usize(mem, node + 0x40).unwrap_or(0);
                let item_vt = if item >= 0x10000 {
                    read_usize(mem, item).unwrap_or(0)
                } else {
                    0
                };
                if item_vt == m.base + VT_UIFLOW_STREAM_GROUP_RVA {
                    let cnt = read_u16(mem, item + 0x28).unwrap_or(0);
                    if (1..=48).contains(&cnt) {
                        let mut pinned = m
                            .pinned_stream_groups
                            .lock()
                            .unwrap_or_else(|e| e.into_inner());
                        if !pinned.contains(&item) && pinned.len() < 8 {
                            pinned.push(item);
                            let total = pinned.len();
                            drop(pinned);
                            let logged = m.stream_pins_logged.fetch_add(1, Ordering::Relaxed);
                            if logged < 16 {
                                m.host.log(
                                    LogLevel::Info,
                                    &format!(
                                        "stream_pin: item={item:#x} node={node:#x} reqs={cnt} pinned_total={total}"
                                    ),
                                );
                            }
                        }
                    }
                }
            }
        }

        if !m.trace_active.load(Ordering::Relaxed) {
            return;
        }
        let mut tr = m.trans_trace.lock().unwrap_or_else(|e| e.into_inner());
        let Some(ms) = tr.elapsed_ms() else {
            m.trace_active.store(false, Ordering::Release);
            return;
        };
        let prev_logged = tr.node_states.iter().find(|(n, _)| *n == node).map(|(_, s)| *s);
        let interesting = match prev_logged {
            None => before_state != 2 || after_state != 2,
            Some(prev) => prev != after_state,
        };
        if !interesting {
            return;
        }
        if let Some(slot) = tr.node_states.iter_mut().find(|(n, _)| *n == node) {
            slot.1 = after_state;
        } else if tr.node_states.len() < 32 {
            tr.node_states.push((node, after_state));
        }
        tr.total_logs += 1;
        drop(tr);

        let item = read_usize(mem, node + 0x40).unwrap_or(0);
        let item_vt = if item >= 0x10000 {
            read_usize(mem, item).unwrap_or(0)
        } else {
            0
        };
        let vt_rva = item_vt.saturating_sub(m.base);
        let ready_enter = if item_vt >= 0x10000 {
            read_usize(mem, item_vt + 0x48).unwrap_or(0).saturating_sub(m.base)
        } else {
            0
        };
        let ready_exit = if item_vt >= 0x10000 {
            read_usize(mem, item_vt + 0x90).unwrap_or(0).saturating_sub(m.base)
        } else {
            0
        };
        m.host.log(
            LogLevel::Info,
            &format!(
                "trans +{ms:4}ms uiflow node={node:#x} state={before_state}->{after_state} item_vt={vt_rva:#x} enter={ready_enter:#x} exit={ready_exit:#x}"
            ),
        );
    }));
}

unsafe extern "C" fn hk_stream_group_release_before(user: usize, regs: *mut Regs) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if user == 0 || regs.is_null() {
            SAVED_STREAM_RELEASE_COUNT.with(|c| c.set((0, 0)));
            return;
        }
        let m = unsafe { &*(user as *const MenuMouseMod) };
        if !m.enabled.load(Ordering::Acquire) || !m.instant_anims.load(Ordering::Acquire) {
            SAVED_STREAM_RELEASE_COUNT.with(|c| c.set((0, 0)));
            return;
        }
        let item = unsafe { (*regs).rcx as usize };
        if item < 0x10000 {
            SAVED_STREAM_RELEASE_COUNT.with(|c| c.set((0, 0)));
            return;
        }
        let is_pinned = {
            let pinned = m
                .pinned_stream_groups
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            pinned.contains(&item)
        };
        if !is_pinned {
            SAVED_STREAM_RELEASE_COUNT.with(|c| c.set((0, 0)));
            return;
        }
        let mem = m.host.memory();
        if let Some(orig_cnt) = read_u16(mem, item + 0x28)
            && orig_cnt > 0
            && write_u16(mem, item + 0x28, 0)
        {
            SAVED_STREAM_RELEASE_COUNT.with(|c| c.set((item, orig_cnt)));
            if m.trace_active.load(Ordering::Relaxed) {
                m.trace_log(&format!(
                    "stream_keep_warm item={item:#x} skipped_release_cnt={orig_cnt}"
                ));
            }
        } else {
            SAVED_STREAM_RELEASE_COUNT.with(|c| c.set((0, 0)));
        }
    }));
}

unsafe extern "C" fn hk_stream_group_release_after(user: usize, _regs: *mut Regs) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let (item, orig_cnt) = SAVED_STREAM_RELEASE_COUNT.with(|c| c.replace((0, 0)));
        if user == 0 || item < 0x10000 || orig_cnt == 0 {
            return;
        }
        let m = unsafe { &*(user as *const MenuMouseMod) };
        let _ = write_u16(m.host.memory(), item + 0x28, orig_cnt);
    }));
}

unsafe extern "C" fn hk_stream_group_dtor_before(user: usize, regs: *mut Regs) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if user == 0 || regs.is_null() {
            return;
        }
        let m = unsafe { &*(user as *const MenuMouseMod) };
        let item = unsafe { (*regs).rcx as usize };
        if item < 0x10000 {
            return;
        }
        let mut pinned = m
            .pinned_stream_groups
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if let Some(pos) = pinned.iter().position(|&p| p == item) {
            pinned.swap_remove(pos);
        }
    }));
}

unsafe extern "C" fn hk_recycler_apply_shift_before(_user: usize, regs: *mut Regs) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let recycler = if regs.is_null() {
            0
        } else {
            unsafe { (*regs).r8 as usize }
        };
        APPLY_SHIFT_RECYCLER.with(|c| c.set(recycler));
    }));
}

unsafe extern "C" fn hk_recycler_apply_shift_after(user: usize, _regs: *mut Regs) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let recycler = APPLY_SHIFT_RECYCLER.with(|c| c.replace(0));
        if user == 0 {
            return;
        }
        let m = unsafe { &*(user as *const MenuMouseMod) };
        if recycler >= 0x10000 {
            let mut pend = m
                .pending_recycler_shift
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            let cleared = pend.is_some_and(|p| p.recycler == recycler);
            if cleared {
                *pend = None;
            }
            drop(pend);
            let ac = m.apply_shifts_logged.load(Ordering::Relaxed);
            if ac < 6
                && m.apply_shifts_logged
                    .compare_exchange(ac, ac + 1, Ordering::Relaxed, Ordering::Relaxed)
                    .is_ok()
            {
                let ws = read_u32(m.host.memory(), recycler + 0x1e8).unwrap_or(0);
                m.host.log(
                    LogLevel::Info,
                    &format!(
                        "apply_shift #{}: recycler={recycler:#x} ws={ws} cleared_pend={cleared}",
                        ac + 1
                    ),
                );
            }
        }
    }));
}

unsafe extern "C" fn hk_uiapp_stream_before(user: usize, regs: *mut Regs) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if user == 0 || regs.is_null() {
            UIAPP_STREAM_CALL.with(|c| c.set((0, 0, false)));
            return;
        }
        let m = unsafe { &*(user as *const MenuMouseMod) };
        if !m.trace_active.load(Ordering::Relaxed) {
            UIAPP_STREAM_CALL.with(|c| c.set((0, 0, false)));
            return;
        }
        let app = unsafe { (*regs).rcx as usize };
        if app < 0x10000 {
            UIAPP_STREAM_CALL.with(|c| c.set((0, 0, false)));
            return;
        }
        let mem = m.host.memory();
        let scene = read_usize(mem, app + 0x50).unwrap_or(0);
        if scene != 0 {
            UIAPP_STREAM_CALL.with(|c| c.set((0, 0, false)));
            return;
        }
        let st = read_u32(mem, app + 0x38).unwrap_or(99);
        UIAPP_STREAM_CALL.with(|c| c.set((app, st, true)));
    }));
}

unsafe extern "C" fn hk_uiapp_stream_after(user: usize, _regs: *mut Regs) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let (app, before_st, active) = UIAPP_STREAM_CALL.with(|c| c.replace((0, 0, false)));
        if user == 0 || !active || app < 0x10000 {
            return;
        }
        let m = unsafe { &*(user as *const MenuMouseMod) };
        if !m.trace_active.load(Ordering::Relaxed) {
            return;
        }
        let mem = m.host.memory();
        let after_st = read_u32(mem, app + 0x38).unwrap_or(99);
        let loaded = read_usize(mem, app + 0x50).unwrap_or(0) != 0;
        let mut tr = m.trans_trace.lock().unwrap_or_else(|e| e.into_inner());
        let Some(ms) = tr.elapsed_ms() else {
            m.trace_active.store(false, Ordering::Release);
            return;
        };
        let prev = tr
            .stream_states
            .iter()
            .find(|(a, _, _)| *a == app)
            .map(|(_, s, l)| (*s, *l));
        if prev == Some((after_st, loaded)) {
            return;
        }
        if let Some(slot) = tr.stream_states.iter_mut().find(|(a, _, _)| *a == app) {
            slot.1 = after_st;
            slot.2 = loaded;
        } else if tr.stream_states.len() < 16 {
            tr.stream_states.push((app, after_st, loaded));
        }
        tr.total_logs += 1;
        drop(tr);
        let app_vt = read_usize(mem, app).unwrap_or(0).saturating_sub(m.base);
        let scene_hash = read_u32(mem, app + 0x68).unwrap_or(0);
        m.host.log(
            LogLevel::Info,
            &format!(
                "trans +{ms:4}ms uiapp_stream app={app:#x} vt={app_vt:#x} st={before_st}->{after_st} loaded={loaded} hash={scene_hash:#x}"
            ),
        );
    }));
}

extern "C" fn on_enabled_change(user: usize, _id: ConfigId, val: bool) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let m = unsafe { &*(user as *const MenuMouseMod) };
        m.enabled.store(val, Ordering::Release);
        if !val {
            m.hide_if_owned();
            m.release_active_key();
            let mut dbg = m.debug.lock().unwrap_or_else(|e| e.into_inner());
            dbg.active = false;
            dbg.scrollbar = None;
        }
    }));
}

extern "C" fn on_hover_focus_change(user: usize, _id: ConfigId, val: bool) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let m = unsafe { &*(user as *const MenuMouseMod) };
        m.hover_focus.store(val, Ordering::Release);
    }));
}

extern "C" fn on_right_click_back_change(user: usize, _id: ConfigId, val: bool) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let m = unsafe { &*(user as *const MenuMouseMod) };
        m.right_click_back.store(val, Ordering::Release);
    }));
}

extern "C" fn on_wheel_scroll_change(user: usize, _id: ConfigId, val: bool) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let m = unsafe { &*(user as *const MenuMouseMod) };
        m.wheel_scroll.store(val, Ordering::Release);
    }));
}

extern "C" fn on_hover_highlight_change(user: usize, _id: ConfigId, val: bool) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let m = unsafe { &*(user as *const MenuMouseMod) };
        m.hover_highlight.store(val, Ordering::Release);
    }));
}

extern "C" fn on_debug_overlay_change(user: usize, _id: ConfigId, val: bool) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let m = unsafe { &*(user as *const MenuMouseMod) };
        m.debug_overlay.store(val, Ordering::Release);
    }));
}

extern "C" fn on_instant_anims_change(user: usize, _id: ConfigId, val: bool) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let m = unsafe { &*(user as *const MenuMouseMod) };
        m.instant_anims.store(val, Ordering::Release);
    }));
}

extern "C" fn on_scroll_step_change(user: usize, _id: ConfigId, val: i64) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let m = unsafe { &*(user as *const MenuMouseMod) };
        m.scroll_step.store(val.clamp(1, 8) as u32, Ordering::Release);
    }));
}

extern "C" fn on_anim_speed_change(user: usize, _id: ConfigId, val: f64) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let m = unsafe { &*(user as *const MenuMouseMod) };
        let clamped = (val as f32).clamp(1.0, MAX_ANIM_SPEED);
        m.anim_speed_bits
            .store(clamped.to_bits(), Ordering::Release);
    }));
}

extern "C" fn on_toggle_action(user: usize, _id: ActionId) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let m = unsafe { &*(user as *const MenuMouseMod) };
        let next = !m.enabled.load(Ordering::Acquire);
        m.enabled.store(next, Ordering::Release);
        let cfg_id = m.enabled_cfg.load(Ordering::Acquire);
        m.host.config().set_bool(cfg_id, next);
        if !next {
            m.hide_if_owned();
            m.release_active_key();
            let mut dbg = m.debug.lock().unwrap_or_else(|e| e.into_inner());
            dbg.active = false;
            dbg.scrollbar = None;
        }
        let state = if next { "ON" } else { "OFF" };
        m.host.toast(&format!("Menu Mouse: {state}"), 1600);
    }));
}

declare_mod!(MenuMouse);

#[cfg(test)]
mod tests {
    use super::*;
    use fwui::FcKind;

    #[test]
    fn handoff_releases_one_held_key_and_discards_pending_input() {
        let now = Instant::now();
        let mut pulse = PulseState::default();
        pulse.enqueue_drag_step(VK_LEFT, Duration::from_secs(1), Duration::ZERO);
        assert_eq!(pulse.step(now), (None, Some(VK_LEFT)));
        pulse.enqueue_wheel(2, Duration::ZERO, Duration::ZERO);
        pulse.pending_accept = Some((now, VK_RETURN));
        pulse.left_down_edge = true;
        assert_eq!(pulse.cancel_all(), Some(VK_LEFT));
        assert_eq!(pulse.cancel_all(), None);
        assert!(!pulse.left_down_edge);
        assert!(pulse.pending_accept.is_none());
        assert_eq!(pulse.step(now), (None, None));
    }

    #[test]
    fn focus_defaults_to_menu_mouse() {
        let focus = Focus::default();
        assert!(!focus.viui_has_focus.load(Ordering::Acquire));
        assert!(focus.enter().is_some());
    }

    #[test]
    fn acquisition_clears_input_once_and_release_resumes() {
        let focus = Focus::default();
        let scroll = ScrollInteraction::default();
        let wheel = AtomicI32::new(3);
        let now = Instant::now();
        *scroll.smooth.lock().unwrap() = Some(SmoothScrollState {
            state: 1, target_y: 100.0, current_y: 20.0, last_step: now,
        });
        *scroll.drag.lock().unwrap() = Some(ScrollbarDragState {
            state: 1, grab_offset_y: 2.0, last_step: now,
        });
        *scroll.hover_lock.lock().unwrap() = Some(ScrollHoverLock {
            until: now, anchor_ptr: (1.0, 2.0),
        });
        let mut resets = 0;
        focus.update(true, &scroll, &wheel, || resets += 1);
        assert!(focus.enter().is_none());
        assert_eq!(wheel.load(Ordering::Acquire), 0);
        assert!(scroll.smooth.lock().unwrap().is_none());
        assert!(scroll.drag.lock().unwrap().is_none());
        assert!(scroll.hover_lock.lock().unwrap().is_none());
        focus.update(true, &scroll, &wheel, || resets += 1);
        focus.update(false, &scroll, &wheel, || resets += 1);
        assert_eq!(resets, 1);
        assert!(focus.enter().is_some());
    }

    #[test]
    fn track_press_glides_until_thumb_is_grabbed() {
        let scroll = ScrollInteraction::default();
        let now = Instant::now();
        let vp = Rect { x: 0.0, y: 0.0, w: 800.0, h: 500.0 };
        let info = ScrollInfo {
            scroll_node: 1, state: 2, viewport_rect: vp, scroll_y: 0.0,
            max_scroll: 4500.0, view_h: vp.h, content_h: 5000.0,
            positive_axis: true, recycler: None,
        };
        let geom = compute_scrollbar_geom(vp, 0.0, 4500.0, vp.h, 5000.0, 1.0).unwrap();
        let x = geom.thumb.x + geom.thumb.w * 0.5;
        scroll.press(geom, info, x, geom.track.y + geom.track.h - 1.0, now);
        assert!(scroll.drag.lock().unwrap().is_none());
        assert_eq!(scroll.smooth.lock().unwrap().unwrap().target_y, info.max_scroll);

        scroll.press(geom, info, x, geom.thumb.y + 5.0, now);
        assert!(scroll.smooth.lock().unwrap().is_none());
        assert_eq!(scroll.drag.lock().unwrap().unwrap().grab_offset_y, 5.0);
    }

    #[test]
    fn page_reset_releases_hover_even_with_stationary_pointer() {
        let scroll = ScrollInteraction::default();
        let now = Instant::now();
        let ptr = (10.0, 12.0);
        *scroll.hover_lock.lock().unwrap() = Some(ScrollHoverLock {
            until: now + Duration::from_secs(1), anchor_ptr: ptr,
        });
        scroll.clear();
        let mut lock = scroll.hover_lock.lock().unwrap();
        assert!(!should_suppress_hover_focus(now, ptr, &mut lock, false, false, false));
    }

    #[test]
    fn short_list_wheel_bursts_preserve_direction_and_cap_at_four() {
        let (hold, gap) = normal_pulse_timing(None);
        for (notches, vk, count) in [
            (1, VK_UP, 1),
            (-3, VK_DOWN, 3),
            (9, VK_UP, 4),
            (i32::MIN, VK_DOWN, 4),
        ] {
            let mut pulses = PulseState::default();
            pulses.enqueue_wheel(notches, hold, gap);
            assert_eq!(pulses.key_queue.len(), count);
            assert!(pulses.key_queue.iter().all(|q| q.vk == vk));
        }
    }

    #[test]
    fn disabled_wheel_passes_through_without_queueing() {
        let pending = AtomicI32::new(0);
        assert!(!handle_wheel(false, &pending, 240));
        assert_eq!(pending.load(Ordering::Acquire), 0);
        assert!(handle_wheel(true, &pending, -240));
        assert_eq!(pending.load(Ordering::Acquire), -2);
    }

    #[test]
    fn pending_shift_only_blocks_its_own_unchanged_recycler_briefly() {
        let now = Instant::now();
        let pending = PendingRecyclerShift {
            recycler: 0x10000, orig_first: 4, expires_at: now + RECYCLER_SHIFT_RETRY,
        };
        assert!(pending.blocks(0x10000, 4, now));
        assert!(!pending.blocks(0x20000, 4, now));
        assert!(!pending.blocks(0x10000, 5, now));
        assert!(!pending.blocks(0x10000, 4, now + Duration::from_millis(150)));
    }

    #[test]
    fn pulse_queue_presses_releases_and_waits_gap() {
        let mut p = PulseState::default();
        let t0 = Instant::now();
        let (hold, gap) = normal_pulse_timing(Some(0.020));
        p.enqueue_tab_jump(VK_E, 2, hold, gap);

        assert_eq!(p.step(t0), (None, Some(VK_E)));
        assert_eq!(p.step(t0 + Duration::from_millis(10)), (None, None));
        let t_rel = t0 + hold;
        assert_eq!(p.step(t_rel), (Some(VK_E), None));
        assert_eq!(p.step(t_rel + Duration::from_millis(10)), (None, None));
        assert_eq!(p.step(t_rel + gap), (None, Some(VK_E)));
        assert_eq!(p.step(t_rel + gap + hold), (Some(VK_E), None));
    }

    #[test]
    fn pulse_timings_exceed_frame_time_across_fps_range() {
        for dt in [0.007_f32, 0.016, 0.020, 0.033] {
            let (nh, ng) = normal_pulse_timing(Some(dt));
            let (dh, dg) = adaptive_drag_timing(Some(dt));
            let dt_dur = Duration::from_secs_f32(dt);
            assert!(nh > dt_dur && ng > dt_dur, "normal timing too short for dt={dt}");
            assert!(dh > dt_dur && dg > dt_dur, "drag timing too short for dt={dt}");
        }
    }

    #[test]
    fn tab_jump_flushes_opposite_and_page_attach_cancels_accept() {
        let mut p = PulseState::default();
        let (hold, gap) = normal_pulse_timing(Some(0.020));
        p.enqueue_tab_jump(VK_Q, 3, hold, gap);
        assert_eq!(p.key_queue.len(), 3);
        p.enqueue_tab_jump(VK_E, 2, hold, gap);
        assert_eq!(p.key_queue.len(), 2);
        assert!(p.key_queue.iter().all(|q| q.vk == VK_E));

        let t0 = Instant::now();
        p.pending_accept = Some((t0 + Duration::from_millis(20), VK_RETURN));
        p.enqueue_key_timed(VK_RETURN, hold, gap);
        p.active_key = Some(KeyPulse { vk: VK_RETURN, release_at: t0 + hold, gap });
        assert_eq!(p.cancel_accept_on_page_change(), Some(VK_RETURN));
        assert!(p.pending_accept.is_none());
        assert!(p.key_queue.iter().all(|q| q.vk != VK_RETURN));
        assert!(p.active_key.is_none());
    }

    #[test]
    fn drag_queue_caps_depth_and_flushes_on_reversal() {
        let mut p = PulseState::default();
        let (hold, gap) = adaptive_drag_timing(Some(0.020));
        assert!(hold >= Duration::from_millis(22) && hold <= Duration::from_millis(38));
        assert!(gap >= Duration::from_millis(22) && gap <= Duration::from_millis(38));

        // Capped at MAX_QUEUED_DRAG_STEPS (2).
        for _ in 0..5 {
            p.enqueue_drag_step(VK_RIGHT, hold, gap);
        }
        assert_eq!(p.key_queue.len(), MAX_QUEUED_DRAG_STEPS);

        // Opposite direction instantly flushes queued VK_RIGHT entries.
        p.enqueue_drag_step(VK_LEFT, hold, gap);
        assert_eq!(p.key_queue.len(), 1);
        assert_eq!(p.key_queue.front().map(|q| q.vk), Some(VK_LEFT));

        // Releasing clears pending drag keys immediately.
        p.clear_pending_drag();
        assert!(p.key_queue.is_empty());
    }

    #[test]
    fn settings_control_classifier_filters_actions_and_pause() {
        let settings_row = HitCandidate {
            page: 1,
            page_id: 0xea876174_2e95ba1e,
            node: 10,
            fc: 2,
            kind: FcKind::Primary,
            container: 1,
            rect: Rect { x: 100.0, y: 400.0, w: 1200.0, h: 128.0 },
            depth: 4,
            has_accept: false,
            row_kind: RowKind::SliderOrStepper,
        };
        assert!(is_settings_control(settings_row));
        assert!(!is_settings_control(HitCandidate { has_accept: true, ..settings_row }));
        assert!(!is_settings_control(HitCandidate { page_id: PAUSE_PAGE_ID, ..settings_row }));
        assert!(!is_settings_control(HitCandidate { page_id: LANDING_PAGE_ID, ..settings_row }));
    }

    #[test]
    fn wheel_to_notches_handles_raw_and_win32_deltas() {
        assert_eq!(wheel_to_notches(0), 0);
        assert_eq!(wheel_to_notches(1), 1);
        assert_eq!(wheel_to_notches(-1), -1);
        assert_eq!(wheel_to_notches(120), 1);
        assert_eq!(wheel_to_notches(-120), -1);
        assert_eq!(wheel_to_notches(240), 2);
        assert_eq!(wheel_to_notches(-360), -3);
    }

    #[test]
    fn compute_fwui_dt_supports_instant_and_speed_modes() {
        assert_eq!(compute_fwui_dt(0.0, 2.5, true), None);
        assert_eq!(compute_fwui_dt(f32::NAN, 2.5, true), None);
        assert_eq!(compute_fwui_dt(0.8, 2.5, true), None);
        assert_eq!(compute_fwui_dt(0.016, 2.5, true), Some(INSTANT_FWUI_DT));
        assert_eq!(compute_fwui_dt(0.020, 4.0, false), Some(0.080));
        assert_eq!(compute_fwui_dt(0.100, 8.0, false), Some(0.40));
        assert_eq!(compute_fwui_dt(0.020, 1.0, false), None);
        assert_eq!(compute_anim_scale(1.0, 2.5, true), Some(INSTANT_ANIM_SCALE));
        assert_eq!(compute_anim_scale(0.0, 2.5, true), Some(INSTANT_ANIM_SCALE));
        assert_eq!(compute_anim_scale(-1.0, 2.5, true), Some(-INSTANT_ANIM_SCALE));
        assert_eq!(compute_anim_scale(1.0, 4.0, false), Some(4.0));
        assert_eq!(compute_anim_scale(1.0, 1.0, false), None);
        assert_eq!(compute_anim_scale(0.0, 4.0, false), None);

        // Track duration scaling: strict 10 ms floor (> 1e-6 IsDone epsilon) so cyclic tracks
        // can never hang in 0x591d9d..0x591e01 or stall in f32 carryover subtraction.
        assert_eq!(compute_track_duration(0.35, false, 2.5, true), Some(INSTANT_TRACK_DUR));
        assert_eq!(compute_track_duration(0.35, true, 2.5, true), Some(INSTANT_TRACK_DUR));
        assert_eq!(compute_track_duration(0.005, false, 2.5, true), None);
        assert_eq!(compute_track_duration(0.40, false, 4.0, false), Some(0.10));
        assert_eq!(compute_track_duration(0.40, true, 4.0, false), None);
        assert_eq!(compute_track_duration(0.0, false, 4.0, true), None);

        // Verify cyclic carryover math terminates in <= 16 steps without f32 ULP stalling.
        let mut elapsed = compute_instant_anim_override_dt(1.0) * INSTANT_ANIM_SCALE;
        let mut iters = 0u32;
        while elapsed >= INSTANT_TRACK_DUR {
            let next = elapsed - INSTANT_TRACK_DUR;
            assert!(next < elapsed, "f32 carryover stalled at {elapsed}");
            elapsed = next;
            iters += 1;
            assert!(iters <= 32, "cyclic animation took too many steps: {iters}");
        }
        assert!(compute_instant_anim_override_dt(4.0) * 4.0 <= INSTANT_ANIM_DT + 1e-6);

        // UIFade (min=1ms) and ScreenFadeCore (min=0ms) duration shortening.
        assert_eq!(compute_fade_ms(300, 1, 2.5, true), Some(1));
        assert_eq!(compute_fade_ms(1, 1, 2.5, true), None);
        assert_eq!(compute_fade_ms(300, 0, 2.5, true), Some(0));
        assert_eq!(compute_fade_ms(0, 0, 2.5, true), None);
        assert_eq!(compute_fade_ms(400, 1, 4.0, false), Some(100));
        assert_eq!(compute_fade_ms(400, 1, 1.0, false), None);
    }

    #[test]
    fn hover_focus_stays_suppressed_during_scroll_and_scrollbar_use() {
        let t0 = Instant::now();
        let mut lock = Some(ScrollHoverLock {
            until: t0 + Duration::from_millis(380),
            anchor_ptr: (500.0, 500.0),
        });
        // Suppressed during active timer even if pointer moves.
        assert!(should_suppress_hover_focus(
            t0 + Duration::from_millis(100),
            (600.0, 500.0),
            &mut lock,
            false,
            false,
            false,
        ));
        // After timer expires, tiny mouse jitter (< 14 px) stays locked.
        assert!(should_suppress_hover_focus(
            t0 + Duration::from_millis(450),
            (505.0, 504.0),
            &mut lock,
            false,
            false,
            false,
        ));
        assert!(lock.is_some());
        // Intentional movement (>= 14 px) unlocks hover-focus cleanly.
        assert!(!should_suppress_hover_focus(
            t0 + Duration::from_millis(460),
            (530.0, 500.0),
            &mut lock,
            false,
            false,
            false,
        ));
        assert!(lock.is_none());
        // Hovering or dragging the scrollbar always suppresses hover-focus.
        assert!(should_suppress_hover_focus(t0, (530.0, 500.0), &mut lock, true, false, false));
        assert!(should_suppress_hover_focus(t0, (530.0, 500.0), &mut lock, false, true, false));
        assert!(should_suppress_hover_focus(t0, (530.0, 500.0), &mut lock, false, false, true));
    }

    #[test]
    fn anim_boost_survives_on_foot_play_on_flicker_while_menu_attached() {
        // On-foot Pause -> Settings handoff briefly flickers play_on=true while Pause is still attached.
        assert_eq!(compute_anim_boost(false, true, true, false, false), (true, false));
        assert_eq!(compute_anim_boost(true, false, true, false, false), (true, false));
        // Actual gameplay (no menu page attached, play_on=true) turns boost off and clears grace.
        assert_eq!(compute_anim_boost(false, false, true, true, false), (false, true));
        // Handoff grace with play_on=false stays boosted.
        assert_eq!(compute_anim_boost(false, false, false, true, false), (true, false));
        // Cutscenes / loading screens (no cursor menu, no menu page, no grace) stay unboosted.
        assert_eq!(compute_anim_boost(false, false, false, false, false), (false, false));
        // Map screen always disables animation boost and clears grace.
        assert_eq!(compute_anim_boost(true, true, false, true, true), (false, true));
        assert!(!is_menu_page_id(MAP_PAGE_ID));
    }

    #[test]
    fn focus_handoff_releases_per_mod_cursor_visibility_once() {
        let gate = Focus::default();
        let scroll = ScrollInteraction::default();
        let wheel = AtomicI32::new(2);
        let cursor_shown = AtomicBool::new(true);
        let mut calls = Vec::new();

        // Yielding to VIUI must call set_cursor_visible(false) exactly once.
        gate.update(true, &scroll, &wheel, || {
            set_cursor_with(&cursor_shown, false, |v| calls.push(v));
        });
        assert!(!cursor_shown.load(Ordering::Acquire));
        assert_eq!(calls, vec![false]);

        // Repeated release when already hidden does not re-emit to the host.
        set_cursor_with(&cursor_shown, false, |v| calls.push(v));
        assert_eq!(calls, vec![false]);
    }
}
