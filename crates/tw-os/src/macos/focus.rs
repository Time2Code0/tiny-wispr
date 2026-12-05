//! The focused field through Accessibility: the system-wide focused
//! element, its role, its selected range and the text on either side.

use std::ffi::c_void;

use tw_core::focus::{CONTEXT_CHARS, MAX_SELECTION_CHARS};
use tw_core::{CursorContext, Editable, FocusedField};

use super::ffi::{
    AXIsProcessTrusted, AXUIElementCopyAttributeValue, AXUIElementCopyParameterizedAttributeValue,
    AXUIElementCreateSystemWide, AXUIElementSetMessagingTimeout, AXValueCreate, AXValueGetValue,
    CFGetTypeID, CFNumberGetTypeID, CFNumberGetValue, CFRange, CFStringCreateWithBytes,
    CFStringGetCharacters, CFStringGetLength, CFStringGetTypeID, CfRef, Owned,
};

const AX_SUCCESS: i32 = 0;
const AX_VALUE_CF_RANGE: u32 = 4;
const CF_NUMBER_SINT64: isize = 4;
const CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
/// Seconds an app may take to answer one Accessibility call.
const TIMEOUT: f32 = 0.25;
/// Fields longer than this (in UTF-16 units) are not read whole when the
/// app can't return a range.
const MAX_VALUE_UNITS: isize = 200_000;

const TEXT_ROLES: &[&str] = &["AXTextField", "AXTextArea", "AXComboBox", "AXSearchField"];
/// Controls that take focus but never typed text.
const NON_TEXT_ROLES: &[&str] = &[
    "AXButton",
    "AXCheckBox",
    "AXRadioButton",
    "AXPopUpButton",
    "AXMenuButton",
    "AXMenuItem",
    "AXMenuBarItem",
    "AXSlider",
    "AXDisclosureTriangle",
    "AXIncrementor",
    "AXColorWell",
    "AXImage",
    "AXList",
    "AXTable",
    "AXOutline",
    "AXBrowser",
    "AXRow",
    "AXCell",
    "AXTabGroup",
];

pub(crate) fn focused_field() -> FocusedField {
    // SAFETY: plain query; it never shows the permission prompt.
    if !unsafe { AXIsProcessTrusted() } {
        return FocusedField::unknown();
    }
    // SAFETY: returns a +1 reference or null.
    let Some(system) = Owned::new(unsafe { AXUIElementCreateSystemWide() }) else {
        return FocusedField::unknown();
    };
    // SAFETY: `system` is a live AXUIElement.
    unsafe { AXUIElementSetMessagingTimeout(system.0, TIMEOUT) };
    let Some(element) = attribute(&system, "AXFocusedUIElement") else {
        return FocusedField::unknown();
    };
    let role = attribute(&element, "AXRole").and_then(|r| string(&r));
    let subrole = attribute(&element, "AXSubrole").and_then(|r| string(&r));
    if is_secure(role.as_deref(), subrole.as_deref()) {
        return FocusedField {
            editable: Editable::Yes,
            around: None,
        };
    }
    let range = attribute(&element, "AXSelectedTextRange").and_then(|r| cf_range(&r));
    FocusedField {
        editable: editable(role.as_deref(), range.is_some()),
        around: range.and_then(|range| around(&element, range)),
    }
}

fn is_secure(role: Option<&str>, subrole: Option<&str>) -> bool {
    [role, subrole].contains(&Some("AXSecureTextField"))
}

/// "No" only for controls that can't take text, so an app that reports
/// its fields oddly still gets the paste.
fn editable(role: Option<&str>, has_text_range: bool) -> Editable {
    match role {
        Some(role) if TEXT_ROLES.contains(&role) => Editable::Yes,
        Some(role) if NON_TEXT_ROLES.contains(&role) && !has_text_range => Editable::No,
        _ => Editable::Unknown,
    }
}

fn around(element: &Owned, selected: CFRange) -> Option<CursorContext> {
    let start = selected.location.max(0);
    let end = start.saturating_add(selected.length.max(0));
    let count = attribute(element, "AXNumberOfCharacters").and_then(|n| number(&n));
    // UTF-16 units: twice the characters is always enough.
    let side = isize::try_from(CONTEXT_CHARS * 2).unwrap_or(isize::MAX);
    let most = isize::try_from(MAX_SELECTION_CHARS * 2).unwrap_or(isize::MAX);
    let before_from = start.saturating_sub(side).max(0);
    let after_to = count.map_or(end.saturating_add(side), |n| {
        n.min(end.saturating_add(side))
    });
    let selection_to = end.min(start.saturating_add(most));
    let ranged = (|| {
        Some(CursorContext::new(
            &string_for_range(element, before_from, start)?,
            &string_for_range(element, start, selection_to)?,
            &string_for_range(element, end, after_to.max(end))?,
        ))
    })();
    ranged.or_else(|| {
        let value = attribute(element, "AXValue")?;
        let units = utf16(&value, MAX_VALUE_UNITS)?;
        let slice = |from: isize, to: isize| {
            let len = isize::try_from(units.len()).unwrap_or(isize::MAX);
            let (from, to) = (from.clamp(0, len), to.clamp(0, len));
            let (from, to) = (from.unsigned_abs(), to.max(from).unsigned_abs());
            String::from_utf16_lossy(&units[from..to])
        };
        Some(CursorContext::new(
            &slice(before_from, start),
            &slice(start, selection_to),
            &slice(end, after_to),
        ))
    })
}

