use reqwest::blocking::Client;
use scraper::{Html, Selector};
use url::Url;

use crate::creds::Credential;

const CHECK_URL: &str = "http://detectportal.firefox.com/success.txt";
const REDIRECT_TRIGGER_URL: &str = "http://neverssl.com";

pub fn check_connection(client: &Client) -> bool {
    if let Ok(resp) = client.get(CHECK_URL).timeout(std::time::Duration::from_secs(5)).send() {
        if let Ok(text) = resp.text() {
            return text.contains("success");
        }
    }
    false
}

pub fn authenticate(client: &Client, creds: &Credential) -> Result<(), String> {
    // Step 1: Trigger captive portal redirect
    let r = client.get(REDIRECT_TRIGGER_URL).timeout(std::time::Duration::from_secs(10)).send()
        .map_err(|e| format!("Trigger redirect failed: {}", e))?;
    
    let text = r.text().map_err(|e| e.to_string())?;
    
    // Find window.location="..."
    let start = text.find("window.location=\"").ok_or("No redirect URL found")?;
    let start_idx = start + "window.location=\"".len();
    let end_idx = text[start_idx..].find('"').ok_or("Malformed redirect URL")? + start_idx;
    let login_url = &text[start_idx..end_idx];

    // Step 2: Load login page to acquire token
    let page = client.get(login_url).timeout(std::time::Duration::from_secs(10)).send()
        .map_err(|e| format!("Failed to load login page: {}", e))?;
    let page_url = page.url().clone();
    let page_text = page.text().map_err(|e| e.to_string())?;

    // Step 3: Parse HTML form
    let document = Html::parse_document(&page_text);
    let form_selector = Selector::parse("form").unwrap();
    let form = document.select(&form_selector).next().ok_or("No form found")?;
    
    let action = form.value().attr("action").unwrap_or(page_url.as_str());

    // Step 4: Collect inputs
    let input_selector = Selector::parse("input").unwrap();
    let mut data = std::collections::HashMap::new();
    
    for input in form.select(&input_selector) {
        if let Some(name) = input.value().attr("name") {
            let value = input.value().attr("value").unwrap_or("");
            data.insert(name.to_string(), value.to_string());
        }
    }

    // Step 5: Inject credentials
    data.insert("username".to_string(), creds.username.clone());
    data.insert("password".to_string(), creds.password.clone());

    // Resolve URL
    let post_url = if action.starts_with("http") {
        Url::parse(action).map_err(|e| e.to_string())?
    } else {
        page_url.join(action).map_err(|e| e.to_string())?
    };

    // Step 6: Submit authentication
    let _resp = client.post(post_url)
        .form(&data)
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .map_err(|e| format!("Submit auth failed: {}", e))?;

    Ok(())
}
