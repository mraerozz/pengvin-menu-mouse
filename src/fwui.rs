//! Safe helpers for inspecting and focusing the title's `fwui` tree (build 1.0.2.1).

use pengvin_mod::hooks::{Memory, MemoryExt};

use crate::coords::Rect;

// Verified pre-boot entry hook RVAs and prologues for title build 1.0.2.1.
pub const FN_PAGE_ON_ATTACH_RVA: usize = 0x5949b30;
pub const PROLOGUE_PAGE_ON_ATTACH: &[u8] = &[0x56, 0x57, 0x48, 0x83, 0xec, 0x28];

pub const FN_PAGE_ON_DETACH_RVA: usize = 0x22bc450;
pub const PROLOGUE_PAGE_ON_DETACH: &[u8] = &[0x56, 0x57, 0x48, 0x83, 0xec, 0x28];

pub const FN_FWUI_UPDATE_RVA: usize = 0x22b2b80;
pub const PROLOGUE_FWUI_UPDATE: &[u8] = &[0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x30];

pub const FN_FWUI_MGR_UPDATE_RVA: usize = 0x526_acf0;
pub const PROLOGUE_FWUI_MGR_UPDATE: &[u8] =
    &[0x56, 0x57, 0x48, 0x81, 0xec, 0x88, 0x00, 0x00, 0x00];

pub const FN_SELECT_TAB_RVA: usize = 0x239_d1b0;
pub const PROLOGUE_SELECT_TAB: &[u8] = &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54];

pub const FN_SCALEFORM_ADVANCE_RVA: usize = 0x530_d870;
pub const PROLOGUE_SCALEFORM_ADVANCE: &[u8] = &[0x56, 0x48, 0x83, 0xec, 0x30];

pub const FN_FWUI_ANIM_UPDATE_RVA: usize = 0x591_bf0;
pub const PROLOGUE_FWUI_ANIM_UPDATE: &[u8] = &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54];

pub const FN_TRACK_GET_DURATION_RVA: usize = 0x591_f20;
pub const PROLOGUE_TRACK_GET_DURATION: &[u8] =
    &[0x48, 0x83, 0xec, 0x38, 0xc5, 0xf8, 0x29, 0x74, 0x24, 0x20];

// Verified UI background/vignette fade, full-screen fade, and 300ms alpha fade-in hooks.
pub const FN_UI_FADE_START_RVA: usize = 0x22f_d7b0;
pub const PROLOGUE_UI_FADE_START: &[u8] = &[0x56, 0x57, 0x8a, 0x44, 0x24, 0x38, 0x8b, 0x31];

pub const FN_SCREEN_FADE_CORE_RVA: usize = 0x323_8bb0;
pub const PROLOGUE_SCREEN_FADE_CORE: &[u8] = &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55];

pub const FN_FADE300_UPDATE_RVA: usize = 0x22c_9370;
pub const PROLOGUE_FADE300_UPDATE: &[u8] = &[0x56, 0x57, 0x48, 0x83, 0xec, 0x68];

pub const FN_UIFLOW_UPDATE_TRANS_RVA: usize = 0x196_9770;
pub const PROLOGUE_UIFLOW_UPDATE_TRANS: &[u8] = &[0x56, 0x57, 0x48, 0x83, 0xec, 0x38];

pub const FN_UIFLOW_FADE_DUR_MS_RVA: usize = 0x27e_8260;
pub const PROLOGUE_UIFLOW_FADE_DUR_MS: &[u8] =
    &[0x48, 0x83, 0xec, 0x38, 0xc5, 0xf8, 0x29, 0x74, 0x24, 0x20];

pub const FN_UIAPP_UPDATE_STREAMING_RVA: usize = 0x51d_9aa0;
pub const PROLOGUE_UIAPP_UPDATE_STREAMING: &[u8] =
    &[0x56, 0x48, 0x83, 0xec, 0x20, 0x48, 0x89, 0xce];

// Verified UIFlowStreamingGroup (vtable 0x658f0c0) exit-release and destructor hooks.
pub const VT_UIFLOW_STREAM_GROUP_RVA: usize = 0x658_f0c0;
pub const FN_STREAM_GROUP_RELEASE_RVA: usize = 0x402_c880;
pub const PROLOGUE_STREAM_GROUP_RELEASE: &[u8] = &[0x56, 0x57, 0x48, 0x83, 0xec, 0x28];
pub const FN_STREAM_GROUP_DTOR_RVA: usize = 0x402_c7b0;
pub const PROLOGUE_STREAM_GROUP_DTOR: &[u8] = &[0x56, 0x57, 0x48, 0x83, 0xec, 0x28];

// Verified virtualized DataList async shift pipeline (build 1.0.2.1):
// `DataSource::ShiftWindow` (0x2301ba0) mutates the VM window and posts `DataListWindowShifted`,
// which `ApplyWindowShift` (0x22e4500) applies to the UI `Recycler` and writes `[recycler+0x1e8]`.
pub const FN_RECYCLER_APPLY_SHIFT_RVA: usize = 0x22e_4500;
pub const PROLOGUE_RECYCLER_APPLY_SHIFT: &[u8] =
    &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54];
pub const MAX_RECYCLER_SHIFT_STEP: i32 = 3;

// Verified vtable RVAs for all 5 classes whose slot[1] (+0x8) is `Track::GetDuration` (0x591f20).
pub const VT_TRACK_UIFADE_RVA: usize = 0x61a_9110;
pub const VT_TRACK_VALUE_RVA: usize = 0x61a_91f0;
pub const VT_TRACK_WAIT_RVA: usize = 0x61a_9240;
pub const VT_TRACK_DELAY_RVA: usize = 0x61b_01e0;
pub const VT_TRACK_SCRFADE_RVA: usize = 0x61b_2600;

pub const PAUSE_PAGE_ID: u64 = 0xf513ba6d_770f1a11;
pub const SETTINGS_PAGE_ID: u64 = 0xea876174_2e95ba1e;
pub const LANDING_PAGE_ID: u64 = 0x44b19b07_9837fb2e;
pub const MAP_PAGE_ID: u64 = 0x9273ee38_8646b488;
pub const SETTINGS_VM_TABS_OFF: usize = 0xed8;
pub const SETTINGS_VM_TAB_IDX_OFF: usize = 0x1b6c;
pub const FN_SET_OBSERVABLE_INT_RVA: usize = 0x22c_d730;
pub const FN_REFRESH_SETTINGS_INFO_RVA: usize = 0x239_b480;
pub const DT_PAUSE_RVA: usize = 0xa94_3794;
pub const DT_GAME_RVA: usize = 0xabb_ef4c;

// Verified input-action table RVAs and hashes (matching PengVIn's RICO).
const ACTION_COUNT_RVA: usize = 0xab7_7bd4;
const ACTION_ARRAY_RVA: usize = 0xab7_7bd8;
const ACTION_STRIDE: usize = 0x160;
const ACTION_MAX: usize = 0x4000;

const PLAY_ACTION: u32 = 0x8fd0_15d8; // INPUT_MOVE_UP_ONLY
const MAP_ACTIONS: [u32; 2] = [0x6140_af6c, 0x8ddd_c16e];
const WHEEL_ACTIONS: [u32; 4] = [0xe71f_89b8, 0x93d6_723f, 0x77e5_6fb3, 0x7bf4_4e8b];
const FREE_MOVE_ACTIONS: [u32; 2] = [joaat("INPUT_MOVE_LR"), joaat("INPUT_MOVE_UD")];
const MENU_ACTIONS: [u32; 9] = [
    joaat("INPUT_FRONTEND_ACCEPT"),
    joaat("INPUT_FRONTEND_CANCEL"),
    joaat("INPUT_FRONTEND_UP"),
    joaat("INPUT_FRONTEND_DOWN"),
    joaat("INPUT_GAME_MENU_ACCEPT"),
    joaat("INPUT_GAME_MENU_CANCEL"),
    joaat("INPUT_GAME_MENU_UP"),
    joaat("INPUT_GAME_MENU_DOWN"),
    joaat("INPUT_CURSOR_ACCEPT"),
];

// Verified fwui globals & function RVAs.
const UI_SIZE_RVA: usize = 0x92D_7924;
const PRIMARY_FC_TYPE_RVA: usize = 0x686_89b8;
const SECONDARY_FC_TYPE_RVA: usize = 0x697_5eb8;
const FN_FIND_COMPONENT_RVA: usize = 0xc80c30;
const FN_IS_FOCUSABLE_RVA: usize = 0xc80b90;
// Scroll-aware screen-rect helper called by FocusNodeAtPoint (0x2a28222): computes global bounds
// and subtracts enclosing scroll-container offsets (0x108ac70).
const FN_GET_GLOBAL_RECT_RVA: usize = 0x108_abf0;
const FN_BAG_TO_OWNER_RVA: usize = 0x160_1b90;
const FN_GET_FOCUSED_NODE_RVA: usize = 0x1a3_f1e0;
const FN_RESOLVE_NODE_INDICES_RVA: usize = 0x2a2_94d0;
const FN_SET_FOCUS_PRIMARY_RVA: usize = 0x232_f300;
const FN_SET_FOCUS_SECONDARY_RVA: usize = 0x2a2_8820;
// Layout-pos hook delta helpers (Exit Game is visually moved via inline hook on 0x593e40).
const FN_GET_LAYOUT_POS_RVA: usize = 0x593_e40;
const FN_GET_LAYOUT_COMP_RVA: usize = 0x593_e80;
const FN_GET_LAYOUT_POS_RAW_RVA: usize = 0x593_e90;
const VT_COMP_BEHAVIOR_RVA: usize = 0x61b_ed90;
const ACCEPT_COMP_HASH: u32 = 0xc427_433c;

