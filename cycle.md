# Wi-Fi Monitor Request Cycle

This document details the exact HTTP request cycle and network lifecycle implemented by the Wi-Fi monitor.

```mermaid
sequenceDiagram
    autonumber
    participant Client as Wi-Fi Monitor Worker
    participant Firefox as detectportal.firefox.com
    participant NeverSSL as neverssl.com
    participant Fortinet as Fortinet Captive Portal

    loop Every 5 Seconds
        Note over Client,Firefox: 1. Connectivity Health Check
        Client->>Firefox: GET http://detectportal.firefox.com/success.txt
        alt Response contains "success"
            Firefox-->>Client: 200 OK ("success\n")
            Note over Client: Internet Connected (Sleep 5s)
        else Offline / Intercepted
            Firefox-->>Client: Timeout or Intercepted Page
            Note over Client: State -> Reconnecting

            Note over Client,NeverSSL: 2. Trigger Portal Interception
            Client->>NeverSSL: GET http://neverssl.com
            Fortinet-->>Client: 200 OK (HTML with window.location="...")

            Note over Client,Fortinet: 3. Load Login Page & Extract Tokens
            Client->>Fortinet: GET <login_url> (ignore SSL warnings)
            Fortinet-->>Client: 200 OK (Login Form HTML)
            Note over Client: Scrape form action & hidden inputs (magic tokens)

            Note over Client,Fortinet: 4. Submit Authentication Payload
            Client->>Fortinet: POST <post_url> (credentials + hidden tokens)
            Fortinet-->>Client: 200/302 (Session Authenticated)

            Note over Client,Firefox: 5. Verify Connectivity
            Note over Client: Wait 2s (allow gateway to update MAC ACL)
            Client->>Firefox: GET http://detectportal.firefox.com/success.txt
            alt Authenticated
                Firefox-->>Client: 200 OK ("success\n")
                Note over Client: State -> Connected
            else Failed
                Firefox-->>Client: Error / Intercepted
                Note over Client: State -> AuthFailed
            end
        end
    end
```

---

## Detailed Step-by-Step Request Flow

### 1. Connectivity Health Check
* **Method & URL:** `GET http://detectportal.firefox.com/success.txt`
* **Timeout:** 5 seconds
* **Purpose:** Determines if device has genuine access to the public internet.
* **Success Criteria:** Response body contains the string `success`.
* **Flow Branch:**
  * **Success:** App enters `Connected` state and sleeps for 5 seconds.
  * **Failure / Interception:** App enters `Reconnecting` state and initiates the authentication cycle.

---

### 2. Captive Portal Interception Trigger
* **Method & URL:** `GET http://neverssl.com`
* **Timeout:** 10 seconds
* **Purpose:** Forces the captive portal / firewall gateway to intercept unencrypted HTTP traffic (Port 80) without encountering TLS/HTTPS certificate mismatch errors.
* **Gateway Response:** The Fortinet appliance intercepts the packet and returns an HTML payload with an embedded JavaScript redirect:
  ```html
  <script>window.location="https://portal.domain:1003/login?..."</script>
  ```
* **Extraction:** The client extracts the URL string enclosed within `window.location="..."`.

---

### 3. Login Page & Token Scraping
* **Method & URL:** `GET <login_url>`
* **Timeout:** 10 seconds
* **TLS Config:** `danger_accept_invalid_certs(true)` (accepts internal/self-signed gateway certificates).
* **Purpose:** Loads the portal interface to obtain dynamic session tokens.
* **Extraction Process:**
  1. Parses the HTML DOM for the primary `<form>`.
  2. Resolves the submission target URL from the `action` attribute.
  3. Scrapes all `<input>` elements to collect hidden parameters (e.g., `magic` tokens, CSRF tokens, redirection flags).

---

### 4. Credential Injection & Authentication Submission
* **Method & URL:** `POST <post_url>`
* **Timeout:** 10 seconds
* **Content-Type:** `application/x-www-form-urlencoded`
* **Payload Structure:**
  * Injected fields: `username` and `password`
  * Preserved fields: All hidden/default form inputs collected in Step 3
* **Gateway Action:** The portal validates the credentials, registers the client's MAC/IP address as authorized, and opens outbound firewall rules.

---

### 5. Verification & Confirmation Check
* **Delay:** 2-second sleep (allows the gateway to update routing and MAC whitelist tables).
* **Method & URL:** `GET http://detectportal.firefox.com/success.txt`
* **Timeout:** 5 seconds
* **Outcome:**
  * **Success (`"success"` returned):** Connection is active; state becomes `Connected`.
  * **Failure:** State becomes `AuthFailed`. The monitor continues the cycle on the next 5-second interval.
