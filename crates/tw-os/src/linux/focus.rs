//! The focused field through AT-SPI on X11: the active window's focused
//! element, found by walking the accessibility tree, and its Text
//! interface. Wayland sessions answer unknown.

use std::time::{Duration, Instant};

use tw_core::focus::{CONTEXT_CHARS, MAX_SELECTION_CHARS};
use tw_core::{CursorContext, Editable, FocusedField};
use zbus::blocking::Connection;
use zbus::blocking::connection::Builder;
use zbus::zvariant::{OwnedObjectPath, OwnedValue};

const REGISTRY: &str = "org.a11y.atspi.Registry";
const ROOT: &str = "/org/a11y/atspi/accessible/root";
const ACCESSIBLE: &str = "org.a11y.atspi.Accessible";
const TEXT: &str = "org.a11y.atspi.Text";

const STATE_ACTIVE: u32 = 1;
const STATE_EDITABLE: u32 = 7;
const STATE_FOCUSED: u32 = 12;
const STATE_SHOWING: u32 = 25;
const ROLE_PASSWORD_TEXT: u32 = 40;

/// The walk gives up after this many elements or this long.
const MAX_NODES: usize = 3_000;
const MAX_WALK: Duration = Duration::from_millis(300);
const CALL_TIMEOUT: Duration = Duration::from_millis(250);

type Node = (String, OwnedObjectPath);

pub(crate) fn focused_field() -> FocusedField {
    if super::is_wayland() {
        return FocusedField::unknown();
    }
    read().unwrap_or_else(|err| {
        tracing::debug!(%err, "could not read the focused field");
        FocusedField::unknown()
    })
}

fn read() -> zbus::Result<FocusedField> {
    let bus = a11y_bus()?;
    let Some(node) = focused(&bus)? else {
        return Ok(FocusedField::unknown());
    };
    let states = states(&bus, &node)?;
    let role: u32 = call(&bus, &node, ACCESSIBLE, "GetRole", &())?;
    if role == ROLE_PASSWORD_TEXT {
        return Ok(FocusedField {
            editable: Editable::Yes,
            around: None,
        });
    }
    Ok(FocusedField {
        editable: editable(&states),
        around: around(&bus, &node).ok(),
    })
}

/// AT-SPI runs on its own bus, whose address the session bus hands out.
fn a11y_bus() -> zbus::Result<Connection> {
    let session = Builder::session()?.method_timeout(CALL_TIMEOUT).build()?;
    let address: String = session
        .call_method(
            Some("org.a11y.Bus"),
            "/org/a11y/bus",
            Some("org.a11y.Bus"),
            "GetAddress",
            &(),
        )?
        .body()
        .deserialize()?;
    Builder::address(address.as_str())?
        .method_timeout(CALL_TIMEOUT)
        .build()
}

/// The focused element inside the active window of any app.
fn focused(bus: &Connection) -> zbus::Result<Option<Node>> {
    let started = Instant::now();
    let root: Node = (REGISTRY.to_owned(), OwnedObjectPath::try_from(ROOT)?);
    let mut stack = Vec::new();
    for app in children(bus, &root)? {
        for window in children(bus, &app).unwrap_or_default() {
            if states(bus, &window).is_ok_and(|s| has(&s, STATE_ACTIVE)) {
                stack.push(window);
            }
        }
    }
    let mut visited = 0;
    while let Some(node) = stack.pop() {
        visited += 1;
        if visited > MAX_NODES || started.elapsed() > MAX_WALK {
            return Ok(None);
        }
        let Ok(states) = states(bus, &node) else {
            continue;
        };
        if has(&states, STATE_FOCUSED) {
            return Ok(Some(node));
        }
        if has(&states, STATE_SHOWING) {
            stack.extend(children(bus, &node).unwrap_or_default());
        }
    }
    Ok(None)
}

/// Text fields carry the editable state; terminals and canvases often
/// don't, so its absence means "can't tell", not "no".
fn editable(states: &[u32]) -> Editable {
    if has(states, STATE_EDITABLE) {
        Editable::Yes
    } else {
        Editable::Unknown
    }
}

fn around(bus: &Connection, node: &Node) -> zbus::Result<CursorContext> {
    let chars = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
    let count = i32::try_from(property(bus, node, TEXT, "CharacterCount")?)?;
    let caret = i32::try_from(property(bus, node, TEXT, "CaretOffset")?)?;
    let selections: i32 = call(bus, node, TEXT, "GetNSelections", &())?;
    let (start, end) = if selections > 0 {
        let (a, b): (i32, i32) = call(bus, node, TEXT, "GetSelection", &(0_i32,))?;
        (a.min(b), a.max(b))
    } else {
        (caret, caret)
    };
    let text = |from: i32, to: i32| -> zbus::Result<String> {
        if to <= from {
            return Ok(String::new());
        }
        call(bus, node, TEXT, "GetText", &(from, to))
    };
    Ok(CursorContext::new(
        &text((start - chars(CONTEXT_CHARS)).max(0), start)?,
        &text(
            start,
            end.min(start.saturating_add(chars(MAX_SELECTION_CHARS))),
        )?,
        &text(end, count.min(end.saturating_add(chars(CONTEXT_CHARS))))?,
    ))
}

fn children(bus: &Connection, node: &Node) -> zbus::Result<Vec<Node>> {
    call(bus, node, ACCESSIBLE, "GetChildren", &())
}

fn states(bus: &Connection, node: &Node) -> zbus::Result<Vec<u32>> {
    call(bus, node, ACCESSIBLE, "GetState", &())
}

/// AT-SPI states are a bit set in 32-bit words.
fn has(states: &[u32], state: u32) -> bool {
    let word = usize::try_from(state / 32).unwrap_or(usize::MAX);
    states
        .get(word)
        .is_some_and(|bits| bits & (1 << (state % 32)) != 0)
}

fn call<B, R>(bus: &Connection, node: &Node, iface: &str, method: &str, body: &B) -> zbus::Result<R>
where
    B: serde::Serialize + zbus::zvariant::DynamicType,
    R: for<'de> serde::Deserialize<'de> + zbus::zvariant::Type,
{
    bus.call_method(Some(node.0.as_str()), &node.1, Some(iface), method, body)?
        .body()
        .deserialize()
}

fn property(bus: &Connection, node: &Node, iface: &str, name: &str) -> zbus::Result<OwnedValue> {
    call(
        bus,
        node,
        "org.freedesktop.DBus.Properties",
        "Get",
        &(iface, name),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_state_bits_across_words() {
        let states = [1 << STATE_FOCUSED | 1 << STATE_EDITABLE, 1 << 2];
        assert!(has(&states, STATE_FOCUSED));
        assert!(!has(&states, STATE_ACTIVE));
        assert!(has(&states, 34));
        assert!(!has(&states, 70));
        assert_eq!(editable(&states), Editable::Yes);
        assert_eq!(editable(&[1 << STATE_FOCUSED]), Editable::Unknown);
    }
}