// Verified ScrollContainer / ScrollState / Recycler helpers (build 1.0.2.1).
// Virtualized lists use `SetScrollPosition` (0x2a3c3c0) for smooth pixel scrolling (which also
// computes exact `[state+0x18] = PosToIndex(y)` via 0x2a28bd0) paired with closed-loop
// `Recycler::UpdateVisibleWindow` (0x2a31e30) synced against `GetItemDataIndex(child0)` (0x2a31d70).
// Calling `NotifyContentScrollDelta` (0x2a3e840) at 385 Hz sub-frame rate double-posts async
// `ShiftWindowEvent`s before layout updates and over-shifts the pool, so we only call it on
// non-virtualized containers.
const FN_IS_SCROLL_CONTAINER_RVA: usize = 0x108_acd0;
const FN_GET_SCROLL_STATE_RVA: usize = 0x19d_b1e0;
const FN_GET_VIEWPORT_HEIGHT_RVA: usize = 0x585_e9c0;
const FN_GET_CONTENT_HEIGHT_RVA: usize = 0x585_e9f0;
const FN_SET_SCROLL_POS_RVA: usize = 0x2a3_c3c0;
const FN_NOTIFY_SCROLL_DELTA_RVA: usize = 0x2a3_e840;
const FN_GET_RECYCLER_RVA: usize = 0x2a3_c000;
const FN_GET_ITEM_DATA_IDX_RVA: usize = 0x2a3_1d70;
const FN_RECYCLER_UPDATE_WINDOW_RVA: usize = 0x2a3_1e30;

const MAX_CHILDREN: usize = 128;
const MAX_DEPTH: usize = 20;
const MAX_NODES: usize = 1500;

