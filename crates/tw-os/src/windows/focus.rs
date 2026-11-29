//! The focused field through UI Automation: the focused element, its
//! control type, and the text on either side of its selection.

use tw_core::focus::{CONTEXT_CHARS, MAX_SELECTION_CHARS};
use tw_core::{CursorContext, Editable, FocusedField};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomation2, IUIAutomationElement, IUIAutomationTextPattern,
    IUIAutomationTextRange, IUIAutomationValuePattern, TextPatternRangeEndpoint_End,
    TextPatternRangeEndpoint_Start, TextUnit_Character, UIA_ButtonControlTypeId,
    UIA_CONTROLTYPE_ID, UIA_CheckBoxControlTypeId, UIA_ComboBoxControlTypeId,
    UIA_DocumentControlTypeId, UIA_EditControlTypeId, UIA_HyperlinkControlTypeId,
    UIA_ImageControlTypeId, UIA_ListControlTypeId, UIA_ListItemControlTypeId,
    UIA_MenuItemControlTypeId, UIA_RadioButtonControlTypeId, UIA_SliderControlTypeId,
    UIA_TabItemControlTypeId, UIA_TextPatternId, UIA_TreeItemControlTypeId, UIA_ValuePatternId,
};
use windows_core::Interface;

/// Milliseconds an app may take to answer.
const TIMEOUT_MS: u32 = 250;

/// Controls that take focus but never typed text.
const NON_TEXT: &[UIA_CONTROLTYPE_ID] = &[
    UIA_ButtonControlTypeId,
    UIA_CheckBoxControlTypeId,
    UIA_RadioButtonControlTypeId,
    UIA_MenuItemControlTypeId,
    UIA_ListControlTypeId,
    UIA_ListItemControlTypeId,
    UIA_TreeItemControlTypeId,
    UIA_TabItemControlTypeId,
    UIA_HyperlinkControlTypeId,
    UIA_ImageControlTypeId,
    UIA_SliderControlTypeId,
];

/// Uninitializes COM on drop when this thread's `CoInitializeEx` succeeded.
struct Com(bool);

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: balances the successful `CoInitializeEx` below.
            unsafe { CoUninitialize() };
        }
    }
}

pub(crate) fn focused_field() -> FocusedField {
    // SAFETY: a thread that already chose another apartment gets an error,
    // and UI Automation still works there.
    let _com = Com(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok());
    read().unwrap_or_else(|err| {
        tracing::debug!(%err, "could not read the focused field");
        FocusedField::unknown()
    })
}

fn read() -> windows_core::Result<FocusedField> {
    // SAFETY: COM calls on interfaces this function owns.
    unsafe {
        let automation: IUIAutomation =
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        if let Ok(timeouts) = automation.cast::<IUIAutomation2>() {
            let _ = timeouts.SetConnectionTimeout(TIMEOUT_MS);
            let _ = timeouts.SetTransactionTimeout(TIMEOUT_MS);
        }
        let element = automation.GetFocusedElement()?;
        let control = element.CurrentControlType()?;
        if element.CurrentIsPassword().is_ok_and(|p| p.as_bool()) {
            return Ok(FocusedField {
                editable: Editable::Yes,
                around: None,
            });
        }
        let read_only = element
            .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
            .and_then(|value| value.CurrentIsReadOnly())
            .ok()
            .map(|r| r.as_bool());
        let around = around(&element).ok();
        Ok(FocusedField {
            editable: editable(control, read_only),
            around,
        })
    }
}

fn editable(control: UIA_CONTROLTYPE_ID, read_only: Option<bool>) -> Editable {
    if [
        UIA_EditControlTypeId,
        UIA_DocumentControlTypeId,
        UIA_ComboBoxControlTypeId,
    ]
    .contains(&control)
        && read_only != Some(true)
    {
        Editable::Yes
    } else if NON_TEXT.contains(&control) {
        Editable::No
    } else {
        Editable::Unknown
    }
}

/// # Safety
/// COM must be initialized on this thread.
unsafe fn around(element: &IUIAutomationElement) -> windows_core::Result<CursorContext> {
    let chars = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
    // SAFETY: COM calls on live interfaces.
    unsafe {
        let pattern: IUIAutomationTextPattern = element.GetCurrentPatternAs(UIA_TextPatternId)?;
        let selected: IUIAutomationTextRange = pattern.GetSelection()?.GetElement(0)?;
        let before = selected.Clone()?;
        before.MoveEndpointByRange(
            TextPatternRangeEndpoint_End,
            &selected,
            TextPatternRangeEndpoint_Start,
        )?;
        before.MoveEndpointByUnit(
            TextPatternRangeEndpoint_Start,
            TextUnit_Character,
            -chars(CONTEXT_CHARS),
        )?;
        let after = selected.Clone()?;
        after.MoveEndpointByRange(
            TextPatternRangeEndpoint_Start,
            &selected,
            TextPatternRangeEndpoint_End,
        )?;
        after.MoveEndpointByUnit(
            TextPatternRangeEndpoint_End,
            TextUnit_Character,
            chars(CONTEXT_CHARS),
        )?;
        Ok(CursorContext::new(
            &before.GetText(-1)?.to_string(),
            &selected.GetText(chars(MAX_SELECTION_CHARS))?.to_string(),
            &after.GetText(-1)?.to_string(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::Accessibility::UIA_PaneControlTypeId;

    use super::*;

    #[test]
    fn edits_take_text_and_plain_controls_do_not() {
        assert_eq!(editable(UIA_EditControlTypeId, Some(false)), Editable::Yes);
        assert_eq!(editable(UIA_DocumentControlTypeId, None), Editable::Yes);
        assert_eq!(
            editable(UIA_EditControlTypeId, Some(true)),
            Editable::Unknown
        );
        assert_eq!(editable(UIA_ButtonControlTypeId, None), Editable::No);
        // Electron and custom editors often report a pane.
        assert_eq!(editable(UIA_PaneControlTypeId, None), Editable::Unknown);
    }
}
