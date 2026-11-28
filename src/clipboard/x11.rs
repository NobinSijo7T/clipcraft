use crate::clipboard::{ClipboardAdapter, ClipboardError, ClipboardPayload};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::*;
use x11rb::protocol::Event;
use x11rb::wrapper::ConnectionExt as _;

const IMAGE_MIMES: &[&str] = &[
    "image/png",
    "image/jpeg",
    "image/jpg",
    "image/webp",
    "image/bmp",
    "image/gif",
];

const TEXT_MIMES: &[&str] = &[
    "UTF8_STRING",
    "text/plain;charset=utf-8",
    "text/plain",
    "STRING",
];

pub struct X11Adapter {
    owner_handle: Arc<Mutex<Option<u64>>>,
    next_id: Arc<Mutex<u64>>,
}

impl X11Adapter {
    pub fn new() -> Self {
        Self {
            owner_handle: Arc::new(Mutex::new(None)),
            next_id: Arc::new(Mutex::new(1)),
        }
    }

    fn read_selection_target(
        conn: &impl Connection,
        window: Window,
        clipboard_atom: Atom,
        target_atom: Atom,
        prop_atom: Atom,
    ) -> Result<Option<Vec<u8>>, ClipboardError> {
        conn.delete_property(window, prop_atom)
            .map_err(|e| ClipboardError::Protocol(e.to_string()))?;
        conn.convert_selection(
            window,
            clipboard_atom,
            target_atom,
            prop_atom,
            x11rb::CURRENT_TIME,
        )
        .map_err(|e| ClipboardError::Protocol(e.to_string()))?;
        conn.flush()
            .map_err(|e| ClipboardError::Protocol(e.to_string()))?;

        let deadline = Instant::now() + Duration::from_millis(1500);
        let mut incr_atom: Option<Atom> = None;

        while Instant::now() < deadline {
            if let Some(Event::SelectionNotify(ev)) = conn
                .poll_for_event()
                .map_err(|e| ClipboardError::Protocol(e.to_string()))?
            {
                if ev.property == x11rb::NONE {
                    return Ok(None);
                }
                let reply = conn
                    .get_property(true, window, prop_atom, GetPropertyType::ANY, 0, u32::MAX)
                    .map_err(|e| ClipboardError::Protocol(e.to_string()))?
                    .reply()
                    .map_err(|e| ClipboardError::Protocol(e.to_string()))?;

                let incr = *incr_atom.get_or_insert_with(|| {
                    conn.intern_atom(false, b"INCR")
                        .ok()
                        .and_then(|c| c.reply().ok())
                        .map(|r| r.atom)
                        .unwrap_or(0)
                });

                if reply.type_ == incr && incr != 0 {
                    return Self::read_incr(conn, window, prop_atom);
                }
                return Ok(Some(reply.value));
            }
            thread::sleep(Duration::from_millis(10));
        }

        Ok(None)
    }

    fn read_incr(
        conn: &impl Connection,
        window: Window,
        prop_atom: Atom,
    ) -> Result<Option<Vec<u8>>, ClipboardError> {
        let mut data = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(5);

        while Instant::now() < deadline {
            if let Some(Event::PropertyNotify(ev)) = conn
                .poll_for_event()
                .map_err(|e| ClipboardError::Protocol(e.to_string()))?
            {
                if ev.atom == prop_atom && ev.state == Property::NEW_VALUE {
                    let reply = conn
                        .get_property(true, window, prop_atom, GetPropertyType::ANY, 0, u32::MAX)
                        .map_err(|e| ClipboardError::Protocol(e.to_string()))?
                        .reply()
                        .map_err(|e| ClipboardError::Protocol(e.to_string()))?;
                    if reply.value.is_empty() {
                        return Ok(Some(data));
                    }
                    data.extend_from_slice(&reply.value);
                }
            }
            thread::sleep(Duration::from_millis(5));
        }
        Ok(if data.is_empty() { None } else { Some(data) })
    }
}