/// Compile-time lowercase JOAAT hash matching RAGE.
pub const fn joaat(text: &str) -> u32 {
    let bytes = text.as_bytes();
    let mut h: u32 = 0;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        let lower = if b >= b'A' && b <= b'Z' { b + 32 } else { b };
        h = h.wrapping_add(lower as u32);
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
        i += 1;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h = h.wrapping_add(h << 15);
    h
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MenuFlags {
    pub play_on: bool,
    pub menu_on: bool,
    pub map_on: bool,
    pub wheel_on: bool,
    pub free_move_on: bool,
}

impl MenuFlags {
    /// Returns true only on standard navigable menus (not gameplay, map, wheels, or photo mode).
    pub fn is_cursor_menu(self) -> bool {
        !self.play_on && self.menu_on && !self.map_on && !self.wheel_on && !self.free_move_on
    }
}

pub fn read_menu_flags(mem: Memory, base: usize) -> MenuFlags {
    let mut flags = MenuFlags::default();
    let Some(count) = read_u32(mem, base + ACTION_COUNT_RVA) else {
        return flags;
    };
    let Some(array) = read_usize(mem, base + ACTION_ARRAY_RVA) else {
        return flags;
    };
    if array < 0x10000 {
        return flags;
    }
    let count = (count as usize).min(ACTION_MAX);
    for i in 0..count {
        let entry = array + i * ACTION_STRIDE;
        let Some(state) = read_u32(mem, entry + 0x158) else {
            break;
        };
        if state & 2 == 0 {
            continue;
        }
        let Some(hash) = read_u32(mem, entry + 0x128) else {
            break;
        };
        if hash == PLAY_ACTION {
            flags.play_on = true;
        }
        if MENU_ACTIONS.contains(&hash) {
            flags.menu_on = true;
        }
        if MAP_ACTIONS.contains(&hash) {
            flags.map_on = true;
        }
        if WHEEL_ACTIONS.contains(&hash) {
            flags.wheel_on = true;
        }
        if FREE_MOVE_ACTIONS.contains(&hash) {
            flags.free_move_on = true;
        }
    }
    flags
}

pub fn read_ui_size(mem: Memory, base: usize) -> (u32, u32) {
    let w = read_u32(mem, base + UI_SIZE_RVA).unwrap_or(3840);
    let h = read_u32(mem, base + UI_SIZE_RVA + 4).unwrap_or(2160);
    (w, h)
}

pub fn read_fc_types(mem: Memory, base: usize) -> (u32, u32) {
    let primary = read_u32(mem, base + PRIMARY_FC_TYPE_RVA).unwrap_or(0);
    let secondary = read_u32(mem, base + SECONDARY_FC_TYPE_RVA).unwrap_or(0);
    (primary, secondary)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FcKind {
    Primary,
    Secondary,
}

#[derive(Clone, Copy, Debug)]
pub struct FocusLink {
    pub fc: usize,
    pub kind: FcKind,
    pub container: usize,
    pub node: usize,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct HitStats {
    pub visited: usize,
    pub fcs_found: usize,
    pub focusable: usize,
    pub rects_ok: usize,
    pub sample_raw: Option<Rect>,
    pub sample_raw2: Option<Rect>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    Button,
    Toggle,
    SliderOrStepper,
}

#[derive(Clone, Copy, Debug)]
pub struct HitCandidate {
    pub page: usize,
    pub page_id: u64,
    pub node: usize,
    pub fc: usize,
    pub kind: FcKind,
    pub container: usize,
    pub rect: Rect,
    pub depth: usize,
    pub has_accept: bool,
    pub row_kind: RowKind,
}

#[derive(Clone, Copy, Debug)]
pub enum TabHit {
    Index { index: usize, count: usize, rect: Rect },
    Prev { rect: Rect },
    Next { rect: Rect },
}

impl TabHit {
    pub fn rect(self) -> Rect {
        match self {
            Self::Index { rect, .. } | Self::Prev { rect } | Self::Next { rect } => rect,
        }
    }
}

#[repr(C)]
struct FocusResult {
    node: usize,
    child_idx: i32,
    data_idx: i32,
    col: i32,
    row: i32,
}

/// Picks the best candidate under `(sx, sy)`: deepest wins ties break by smallest area.
pub fn pick_best_hit(current: Option<HitCandidate>, next: HitCandidate) -> HitCandidate {
    match current {
        None => next,
        Some(best) => {
            if next.depth > best.depth
                || (next.depth == best.depth && next.rect.area() < best.rect.area())
            {
                next
            } else {
                best
            }
        }
    }
}

pub fn read_u8(mem: Memory, addr: usize) -> Option<u8> {
    if addr < 0x10000 {
        return None;
    }
    // SAFETY: any byte pattern is valid for u8, guarded by host memory read.
    unsafe { mem.read_val::<u8>(addr) }
}

pub fn read_u16(mem: Memory, addr: usize) -> Option<u16> {
    if addr < 0x10000 {
        return None;
    }
    unsafe { mem.read_val::<u16>(addr) }
}

pub fn write_u16(mem: Memory, addr: usize, val: u16) -> bool {
    if addr < 0x10000 {
        return false;
    }
    // SAFETY: guarded host write of a 2-byte scalar to a verified engine field.
    unsafe { mem.write(addr, &val.to_le_bytes()) }
}

pub fn read_u32(mem: Memory, addr: usize) -> Option<u32> {
    if addr < 0x10000 {
        return None;
    }
    unsafe { mem.read_val::<u32>(addr) }
}

pub fn read_u64(mem: Memory, addr: usize) -> Option<u64> {
    if addr < 0x10000 {
        return None;
    }
    unsafe { mem.read_val::<u64>(addr) }
}

pub fn read_usize(mem: Memory, addr: usize) -> Option<usize> {
    read_u64(mem, addr).map(|v| v as usize)
}

pub fn read_f32(mem: Memory, addr: usize) -> Option<f32> {
    read_u32(mem, addr).map(f32::from_bits)
}

pub fn write_u32(mem: Memory, addr: usize, val: u32) -> bool {
    if addr < 0x10000 {
        return false;
    }
    // SAFETY: guarded host write of a 4-byte scalar to a verified engine field.
    unsafe { mem.write(addr, &val.to_le_bytes()) }
}

/// Applies the difference between hooked `GetLayoutPos` and unhooked raw layout pos (Y-up -> Y-down).
pub fn apply_layout_delta(rect: Rect, hooked: [f32; 2], raw: [f32; 2]) -> Rect {
    if !hooked[0].is_finite()
        || !hooked[1].is_finite()
        || !raw[0].is_finite()
        || !raw[1].is_finite()
    {
        return rect;
    }
    let dx = hooked[0] - raw[0];
    let dy = raw[1] - hooked[1];
    if (dx.abs() > 1.0 || dy.abs() > 1.0) && dx.abs() < 4000.0 && dy.abs() < 4000.0 {
        Rect {
            x: rect.x + dx,
            y: rect.y + dy,
            w: rect.w,
            h: rect.h,
        }
    } else {
        rect
    }
}

fn adjust_for_layout_pos_hook(mem: Memory, base: usize, node: usize, rect: Rect) -> Rect {
    let mut hooked = [0.0f32; 2];
    if unsafe {
        mem.call_win64(
            base + FN_GET_LAYOUT_POS_RVA,
            &[node as u64, hooked.as_mut_ptr() as u64],
        )
    }
    .is_err()
    {
        return rect;
    }
    let Ok(comp) = (unsafe { mem.call_win64(base + FN_GET_LAYOUT_COMP_RVA, &[node as u64]) }) else {
        return rect;
    };
    if (comp as usize) < 0x10000 {
        return rect;
    }
    let mut raw = [0.0f32; 2];
    if unsafe {
        mem.call_win64(
            base + FN_GET_LAYOUT_POS_RAW_RVA,
            &[comp, raw.as_mut_ptr() as u64],
        )
    }
    .is_err()
    {
        return rect;
    }
    apply_layout_delta(rect, hooked, raw)
}

fn has_accept_behavior(mem: Memory, base: usize, node: usize) -> bool {
    let Some(bag) = read_usize(mem, node + 0x78) else {
        return false;
    };
    if bag < 0x10000 {
        return false;
    }
    let Some(arr) = read_usize(mem, bag) else {
        return false;
    };
    let cnt = read_u32(mem, bag + 8).map_or(0, |v| (v & 0xffff) as usize);
    if arr < 0x10000 || cnt == 0 || cnt > 32 {
        return false;
    }
    let want_vt = base + VT_COMP_BEHAVIOR_RVA;
    for i in 0..cnt {
        let Some(comp) = read_usize(mem, arr + i * 8) else {
            continue;
        };
        if comp < 0x10000 {
            continue;
        }
        if read_usize(mem, comp) == Some(want_vt)
            && read_u32(mem, comp + 0x38) == Some(ACCEPT_COMP_HASH)
        {
            return true;
        }
    }
    false
}

pub fn get_global_rect(mem: Memory, base: usize, node: usize) -> Option<Rect> {
    if node < 0x10000 {
        return None;
    }
    let mut raw = [0.0f32; 4];
    let args = [node as u64, raw.as_mut_ptr() as u64];
    // SAFETY: called on the fwui UI thread inside a fault-guarded Win64 call.
    unsafe { mem.call_win64(base + FN_GET_GLOBAL_RECT_RVA, &args) }.ok()?;
    let rect = Rect { x: raw[0], y: raw[1], w: raw[2], h: raw[3] };
    if rect.x.is_finite() && rect.y.is_finite() && rect.w.is_finite() && rect.h.is_finite() {
        Some(rect)
    } else {
        None
    }
}

fn is_focusable(mem: Memory, base: usize, node: usize) -> bool {
    if node < 0x10000 {
        return false;
    }
    if read_u8(mem, node + 0x154) == Some(0) {
        return false;
    }
    let args = [node as u64];
    unsafe { mem.call_win64(base + FN_IS_FOCUSABLE_RVA, &args) }
        .is_ok_and(|rax| (rax & 0xff) != 0)
}

fn find_focus_controller(
    mem: Memory,
    base: usize,
    node: usize,
    types: (u32, u32),
) -> Option<(usize, FcKind)> {
    if (types.0 == 0 && types.1 == 0) || node < 0x10000 {
        return None;
    }
    let bag = read_usize(mem, node + 0x78)?;
    if bag < 0x10000 {
        return None;
    }
    if types.0 != 0 {
        let args = [bag as u64, u64::from(types.0)];
        if let Ok(fc) = unsafe { mem.call_win64(base + FN_FIND_COMPONENT_RVA, &args) }
            && (fc as usize) >= 0x10000
        {
            return Some((fc as usize, FcKind::Primary));
        }
    }
    if types.1 != 0 {
        let args = [bag as u64, u64::from(types.1)];
        if let Ok(fc) = unsafe { mem.call_win64(base + FN_FIND_COMPONENT_RVA, &args) }
            && (fc as usize) >= 0x10000
        {
            return Some((fc as usize, FcKind::Secondary));
        }
    }
    None
}

pub fn get_focused_node(mem: Memory, base: usize, fc: usize, kind: FcKind) -> Option<usize> {
    if fc < 0x10000 {
        return None;
    }
    let bag = read_usize(mem, fc + 0x30)?;
    if bag < 0x10000 {
        return None;
    }
    let owner = unsafe { mem.call_win64(base + FN_BAG_TO_OWNER_RVA, &[bag as u64]) }.ok()?;
    let (off0, off1) = match kind {
        FcKind::Primary => (0x78, 0x80),
        FcKind::Secondary => (0x70, 0x78),
    };
    let p0 = read_usize(mem, fc + off0)?;
    let p1 = read_usize(mem, fc + off1)?;
    if p0 < 0x10000 {
        return None;
    }
    let node = unsafe { mem.call_win64(base + FN_GET_FOCUSED_NODE_RVA, &[p0 as u64, p1 as u64, owner]) }
        .ok()? as usize;
    (node >= 0x10000).then_some(node)
}

fn focus_single(mem: Memory, base: usize, link: FocusLink) -> bool {
    let mut child_idx = -1i32;
    let mut data_idx = -1i32;
    let mut col = -1i32;
    let mut row = -1i32;
    let resolve_args = [
        link.container as u64,
        link.node as u64,
        std::ptr::addr_of_mut!(child_idx) as u64,
        std::ptr::addr_of_mut!(data_idx) as u64,
        std::ptr::addr_of_mut!(col) as u64,
        std::ptr::addr_of_mut!(row) as u64,
    ];
    let _ = unsafe { mem.call_win64(base + FN_RESOLVE_NODE_INDICES_RVA, &resolve_args) };

    let result = FocusResult {
        node: link.node,
        child_idx,
        data_idx,
        col,
        row,
    };
    let set_args = [
        link.fc as u64,
        std::ptr::addr_of!(result) as u64,
        1u64, // reason = 1 (direct focus selection)
    ];
    let set_rva = match link.kind {
        FcKind::Primary => FN_SET_FOCUS_PRIMARY_RVA,
        FcKind::Secondary => FN_SET_FOCUS_SECONDARY_RVA,
    };
    unsafe { mem.call_win64(base + set_rva, &set_args) }.is_ok()
}

/// Focuses any enclosing parent FocusControllers top-down before focusing `target`.
pub fn focus_chain_and_node(mem: Memory, base: usize, target: HitCandidate) -> bool {
    let fc_types = read_fc_types(mem, base);
    let mut chain = Vec::with_capacity(4);
    chain.push(FocusLink {
        fc: target.fc,
        kind: target.kind,
        container: target.container,
        node: target.node,
    });

    // Walk up from target.container looking for parent FocusControllers (nested grids/lists).
    let mut last_fc_owner = target.container;
    let mut child_node = target.container;
    for _ in 0..8 {
        let Some(parent) = read_usize(mem, child_node + 0x70) else {
            break;
        };
        if parent < 0x10000 || parent == child_node {
            break;
        }
        if let Some((parent_fc, parent_kind)) = find_focus_controller(mem, base, parent, fc_types)
            && parent_fc != chain.last().map_or(0, |l| l.fc)
        {
            chain.push(FocusLink {
                fc: parent_fc,
                kind: parent_kind,
                container: parent,
                node: last_fc_owner,
            });
            last_fc_owner = parent;
        }
        child_node = parent;
    }

    let mut ok = true;
    for link in chain.into_iter().rev() {
        if get_focused_node(mem, base, link.fc, link.kind) != Some(link.node) {
            ok &= focus_single(mem, base, link);
        }
    }
    ok
}

/// Classifies a wide Settings row from its visible descendant rects and focusable flags.
pub fn classify_row_from_rects(row_rect: Rect, children: &[(Rect, bool)]) -> RowKind {
    let mut has_right_control = false;
    for &(r, focusable) in children {
        if focusable
            && r.x >= row_rect.x + row_rect.w * 0.55
            && r.w >= 48.0
            && r.w <= 280.0
            && r.h >= 32.0
            && r.h <= 120.0
        {
            return RowKind::Toggle;
        }
        let is_tiny_chevron = r.w <= 56.0 && r.x >= row_rect.x + row_rect.w - 110.0;
        if !is_tiny_chevron
            && r.x >= row_rect.x + row_rect.w * 0.45
            && r.x + r.w <= row_rect.x + row_rect.w + 8.0
            && r.w >= 56.0
            && r.w <= row_rect.w * 0.55
            && r.h >= 8.0
            && r.h <= row_rect.h * 0.95
        {
            has_right_control = true;
        }
    }
    if has_right_control {
        RowKind::SliderOrStepper
    } else {
        RowKind::Button
    }
}

fn classify_settings_row(mem: Memory, base: usize, row_node: usize, row_rect: Rect) -> RowKind {
    let mut rects: Vec<(Rect, bool)> = Vec::with_capacity(16);
    let mut stack: Vec<(usize, usize)> = Vec::with_capacity(16);
    stack.push((row_node, 0));
    let mut visited = 0usize;

    while let Some((node, depth)) = stack.pop() {
        if depth >= 6 || visited >= 64 {
            continue;
        }
        let Some(nch) = read_u32(mem, node + 0x16c).map(|n| n as usize) else {
            continue;
        };
        if nch == 0 || nch > MAX_CHILDREN {
            continue;
        }
        let Some(ch_arr) = read_usize(mem, node + 0x170) else {
            continue;
        };
        if ch_arr < 0x10000 {
            continue;
        }
        for i in 0..nch {
            if visited >= 64 {
                break;
            }
            let Some(child) = read_usize(mem, ch_arr + i * 8) else {
                continue;
            };
            if child < 0x10000 || read_usize(mem, child + 0x70) != Some(node) {
                continue;
            }
            if read_u8(mem, child + 0x154) == Some(0) {
                continue;
            }
            visited += 1;
            let focusable = is_focusable(mem, base, child);
            if let Some(r) = get_global_rect(mem, base, child) {
                rects.push((r, focusable));
                if focusable
                    && r.x >= row_rect.x + row_rect.w * 0.55
                    && r.w >= 48.0
                    && r.w <= 280.0
                    && r.h >= 32.0
                    && r.h <= 120.0
                {
                    return RowKind::Toggle;
                }
            }
            if depth + 1 < 6 {
                stack.push((child, depth + 1));
            }
        }
    }

    classify_row_from_rects(row_rect, &rects)
}

fn is_wide_settings_row(page_id: u64, has_accept: bool, rect: Rect) -> bool {
    !has_accept
        && page_id != PAUSE_PAGE_ID
        && page_id != LANDING_PAGE_ID
        && rect.w >= 650.0
        && rect.h >= 50.0
        && rect.h <= 250.0
}

fn rect_center_inside(inner: Rect, outer: Rect) -> bool {
    let cx = inner.x + inner.w * 0.5;
    let cy = inner.y + inner.h * 0.5;
    outer.contains(cx, cy)
}

/// Hit-tests the topmost visible attached page at stage coordinates `(sx, sy)`.
pub fn hit_test_pages(
    mem: Memory,
    base: usize,
    pages_top_first: &[usize],
    sx: f32,
    sy: f32,
    stage: Rect,
    scroll_clip: Option<(usize, Rect)>,
) -> (Option<HitCandidate>, HitStats) {
    let mut stats = HitStats::default();
    let fc_types = read_fc_types(mem, base);
    if fc_types.0 == 0 && fc_types.1 == 0 {
        return (None, stats);
    }

    for &page in pages_top_first {
        if page < 0x10000 {
            continue;
        }
        if read_u8(mem, page + 0x154) == Some(0) {
            continue;
        }
        let page_id = read_u64(mem, page + 0x80).unwrap_or(0);
        let mut best = None;
        let mut visited = 0usize;
        let mut root_fc =
            find_focus_controller(mem, base, page, fc_types).map(|(fc, kind)| (fc, kind, page));
        if root_fc.is_none() {
            let mut cur = page;
            for _ in 0..6 {
                let Some(parent) = read_usize(mem, cur + 0x70) else {
                    break;
                };
                if parent < 0x10000 || parent == cur {
                    break;
                }
                if let Some((fc, kind)) = find_focus_controller(mem, base, parent, fc_types) {
                    root_fc = Some((fc, kind, parent));
                    break;
                }
                cur = parent;
            }
        }
        if root_fc.is_some() {
            stats.fcs_found += 1;
        }
        walk_node(
            mem,
            base,
            fc_types,
            page,
            page_id,
            page,
            root_fc,
            None,
            scroll_clip,
            0,
            sx,
            sy,
            stage,
            &mut visited,
            &mut stats,
            &mut best,
        );
        stats.visited += visited;
        if best.is_some() {
            return (best, stats);
        }
    }
    (None, stats)
}

#[allow(clippy::too_many_arguments)]
fn walk_node(
    mem: Memory,
    base: usize,
    fc_types: (u32, u32),
    page: usize,
    page_id: u64,
    node: usize,
    enclosing_fc: Option<(usize, FcKind, usize)>,
    enclosing_row_rect: Option<Rect>,
    scroll_clip: Option<(usize, Rect)>,
    depth: usize,
    sx: f32,
    sy: f32,
    stage: Rect,
    visited: &mut usize,
    stats: &mut HitStats,
    best: &mut Option<HitCandidate>,
) {
    if node < 0x10000 || depth > MAX_DEPTH || *visited >= MAX_NODES {
        return;
    }
    *visited += 1;

    if read_u8(mem, node + 0x154) == Some(0) {
        return;
    }
    // Never hit-test children inside a ScrollContainer if the cursor is outside its viewport.
    if let Some((sc_node, vp)) = scroll_clip
        && node == sc_node
        && !vp.contains(sx, sy)
    {
        return;
    }

    let mut next_row_rect = enclosing_row_rect;

    if let Some((fc, kind, container)) = enclosing_fc
        && is_focusable(mem, base, node)
    {
        stats.focusable += 1;
        if let Some(raw_rect) = get_global_rect(mem, base, node) {
            let rect = adjust_for_layout_pos_hook(mem, base, node, raw_rect);
            stats.rects_ok += 1;
            if stats.sample_raw.is_none() {
                stats.sample_raw = Some(rect);
            } else if stats.sample_raw2.is_none() {
                stats.sample_raw2 = Some(rect);
            }
            let oversized = rect.h > 420.0 || rect.h > stage.h * 0.22;
            let suppressed_inner = enclosing_row_rect
                .is_some_and(|rr| rect.w < rr.w * 0.5 && rect_center_inside(rect, rr));
            if !oversized && !suppressed_inner && rect.is_valid_item(stage) && rect.contains(sx, sy) {
                let has_accept = has_accept_behavior(mem, base, node);
                let is_wide = is_wide_settings_row(page_id, has_accept, rect);
                let row_kind = if is_wide {
                    next_row_rect = Some(rect);
                    classify_settings_row(mem, base, node, rect)
                } else {
                    RowKind::Button
                };
                let cand = HitCandidate {
                    page,
                    page_id,
                    node,
                    fc,
                    kind,
                    container,
                    rect,
                    depth,
                    has_accept,
                    row_kind,
                };
                *best = Some(pick_best_hit(*best, cand));
            }
        }
    }

    let next_fc = find_focus_controller(mem, base, node, fc_types)
        .map(|(fc, kind)| {
            stats.fcs_found += 1;
            (fc, kind, node)
        })
        .or(enclosing_fc);

    let Some(nch) = read_u32(mem, node + 0x16c).map(|n| n as usize) else {
        return;
    };
    if nch == 0 || nch > MAX_CHILDREN {
        return;
    }
    let Some(ch_arr) = read_usize(mem, node + 0x170) else {
        return;
    };
    if ch_arr < 0x10000 {
        return;
    }

    for i in 0..nch {
        if *visited >= MAX_NODES {
            break;
        }
        let Some(child) = read_usize(mem, ch_arr + i * 8) else {
            continue;
        };
        if child < 0x10000 {
            continue;
        }
        // Strict parent back-pointer check: prevents walking non-container nodes (e.g. fwuiText).
        if read_usize(mem, child + 0x70) != Some(node) {
            continue;
        }
        walk_node(
            mem,
            base,
            fc_types,
            page,
            page_id,
            child,
            next_fc,
            next_row_rect,
            scroll_clip,
            depth + 1,
            sx,
            sy,
            stage,
            visited,
            stats,
            best,
        );
    }
}

/// Scans visible attached pages for a horizontal top tab bar strip and hit-tests `(sx, sy)`.
pub fn find_tab_bar_hit(
    mem: Memory,
    base: usize,
    pages_top_first: &[usize],
    sx: f32,
    sy: f32,
    stage: Rect,
) -> Option<TabHit> {
    if sy > stage.h * 0.25 {
        return None;
    }

    let mut best_strip: Option<(bool, usize, f32, Vec<Rect>)> = None;
    for &page in pages_top_first {
        if page < 0x10000 || read_u8(mem, page + 0x154) == Some(0) {
            continue;
        }
        let mut visited = 0usize;
        scan_tab_strips(mem, base, page, 0, sy, stage, &mut visited, &mut best_strip);
    }

    let (_, _, _, tabs) = best_strip?;
    if tabs.len() < 2 {
        return None;
    }

    for (i, &r) in tabs.iter().enumerate() {
        if r.contains(sx, sy) {
            return Some(TabHit::Index {
                index: i,
                count: tabs.len(),
                rect: r,
            });
        }
    }

    let band_top = tabs.iter().map(|t| t.y).fold(f32::INFINITY, f32::min) - 12.0;
    let band_bot = tabs
        .iter()
        .map(|t| t.y + t.h)
        .fold(f32::NEG_INFINITY, f32::max)
        + 12.0;
    if sy >= band_top && sy <= band_bot {
        let first = tabs[0];
        if sx >= first.x - 240.0 && sx < first.x {
            return Some(TabHit::Prev {
                rect: Rect {
                    x: (first.x - 200.0).max(0.0),
                    y: first.y,
                    w: 200.0,
                    h: first.h,
                },
            });
        }
        let last = tabs[tabs.len() - 1];
        if sx > last.x + last.w && sx <= last.x + last.w + 240.0 {
            return Some(TabHit::Next {
                rect: Rect {
                    x: last.x + last.w,
                    y: last.y,
                    w: 200.0,
                    h: last.h,
                },
            });
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn scan_tab_strips(
    mem: Memory,
    base: usize,
    node: usize,
    depth: usize,
    sy: f32,
    stage: Rect,
    visited: &mut usize,
    best_strip: &mut Option<(bool, usize, f32, Vec<Rect>)>,
) {
    if node < 0x10000 || depth > 14 || *visited >= 300 {
        return;
    }
    *visited += 1;
    if read_u8(mem, node + 0x154) == Some(0) {
        return;
    }

    let Some(nch) = read_u32(mem, node + 0x16c).map(|n| n as usize) else {
        return;
    };
    if nch == 0 || nch > MAX_CHILDREN {
        return;
    }
    let Some(ch_arr) = read_usize(mem, node + 0x170) else {
        return;
    };
    if ch_arr < 0x10000 {
        return;
    }

    let mut direct_children = Vec::new();
    let mut tab_rects = Vec::new();
    for i in 0..nch {
        let Some(child) = read_usize(mem, ch_arr + i * 8) else {
            continue;
        };
        if child < 0x10000 || read_usize(mem, child + 0x70) != Some(node) {
            continue;
        }
        if read_u8(mem, child + 0x154) == Some(0) {
            continue;
        }
        direct_children.push(child);
        if let Some(r) = get_global_rect(mem, base, child)
            && r.w >= 45.0
            && r.w <= stage.w * 0.45
            && r.h >= 24.0
            && r.h <= 220.0
            && r.y >= 0.0
            && r.y + r.h <= stage.h * 0.26
        {
            tab_rects.push(r);
        }
    }

    if tab_rects.len() >= 2 {
        let ref_y = tab_rects[0].y;
        let same_row = tab_rects.iter().all(|r| (r.y - ref_y).abs() <= 45.0);
        if same_row {
            tab_rects.sort_by(|a, b| a.x.total_cmp(&b.x));
            let non_overlapping = tab_rects
                .windows(2)
                .all(|w| w[1].x >= w[0].x + w[0].w * 0.4);
            if non_overlapping {
                let top = tab_rects.iter().map(|t| t.y).fold(f32::INFINITY, f32::min) - 12.0;
                let bot = tab_rects
                    .iter()
                    .map(|t| t.y + t.h)
                    .fold(f32::NEG_INFINITY, f32::max)
                    + 12.0;
                let contains_y = sy >= top && sy <= bot;
                let count = tab_rects.len();
                let replace = match best_strip {
                    None => true,
                    Some((b_cy, b_cnt, b_top, _)) => {
                        (contains_y && !*b_cy)
                            || (contains_y == *b_cy && count > *b_cnt)
                            || (contains_y == *b_cy && count == *b_cnt && top < *b_top)
                    }
                };
                if replace {
                    *best_strip = Some((contains_y, count, top, tab_rects));
                }
            }
        }
    }

    for child in direct_children {
        if *visited >= 300 {
            break;
        }
        scan_tab_strips(mem, base, child, depth + 1, sy, stage, visited, best_strip);
    }
}

/// Calls `GFx::Movie::Advance(movie, extra_dt, catchup, false)` directly to bypass
/// `sf_advance_inner`'s hard `1.0 / fps` per-tick clamp while a menu is open.
pub fn advance_scaleform_movie(
    mem: Memory,
    mem_ext: MemoryExt,
    wrapper: usize,
    extra_dt: f32,
    catchup: u32,
) -> bool {
    if wrapper < 0x10000 || !extra_dt.is_finite() || extra_dt <= 0.0 || catchup == 0 {
        return false;
    }
    let Some(movie) = read_usize(mem, wrapper + 0xc0) else {
        return false;
    };
    if movie < 0x10000 {
        return false;
    }
    let flags = read_u8(mem, wrapper + 0xcc).unwrap_or(0x50);
    // Bit 0x10 = paused/disabled in Scaleform::Advance; bit 0x40 = rebuild pending.
    if flags & 0x50 != 0 {
        return false;
    }
    let Some(vtable) = read_usize(mem, movie) else {
        return false;
    };
    if vtable < 0x10000 {
        return false;
    }
    let Some(adv_fn_addr) = read_usize(mem, vtable + 0xb0) else {
        return false;
    };
    if adv_fn_addr < 0x10000 {
        return false;
    }
    mem_ext
        .run_guarded(|| unsafe {
            let adv_fn: unsafe extern "win64" fn(usize, f32, u32, u8) =
                std::mem::transmute(adv_fn_addr);
            adv_fn(movie, extra_dt, catchup, 0);
        })
        .is_ok()
}

/// Jumps directly to `target_index` on `SettingsVM` in one frame (without stepping through
/// intermediate tabs via Q/E). Works for both stock Settings and PengVIn Settings.
pub fn select_settings_tab(mem: Memory, base: usize, vm: usize, target_index: usize) -> bool {
    if vm < 0x10000 || target_index >= 32 {
        return false;
    }
    let tabs = vm + SETTINGS_VM_TABS_OFF;
    let Some(vt) = read_usize(mem, tabs) else {
        return false;
    };
    if vt < 0x10000 {
        return false;
    }
    let Some(get_count_addr) = read_usize(mem, vt + 0x78) else {
        return false;
    };
    if get_count_addr < 0x10000 {
        return false;
    }
    let live_count = unsafe { mem.call_win64(get_count_addr, &[tabs as u64]) }
        .ok()
        .map(|v| (v as u32) as usize)
        .unwrap_or(0);
    if live_count == 0 || live_count > 32 || target_index >= live_count {
        return false;
    }
    if read_u32(mem, vm + SETTINGS_VM_TAB_IDX_OFF) == Some(target_index as u32) {
        return true;
    }
    if unsafe {
        mem.call_win64(
            base + FN_SET_OBSERVABLE_INT_RVA,
            &[(vm + SETTINGS_VM_TAB_IDX_OFF) as u64, target_index as u64, 0],
        )
    }
    .is_err()
    {
        return false;
    }
    if unsafe { mem.call_win64(base + FN_SELECT_TAB_RVA, &[vm as u64]) }.is_err() {
        return false;
    }
    let _ = unsafe { mem.call_win64(base + FN_REFRESH_SETTINGS_INFO_RVA, &[vm as u64]) };
    read_u32(mem, vm + SETTINGS_VM_TAB_IDX_OFF) == Some(target_index as u32)
}

/// Steps `fwui::Animation::Update(anim, scale, override_dt)` directly inside a fault guard
/// to finish multi-stage chained tracks in a single frame when Instant animations is on.
pub fn step_fwui_anim_update(
    mem_ext: MemoryExt,
    base: usize,
    anim: usize,
    scale: f32,
    override_dt: f32,
) -> bool {
    if anim < 0x10000 {
        return false;
    }
    let fn_addr = base + FN_FWUI_ANIM_UPDATE_RVA;
    mem_ext
        .run_guarded(|| unsafe {
            let f: unsafe extern "win64" fn(usize, f32, f32) = std::mem::transmute(fn_addr);
            f(anim, scale, override_dt);
        })
        .is_ok()
}

/// Preserve the original 420 stage pixels at 60 Hz and bound catch-up after a stall.
fn scroll_step_limit(dt_sec: f32) -> f32 {
    420.0 * 60.0 * dt_sec.clamp(0.001, 0.05)
}

/// Live state of a virtualized `fwuiDataList` recycler attached to a `ScrollContainer`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScrollRecyclerInfo {
    pub recycler: usize,
    pub total_items: u32,
    pub pool_size: u32,
    /// First materialized data index inferred from `ch_arr` via `GetItemDataIndex` (`0x2a31d70`).
    pub actual_first: u32,
    /// Raw `[recycler+0x1e8]` field (diagnostic).
    pub win_start: u32,
    /// Exact data index at the current scroll pixel offset (`[state+0x18]`, computed by `PosToIndex`).
    pub top_idx: u32,
    /// `true` when `nch == pool_cap` and at least one pooled child reports a valid data index.
    pub consistent: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct ScrollInfo {
    pub scroll_node: usize,
    pub state: usize,
    pub viewport_rect: Rect,
    /// Normalized pixel scroll offset in `[0.0, max_scroll]` (`0.0` = top, `max_scroll` = bottom).
    pub scroll_y: f32,
    pub max_scroll: f32,
    pub view_h: f32,
    pub content_h: f32,
    /// `true` when raw `[state+0x14]` lives in `[0, max_scroll]`; `false` for `[-max_scroll, 0]`.
    pub positive_axis: bool,
    /// Present when the container is backed by a virtualized recycler (`total_items > pool_size`).
    pub recycler: Option<ScrollRecyclerInfo>,
}

fn estimate_row_metrics(view_h: f32, content_h: f32, total_items: u32) -> (f32, u32) {
    let avg_row_h = if total_items > 0 && content_h > 0.0 && content_h.is_finite() {
        (content_h / total_items as f32).clamp(40.0, 320.0)
    } else {
        137.0
    };
    let vis_rows = (view_h.max(avg_row_h) / avg_row_h).ceil() as u32;
    (avg_row_h, vis_rows)
}

/// Computes the ideal `first_idx` for a virtualized recycler pool so the visible viewport starting
/// at `top_idx` is centered inside `[first_idx .. first_idx + pool_size]` with margin on both ends.
#[cfg(test)]
pub fn compute_recycler_window_target(
    top_idx: u32,
    view_h: f32,
    content_h: f32,
    total_items: u32,
    pool_size: u32,
) -> u32 {
    compute_recycler_window_target_with_lookahead(
        top_idx,
        None,
        view_h,
        content_h,
        total_items,
        pool_size,
    )
}

/// Like [`compute_recycler_window_target`], but when actively scrolling toward `target_top_idx`,
/// biases `want_first` ahead in the scroll direction while NEVER evicting currently visible rows.
pub fn compute_recycler_window_target_with_lookahead(
    top_idx: u32,
    target_top_idx: Option<u32>,
    view_h: f32,
    content_h: f32,
    total_items: u32,
    pool_size: u32,
) -> u32 {
    if total_items <= pool_size || pool_size == 0 {
        return 0;
    }
    let (_, vis_rows) = estimate_row_metrics(view_h, content_h, total_items);
    let spare = pool_size.saturating_sub(vis_rows);
    let head_buf = if spare >= 4 {
        spare / 2
    } else {
        spare.min(2)
    };
    let max_first = total_items.saturating_sub(pool_size);
    let centered = top_idx.saturating_sub(head_buf).min(max_first);
    let Some(goal_top) = target_top_idx else {
        return centered;
    };
    if goal_top == top_idx || spare < 2 {
        return centered;
    }
    let pad = if spare >= 4 { 1 } else { 0 };
    let min_safe = (top_idx + vis_rows + pad)
        .saturating_sub(pool_size)
        .min(max_first);
    let max_safe = top_idx.saturating_sub(pad).min(max_first);
    if min_safe > max_safe {
        return centered;
    }
    let goal_centered = goal_top.saturating_sub(head_buf).min(max_first);
    goal_centered.clamp(min_safe, max_safe)
}

/// Computes a bounded, wrap-safe signed row shift from `actual_first` toward `want_first`.
/// Guarantees `0 <= actual_first + delta <= total_items - pool_size` so `DataSource::ShiftWindow`
/// can never trigger modulo wraparound.
pub fn compute_safe_recycler_delta(
    actual_first: u32,
    want_first: u32,
    total_items: u32,
    pool_size: u32,
    max_step: i32,
) -> i32 {
    if total_items <= pool_size || pool_size == 0 || max_step <= 0 {
        return 0;
    }
    let max_first = total_items.saturating_sub(pool_size);
    let cur = actual_first.min(max_first) as i32;
    let dst = want_first.min(max_first) as i32;
    let raw = (dst - cur).clamp(-max_step, max_step);
    let next = (cur + raw).clamp(0, max_first as i32);
    next - cur
}

/// Clamps `proposed_y` so a virtualized list's viewport never scrolls past the currently
/// materialized pool `[actual_first .. actual_first + pool_size)` while an async shift is in
/// flight, without ever pulling `scroll_y` backwards against the user's scroll direction.
pub fn clamp_scroll_to_recycler_pool(
    current_y: f32,
    proposed_y: f32,
    view_h: f32,
    content_h: f32,
    max_scroll: f32,
    recycler: ScrollRecyclerInfo,
) -> f32 {
    if !proposed_y.is_finite()
        || !current_y.is_finite()
        || max_scroll <= 0.0
        || recycler.total_items <= recycler.pool_size
        || recycler.pool_size == 0
    {
        return proposed_y.clamp(0.0, max_scroll.max(0.0));
    }
    let (avg_row_h, vis_rows) = estimate_row_metrics(view_h, content_h, recycler.total_items);
    let spare = recycler.pool_size.saturating_sub(vis_rows);
    let margin_rows = (spare as f32 * 0.25).clamp(0.25, 1.0);
    let safe_min_y = if recycler.actual_first == 0 {
        0.0
    } else {
        // Ensure upward scrolling can always reach `actual_first` so lookahead shifts never stall.
        let min_by_margin = (recycler.actual_first as f32 + margin_rows) * avg_row_h;
        let max_floor = (recycler.actual_first as f32 + 0.5) * avg_row_h;
        min_by_margin.min(max_floor).clamp(0.0, max_scroll)
    };
    let safe_max_y = if recycler.actual_first + recycler.pool_size >= recycler.total_items {
        max_scroll
    } else {
        // Ensure downward scrolling can always reach at least `actual_first + 2.5` rows so
        // `top_idx` reaches `actual_first + 2` and lookahead can always advance `actual_first`.
        let max_by_pool =
            ((recycler.actual_first + recycler.pool_size) as f32 - margin_rows) * avg_row_h
                - view_h;
        let min_ceiling = (recycler.actual_first as f32 + 2.5) * avg_row_h;
        max_by_pool.max(min_ceiling).clamp(0.0, max_scroll)
    };
    let target = proposed_y.clamp(0.0, max_scroll);
    if target > current_y {
        target.min(safe_max_y.max(current_y))
    } else if target < current_y {
        target.max(safe_min_y.min(current_y))
    } else {
        target
    }
}

impl ScrollInfo {
    pub fn norm_to_raw(self, norm_y: f32) -> f32 {
        let clamped = norm_y.clamp(0.0, self.max_scroll.max(0.0));
        if self.positive_axis { clamped } else { -clamped }
    }
}

/// Moves `current` toward `target` at the capped drag speed.
pub fn step_capped_scroll(current: f32, target: f32, dt_sec: f32) -> (f32, bool) {
    let diff = target - current;
    if diff.abs() <= 1.0 || !diff.is_finite() {
        return (target, true);
    }
    let lim = scroll_step_limit(dt_sec);
    if diff.abs() <= lim {
        (target, true)
    } else {
        (current + diff.signum() * lim, false)
    }
}

/// Window-pixel geometry for the interactive right-edge scrollbar track and thumb.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollbarGeom {
    pub track: Rect,
    pub hit: Rect,
    pub thumb: Rect,
    pub travel: f32,
}

pub fn compute_scrollbar_geom(
    vp_win: Rect,
    scroll_y: f32,
    max_scroll: f32,
    view_h: f32,
    content_h: f32,
    u: f32,
) -> Option<ScrollbarGeom> {
    if !vp_win.w.is_finite()
        || !vp_win.h.is_finite()
        || vp_win.w < 40.0
        || vp_win.h < 40.0
        || max_scroll <= 1.0
        || content_h <= view_h
        || view_h <= 1.0
    {
        return None;
    }
    let track_w = (8.0 * u).clamp(5.0, 14.0);
    let track_x = vp_win.x + vp_win.w + 4.0 * u;
    let track = Rect {
        x: track_x,
        y: vp_win.y,
        w: track_w,
        h: vp_win.h,
    };
    let hit = Rect {
        x: vp_win.x + vp_win.w - 14.0 * u,
        y: vp_win.y - 6.0 * u,
        w: 38.0 * u,
        h: vp_win.h + 12.0 * u,
    };
    let ratio = (view_h / content_h).clamp(0.08, 1.0);
    let thumb_h = (vp_win.h * ratio).max(32.0 * u).min(vp_win.h);
    let travel = (vp_win.h - thumb_h).max(1.0);
    let frac = (scroll_y / max_scroll).clamp(0.0, 1.0);
    let thumb = Rect {
        x: track_x,
        y: vp_win.y + frac * travel,
        w: track_w,
        h: thumb_h,
    };
    Some(ScrollbarGeom {
        track,
        hit,
        thumb,
        travel,
    })
}

pub fn scrollbar_drag_to_scroll_y(
    geom: ScrollbarGeom,
    pointer_y: f32,
    grab_offset_y: f32,
    max_scroll: f32,
) -> f32 {
    if max_scroll <= 0.0 || geom.travel <= 0.0 {
        return 0.0;
    }
    let new_thumb_y = (pointer_y - grab_offset_y).clamp(geom.track.y, geom.track.y + geom.travel);
    let frac = ((new_thumb_y - geom.track.y) / geom.travel).clamp(0.0, 1.0);
    frac * max_scroll
}

/// Ease toward the target with the same speed limit as thumb dragging.
pub fn step_smooth_scroll(current: f32, target: f32, dt_sec: f32) -> (f32, bool) {
    let diff = target - current;
    if diff.abs() <= 1.0 || !diff.is_finite() {
        return (target, true);
    }
    let dt = dt_sec.clamp(0.001, 0.05);
    let alpha = 1.0 - (-22.0 * dt).exp();
    let limit = scroll_step_limit(dt);
    let step = (diff * alpha).clamp(-limit, limit);
    let next = current + step;
    if (target - next).abs() <= 1.0 {
        (target, true)
    } else {
        (next, false)
    }
}

fn query_scroll_info(
    mem: Memory,
    mem_ext: MemoryExt,
    base: usize,
    node: usize,
    stage: Rect,
) -> Option<ScrollInfo> {
    let is_sc = unsafe { mem.call_win64(base + FN_IS_SCROLL_CONTAINER_RVA, &[node as u64]) }
        .ok()
        .map(|v| v as usize)
        .unwrap_or(0);
    if is_sc < 0x10000 {
        return None;
    }
    let state = unsafe { mem.call_win64(base + FN_GET_SCROLL_STATE_RVA, &[is_sc as u64]) }
        .ok()
        .map(|v| v as usize)
        .unwrap_or(0);
    if state < 0x10000 {
        return None;
    }
    let viewport_node = read_usize(mem, state)?;
    let content_node = read_usize(mem, state + 8)?;
    if viewport_node < 0x10000 || content_node < 0x10000 {
        return None;
    }
    let vp_vtable = read_usize(mem, viewport_node)?;
    if vp_vtable < 0x10000 {
        return None;
    }
    let pos_fn_addr = read_usize(mem, vp_vtable + 0x368)?;
    if pos_fn_addr < 0x10000 {
        return None;
    }

    let get_vp_h_addr = base + FN_GET_VIEWPORT_HEIGHT_RVA;
    let get_ct_h_addr = base + FN_GET_CONTENT_HEIGHT_RVA;
    let (view_h, content_h, positive_axis) = mem_ext
        .run_guarded(|| unsafe {
            let get_vp_h: unsafe extern "win64" fn(usize) -> f32 =
                std::mem::transmute(get_vp_h_addr);
            let get_ct_h: unsafe extern "win64" fn(usize) -> f32 =
                std::mem::transmute(get_ct_h_addr);
            let is_pos: unsafe extern "win64" fn(usize) -> u8 = std::mem::transmute(pos_fn_addr);
            (
                get_vp_h(viewport_node),
                get_ct_h(content_node),
                is_pos(viewport_node) != 0,
            )
        })
        .ok()?;

    if !view_h.is_finite() || !content_h.is_finite() || view_h < 60.0 {
        return None;
    }
    let max_scroll = content_h - view_h;
    if max_scroll <= 4.0 || max_scroll > 50_000.0 {
        return None;
    }

    let viewport_rect = get_global_rect(mem, base, viewport_node)
        .or_else(|| get_global_rect(mem, base, is_sc))?;
    if !viewport_rect.is_valid_item(stage) {
        return None;
    }

    let raw_y = read_f32(mem, state + 0x14).unwrap_or(0.0);
    let scroll_y = if positive_axis {
        raw_y.clamp(0.0, max_scroll)
    } else {
        (-raw_y).clamp(0.0, max_scroll)
    };

    let recycler_ptr = unsafe { mem.call_win64(base + FN_GET_RECYCLER_RVA, &[is_sc as u64]) }
        .ok()
        .map(|v| v as usize)
        .unwrap_or(0);
    let recycler = if recycler_ptr >= 0x10000 {
        let total_items = read_u32(mem, recycler_ptr + 0x1e0).unwrap_or(0);
        let pool_cap = read_u32(mem, recycler_ptr + 0x1e4).unwrap_or(0);
        let nch = read_u32(mem, recycler_ptr + 0x16c).unwrap_or(0);
        let ch_arr = read_usize(mem, recycler_ptr + 0x170).unwrap_or(0);
        let pool_size = nch.min(pool_cap);
        if total_items > pool_size
            && pool_size > 0
            && (nch as usize) <= MAX_CHILDREN
            && ch_arr >= 0x10000
        {
            let max_first = total_items.saturating_sub(pool_size);
            let win_start = read_u32(mem, recycler_ptr + 0x1e8).unwrap_or(0);
            // Infer `actual_first` from the first pooled child reporting a non-negative data
            // index (handles leading section headers whose `GetItemDataIndex` returns -1).
            let mut inferred_first: Option<u32> = None;
            for i in 0..pool_size {
                let child = read_usize(mem, ch_arr + (i as usize) * 8).unwrap_or(0);
                if child < 0x10000 {
                    continue;
                }
                let idx = unsafe { mem.call_win64(base + FN_GET_ITEM_DATA_IDX_RVA, &[child as u64]) }
                    .ok()
                    .map(|v| v as i32)
                    .unwrap_or(-1);
                if idx >= 0 {
                    inferred_first = Some(((idx as u32).saturating_sub(i)).min(max_first));
                    break;
                }
            }
            let consistent = nch == pool_cap && inferred_first.is_some();
            let actual_first = inferred_first.unwrap_or_else(|| win_start.min(max_first));
            let top_idx = read_u32(mem, state + 0x18)
                .unwrap_or(0)
                .min(total_items.saturating_sub(1));
            Some(ScrollRecyclerInfo {
                recycler: recycler_ptr,
                total_items,
                pool_size,
                actual_first,
                win_start,
                top_idx,
                consistent,
            })
        } else {
            None
        }
    } else {
        None
    };

    Some(ScrollInfo {
        scroll_node: is_sc,
        state,
        viewport_rect,
        scroll_y,
        max_scroll,
        view_h,
        content_h,
        positive_axis,
        recycler,
    })
}

/// Scans visible attached pages (top-most first) for the active scrollable `ScrollContainer`.
pub fn find_active_scroll_container(
    mem: Memory,
    mem_ext: MemoryExt,
    base: usize,
    pages_top_first: &[usize],
    stage_pt: Option<(f32, f32)>,
    stage: Rect,
) -> Option<ScrollInfo> {
    let mut best: Option<(bool, f32, ScrollInfo)> = None;

    for &page in pages_top_first {
        if page < 0x10000 || read_u8(mem, page + 0x154) == Some(0) {
            continue;
        }
        let mut stack: Vec<(usize, usize)> = Vec::with_capacity(64);
        stack.push((page, 0));
        let mut visited = 0usize;
        let mut found_on_page = false;

        while let Some((node, depth)) = stack.pop() {
            if node < 0x10000 || depth > MAX_DEPTH || visited >= MAX_NODES {
                continue;
            }
            visited += 1;
            if read_u8(mem, node + 0x154) == Some(0) {
                continue;
            }
            if let Some(info) = query_scroll_info(mem, mem_ext, base, node, stage) {
                found_on_page = true;
                let contains_pt = stage_pt.is_some_and(|(sx, sy)| {
                    sx >= info.viewport_rect.x - 40.0
                        && sx <= info.viewport_rect.x + info.viewport_rect.w + 120.0
                        && sy >= info.viewport_rect.y - 20.0
                        && sy <= info.viewport_rect.y + info.viewport_rect.h + 20.0
                });
                let area = info.viewport_rect.area();
                let replace = match best {
                    None => true,
                    Some((prev_contains, prev_area, _)) => {
                        (contains_pt && !prev_contains)
                            || (contains_pt == prev_contains && area > prev_area)
                    }
                };
                if replace {
                    best = Some((contains_pt, area, info));
                }
            }
            let Some(nch) = read_u32(mem, node + 0x16c).map(|n| n as usize) else {
                continue;
            };
            if nch == 0 || nch > MAX_CHILDREN {
                continue;
            }
            let Some(ch_arr) = read_usize(mem, node + 0x170) else {
                continue;
            };
            if ch_arr < 0x10000 {
                continue;
            }
            for i in 0..nch {
                let Some(child) = read_usize(mem, ch_arr + i * 8) else {
                    continue;
                };
                if child < 0x10000 || read_usize(mem, child + 0x70) != Some(node) {
                    continue;
                }
                stack.push((child, depth + 1));
            }
        }
        if found_on_page {
            break;
        }
    }

    best.map(|(_, _, info)| info)
}

/// Sets the `ScrollContainer`'s vertical pixel scroll position (`0..=max_scroll`) via
/// `ScrollContainer::SetScrollPosition` (`0x2a3c3c0`). For non-virtualized containers, also
/// dispatches `NotifyContentScrollDelta` (`0x2a3e840`); virtualized containers are synced by our
/// closed-loop `shift_virtual_recycler` controller instead so sub-frame calls can never double-post
/// `ShiftWindowEvent`.
pub fn set_scroll_y(mem: Memory, base: usize, info: ScrollInfo, norm_y: f32) -> bool {
    if info.scroll_node < 0x10000 || !norm_y.is_finite() {
        return false;
    }
    let raw_x = read_f32(mem, info.state + 0x10).unwrap_or(0.0);
    let old_raw_y = read_f32(mem, info.state + 0x14).unwrap_or(0.0);
    let new_raw_y = info.norm_to_raw(norm_y);
    let target = [raw_x, new_raw_y];
    let delta = [0.0f32, new_raw_y - old_raw_y];
    // r8b = 0: apply visual layout immediately (no extra slow engine tween on top of our easing).
    let changed = unsafe {
        mem.call_win64(
            base + FN_SET_SCROLL_POS_RVA,
            &[info.scroll_node as u64, target.as_ptr() as u64, 0],
        )
    }
    .is_ok_and(|r| (r & 0xff) != 0);
    if changed && info.recycler.is_none() {
        let _ = unsafe {
            mem.call_win64(
                base + FN_NOTIFY_SCROLL_DELTA_RVA,
                &[info.scroll_node as u64, delta.as_ptr() as u64],
            )
        };
    }
    changed
}

/// Posts a single exact signed row shift to `Recycler::UpdateVisibleWindow` (`0x2a31e30`).
pub fn shift_virtual_recycler(mem: Memory, base: usize, recycler: usize, delta_rows: i32) -> bool {
    if recycler < 0x10000 || delta_rows == 0 {
        return false;
    }
    unsafe {
        mem.call_win64(
            base + FN_RECYCLER_UPDATE_WINDOW_RVA,
            &[recycler as u64, (delta_rows as i64) as u64],
        )
    }
    .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_flags_classifier_filters_non_menus() {
        let m = MenuFlags {
            play_on: false,
            menu_on: true,
            map_on: false,
            wheel_on: false,
            free_move_on: false,
        };
        assert!(m.is_cursor_menu());
        assert!(!MenuFlags { play_on: true, ..m }.is_cursor_menu());
        assert!(!MenuFlags { map_on: true, ..m }.is_cursor_menu());
        assert!(!MenuFlags { wheel_on: true, ..m }.is_cursor_menu());
        assert!(!MenuFlags { free_move_on: true, ..m }.is_cursor_menu());
        assert!(!MenuFlags { menu_on: false, ..m }.is_cursor_menu());
    }

    #[test]
    fn pick_best_hit_prefers_deeper_then_smaller() {
        let outer = HitCandidate {
            page: 1,
            page_id: 1,
            node: 10,
            fc: 2,
            kind: FcKind::Primary,
            container: 1,
            rect: Rect { x: 0.0, y: 0.0, w: 500.0, h: 400.0 },
            depth: 2,
            has_accept: false,
            row_kind: RowKind::Button,
        };
        let inner_large = HitCandidate {
            node: 11,
            rect: Rect { x: 10.0, y: 10.0, w: 300.0, h: 100.0 },
            depth: 3,
            ..outer
        };
        let inner_small = HitCandidate {
            node: 12,
            rect: Rect { x: 20.0, y: 20.0, w: 120.0, h: 60.0 },
            depth: 3,
            ..outer
        };
        let best = pick_best_hit(None, outer);
        let best = pick_best_hit(Some(best), inner_large);
        let best = pick_best_hit(Some(best), inner_small);
        assert_eq!(best.node, 12);
    }

    #[test]
    fn joaat_matches_known_hash() {
        assert_eq!(joaat("INPUT_MOVE_UP_ONLY"), PLAY_ACTION);
    }

    #[test]
    fn apply_layout_delta_shifts_exit_game_downward() {
        let orig = Rect { x: 64.0, y: 1296.0, w: 960.0, h: 128.0 };
        let shifted = apply_layout_delta(orig, [0.0, -57.6], [0.0, 432.0]);
        assert!((shifted.x - 64.0).abs() < 0.01);
        assert!((shifted.y - (1296.0 + 489.6)).abs() < 0.05);
        assert_eq!(shifted.w, 960.0);
        assert_eq!(shifted.h, 128.0);
    }

    #[test]
    fn apply_layout_delta_noop_when_equal() {
        let orig = Rect { x: 64.0, y: 432.0, w: 960.0, h: 128.0 };
        assert_eq!(apply_layout_delta(orig, [10.0, 432.0], [10.0, 432.0]), orig);
    }

    #[test]
    fn classify_row_detects_toggle_slider_and_button() {
        let row = Rect { x: 64.0, y: 476.0, w: 1874.0, h: 137.0 };
        let toggle_switch = (Rect { x: 1746.0, y: 512.0, w: 128.0, h: 64.0 }, true);
        assert_eq!(classify_row_from_rects(row, &[toggle_switch]), RowKind::Toggle);

        let slider_bar = (Rect { x: 1120.0, y: 525.0, w: 720.0, h: 36.0 }, false);
        assert_eq!(classify_row_from_rects(row, &[slider_bar]), RowKind::SliderOrStepper);

        let label_only = (Rect { x: 96.0, y: 500.0, w: 420.0, h: 80.0 }, false);
        let tiny_chevron = (Rect { x: 1860.0, y: 520.0, w: 40.0, h: 40.0 }, false);
        assert_eq!(classify_row_from_rects(row, &[label_only, tiny_chevron]), RowKind::Button);
    }

    #[test]
    fn scrollbar_geometry_and_drag_roundtrip() {
        let vp = Rect { x: 40.0, y: 300.0, w: 1200.0, h: 800.0 };
        let g = compute_scrollbar_geom(vp, 500.0, 1000.0, 800.0, 1800.0, 1.0).unwrap();
        assert!(g.thumb.h >= 32.0 && g.thumb.h < vp.h);
        // Halfway scrolled -> thumb at track.y + travel * 0.5
        assert!((g.thumb.y - (g.track.y + g.travel * 0.5)).abs() < 0.5);
        // Dragging thumb to top/bottom maps cleanly to 0 and max_scroll
        let top = scrollbar_drag_to_scroll_y(g, g.track.y, 0.0, 1000.0);
        let bot = scrollbar_drag_to_scroll_y(g, g.track.y + g.travel, 0.0, 1000.0);
        assert!(top.abs() < 0.01);
        assert!((bot - 1000.0).abs() < 0.01);
    }

    #[test]
    fn smooth_and_drag_speed_limits_scale_with_elapsed_time() {
        for (dt, expected) in [
            (0.008, 201.6),
            (1.0 / 60.0, 420.0),
            (1.0 / 30.0, 840.0),
            (0.0, 25.2),
            (1.0, 1260.0),
        ] {
            for step in [step_smooth_scroll, step_capped_scroll] {
                let (next, done) = step(0.0, 50_000.0, dt);
                assert!(!done && (next - expected).abs() < 0.01);
            }
        }
    }

    #[test]
    fn smooth_and_capped_scroll_never_outrun_recycler_pool() {
        let mut cur = 0.0;
        let target = 2800.0;
        for _ in 0..80 {
            let (next, done) = step_smooth_scroll(cur, target, 0.016);
            assert!(next >= cur && next <= target);
            assert!(next - cur <= scroll_step_limit(0.016) + 0.01);
            cur = next;
            if done {
                break;
            }
        }
        assert!((cur - target).abs() <= 1.0);

        // Scrollbar drag stepping stays strictly bounded per frame in both directions.
        let (down, done) = step_capped_scroll(0.0, 5000.0, 1.0 / 60.0);
        assert!(!done && (down - 420.0).abs() < 0.01);
        let (up, done) = step_capped_scroll(5000.0, 0.0, 1.0 / 60.0);
        assert!(!done && (5000.0 - up - 420.0).abs() < 0.01);
        let (snap, done) = step_capped_scroll(100.0, 300.0, 1.0 / 60.0);
        assert!(done && (snap - 300.0).abs() < 0.01);
    }

    #[test]
    fn recycler_window_centers_viewport_inside_pool() {
        // 87 items, pool=17, view_h=1147, content_h=10832 (avg=124.5 -> 10 visible rows, head_buf=3).
        assert_eq!(compute_recycler_window_target(0, 1147.0, 10832.0, 87, 17), 0);
        assert_eq!(compute_recycler_window_target(3, 1147.0, 10832.0, 87, 17), 0);
        // At top_idx=8 (screenshot scenario!), pool starts at 5 (covers 5..22: 3 above, 4 below!).
        assert_eq!(compute_recycler_window_target(8, 1147.0, 10832.0, 87, 17), 5);
        // Near bottom, clamps cleanly to total_items - pool_size = 70.
        assert_eq!(compute_recycler_window_target(82, 1147.0, 10832.0, 87, 17), 70);
        // Non-virtualized list (total <= pool) always returns 0.
        assert_eq!(compute_recycler_window_target(5, 1147.0, 1800.0, 12, 17), 0);
    }

    #[test]
    fn recycler_lookahead_and_delta_never_evict_visible_or_wrap() {
        // 30 items, pool=17, view_h=1147, content_h=3649 (avg=121.6, vis=10, max_first=13).
        // Scrolling down from top_idx=4 toward row 20: safe max is top_idx-1=3, so lookahead
        // shifts ahead to 3 without evicting row 3 or any visible row [4..14).
        let want = compute_recycler_window_target_with_lookahead(
            4,
            Some(20),
            1147.0,
            3649.0,
            30,
            17,
        );
        assert_eq!(want, 3);
        // Scrolling up from top_idx=12 toward row 0: min_safe = 12+10+1-17 = 6 (keeps row 22 below).
        let want_up = compute_recycler_window_target_with_lookahead(
            12,
            Some(0),
            1147.0,
            3649.0,
            30,
            17,
        );
        assert_eq!(want_up, 6);
        // Safe delta caps to MAX_RECYCLER_SHIFT_STEP and never wraps past [0, max_first].
        assert_eq!(compute_safe_recycler_delta(0, 10, 30, 17, 3), 3);
        assert_eq!(compute_safe_recycler_delta(12, 20, 30, 17, 3), 1);
        assert_eq!(compute_safe_recycler_delta(13, 20, 30, 17, 3), 0);
        assert_eq!(compute_safe_recycler_delta(1, 0, 30, 17, 3), -1);
        assert_eq!(compute_safe_recycler_delta(0, 0, 30, 17, 3), 0);
    }

    #[test]
    fn scroll_clamp_keeps_viewport_inside_materialized_pool() {
        let r0 = ScrollRecyclerInfo {
            recycler: 0x10000,
            total_items: 30,
            pool_size: 17,
            actual_first: 0,
            win_start: 0,
            top_idx: 0,
            consistent: true,
        };
        // Attempting to jump straight to bottom (2502) while pool is [0..17) clamps to safe_max_y (~799).
        let clamped = clamp_scroll_to_recycler_pool(0.0, 2502.0, 1147.0, 3649.0, 2502.0, r0);
        assert!(clamped > 600.0 && clamped < 900.0);
        // Never pulls backwards if current_y is already past safe_max_y.
        let no_back = clamp_scroll_to_recycler_pool(1000.0, 1500.0, 1147.0, 3649.0, 2502.0, r0);
        assert!((no_back - 1000.0).abs() < 0.01);
        // Even on tall 5160x2160 viewports where pool barely exceeds view_h, safe_max_y always
        // leaves >= 2.5 rows of headroom so top_idx reaches 2 and shifting can never deadlock.
        let tall = ScrollRecyclerInfo {
            total_items: 87,
            pool_size: 17,
            ..r0
        };
        let clamped_tall = clamp_scroll_to_recycler_pool(0.0, 9685.0, 1850.0, 11535.0, 9685.0, tall);
        assert!(clamped_tall >= 2.4 * (11535.0 / 87.0));
        // Once pool reaches bottom (actual_first = 13), full max_scroll is unlocked.
        let r_end = ScrollRecyclerInfo { actual_first: 13, ..r0 };
        let at_end = clamp_scroll_to_recycler_pool(2000.0, 2502.0, 1147.0, 3649.0, 2502.0, r_end);
        assert!((at_end - 2502.0).abs() < 0.01);
    }
}