fn string_for_range(element: &Owned, from: isize, to: isize) -> Option<String> {
    if to <= from {
        return Some(String::new());
    }
    let range = CFRange {
        location: from,
        length: to - from,
    };
    // SAFETY: `range` outlives the call; the result is +1 or null.
    let value = Owned::new(unsafe {
        AXValueCreate(AX_VALUE_CF_RANGE, (&raw const range).cast::<c_void>())
    })?;
    let name = cf_string("AXStringForRange")?;
    let mut out: CfRef = std::ptr::null();
    // SAFETY: live element, attribute and parameter; `out` receives +1.
    let error =
        unsafe { AXUIElementCopyParameterizedAttributeValue(element.0, name.0, value.0, &mut out) };
    let out = Owned::new(out)?;
    (error == AX_SUCCESS).then(|| string(&out)).flatten()
}

pub(super) fn attribute(element: &Owned, name: &str) -> Option<Owned> {
    let name = cf_string(name)?;
    let mut out: CfRef = std::ptr::null();
    // SAFETY: live element and attribute name; `out` receives +1.
    let error = unsafe { AXUIElementCopyAttributeValue(element.0, name.0, &mut out) };
    let out = Owned::new(out)?;
    (error == AX_SUCCESS).then_some(out)
}

fn cf_string(text: &str) -> Option<Owned> {
    let len = isize::try_from(text.len()).ok()?;
    // SAFETY: `text` is valid UTF-8 of `len` bytes; the result is +1.
    Owned::new(unsafe {
        CFStringCreateWithBytes(
            std::ptr::null(),
            text.as_ptr(),
            len,
            CF_STRING_ENCODING_UTF8,
            false,
        )
    })
}

fn utf16(value: &Owned, max: isize) -> Option<Vec<u16>> {
    // SAFETY: type checks on a live reference.
    if unsafe { CFGetTypeID(value.0) != CFStringGetTypeID() } {
        return None;
    }
    // SAFETY: `value` is a CFString.
    let len = unsafe { CFStringGetLength(value.0) };
    if !(0..=max).contains(&len) {
        return None;
    }
    let mut units = vec![0_u16; len.unsigned_abs()];
    let range = CFRange {
        location: 0,
        length: len,
    };
    // SAFETY: `units` has room for `len` UTF-16 units.
    unsafe { CFStringGetCharacters(value.0, range, units.as_mut_ptr()) };
    Some(units)
}

pub(super) fn string(value: &Owned) -> Option<String> {
    utf16(value, isize::MAX).map(|units| String::from_utf16_lossy(&units))
}

fn number(value: &Owned) -> Option<isize> {
    // SAFETY: type check on a live reference.
    if unsafe { CFGetTypeID(value.0) != CFNumberGetTypeID() } {
        return None;
    }
    let mut out = 0_i64;
    // SAFETY: `value` is a CFNumber and `out` holds an SInt64.
    let ok =
        unsafe { CFNumberGetValue(value.0, CF_NUMBER_SINT64, (&raw mut out).cast::<c_void>()) };
    ok.then(|| isize::try_from(out).ok()).flatten()
}

fn cf_range(value: &Owned) -> Option<CFRange> {
    let mut range = CFRange {
        location: 0,
        length: 0,
    };
    // SAFETY: AXValueGetValue checks the type and writes a CFRange.
    let ok = unsafe {
        AXValueGetValue(
            value.0,
            AX_VALUE_CF_RANGE,
            (&raw mut range).cast::<c_void>(),
        )
    };
    ok.then_some(range)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_roles_are_editable_and_plain_controls_are_not() {
        assert_eq!(editable(Some("AXTextArea"), true), Editable::Yes);
        assert_eq!(editable(Some("AXSearchField"), false), Editable::Yes);
        assert_eq!(editable(Some("AXButton"), false), Editable::No);
        assert_eq!(editable(Some("AXTable"), false), Editable::No);
        // A web area or group might be a rich text editor.
        assert_eq!(editable(Some("AXWebArea"), false), Editable::Unknown);
        assert_eq!(editable(Some("AXGroup"), true), Editable::Unknown);
        assert_eq!(editable(Some("AXList"), true), Editable::Unknown);
        assert_eq!(editable(None, false), Editable::Unknown);
    }

    #[test]
    fn password_fields_are_never_read() {
        assert!(is_secure(Some("AXSecureTextField"), None));
        assert!(is_secure(Some("AXTextField"), Some("AXSecureTextField")));
        assert!(!is_secure(Some("AXTextField"), Some("AXSearchField")));
    }

    #[test]
    fn reads_without_prompting() {
        // With the grant the answer depends on whatever app the machine has
        // focused, so there is nothing to check. GitHub's macOS runners grant
        // it to bash, and the test process died with SIGTRAP during this call.
        // SAFETY: plain query.
        if unsafe { AXIsProcessTrusted() } {
            return;
        }
        assert_eq!(focused_field(), FocusedField::unknown());
    }
}
