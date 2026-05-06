#![windows_subsystem = "windows"]

mod auth;
mod creds;
mod startup;

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use reqwest::blocking::Client;
use tray_icon::{TrayIconBuilder, Icon, menu::{Menu, MenuItem, PredefinedMenuItem}};
use winit::event_loop::{EventLoop, ControlFlow};
use winit::event::Event;
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONWARNING, MB_OK};
use windows::core::PCWSTR;
use std::os::windows::ffi::OsStringExt;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MonitorState {
    Connected,
    Reconnecting,
    AuthFailed,
    CredentialsMissing,
    StartupFailed,
}

fn create_rgba_icon(color: (u8, u8, u8, u8)) -> Icon {
    let width = 16;
    let height = 16;
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for _ in 0..(width * height) {
        rgba.push(color.0);
        rgba.push(color.1);
        rgba.push(color.2);
        rgba.push(color.3);
    }
    Icon::from_rgba(rgba, width, height).expect("Failed to create icon")
}

fn show_message_box(msg: &str, title: &str) {
    unsafe {
        let msg_w: Vec<u16> = msg.encode_utf16().chain(std::iter::once(0)).collect();
        let title_w: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
        MessageBoxW(None, PCWSTR(msg_w.as_ptr()), PCWSTR(title_w.as_ptr()), MB_ICONWARNING | MB_OK);
    }
}

fn main() {
    let _ = startup::register_startup();

    let (tx, rx) = mpsc::channel::<MonitorState>();

    // Start worker thread
    thread::spawn(move || {
        let client = Client::builder()
            .danger_accept_invalid_certs(true) // For captive portal interception
            .build()
            .unwrap();

        let mut credentials_missing_alerted = false;

        loop {
            if auth::check_connection(&client) {
                let _ = tx.send(MonitorState::Connected);
                credentials_missing_alerted = false;
                thread::sleep(Duration::from_secs(5));
            } else {
                let _ = tx.send(MonitorState::Reconnecting);
                
                // Read credentials
                match creds::read_fortinet_credential() {
                    Ok(creds) => {
                        credentials_missing_alerted = false;
                        if auth::authenticate(&client, &creds).is_ok() {
                            thread::sleep(Duration::from_secs(2));
                            if auth::check_connection(&client) {
                                let _ = tx.send(MonitorState::Connected);
                            } else {
                                let _ = tx.send(MonitorState::AuthFailed);
                            }
                        } else {
                            let _ = tx.send(MonitorState::AuthFailed);
                        }
                    }
                    Err(_) => {
                        let _ = tx.send(MonitorState::CredentialsMissing);
                        if !credentials_missing_alerted {
                            show_message_box(
                                "Wi-Fi Monitor could not find credentials in the Windows Credential Manager.\n\nPlease add a Generic Credential with target 'wifi-monitor/fortinet'.",
                                "Wi-Fi Monitor - Credentials Missing",
                            );
                            credentials_missing_alerted = true;
                        }
                    }
                }
                
                thread::sleep(Duration::from_secs(5));
            }
        }
    });

    let event_loop = EventLoop::new().unwrap();
    event_loop.set_control_flow(ControlFlow::Wait);

    let connected_icon = create_rgba_icon((168, 195, 160, 255)); // #A8C3A0
    let disconnected_icon = create_rgba_icon((231, 165, 165, 255)); // #E7A5A5

    let tray_menu = Menu::new();
    let quit_item = MenuItem::new("Quit", true, None);
    let _ = tray_menu.append(&quit_item);

    let mut tray_icon = Some(
        TrayIconBuilder::new()
            .with_menu(Box::new(tray_menu))
            .with_tooltip("Wi-Fi Monitor")
            .with_icon(disconnected_icon.clone())
            .build()
            .unwrap(),
    );

    let mut current_state = MonitorState::Reconnecting;

    let _ = event_loop.run(move |event, window_target| {
        if let Event::AboutToWait = event {
            // Check for state updates from worker
            while let Ok(state) = rx.try_recv() {
                if state != current_state {
                    current_state = state;
                    if let Some(tray) = &mut tray_icon {
                        let tooltip = match state {
                            MonitorState::Connected => "Connected",
                            MonitorState::Reconnecting => "Reconnecting...",
                            MonitorState::AuthFailed => "Auth failed",
                            MonitorState::CredentialsMissing => "Credentials missing",
                            MonitorState::StartupFailed => "Startup registration failed",
                        };
                        let _ = tray.set_tooltip(Some(tooltip));
                        
                        if state == MonitorState::Connected {
                            let _ = tray.set_icon(Some(connected_icon.clone()));
                        } else {
                            let _ = tray.set_icon(Some(disconnected_icon.clone()));
                        }
                    }
                }
            }
        }

        if let Ok(event) = tray_icon::TrayIconEvent::receiver().try_recv() {
            // handle tray click if needed
        }

        if let Ok(event) = tray_icon::menu::MenuEvent::receiver().try_recv() {
            if event.id == quit_item.id() {
                tray_icon.take();
                window_target.exit();
            }
        }
    });
}
