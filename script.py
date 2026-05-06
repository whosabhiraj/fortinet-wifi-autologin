import os
import re
import time
import requests
from bs4 import BeautifulSoup
import urllib3

# Suppress the unverified HTTPS warnings for clean console output
urllib3.disable_warnings(urllib3.exceptions.InsecureRequestWarning)

# Credentials come from the environment
USERNAME = os.environ["WIFI_USERNAME"]
PASSWORD = os.environ["WIFI_PASSWORD"]

# Endpoints for connection checking and portal triggering
CHECK_URL = "http://detectportal.firefox.com/success.txt"
REDIRECT_TRIGGER_URL = "http://neverssl.com"

def check_connection(session):
    """
    Checks for an active internet connection.
    Returns True if the specific success string is received, False otherwise.
    """
    try:
        response = session.get(CHECK_URL, timeout=5)
        if "success" in response.text:
            return True
        return False
    except requests.RequestException:
        # A RequestException indicates the network is entirely unreachable or timing out
        return False

def authenticate():
    """
    Executes the login process against the Fortinet portal.
    """
    print("Initiating authentication sequence...")
    # Using a fresh session prevents cached cookies from interfering with the portal's token generation
    session = requests.Session()
    
    try:
        # Step 1: Trigger the captive portal redirect
        r = session.get(REDIRECT_TRIGGER_URL, timeout=10)
        
        m = re.search(r'window\.location="([^"]+)"', r.text)
        if not m:
            print("No redirect URL found in the response. The portal may be down.")
            return

        login_url = m.group(1)
        
        # Step 2: Load the actual login page to acquire the token
        page = session.get(login_url, timeout=10, verify=False)
        
        # Step 3: Parse the HTML form
        soup = BeautifulSoup(page.text, "html.parser")
        form = soup.find("form")
        if not form:
            print("No form found on the parsed login page.")
            return

        action = form.get("action") or page.url
        
        # Step 4: Collect all hidden form inputs, including the 'magic' token
        data = {}
        for inp in form.find_all("input"):
            name = inp.get("name")
            value = inp.get("value", "")
            if name:
                data[name] = value

        # Step 5: Inject the credentials
        data["username"] = USERNAME
        data["password"] = PASSWORD

        post_url = action if action.startswith("http") else requests.compat.urljoin(page.url, action)

        # Step 6: Submit the authentication payload
        session.post(post_url, data=data, timeout=10, verify=False, allow_redirects=False)
        print("Authentication payload delivered.")
        
    except requests.RequestException as e:
        print(f"Network error encountered during the login sequence: {e}")

def main():
    """
    The main monitoring loop.
    """
    print("Initializing network monitor. Checking connection every 5 seconds...")
    monitor_session = requests.Session()
    
    while True:
        current_time = time.strftime('%Y-%m-%d %H:%M:%S')
        is_connected = check_connection(monitor_session)
        
        if is_connected:
            # Uncomment the next line if you want continuous confirmation, 
            # otherwise it remains silent while connected to reduce console clutter.
            print(f"[{current_time}] Connection active.")
            pass
        else:
            print(f"[{current_time}] Connection offline or portal intercepted.")
            authenticate()
            
            # Allow the network to register the authenticated MAC address before re-checking
            time.sleep(2) 
            
            if check_connection(monitor_session):
                print(f"[{time.strftime('%Y-%m-%d %H:%M:%S')}] Connection successfully restored.")
            else:
                print(f"[{time.strftime('%Y-%m-%d %H:%M:%S')}] Authentication failed. Retrying in the next cycle.")
                
        time.sleep(5)

if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        print("\nNetwork monitor terminated by user.")