impl ClipboardAdapter for X11Adapter {
    fn backend_name(&self) -> &'static str {
        "X11 (x11rb)"
    }

    fn read(&self) -> Result<Option<ClipboardPayload>, ClipboardError> {
        let (conn, screen_num) = x11rb::connect(None)
            .map_err(|e| ClipboardError::Unavailable(format!("X11 connect failed: {}", e)))?;
        let screen = &conn.setup().roots[screen_num];
        let window = conn
            .generate_id()
            .map_err(|e| ClipboardError::Protocol(e.to_string()))?;

        conn.create_window(
            x11rb::COPY_FROM_PARENT as u8,
            window,
            screen.root,
            0,
            0,
            1,
            1,
            0,
            WindowClass::INPUT_OUTPUT,
            0,
            &CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE),
        )
        .map_err(|e| ClipboardError::Protocol(e.to_string()))?;

        let clipboard_atom = conn
            .intern_atom(false, b"CLIPBOARD")
            .map_err(|e| ClipboardError::Protocol(e.to_string()))?
            .reply()
            .map_err(|e| ClipboardError::Protocol(e.to_string()))?
            .atom;
        let targets_atom = conn
            .intern_atom(false, b"TARGETS")
            .map_err(|e| ClipboardError::Protocol(e.to_string()))?
            .reply()
            .map_err(|e| ClipboardError::Protocol(e.to_string()))?
            .atom;
        let prop_atom = conn
            .intern_atom(false, b"CLIPCRAFT_SEL")
            .map_err(|e| ClipboardError::Protocol(e.to_string()))?
            .reply()
            .map_err(|e| ClipboardError::Protocol(e.to_string()))?
            .atom;

        let targets_bytes = match Self::read_selection_target(
            &conn,
            window,
            clipboard_atom,
            targets_atom,
            prop_atom,
        )? {
            Some(b) => b,
            None => {
                let _ = conn.destroy_window(window);
                return Ok(None);
            }
        };

        let target_atoms: Vec<Atom> = targets_bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| u32::from_ne_bytes([c[0], c[1], c[2], c[3]]))
            .collect();

        let mut available_names = Vec::new();
        for atom in target_atoms {
            if let Ok(cookie) = conn.get_atom_name(atom) {
                if let Ok(reply) = cookie.reply() {
                    available_names.push((atom, String::from_utf8_lossy(&reply.name).to_string()));
                }
            }
        }

        if available_names
            .iter()
            .any(|(_, n)| n == "x-kde-passwordManagerHint")
        {
            let _ = conn.destroy_window(window);
            return Ok(None);
        }

        for &img_mime in IMAGE_MIMES {
            if let Some((atom, _)) = available_names
                .iter()
                .find(|(_, n)| n.eq_ignore_ascii_case(img_mime))
            {
                if let Some(bytes) =
                    Self::read_selection_target(&conn, window, clipboard_atom, *atom, prop_atom)?
                {
                    if !bytes.is_empty() {
                        let _ = conn.destroy_window(window);
                        return Ok(Some(ClipboardPayload::Image {
                            bytes,
                            mime: img_mime.to_string(),
                        }));
                    }
                }
            }
        }

        if let Some((atom, _)) = available_names
            .iter()
            .find(|(_, n)| n.eq_ignore_ascii_case("text/uri-list"))
        {
            if let Some(bytes) =
                Self::read_selection_target(&conn, window, clipboard_atom, *atom, prop_atom)?
            {
                let uris = String::from_utf8_lossy(&bytes).trim().to_string();
                if !uris.is_empty() {
                    let _ = conn.destroy_window(window);
                    return Ok(Some(ClipboardPayload::Files {
                        uris,
                        mime: "text/uri-list".to_string(),
                    }));
                }
            }
        }

        for &txt_mime in TEXT_MIMES {
            if let Some((atom, _)) = available_names
                .iter()
                .find(|(_, n)| n.eq_ignore_ascii_case(txt_mime))
            {
                if let Some(bytes) =
                    Self::read_selection_target(&conn, window, clipboard_atom, *atom, prop_atom)?
                {
                    let text = String::from_utf8_lossy(&bytes).to_string();
                    if !text.trim().is_empty() {
                        let _ = conn.destroy_window(window);
                        return Ok(Some(ClipboardPayload::Text {
                            text,
                            mime: txt_mime.to_string(),
                        }));
                    }
                }
            }
        }

        let _ = conn.destroy_window(window);
        Ok(None)
    }

    fn write(&self, payload: &ClipboardPayload) -> Result<(), ClipboardError> {
        let token = {
            let mut id = self.next_id.lock().unwrap();
            *id += 1;
            let val = *id;
            *self.owner_handle.lock().unwrap() = Some(val);
            val
        };

        let owner_handle = Arc::clone(&self.owner_handle);
        let payload = payload.clone();

        thread::spawn(move || {
            let Ok((conn, screen_num)) = x11rb::connect(None) else {
                return;
            };
            let screen = &conn.setup().roots[screen_num];
            let Ok(window) = conn.generate_id() else {
                return;
            };
            let _ = conn.create_window(
                x11rb::COPY_FROM_PARENT as u8,
                window,
                screen.root,
                0,
                0,
                1,
                1,
                0,
                WindowClass::INPUT_OUTPUT,
                0,
                &CreateWindowAux::new(),
            );

            let Ok(clipboard_atom) = conn.intern_atom(false, b"CLIPBOARD").map(|c| c.reply())
            else {
                return;
            };
            let Ok(clipboard_atom) = clipboard_atom.map(|r| r.atom) else {
                return;
            };
            let targets_atom = conn
                .intern_atom(false, b"TARGETS")
                .unwrap()
                .reply()
                .unwrap()
                .atom;
            let atom_type = conn
                .intern_atom(false, b"ATOM")
                .unwrap()
                .reply()
                .unwrap()
                .atom;
            let utf8_atom = conn
                .intern_atom(false, b"UTF8_STRING")
                .unwrap()
                .reply()
                .unwrap()
                .atom;

            let (mime_str, data_bytes): (String, Vec<u8>) = match &payload {
                ClipboardPayload::Text { text, .. } => {
                    ("text/plain;charset=utf-8".into(), text.as_bytes().to_vec())
                }
                ClipboardPayload::Files { uris, .. } => {
                    ("text/uri-list".into(), uris.as_bytes().to_vec())
                }
                ClipboardPayload::Image { bytes, mime } => (mime.clone(), bytes.clone()),
            };
            let mime_atom = conn
                .intern_atom(false, mime_str.as_bytes())
                .unwrap()
                .reply()
                .unwrap()
                .atom;

            let _ = conn.set_selection_owner(window, clipboard_atom, x11rb::CURRENT_TIME);
            let _ = conn.flush();

            let mut supported_targets = vec![targets_atom, mime_atom];
            if matches!(payload, ClipboardPayload::Text { .. }) {
                supported_targets.push(utf8_atom);
            }

            loop {
                if *owner_handle.lock().unwrap() != Some(token) {
                    break;
                }
                match conn.poll_for_event() {
                    Ok(Some(Event::SelectionClear(_))) => break,
                    Ok(Some(Event::SelectionRequest(req))) => {
                        let prop = if req.property == x11rb::NONE {
                            req.target
                        } else {
                            req.property
                        };
                        let mut served_prop = x11rb::NONE;

                        if req.target == targets_atom {
                            let bytes: Vec<u8> = supported_targets
                                .iter()
                                .flat_map(|a| a.to_ne_bytes())
                                .collect();
                            let _ = conn.change_property8(
                                PropMode::REPLACE,
                                req.requestor,
                                prop,
                                atom_type,
                                &bytes,
                            );
                            served_prop = prop;
                        } else if req.target == mime_atom
                            || (req.target == utf8_atom
                                && matches!(payload, ClipboardPayload::Text { .. }))
                        {
                            let _ = conn.change_property8(
                                PropMode::REPLACE,
                                req.requestor,
                                prop,
                                req.target,
                                &data_bytes,
                            );
                            served_prop = prop;
                        }

                        let notify = SelectionNotifyEvent {
                            response_type: SELECTION_NOTIFY_EVENT,
                            sequence: 0,
                            time: req.time,
                            requestor: req.requestor,
                            selection: req.selection,
                            target: req.target,
                            property: served_prop,
                        };
                        let _ = conn.send_event(false, req.requestor, EventMask::NO_EVENT, notify);
                        let _ = conn.flush();
                    }
                    _ => thread::sleep(Duration::from_millis(15)),
                }
            }
            let _ = conn.destroy_window(window);
        });

        Ok(())
    }
}
