use std::os::windows::ffi::OsStringExt;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{GetLastError, ERROR_NOT_FOUND};
use windows::Win32::Security::Credentials::{CredFree, CredReadW, CREDENTIALW, CRED_TYPE};

pub struct Credential {
    pub username: String,
    pub password: String,
}

pub fn read_fortinet_credential() -> Result<Credential, String> {
    let target = "wifi-monitor/fortinet";
    let target_w: Vec<u16> = target.encode_utf16().chain(std::iter::once(0)).collect();

    unsafe {
        let mut cred_ptr: *mut CREDENTIALW = std::ptr::null_mut();
        
        if CredReadW(PCWSTR(target_w.as_ptr()), CRED_TYPE(1), Some(0), &mut cred_ptr).is_ok() {
            if cred_ptr.is_null() {
                return Err("Credential pointer is null".to_string());
            }

            let cred = &*cred_ptr;
            
            // Read username
            let username = if !cred.UserName.is_null() {
                let len = (0..).take_while(|&i| *cred.UserName.0.add(i) != 0).count();
                let slice = std::slice::from_raw_parts(cred.UserName.0, len);
                String::from_utf16_lossy(slice)
            } else {
                String::new()
            };

            // Read password (it's stored as bytes in CredentialBlob)
            let password = if !cred.CredentialBlob.is_null() && cred.CredentialBlobSize > 0 {
                // The password might be utf-16 encoded depending on how it was saved, but typically it's utf-16le bytes.
                let blob_slice = std::slice::from_raw_parts(cred.CredentialBlob, cred.CredentialBlobSize as usize);
                // Convert bytes to u16 slice
                let u16_slice: Vec<u16> = blob_slice.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                
                // Sometimes Windows adds a null terminator in the blob, let's remove it if present.
                let clean_slice = if u16_slice.last() == Some(&0) {
                    &u16_slice[..u16_slice.len() - 1]
                } else {
                    &u16_slice[..]
                };
                
                String::from_utf16_lossy(clean_slice)
            } else {
                String::new()
            };

            CredFree(cred_ptr as *mut _);

            Ok(Credential { username, password })
        } else {
            let err = GetLastError().0;
            if err == ERROR_NOT_FOUND.0 {
                Err("Credential not found".to_string())
            } else {
                Err(format!("Failed to read credential, error code: {}", err))
            }
        }
    }
}
